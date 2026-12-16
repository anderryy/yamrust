use rodio::source::SeekError;
use rodio::{Decoder, OutputStream, Sink, Source};
use std::f32::consts::{FRAC_PI_2, PI};
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const EQ_BAND_FREQS: [f32; 5] = [60.0, 230.0, 910.0, 3600.0, 14000.0];
const EQ_BAND_Q: f32 = 1.1;

#[derive(Debug, Clone, Default)]
pub struct AudioState {
    pub is_loaded: bool,
    pub is_paused: bool,
    pub position_secs: f32,
    pub track_finished: bool,
    pub energy: f32,
}

enum AudioCmd {
    Play(u64, Vec<u8>, f32, f32),
    Pause,
    Resume,
    Stop,
    SetVolume(f32),
    SetCrossfade(f32),
    SetSpeed(f32),
    Seek(u64, f32),
}

struct FadingSink {
    sink: Sink,
    started_at: Instant,
    duration_secs: f32,
    start_factor: f32,
}

#[derive(Clone, Copy)]
struct BiquadBand {
    cached_tenths: i32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: [f32; 2],
    x2: [f32; 2],
    y1: [f32; 2],
    y2: [f32; 2],
}

impl Default for BiquadBand {
    fn default() -> Self {
        Self {
            cached_tenths: 0,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: [0.0; 2],
            x2: [0.0; 2],
            y1: [0.0; 2],
            y2: [0.0; 2],
        }
    }
}

impl BiquadBand {
    fn update_coeffs(&mut self, freq_hz: f32, sample_rate: f32, gain_tenths: i32) {
        self.cached_tenths = gain_tenths;
        if gain_tenths == 0 || sample_rate <= 0.0 || freq_hz >= sample_rate * 0.45 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let db = (gain_tenths as f32 / 10.0).clamp(-12.0, 12.0);
        let a = 10.0f32.powf(db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * EQ_BAND_Q);
        let a0 = 1.0 + alpha / a;

        self.b0 = (1.0 + alpha * a) / a0;
        self.b1 = (-2.0 * cos_w0) / a0;
        self.b2 = (1.0 - alpha * a) / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha / a) / a0;
    }

    #[inline]
    fn process(&mut self, ch: usize, x: f32) -> f32 {
        if self.cached_tenths == 0 {
            return x;
        }
        let y = self.b0 * x + self.b1 * self.x1[ch] + self.b2 * self.x2[ch]
            - self.a1 * self.y1[ch]
            - self.a2 * self.y2[ch];
        self.x2[ch] = self.x1[ch];
        self.x1[ch] = x;
        self.y2[ch] = self.y1[ch];
        self.y1[ch] = if y.is_finite() { y } else { 0.0 };
        self.y1[ch]
    }
}

mod spectrum;
use spectrum::{Spectrum, FFT_LEN};

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScopeMode {
    Fl,
    Spectrum,
    Waveform,
}

const MIX_RATE: u32 = 48000;
const SCOPE_LEN: usize = 1152;
// Leave a full window of headroom while the UI copies the latest frames.
const RING_LEN: usize = FFT_LEN * 2;
struct Scope {
    samples: Vec<AtomicU32>,
    cursor: AtomicU64,
}

impl Scope {
    fn new() -> Self {
        Self {
            samples: (0..RING_LEN).map(|_| AtomicU32::new(0)).collect(),
            cursor: AtomicU64::new(0),
        }
    }
    fn push(&self, left: f32, right: f32) {
        let n = self.cursor.load(Ordering::Relaxed);
        // The mixer is the sole writer. Publish a stereo pair as one atomic word.
        let pcm = |v: f32| (v.clamp(-1., 1.) * 32767.) as i16 as u16 as u32;
        self.samples[n as usize % RING_LEN]
            .store(pcm(left) | (pcm(right) << 16), Ordering::Relaxed);
        self.cursor.store(n.wrapping_add(1), Ordering::Release);
    }
    fn recent(&self, len: usize) -> impl Iterator<Item = (i16, i16)> + '_ {
        let start = self.cursor.load(Ordering::Acquire) as usize % RING_LEN + RING_LEN - len;
        (start..start + len).map(|i| {
            let pair = self.samples[i % RING_LEN].load(Ordering::Relaxed);
            (pair as i16, (pair >> 16) as i16)
        })
    }
    fn snapshot(&self) -> Vec<i16> {
        // Pick a single channel for the entire sweep. Switching per sample
        // creates spikes that neither channel contains, especially in stereo.
        let mut frames = [(0i16, 0i16); SCOPE_LEN];
        let (mut left, mut right) = (0i64, 0i64);
        for (frame, (l, r)) in frames.iter_mut().zip(self.recent(SCOPE_LEN)) {
            *frame = (l, r);
            left += i64::from(l).pow(2);
            right += i64::from(r).pow(2);
        }
        frames
            .chunks_exact(4)
            .map(|group| {
                group
                    .iter()
                    .map(|&(l, r)| if left >= right { l } else { r })
                    .max_by_key(|v| v.unsigned_abs())
                    .unwrap_or_default()
            })
            .collect()
    }
}

struct MonitoredMix {
    inner: rodio::dynamic_mixer::DynamicMixer<f32>,
    scope: Arc<Scope>,
    left: Option<f32>,
}

impl Iterator for MonitoredMix {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        // Keep the bus alive between tracks. Only silence is written when idle.
        let x = self.inner.next().unwrap_or(0.);
        if let Some(left) = self.left.take() {
            self.scope.push(left, x);
        } else {
            self.left = Some(x);
        }
        Some(x)
    }
}
impl Source for MonitoredMix {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        MIX_RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

pub struct AudioPlayer {
    scope: Arc<Scope>,
    spectrum: Spectrum,
    tx: Sender<AudioCmd>,
    state: Arc<Mutex<AudioState>>,
    play_seq: Arc<AtomicU64>,
    normalize_enabled: Arc<AtomicBool>,
    eq_tenths: Arc<[AtomicI32; 5]>,
    energy_bits: Arc<AtomicU32>,
}

struct ProcessedSource<S> {
    inner: S,
    gain: f32,
    normalize_enabled: Arc<AtomicBool>,
    eq_tenths: Arc<[AtomicI32; 5]>,
    bands: [BiquadBand; 5],
    sample_idx: u32,
    ch_count: usize,
    sample_rate: f32,
    energy_bits: Arc<AtomicU32>,
    meter_sum_sq: f32,
    meter_count: u32,
}

impl<S> ProcessedSource<S>
where
    S: Source<Item = i16>,
{
    fn new(
        inner: S,
        gain: f32,
        normalize_enabled: Arc<AtomicBool>,
        eq_tenths: Arc<[AtomicI32; 5]>,
        energy_bits: Arc<AtomicU32>,
    ) -> Self {
        let ch_count = inner.channels().max(1) as usize;
        let sample_rate = inner.sample_rate().max(8000) as f32;
        let mut bands = [BiquadBand::default(); 5];
        for i in 0..5 {
            let gt = eq_tenths[i].load(Ordering::Relaxed);
            bands[i].update_coeffs(EQ_BAND_FREQS[i], sample_rate, gt);
        }
        Self {
            inner,
            gain,
            normalize_enabled,
            eq_tenths,
            bands,
            sample_idx: 0,
            ch_count,
            sample_rate,
            energy_bits,
            meter_sum_sq: 0.0,
            meter_count: 0,
        }
    }

    #[inline]
    fn refresh_eq_if_needed(&mut self) {
        for i in 0..5 {
            let target = self.eq_tenths[i].load(Ordering::Relaxed);
            if target != self.bands[i].cached_tenths {
                self.bands[i].update_coeffs(EQ_BAND_FREQS[i], self.sample_rate, target);
            }
        }
    }
}

impl<S> Iterator for ProcessedSource<S>
where
    S: Source<Item = i16>,
{
    type Item = i16;

    #[inline]
    fn next(&mut self) -> Option<i16> {
        let sample = self.inner.next()?;
        if (self.sample_idx & 127) == 0 {
            self.refresh_eq_if_needed();
        }
        let ch = (self.sample_idx as usize % self.ch_count).min(1);
        self.sample_idx = self.sample_idx.wrapping_add(1);

        let mut x = sample as f32 / 32768.0;
        let mut eq_active = false;
        if self.ch_count <= 2 {
            for band in &mut self.bands {
                if band.cached_tenths != 0 {
                    eq_active = true;
                    x = band.process(ch, x);
                }
            }
        }

        let norm_on = self.normalize_enabled.load(Ordering::Relaxed);
        if norm_on {
            x *= self.gain;
        }

        self.meter_sum_sq += x * x;
        self.meter_count += 1;
        if self.meter_count >= 1024 {
            let rms = (self.meter_sum_sq / self.meter_count as f32).sqrt();
            let scaled = (rms / 0.34).clamp(0.0, 1.0);
            self.energy_bits.store(scaled.to_bits(), Ordering::Relaxed);
            self.meter_sum_sq = 0.0;
            self.meter_count = 0;
        }

        if !norm_on && !eq_active {
            return Some(sample);
        }
        Some(soft_limit_i16(x))
    }
}

impl<S> Source for ProcessedSource<S>
where
    S: Source<Item = i16>,
{
    #[inline]
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }

    #[inline]
    fn channels(&self) -> u16 {
        self.inner.channels()
    }

    #[inline]
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    #[inline]
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    #[inline]
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.meter_count = 0;
        self.meter_sum_sq = 0.0;
        self.sample_idx = 0;
        for band in &mut self.bands {
            band.x1 = [0.0; 2];
            band.x2 = [0.0; 2];
            band.y1 = [0.0; 2];
            band.y2 = [0.0; 2];
        }
        self.inner.try_seek(pos)
    }
}

/// Computes target linear gain from active signal RMS targeting ~-14.9 dBFS (0.18).
pub fn compute_normalization_gain(rms: f32) -> f32 {
    if !rms.is_finite() || rms <= 0.001 {
        return 1.0;
    }
    const TARGET_RMS: f32 = 0.18;
    (TARGET_RMS / rms).clamp(0.32, 1.75)
}

/// Smooth soft-knee limiter above 0.85 full-scale to prevent digital clipping on boosts.
#[inline]
pub fn soft_limit_i16(sample: f32) -> i16 {
    let abs = sample.abs();
    let limited = if abs <= 0.85 {
        sample
    } else {
        let over = abs - 0.85;
        let knee = 0.85 + 0.145 * (over / (over + 0.35));
        knee.copysign(sample)
    };
    (limited.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

/// Equal-power crossfade factors `(outgoing, incoming)` for normalized progress `t in [0.0, 1.0]`.
#[inline]
pub fn crossfade_gains(t: f32) -> (f32, f32) {
    let clamped = t.clamp(0.0, 1.0);
    let angle = clamped * FRAC_PI_2;
    (angle.cos().max(0.0), angle.sin().max(0.0))
}

#[derive(Clone)]
struct SharedBytes(Arc<Vec<u8>>);

impl AsRef<[u8]> for SharedBytes {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

fn estimate_track_gain(bytes: SharedBytes) -> f32 {
    let Ok(decoder) = Decoder::new(Cursor::new(bytes)) else {
        return 1.0;
    };
    let mut sum_sq: f64 = 0.0;
    let mut active_count: u64 = 0;

    for sample in decoder.take(900_000) {
        let norm = sample as f64 / 32768.0;
        if norm.abs() >= 0.004 {
            sum_sq += norm * norm;
            active_count += 1;
        }
    }

    if active_count < 2000 {
        return 1.0;
    }
    let rms = (sum_sq / active_count as f64).sqrt() as f32;
    compute_normalization_gain(rms)
}

impl AudioPlayer {
    pub fn new(
        initial_crossfade_secs: f32,
        initial_normalize: bool,
        initial_eq: [f32; 5],
        initial_speed: f32,
    ) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel::<AudioCmd>();
        let state = Arc::new(Mutex::new(AudioState::default()));
        let state_bg = Arc::clone(&state);
        let play_seq = Arc::new(AtomicU64::new(0));
        let seq_bg = Arc::clone(&play_seq);
        let normalize_enabled = Arc::new(AtomicBool::new(initial_normalize));
        let norm_bg = Arc::clone(&normalize_enabled);
        let eq_tenths = Arc::new(initial_eq.map(|db| AtomicI32::new((db * 10.0).round() as i32)));
        let eq_bg = Arc::clone(&eq_tenths);
        let energy_bits = Arc::new(AtomicU32::new(0f32.to_bits()));
        let energy_bg = Arc::clone(&energy_bits);

        let scope = Arc::new(Scope::new());
        let scope_bg = scope.clone();
        let (init_tx, init_rx) = mpsc::channel::<Result<(), String>>();

        std::thread::spawn(move || {
            let stream_res = OutputStream::try_default();
            let (_stream, stream_handle) = match stream_res {
                Ok(pair) => pair,
                Err(e) => {
                    let _ = init_tx.send(Err(format!("Не удалось инициализировать аудио: {e}")));
                    return;
                }
            };

            let (mixer, inner) = rodio::dynamic_mixer::mixer::<f32>(2, MIX_RATE);
            if let Err(e) = stream_handle.play_raw(MonitoredMix {
                inner,
                scope: scope_bg,
                left: None,
            }) {
                let _ = init_tx.send(Err(format!("Ошибка вывода аудио: {e}")));
                return;
            }
            let _ = init_tx.send(Ok(()));
            let mut sink: Option<Sink> = None;
            let mut fading_out: Option<FadingSink> = None;
            let mut fade_in: Option<(Instant, f32)> = None;
            let mut master_volume: f32 = 0.8;
            let mut crossfade_secs: f32 = initial_crossfade_secs.clamp(0.0, 8.0);
            let mut playback_speed: f32 = initial_speed.clamp(0.75, 1.5);
            let mut base_pos_secs: f32 = 0.0;
            let mut play_started_at: Option<Instant> = None;
            let mut paused = false;
            let mut active_seq: u64 = 0;
            let mut active_duration_secs: f32 = 0.0;
            let mut early_finished_sent_seq: u64 = 0;

            loop {
                // A command wakes the worker immediately, even when the track is paused.
                let first = match rx.recv_timeout(Duration::from_millis(12)) {
                    Ok(cmd) => Some(cmd),
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                };
                let mut commands = first.into_iter().chain(rx.try_iter()).peekable();
                while let Some(cmd) = commands.next() {
                    if matches!(cmd, AudioCmd::Seek(..))
                        && matches!(commands.peek(), Some(AudioCmd::Seek(..)))
                    {
                        continue;
                    }
                    match cmd {
                        AudioCmd::Play(seq, bytes, vol, duration_hint_secs) => {
                            if seq < seq_bg.load(Ordering::Acquire) {
                                continue;
                            }
                            active_seq = seq;
                            master_volume = vol.clamp(0.0, 1.0);
                            early_finished_sent_seq = 0;

                            let shared = SharedBytes(Arc::new(bytes));
                            let gain = if norm_bg.load(Ordering::Relaxed) {
                                estimate_track_gain(shared.clone())
                            } else {
                                1.0
                            };
                            let should_crossfade =
                                crossfade_secs > 0.05 && !paused && sink.is_some();

                            if let Some(prev_fading) = fading_out.take() {
                                prev_fading.sink.stop();
                            }

                            let prev_fade_factor = fade_in
                                .map(|(st, dur)| {
                                    crossfade_gains(st.elapsed().as_secs_f32() / dur.max(0.05)).1
                                })
                                .unwrap_or(1.0);
                            fade_in = None;

                            if let Some(old) = sink.take() {
                                if should_crossfade && !old.empty() {
                                    fading_out = Some(FadingSink {
                                        sink: old,
                                        started_at: Instant::now(),
                                        duration_secs: crossfade_secs,
                                        start_factor: prev_fade_factor,
                                    });
                                } else {
                                    old.stop();
                                }
                            }

                            match Decoder::new(Cursor::new(shared)) {
                                Ok(source) => {
                                    let detected_dur = source
                                        .total_duration()
                                        .map(|d| d.as_secs_f32())
                                        .unwrap_or(0.0);
                                    active_duration_secs = if duration_hint_secs > 1.0 {
                                        duration_hint_secs
                                    } else {
                                        detected_dur
                                    };

                                    let wrapped = ProcessedSource::new(
                                        source,
                                        gain,
                                        Arc::clone(&norm_bg),
                                        Arc::clone(&eq_bg),
                                        Arc::clone(&energy_bg),
                                    );
                                    {
                                        let (new_sink, output) = Sink::new_idle();
                                        new_sink.set_speed(playback_speed);
                                        if should_crossfade {
                                            new_sink.set_volume(0.0);
                                            fade_in = Some((Instant::now(), crossfade_secs));
                                        } else {
                                            new_sink.set_volume(master_volume);
                                        }
                                        new_sink.append(wrapped);
                                        mixer.add(output);
                                        sink = Some(new_sink);
                                        base_pos_secs = 0.0;
                                        play_started_at = Some(Instant::now());
                                        paused = false;
                                        if let Ok(mut st) = state_bg.lock() {
                                            st.is_loaded = true;
                                            st.is_paused = false;
                                            st.position_secs = 0.0;
                                            st.track_finished = false;
                                        }
                                    }
                                }
                                Err(_) => {
                                    if active_seq == seq_bg.load(Ordering::Acquire) {
                                        if let Ok(mut st) = state_bg.lock() {
                                            st.is_loaded = false;
                                            st.track_finished = true;
                                        }
                                    }
                                }
                            }
                        }
                        AudioCmd::Pause => {
                            if let Some(prev_fading) = fading_out.take() {
                                prev_fading.sink.stop();
                            }
                            fade_in = None;
                            energy_bg.store(0f32.to_bits(), Ordering::Relaxed);
                            if let Some(ref s) = sink {
                                s.set_volume(master_volume);
                                if !paused {
                                    s.pause();
                                    if let Some(started) = play_started_at.take() {
                                        base_pos_secs +=
                                            started.elapsed().as_secs_f32() * playback_speed;
                                    }
                                    paused = true;
                                    if let Ok(mut st) = state_bg.lock() {
                                        st.is_paused = true;
                                        st.position_secs = base_pos_secs;
                                        st.energy = 0.0;
                                    }
                                }
                            }
                        }
                        AudioCmd::Resume => {
                            if let Some(ref s) = sink {
                                if paused {
                                    s.set_volume(master_volume);
                                    s.play();
                                    play_started_at = Some(Instant::now());
                                    paused = false;
                                    if let Ok(mut st) = state_bg.lock() {
                                        st.is_paused = false;
                                    }
                                }
                            }
                        }
                        AudioCmd::Stop => {
                            if let Some(prev_fading) = fading_out.take() {
                                prev_fading.sink.stop();
                            }
                            fade_in = None;
                            energy_bg.store(0f32.to_bits(), Ordering::Relaxed);
                            if let Some(old) = sink.take() {
                                old.stop();
                            }
                            base_pos_secs = 0.0;
                            active_duration_secs = 0.0;
                            early_finished_sent_seq = 0;
                            play_started_at = None;
                            paused = false;
                            if active_seq == seq_bg.load(Ordering::Acquire) {
                                if let Ok(mut st) = state_bg.lock() {
                                    *st = AudioState::default();
                                }
                            }
                        }
                        AudioCmd::SetVolume(v) => {
                            master_volume = v.clamp(0.0, 1.0);
                            if let Some(ref s) = sink {
                                let factor = fade_in
                                    .map(|(st, dur)| {
                                        crossfade_gains(st.elapsed().as_secs_f32() / dur.max(0.05))
                                            .1
                                    })
                                    .unwrap_or(1.0);
                                s.set_volume(master_volume * factor);
                            }
                        }
                        AudioCmd::SetCrossfade(secs) => {
                            crossfade_secs = secs.clamp(0.0, 8.0);
                        }
                        AudioCmd::SetSpeed(sp) => {
                            let next_speed = sp.clamp(0.75, 1.5);
                            if !paused {
                                if let Some(started) = play_started_at.take() {
                                    base_pos_secs +=
                                        started.elapsed().as_secs_f32() * playback_speed;
                                    play_started_at = Some(Instant::now());
                                }
                            }
                            playback_speed = next_speed;
                            if let Some(ref s) = sink {
                                s.set_speed(playback_speed);
                            }
                        }
                        AudioCmd::Seek(seq, secs) => {
                            if active_seq != seq || seq_bg.load(Ordering::Acquire) != seq {
                                continue;
                            }
                            if let Some(prev_fading) = fading_out.take() {
                                prev_fading.sink.stop();
                            }
                            fade_in = None;
                            if let Some(ref s) = sink {
                                s.set_volume(master_volume);
                                // Rodio 0.19 Speed::try_seek multiplies the target by its factor.
                                let target =
                                    Duration::from_secs_f32(secs.max(0.0) / playback_speed);
                                if s.try_seek(target).is_ok() {
                                    early_finished_sent_seq = 0;
                                    base_pos_secs = secs.max(0.0);
                                    if !paused {
                                        play_started_at = Some(Instant::now());
                                    }
                                    if let Ok(mut st) = state_bg.lock() {
                                        st.position_secs = base_pos_secs;
                                        st.track_finished = false;
                                    }
                                } else if let Ok(mut st) = state_bg.lock() {
                                    st.position_secs = base_pos_secs
                                        + play_started_at
                                            .map(|t| t.elapsed().as_secs_f32() * playback_speed)
                                            .unwrap_or_default();
                                }
                            }
                        }
                    }
                }

                if let Some((started_at, dur)) = fade_in {
                    let progress = started_at.elapsed().as_secs_f32() / dur.max(0.05);
                    if progress >= 1.0 {
                        if let Some(ref s) = sink {
                            s.set_volume(master_volume);
                        }
                        fade_in = None;
                    } else if let Some(ref s) = sink {
                        let (_, incoming) = crossfade_gains(progress);
                        s.set_volume(master_volume * incoming);
                    }
                }

                if let Some(ref mut out) = fading_out {
                    let progress =
                        out.started_at.elapsed().as_secs_f32() / out.duration_secs.max(0.05);
                    if progress >= 1.0 || out.sink.empty() {
                        if let Some(done) = fading_out.take() {
                            done.sink.stop();
                        }
                    } else {
                        let (outgoing, _) = crossfade_gains(progress);
                        out.sink
                            .set_volume(master_volume * out.start_factor * outgoing);
                    }
                }

                if let Some(ref s) = sink {
                    if s.empty() {
                        sink = None;
                        fade_in = None;
                        play_started_at = None;
                        energy_bg.store(0f32.to_bits(), Ordering::Relaxed);
                        if active_seq == seq_bg.load(Ordering::Acquire) {
                            let already_early = early_finished_sent_seq == active_seq;
                            if let Ok(mut st) = state_bg.lock() {
                                st.is_loaded = false;
                                st.is_paused = false;
                                st.energy = 0.0;
                                if !already_early {
                                    st.track_finished = true;
                                }
                            }
                        }
                    } else if !paused {
                        let pos = base_pos_secs
                            + play_started_at
                                .map(|t| t.elapsed().as_secs_f32() * playback_speed)
                                .unwrap_or(0.0);
                        let trigger_early = crossfade_secs > 0.05
                            && active_duration_secs > crossfade_secs * 2.5 + 1.0
                            && pos
                                >= (active_duration_secs
                                    - (crossfade_secs + 0.35) * playback_speed)
                            && early_finished_sent_seq != active_seq
                            && active_seq == seq_bg.load(Ordering::Acquire);

                        if trigger_early {
                            early_finished_sent_seq = active_seq;
                        }

                        let live_energy = f32::from_bits(energy_bg.load(Ordering::Relaxed));
                        if let Ok(mut st) = state_bg.lock() {
                            st.position_secs = pos;
                            st.energy = live_energy;
                            if trigger_early {
                                st.track_finished = true;
                            }
                        }
                    }
                }
            }
        });

        init_rx
            .recv()
            .map_err(|e| format!("Ошибка потока аудио: {e}"))??;

        Ok(Self {
            scope,
            spectrum: Spectrum::new(),
            tx,
            state,
            play_seq,
            normalize_enabled,
            eq_tenths,
            energy_bits,
        })
    }

    pub fn play_bytes_with_duration(&self, bytes: Vec<u8>, volume: f32, duration_hint_secs: f32) {
        let seq = self.play_seq.fetch_add(1, Ordering::AcqRel) + 1;
        if let Ok(mut st) = self.state.lock() {
            st.is_loaded = true;
            st.is_paused = false;
            st.position_secs = 0.0;
            st.track_finished = false;
        }
        let _ = self
            .tx
            .send(AudioCmd::Play(seq, bytes, volume, duration_hint_secs));
    }

    pub fn set_crossfade(&self, secs: f32) {
        let _ = self.tx.send(AudioCmd::SetCrossfade(secs));
    }

    pub fn set_normalize(&self, enabled: bool) {
        self.normalize_enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn set_eq_bands(&self, bands_db: [f32; 5]) {
        for (i, db) in bands_db.iter().enumerate() {
            let tenths = (db.clamp(-12.0, 12.0) * 10.0).round() as i32;
            self.eq_tenths[i].store(tenths, Ordering::Relaxed);
        }
    }

    pub fn set_speed(&self, speed: f32) {
        let _ = self.tx.send(AudioCmd::SetSpeed(speed));
    }

    pub fn pause(&self) {
        self.energy_bits.store(0f32.to_bits(), Ordering::Relaxed);
        if let Ok(mut st) = self.state.lock() {
            if st.is_loaded {
                st.is_paused = true;
                st.energy = 0.0;
            }
        }
        let _ = self.tx.send(AudioCmd::Pause);
    }

    pub fn resume(&self) {
        if let Ok(mut st) = self.state.lock() {
            if st.is_loaded {
                st.is_paused = false;
            }
        }
        let _ = self.tx.send(AudioCmd::Resume);
    }

    pub fn stop(&self) {
        self.play_seq.fetch_add(1, Ordering::AcqRel);
        self.energy_bits.store(0f32.to_bits(), Ordering::Relaxed);
        if let Ok(mut st) = self.state.lock() {
            *st = AudioState::default();
        }
        let _ = self.tx.send(AudioCmd::Stop);
    }

    pub fn set_volume(&self, volume: f32) {
        let _ = self.tx.send(AudioCmd::SetVolume(volume));
    }

    pub fn scope(&mut self, mode: ScopeMode) -> Vec<i16> {
        match mode {
            ScopeMode::Waveform => self.scope.snapshot(),
            ScopeMode::Spectrum => self.spectrum.analyze(&self.scope, spectrum::Scale::Classic),
            ScopeMode::Fl => self.spectrum.analyze(&self.scope, spectrum::Scale::Fl),
        }
    }

    pub fn seek(&self, secs: f32) {
        if !secs.is_finite() {
            return;
        }
        if let Ok(mut st) = self.state.lock() {
            if st.is_loaded {
                st.position_secs = secs.max(0.0);
            }
        }
        let _ = self
            .tx
            .send(AudioCmd::Seek(self.play_seq.load(Ordering::Acquire), secs));
    }

    pub fn state(&self) -> AudioState {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn clear_finished(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.track_finished = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{compute_normalization_gain, crossfade_gains, soft_limit_i16, BiquadBand};

    #[test]
    fn output_follows_pause_seek_resume_and_mute() {
        use super::*;
        let (mixer, inner) = rodio::dynamic_mixer::mixer::<f32>(2, 48000);
        let scope = Arc::new(Scope::new());
        let mut bus = MonitoredMix {
            inner,
            scope: scope.clone(),
            left: None,
        };
        let (sink, output) = Sink::new_idle();
        let pcm = [vec![0.25f32; 96000], vec![-0.5; 96000]].concat();
        sink.append(rodio::buffer::SamplesBuffer::new(2, 48000, pcm));
        mixer.add(output);
        let mut block = || {
            for _ in 0..SCOPE_LEN * 6 {
                bus.next();
            }
            scope.snapshot()
        };
        assert!(block().iter().all(|v| *v > 0));
        sink.pause();
        assert!(block().iter().all(|v| *v == 0));
        std::thread::scope(|s| {
            let seek = s.spawn(|| sink.try_seek(Duration::from_millis(1200)));
            let deadline = Instant::now() + Duration::from_secs(2);
            while !seek.is_finished() && Instant::now() < deadline {
                block();
                std::thread::yield_now();
            }
            assert!(seek.join().unwrap().is_ok());
        });
        sink.play();
        assert!(block().iter().all(|v| *v < 0));
        sink.set_volume(0.);
        assert!(block().iter().all(|v| *v == 0));
    }
    #[test]
    fn waveform_does_not_splice_opposite_channels() {
        let scope = super::Scope::new();
        for n in 0..super::SCOPE_LEN {
            scope.push(0.6, if n % 8 == 0 { -0.8 } else { 0.0 });
        }
        assert!(scope.snapshot().iter().all(|x| *x > 0));
    }

    #[test]
    fn scope_observes_post_gain_mix_and_silence() {
        use super::*;
        let (mixer, inner) = rodio::dynamic_mixer::mixer::<f32>(2, 48000);
        let scope = Arc::new(Scope::new());
        let mut bus = MonitoredMix {
            inner,
            scope: scope.clone(),
            left: None,
        };
        for _ in 0..SCOPE_LEN * 2 {
            assert_eq!(bus.next(), Some(0.));
        }
        assert!(scope.snapshot().iter().all(|x| *x == 0));
        for v in [0.25, 0.5] {
            mixer.add(
                rodio::buffer::SamplesBuffer::new(2, 48000, vec![v; SCOPE_LEN * 4]).amplify(0.5),
            );
        }
        for _ in 0..SCOPE_LEN * 2 {
            assert_eq!(bus.next(), Some(0.375));
        }
        assert!(scope.snapshot().iter().all(|x| *x == 12287));
        for _ in 0..SCOPE_LEN * 6 {
            bus.next();
        }
        assert!(scope.snapshot().iter().all(|x| *x == 0));
    }

    #[test]
    fn normalization_clamps_quiet_and_loud_tracks() {
        assert!((compute_normalization_gain(0.18) - 1.0).abs() < 1e-3);
        assert!((compute_normalization_gain(0.60) - 0.32).abs() < 1e-3);
        assert!((compute_normalization_gain(0.05) - 1.75).abs() < 1e-3);
        assert!((compute_normalization_gain(0.0) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn soft_limiter_prevents_overflow() {
        assert_eq!(soft_limit_i16(0.5), 16384);
        let peak = soft_limit_i16(4.0);
        assert!(peak > 28000);
        let neg_peak = soft_limit_i16(-4.0);
        assert!(neg_peak >= -32767 && neg_peak < -28000);
    }

    #[test]
    fn equal_power_crossfade_preserves_energy() {
        let (out0, in0) = crossfade_gains(0.0);
        assert!((out0 - 1.0).abs() < 1e-5 && in0.abs() < 1e-5);
        let (out_mid, in_mid) = crossfade_gains(0.5);
        assert!((out_mid * out_mid + in_mid * in_mid - 1.0).abs() < 1e-4);
        let (out1, in1) = crossfade_gains(1.0);
        assert!(out1.abs() < 1e-5 && (in1 - 1.0).abs() < 1e-5);
    }

    #[test]
    fn biquad_eq_flat_and_boost_behave_cleanly() {
        let mut band = BiquadBand::default();
        assert_eq!(band.process(0, 0.5), 0.5);
        band.update_coeffs(60.0, 44100.0, 60);
        let out = band.process(0, 0.25);
        assert!(out.is_finite() && out > 0.25);
    }
}
