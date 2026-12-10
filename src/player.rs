use rodio::{Decoder, OutputStream, Sink};
use std::io::Cursor;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct AudioState {
    pub is_loaded: bool,
    pub is_paused: bool,
    pub position_secs: f32,
    pub track_finished: bool,
}

enum AudioCmd {
    Play(u64, Vec<u8>, f32),
    Pause,
    Resume,
    Stop,
    SetVolume(f32),
    Seek(f32),
}

pub struct AudioPlayer {
    tx: Sender<AudioCmd>,
    state: Arc<Mutex<AudioState>>,
    play_seq: Arc<AtomicU64>,
}

impl AudioPlayer {
    pub fn new() -> Result<Self, String> {
        let (tx, rx) = mpsc::channel::<AudioCmd>();
        let state = Arc::new(Mutex::new(AudioState::default()));
        let state_bg = Arc::clone(&state);
        let play_seq = Arc::new(AtomicU64::new(0));
        let seq_bg = Arc::clone(&play_seq);

        let (init_tx, init_rx) = mpsc::channel::<Result<(), String>>();

        std::thread::spawn(move || {
            let stream_res = OutputStream::try_default();
            let (_stream, stream_handle) = match stream_res {
                Ok(pair) => {
                    let _ = init_tx.send(Ok(()));
                    pair
                }
                Err(e) => {
                    let _ = init_tx.send(Err(format!("Не удалось инициализировать аудио: {e}")));
                    return;
                }
            };

            let mut sink: Option<Sink> = None;
            let mut base_pos_secs: f32 = 0.0;
            let mut play_started_at: Option<Instant> = None;
            let mut paused = false;
            let mut active_seq: u64 = 0;

            loop {
                // Process all pending commands
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        AudioCmd::Play(seq, bytes, vol) => {
                            // Skip stale queued decodes when skipping tracks rapidly
                            if seq < seq_bg.load(Ordering::Acquire) {
                                continue;
                            }
                            active_seq = seq;
                            let volume = vol.clamp(0.0, 1.0);
                            if let Some(old) = sink.take() {
                                old.stop();
                            }
                            match Decoder::new(Cursor::new(bytes)) {
                                Ok(source) => {
                                    if let Ok(new_sink) = Sink::try_new(&stream_handle) {
                                        new_sink.set_volume(volume);
                                        new_sink.append(source);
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
                            if let Some(ref s) = sink {
                                if !paused {
                                    s.pause();
                                    if let Some(started) = play_started_at.take() {
                                        base_pos_secs += started.elapsed().as_secs_f32();
                                    }
                                    paused = true;
                                    if let Ok(mut st) = state_bg.lock() {
                                        st.is_paused = true;
                                        st.position_secs = base_pos_secs;
                                    }
                                }
                            }
                        }
                        AudioCmd::Resume => {
                            if let Some(ref s) = sink {
                                if paused {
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
                            if let Some(old) = sink.take() {
                                old.stop();
                            }
                            base_pos_secs = 0.0;
                            play_started_at = None;
                            paused = false;
                            if active_seq == seq_bg.load(Ordering::Acquire) {
                                if let Ok(mut st) = state_bg.lock() {
                                    *st = AudioState::default();
                                }
                            }
                        }
                        AudioCmd::SetVolume(v) => {
                            if let Some(ref s) = sink {
                                s.set_volume(v.clamp(0.0, 1.0));
                            }
                        }
                        AudioCmd::Seek(secs) => {
                            if let Some(ref s) = sink {
                                let target = Duration::from_secs_f32(secs.max(0.0));
                                if s.try_seek(target).is_ok() {
                                    base_pos_secs = secs.max(0.0);
                                    if !paused {
                                        play_started_at = Some(Instant::now());
                                    }
                                    if let Ok(mut st) = state_bg.lock() {
                                        st.position_secs = base_pos_secs;
                                    }
                                }
                            }
                        }
                    }
                }

                // Update playback position and check completion
                if let Some(ref s) = sink {
                    if s.empty() {
                        sink = None;
                        play_started_at = None;
                        if active_seq == seq_bg.load(Ordering::Acquire) {
                            if let Ok(mut st) = state_bg.lock() {
                                st.is_loaded = false;
                                st.is_paused = false;
                                st.track_finished = true;
                            }
                        }
                    } else if !paused {
                        let pos = base_pos_secs
                            + play_started_at
                                .map(|t| t.elapsed().as_secs_f32())
                                .unwrap_or(0.0);
                        if let Ok(mut st) = state_bg.lock() {
                            st.position_secs = pos;
                        }
                    }
                }

                std::thread::sleep(Duration::from_millis(80));
            }
        });

        init_rx
            .recv()
            .map_err(|e| format!("Ошибка потока аудио: {e}"))??;

        Ok(Self {
            tx,
            state,
            play_seq,
        })
    }

    pub fn play_bytes(&self, bytes: Vec<u8>, volume: f32) {
        let seq = self.play_seq.fetch_add(1, Ordering::AcqRel) + 1;
        if let Ok(mut st) = self.state.lock() {
            st.is_loaded = true;
            st.is_paused = false;
            st.position_secs = 0.0;
            st.track_finished = false;
        }
        let _ = self.tx.send(AudioCmd::Play(seq, bytes, volume));
    }

    pub fn pause(&self) {
        if let Ok(mut st) = self.state.lock() {
            if st.is_loaded {
                st.is_paused = true;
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
        if let Ok(mut st) = self.state.lock() {
            *st = AudioState::default();
        }
        let _ = self.tx.send(AudioCmd::Stop);
    }

    pub fn set_volume(&self, volume: f32) {
        let _ = self.tx.send(AudioCmd::SetVolume(volume));
    }

    pub fn seek(&self, secs: f32) {
        if let Ok(mut st) = self.state.lock() {
            if st.is_loaded {
                st.position_secs = secs.max(0.0);
            }
        }
        let _ = self.tx.send(AudioCmd::Seek(secs));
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
