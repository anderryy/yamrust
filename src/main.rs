#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api;
mod config;
mod discord;
mod instance;
mod oauth;
mod player;
mod smtc;
mod taskbar;
mod tray;
#[cfg(bundled_webview_loader)]
mod webview_loader;

use api::{TrackView, YandexMusicClient};
use config::{load_config, local_data_dir, save_config, AppConfig};
use discord::{DiscordPresence, DiscordRpcClient};
use player::{AudioPlayer, ScopeMode};
use serde::{Deserialize, Serialize};
use smtc::{SmtcAction, SmtcController};
use std::borrow::Cow;
use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
#[cfg(target_os = "windows")]
use tao::platform::windows::WindowExtWindows;
use tao::window::{Icon, Window, WindowBuilder};
use taskbar::{TaskbarAction, TaskbarController};
use tray::{TrayAction, TrayController};
use wry::http::{header::CONTENT_TYPE, Response};
use wry::{WebContext, WebViewBuilder};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_WEB_BASE: &str = "https://github.com/anderryy/yamrust";
const GITHUB_RELEASES_URL: &str = "https://api.github.com/repos/anderryy/yamrust/releases/latest";

/// Maps a relative UI or asset key to its expected path under `base`.
fn disk_path_for_rel(base: &std::path::Path, rel: &str) -> Option<std::path::PathBuf> {
    if let Some(asset_rel) = rel.strip_prefix("assets/") {
        if matches!(
            asset_rel,
            "logo.svg" | "icon_64.png" | "icon_256.png" | "icon_64.rgba"
        ) {
            return Some(base.join("assets").join(asset_rel));
        }
        return None;
    }
    if matches!(
        rel,
        "index.html" | "tokens.css" | "base.css" | "app.css" | "app.js"
    ) {
        return Some(base.join("ui").join(rel));
    }
    None
}

/// Reads a UI or brand asset from `ui/` or `assets/` next to the executable
/// (falling back to `CARGO_MANIFEST_DIR` only in debug builds).
fn read_disk_asset(rel: &str) -> Option<Vec<u8>> {
    if rel.contains("..") {
        return None;
    }
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            if let Some(p) = disk_path_for_rel(exe_dir, rel) {
                if let Ok(bytes) = std::fs::read(&p) {
                    return Some(bytes);
                }
            }
        }
    }
    #[cfg(debug_assertions)]
    {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        if let Some(p) = disk_path_for_rel(manifest_dir, rel) {
            if let Ok(bytes) = std::fs::read(&p) {
                return Some(bytes);
            }
        }
    }
    None
}

fn make_app_icon() -> Option<Icon> {
    let bytes = read_disk_asset("assets/icon_64.rgba")?;
    if bytes.len() != 64 * 64 * 4 {
        return None;
    }
    Icon::from_rgba(bytes, 64, 64).ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum RepeatMode {
    Off,
    All,
    One,
}

enum AppEvent {
    PushUi(String),
    AccountVerified(Arc<YandexMusicClient>, String, api::AccountInfo),
    RadioPage(String, String, String, Vec<TrackView>),
    BrowserLogin(
        Arc<std::sync::atomic::AtomicBool>,
        Result<String, &'static str>,
    ),
    TrackAudioReady(u64, String, Vec<u8>),
    TrackLoadFailed(u64, String),
    PrefetchAudioReady(String, Vec<u8>),
    PrefetchDone(String),
    WinDrag,
    WinMinimize,
    WinToggleMaximize,
    WinClose,
    AutoNextTrack,
    StartPlaylistQueue(Vec<TrackView>),
    StartCustomWave(String, String, Vec<TrackView>),
    RollbackTrackLike(String, bool),
    RollbackArtistLike(String, bool),
    RollbackAlbumLike(String, bool),
    Smtc(SmtcAction),
    Taskbar(TaskbarAction),
    Tray(TrayAction),
    SleepTimerExpired,
    SyncIntegrations {
        track: Option<TrackView>,
        is_playing: bool,
        is_paused: bool,
        is_liked: bool,
        position_secs: f32,
        metadata_changed: bool,
    },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum IpcCommand {
    Init,
    #[serde(rename = "open_oauth", alias = "open_o_auth")]
    OpenOAuth,
    #[serde(rename = "cancel_oauth")]
    CancelOAuth,
    LoginToken {
        token: String,
    },
    Logout,
    LoadPlaylist {
        kind: u64,
        #[serde(default)]
        owner_uid: Option<u64>,
    },
    PlayPlaylist {
        kind: u64,
        #[serde(default)]
        owner_uid: Option<u64>,
    },
    LoadArtist {
        artist_id: String,
    },
    LoadReleases {
        artist_id: String,
    },
    Scope {
        mode: ScopeMode,
    },
    LoadAlbum {
        album_id: String,
    },
    LoadHome,
    PlayArtistWave {
        artist_id: String,
    },
    PlayTrackWave {
        track_id: String,
    },
    PlayStation {
        station_id: String,
    },
    ToggleLikeArtist {
        artist_id: String,
    },
    ToggleLikeAlbum {
        album_id: String,
    },
    CreatePlaylist {
        title: String,
    },
    DeletePlaylist {
        kind: u64,
    },
    RenamePlaylist {
        kind: u64,
        title: String,
    },
    AddTrackToPlaylist {
        kind: u64,
        track_id: String,
        #[serde(default)]
        album_id: Option<String>,
    },
    RemoveTrackFromPlaylist {
        kind: u64,
        index: usize,
    },
    QueueInsertNext {
        track: TrackView,
    },
    QueueAppend {
        track: TrackView,
    },
    QueueRemove {
        index: usize,
    },
    QueueMove {
        from: usize,
        to: usize,
    },
    QueueClearUpcoming,
    UpdateSettings {
        #[serde(default)]
        minimize_to_tray: Option<bool>,
        #[serde(default)]
        discord_rpc: Option<bool>,
        #[serde(default)]
        crossfade_secs: Option<f32>,
        #[serde(default)]
        normalize_volume: Option<bool>,
        #[serde(default)]
        inline_wave_lyrics: Option<bool>,
        #[serde(default)]
        eq_bands: Option<[f32; 5]>,
        #[serde(default)]
        playback_speed: Option<f32>,
        #[serde(default)]
        autostart: Option<bool>,
    },
    SetSleepTimer {
        mode: String,
    },
    LoadWave {
        append: bool,
    },
    SetWaveSettings {
        mood_energy: String,
        diversity: String,
        language: String,
    },
    Search {
        query: String,
    },
    PlayQueue {
        tracks: Vec<TrackView>,
        index: usize,
        source: String,
    },
    PlayQueueIndex {
        index: usize,
    },
    LoadLyrics {
        track_id: String,
        #[serde(default)]
        title: String,
        #[serde(default)]
        artists: String,
        #[serde(default)]
        album: Option<String>,
        #[serde(default)]
        duration_secs: f32,
    },
    LoadCollection,
    TogglePlay,
    NextTrack,
    PrevTrack,
    ToggleShuffle,
    CycleRepeat,
    Seek {
        secs: f32,
    },
    SetVolume {
        vol: f32,
    },
    ToggleLike {
        track_id: String,
    },
    WaveDislike,
    WinDrag,
    WinMinimize,
    WinToggleMaximize,
    WinClose,
    OpenExternalUrl {
        url: String,
    },
    CheckUpdates {
        #[serde(default)]
        silent: bool,
    },
    DownloadAndInstallUpdate {
        url: String,
        #[serde(default)]
        asset_name: String,
    },
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum UiOutEvent<'a> {
    Ready {
        version: &'a str,
        has_token: bool,
        volume: f32,
        shuffle: bool,
        repeat: RepeatMode,
        player_error: Option<&'a str>,
        minimize_to_tray: bool,
        discord_rpc: bool,
        crossfade_secs: f32,
        normalize_volume: bool,
        inline_wave_lyrics: bool,
        eq_bands: [f32; 5],
        playback_speed: f32,
        autostart: bool,
        sleep_timer_mode: &'a str,
        sleep_timer_remaining_secs: Option<u64>,
    },
    SettingsUpdated {
        minimize_to_tray: bool,
        discord_rpc: bool,
        crossfade_secs: f32,
        normalize_volume: bool,
        inline_wave_lyrics: bool,
        eq_bands: [f32; 5],
        playback_speed: f32,
        autostart: bool,
    },
    SleepTimerState {
        mode: &'a str,
        remaining_secs: Option<u64>,
    },
    WindowState {
        maximized: bool,
    },
    UpdateStatus {
        status: &'a str,
        latest_version: Option<&'a str>,
        asset_url: Option<&'a str>,
        asset_name: Option<&'a str>,
        notes: Option<&'a str>,
        progress: u8,
        message: Option<&'a str>,
        silent: bool,
    },
    AuthRequired,
    LoggedIn {
        account: &'a api::AccountInfo,
    },
    LoginError {
        message: &'a str,
    },
    LikedTracks {
        tracks: Vec<TrackView>,
        liked_ids: Vec<String>,
    },
    Playlists {
        playlists: Vec<api::PlaylistSummary>,
    },
    LikedArtists {
        artists: Vec<api::LikedArtistSummary>,
    },
    LikedAlbums {
        albums: Vec<api::AlbumSummary>,
    },
    HomeFeed {
        data: api::HomeFeedData,
    },
    PlaylistTracks {
        kind: u64,
        tracks: Vec<TrackView>,
    },
    PlaylistCreated {
        playlist: api::PlaylistSummary,
    },
    PlaylistDeleted {
        kind: u64,
    },
    PlaylistRenamed {
        kind: u64,
        title: String,
    },
    PlaylistTrackAdded {
        kind: u64,
        track_count: usize,
    },
    SearchAll {
        data: api::SearchAllData,
    },
    Stations {
        stations: Vec<api::RotorStationSummary>,
    },
    Scope {
        samples: Vec<i16>,
        mode: ScopeMode,
    },
    Releases {
        artist_id: &'a str,
        albums: Vec<api::AlbumSummary>,
        error: Option<String>,
    },
    WaveTracks {
        batch_id: &'a str,
        tracks: Vec<TrackView>,
        append: bool,
    },
    QueueUpdated {
        tracks: &'a [TrackView],
        index: usize,
        source: &'a str,
    },
    TrackLyrics {
        lyrics: api::TrackLyricsData,
    },
    NowPlaying {
        track: &'a TrackView,
        index: usize,
        queue_len: usize,
        loading: bool,
    },
    PlaybackTick {
        position_secs: f32,
        is_loaded: bool,
        is_paused: bool,
        energy: f32,
    },
    ModesUpdated {
        shuffle: bool,
        repeat: RepeatMode,
    },
    LikeToggled {
        track_id: &'a str,
        liked: bool,
    },
    ArtistVisual {
        track_id: &'a str,
        artist_cover: &'a str,
    },
    ArtistPage {
        artist: api::ArtistPageData,
        liked: bool,
    },
    AlbumPage {
        album: api::AlbumPageData,
        liked: bool,
    },
    ArtistLikeToggled {
        artist_id: &'a str,
        liked: bool,
    },
    AlbumLikeToggled {
        album_id: &'a str,
        liked: bool,
    },
    Error {
        message: &'a str,
    },
}

#[derive(Debug, Clone)]
enum SleepTimerMode {
    Off,
    EndOfTrack,
    Until(Instant),
}

struct AppState {
    rt: tokio::runtime::Runtime,
    proxy: EventLoopProxy<AppEvent>,
    config: AppConfig,
    client: Option<Arc<YandexMusicClient>>,
    browser_login: Option<Arc<std::sync::atomic::AtomicBool>>,
    account: Option<api::AccountInfo>,
    player: Option<AudioPlayer>,
    player_error: Option<String>,
    discord: DiscordRpcClient,
    liked_ids: HashSet<String>,
    liked_artist_ids: HashSet<String>,
    liked_album_ids: HashSet<String>,
    queue: Vec<TrackView>,
    queue_index: Option<usize>,
    queue_source: String,
    wave_batch_id: String,
    loading_track_id: Option<String>,
    pending_seek: Option<f32>,
    waiting_for_radio: bool,
    play_generation: u64,
    audio_cache: VecDeque<(String, Vec<u8>)>,
    prefetching_ids: HashSet<String>,
    shuffle: bool,
    repeat: RepeatMode,
    sleep_timer: SleepTimerMode,
    rng_state: u64,
}

impl AppState {
    fn get_cached_audio(&self, tid: &str) -> Option<Vec<u8>> {
        self.audio_cache
            .iter()
            .find(|(id, _)| id == tid)
            .map(|(_, bytes)| bytes.clone())
    }

    fn store_cached_audio(&mut self, tid: String, bytes: Vec<u8>) {
        if let Some(pos) = self.audio_cache.iter().position(|(id, _)| id == &tid) {
            self.audio_cache.remove(pos);
        }
        while self.audio_cache.len() >= 4 {
            self.audio_cache.pop_front();
        }
        self.audio_cache.push_back((tid, bytes));
    }

    fn prefetch_next_track(&mut self) {
        let Some(idx) = self.queue_index else {
            return;
        };
        let next_idx = if idx + 1 < self.queue.len() {
            idx + 1
        } else {
            return;
        };
        let next_tid = self.queue[next_idx].id.clone();
        if self.get_cached_audio(&next_tid).is_some() || self.prefetching_ids.contains(&next_tid) {
            return;
        }
        let Some(client) = self.client.clone() else {
            return;
        };
        self.prefetching_ids.insert(next_tid.clone());
        let proxy = self.proxy.clone();
        self.rt.spawn(async move {
            let fetched = match client.track_stream_url(&next_tid).await {
                Ok(url) => client.download_bytes(&url).await.ok(),
                Err(_) => None,
            };
            if let Some(bytes) = fetched {
                let _ = proxy.send_event(AppEvent::PrefetchAudioReady(next_tid, bytes));
            } else {
                let _ = proxy.send_event(AppEvent::PrefetchDone(next_tid));
            }
        });
    }
    fn emit(&self, ev: &UiOutEvent<'_>) {
        if let Ok(json) = serde_json::to_string(ev) {
            let _ = self.proxy.send_event(AppEvent::PushUi(json));
        }
    }

    fn emit_queue(&self) {
        self.emit(&UiOutEvent::QueueUpdated {
            tracks: &self.queue,
            index: self.queue_index.unwrap_or(0),
            source: &self.queue_source,
        });
    }

    fn sleep_timer_snapshot(&self) -> (&'static str, Option<u64>) {
        match self.sleep_timer {
            SleepTimerMode::Off => ("off", None),
            SleepTimerMode::EndOfTrack => ("end_of_track", None),
            SleepTimerMode::Until(deadline) => {
                let rem = deadline.saturating_duration_since(Instant::now()).as_secs();
                ("timer", Some(rem))
            }
        }
    }

    fn emit_sleep_timer(&self) {
        let (mode, remaining_secs) = self.sleep_timer_snapshot();
        self.emit(&UiOutEvent::SleepTimerState {
            mode,
            remaining_secs,
        });
    }

    fn sync_presence(&self, metadata_changed: bool) {
        let current = self.queue_index.and_then(|i| self.queue.get(i).cloned());
        let audio = self.player.as_ref().map(|p| p.state()).unwrap_or_default();
        let is_playing = audio.is_loaded && !audio.is_paused;
        let is_liked = current
            .as_ref()
            .map(|t| self.liked_ids.contains(&t.id))
            .unwrap_or(false);

        let presence = current.as_ref().map(|t| DiscordPresence {
            title: t.title.clone(),
            artist: if t.artists.is_empty() {
                "Исполнитель".to_string()
            } else {
                t.artists.clone()
            },
            album: t.album.clone(),
            cover_url: t.cover_lg.clone().or_else(|| t.cover_sm.clone()),
            position_secs: audio.position_secs as f64,
            duration_secs: t.duration_secs as f64,
            is_playing,
        });
        self.discord.set_presence(presence);

        let _ = self.proxy.send_event(AppEvent::SyncIntegrations {
            track: current,
            is_playing,
            is_paused: audio.is_paused,
            is_liked,
            position_secs: audio.position_secs,
            metadata_changed,
        });
    }

    fn toggle_like_track(&mut self, track_id: String) {
        let (Some(client), Some(acc)) = (self.client.clone(), self.account.clone()) else {
            return;
        };
        let currently_liked = self.liked_ids.contains(&track_id);
        let next_liked = !currently_liked;
        if next_liked {
            self.liked_ids.insert(track_id.clone());
        } else {
            self.liked_ids.remove(&track_id);
        }
        self.emit(&UiOutEvent::LikeToggled {
            track_id: &track_id,
            liked: next_liked,
        });
        self.sync_presence(false);

        let proxy = self.proxy.clone();
        self.rt.spawn(async move {
            let res = if currently_liked {
                client.unlike_track(acc.uid, &track_id).await
            } else {
                client.like_track(acc.uid, &track_id).await
            };
            if let Err(e) = res {
                let _ = proxy.send_event(AppEvent::RollbackTrackLike(track_id, currently_liked));
                let msg = format!("Не удалось обновить лайк: {e}");
                if let Ok(json) = serde_json::to_string(&UiOutEvent::Error { message: &msg }) {
                    let _ = proxy.send_event(AppEvent::PushUi(json));
                }
            }
        });
    }

    fn set_playback_paused(&mut self, should_pause: bool) {
        if self.loading_track_id.is_some() {
            return;
        }
        if let Some(ref p) = self.player {
            let st = p.state();
            if st.is_loaded {
                if should_pause {
                    if !st.is_paused {
                        p.pause();
                    }
                } else if st.is_paused {
                    p.resume();
                }
                let updated = p.state();
                self.emit(&UiOutEvent::PlaybackTick {
                    position_secs: updated.position_secs,
                    is_loaded: updated.is_loaded,
                    is_paused: updated.is_paused,
                    energy: updated.energy,
                });
                self.sync_presence(false);
            } else if !should_pause && !self.queue.is_empty() {
                self.start_current_track();
            }
        }
    }

    fn toggle_playback(&mut self) {
        let is_paused = self
            .player
            .as_ref()
            .map(|p| p.state().is_paused)
            .unwrap_or(true);
        self.set_playback_paused(!is_paused);
    }

    fn handle_ipc(&mut self, raw: &str) {
        let Ok(cmd) = serde_json::from_str::<IpcCommand>(raw) else {
            return;
        };

        match cmd {
            IpcCommand::Init => {
                let has_token = self
                    .config
                    .token
                    .as_deref()
                    .map(|t| !t.trim().is_empty())
                    .unwrap_or(false);
                let (sleep_timer_mode, sleep_timer_remaining_secs) = self.sleep_timer_snapshot();
                self.emit(&UiOutEvent::Ready {
                    version: APP_VERSION,
                    has_token,
                    volume: self.config.volume,
                    shuffle: self.shuffle,
                    repeat: self.repeat,
                    player_error: self.player_error.as_deref(),
                    minimize_to_tray: self.config.minimize_to_tray,
                    discord_rpc: self.config.discord_rpc,
                    crossfade_secs: self.config.crossfade_secs,
                    normalize_volume: self.config.normalize_volume,
                    inline_wave_lyrics: self.config.inline_wave_lyrics,
                    eq_bands: self.config.eq_bands,
                    playback_speed: self.config.playback_speed,
                    autostart: self.config.autostart,
                    sleep_timer_mode,
                    sleep_timer_remaining_secs,
                });
                if let Some(tok) = self.config.token.clone() {
                    if !tok.trim().is_empty() {
                        self.login_with_token(&tok);
                    }
                }
                self.spawn_update_check(true);
            }
            IpcCommand::OpenOAuth => {
                if self.browser_login.is_some() {
                    return;
                }
                let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
                self.browser_login = Some(cancel.clone());
                let proxy = self.proxy.clone();
                let flag = cancel.clone();
                self.rt.spawn(async move {
                    let result = match tokio::task::spawn_blocking(move || oauth::wait(&flag)).await
                    {
                        Ok(Ok((code, verifier))) => oauth::exchange(code, verifier).await,
                        Ok(Err(message)) => Err(message),
                        Err(_) => Err("Не удалось запустить вход."),
                    };
                    let _ = proxy.send_event(AppEvent::BrowserLogin(cancel, result));
                });
            }
            IpcCommand::CancelOAuth => self.cancel_browser_login(),
            IpcCommand::LoginToken { token } => {
                self.cancel_browser_login();
                let extracted = extract_token(&token);
                if extracted.is_empty() {
                    self.emit(&UiOutEvent::LoginError {
                        message: "Вставьте корректный токен или ссылку авторизации.",
                    });
                    return;
                }
                self.login_with_token(&extracted);
            }
            IpcCommand::Logout => {
                self.cancel_browser_login();
                self.queue_source.clear();
                self.wave_batch_id.clear();
                self.pending_seek = None;
                if let Some(ref p) = self.player {
                    p.stop();
                }
                self.client = None;
                self.account = None;
                self.liked_ids.clear();
                self.liked_artist_ids.clear();
                self.liked_album_ids.clear();
                self.queue.clear();
                self.queue_index = None;
                self.loading_track_id = None;
                self.play_generation += 1;
                self.audio_cache.clear();
                self.prefetching_ids.clear();
                self.config.token = None;
                save_config(&self.config);
                self.emit(&UiOutEvent::AuthRequired);
            }
            IpcCommand::LoadPlaylist { kind, owner_uid } => {
                let (Some(client), Some(acc)) = (self.client.clone(), self.account.clone()) else {
                    return;
                };
                let target_uid = owner_uid.unwrap_or(acc.uid);
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    match client.playlist_tracks(target_uid, kind).await {
                        Ok(tracks) => {
                            let views: Vec<TrackView> =
                                tracks.iter().map(api::Track::to_view).collect();
                            if let Ok(json) = serde_json::to_string(&UiOutEvent::PlaylistTracks {
                                kind,
                                tracks: views,
                            }) {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                        Err(e) => {
                            let msg = format!("Не удалось загрузить плейлист: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::PlayPlaylist { kind, owner_uid } => {
                let (Some(client), Some(acc)) = (self.client.clone(), self.account.clone()) else {
                    return;
                };
                let target_uid = owner_uid.unwrap_or(acc.uid);
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    match client.playlist_tracks(target_uid, kind).await {
                        Ok(tracks) => {
                            let views: Vec<TrackView> =
                                tracks.iter().map(api::Track::to_view).collect();
                            if let Ok(json) = serde_json::to_string(&UiOutEvent::PlaylistTracks {
                                kind,
                                tracks: views.clone(),
                            }) {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                            if !views.is_empty() {
                                let _ = proxy.send_event(AppEvent::StartPlaylistQueue(views));
                            }
                        }
                        Err(e) => {
                            let msg = format!("Не удалось запустить плейлист: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::LoadWave { append } => {
                let queue_tail = if append {
                    self.queue.last().map(|t| t.id.clone())
                } else {
                    None
                };
                self.fetch_wave(append, queue_tail);
            }
            IpcCommand::SetWaveSettings {
                mood_energy,
                diversity,
                language,
            } => {
                let Some(client) = self.client.clone() else {
                    return;
                };
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    if let Err(e) = client
                        .set_wave_settings(&mood_energy, &diversity, &language)
                        .await
                    {
                        let msg = format!("Настройка волны: {e}");
                        if let Ok(json) =
                            serde_json::to_string(&UiOutEvent::Error { message: &msg })
                        {
                            let _ = proxy.send_event(AppEvent::PushUi(json));
                        }
                        return;
                    }
                    match client.wave_tracks(None).await {
                        Ok((batch_id, tracks)) => {
                            let views: Vec<TrackView> =
                                tracks.iter().map(api::Track::to_view).collect();
                            if views.is_empty() {
                                if let Ok(json) = serde_json::to_string(&UiOutEvent::Error {
                                    message: "Моя волна: нет треков для выбранного настроения.",
                                }) {
                                    let _ = proxy.send_event(AppEvent::PushUi(json));
                                }
                            } else {
                                let _ = proxy.send_event(AppEvent::StartCustomWave(
                                    "wave".into(),
                                    batch_id,
                                    views,
                                ));
                            }
                        }
                        Err(e) => {
                            let msg = format!("Моя волна: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::LoadHome => {
                let Some(client) = self.client.clone() else {
                    return;
                };
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    let data = client.home_feed().await;
                    if let Ok(json) = serde_json::to_string(&UiOutEvent::HomeFeed { data }) {
                        let _ = proxy.send_event(AppEvent::PushUi(json));
                    }
                });
            }
            IpcCommand::Search { query } => {
                let q = query.trim().to_string();
                if q.is_empty() {
                    return;
                }
                let Some(client) = self.client.clone() else {
                    return;
                };
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    match client.search_all(&q).await {
                        Ok(data) => {
                            if let Ok(json) = serde_json::to_string(&UiOutEvent::SearchAll { data })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                        Err(e) => {
                            let msg = format!("Ошибка поиска: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::PlayQueue {
                tracks,
                index,
                source,
            } => {
                if index >= tracks.len() {
                    return;
                }
                self.queue = tracks;
                self.queue_index = Some(index);
                self.queue_source = source;
                self.emit_queue();
                self.start_current_track();
            }
            IpcCommand::PlayQueueIndex { index } => {
                if index < self.queue.len() {
                    self.queue_index = Some(index);
                    self.start_current_track();
                }
            }
            IpcCommand::LoadLyrics {
                track_id,
                title,
                artists,
                album,
                duration_secs,
            } => {
                let Some(client) = self.client.clone() else {
                    return;
                };
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    let lyrics = client
                        .resolve_track_lyrics(
                            &track_id,
                            &title,
                            &artists,
                            album.as_deref(),
                            duration_secs,
                        )
                        .await;
                    if let Ok(json) = serde_json::to_string(&UiOutEvent::TrackLyrics { lyrics }) {
                        let _ = proxy.send_event(AppEvent::PushUi(json));
                    }
                });
            }
            IpcCommand::LoadCollection => {
                let Some(client) = self.client.clone() else {
                    return;
                };
                let proxy = self.proxy.clone();
                let known_uid = self.account.as_ref().map(|a| a.uid);
                self.rt.spawn(async move {
                    let uid = match known_uid {
                        Some(id) => id,
                        None => match client.account_status().await {
                            Ok(info) => info.uid,
                            Err(_) => return,
                        },
                    };
                    spawn_collection_refresh(client, proxy, uid, false);
                });
            }
            IpcCommand::TogglePlay => {
                self.toggle_playback();
            }
            IpcCommand::NextTrack => {
                self.next_track(false);
            }
            IpcCommand::PrevTrack => {
                self.prev_track();
            }
            IpcCommand::ToggleShuffle => {
                self.shuffle = !self.shuffle;
                self.emit(&UiOutEvent::ModesUpdated {
                    shuffle: self.shuffle,
                    repeat: self.repeat,
                });
            }
            IpcCommand::CycleRepeat => {
                self.repeat = match self.repeat {
                    RepeatMode::Off => RepeatMode::All,
                    RepeatMode::All => RepeatMode::One,
                    RepeatMode::One => RepeatMode::Off,
                };
                self.emit(&UiOutEvent::ModesUpdated {
                    shuffle: self.shuffle,
                    repeat: self.repeat,
                });
            }
            IpcCommand::Scope { mode } => {
                let samples = self
                    .player
                    .as_mut()
                    .map(|player| player.scope(mode))
                    .unwrap_or_default();
                self.emit(&UiOutEvent::Scope { samples, mode });
            }
            IpcCommand::Seek { secs } => {
                if !secs.is_finite() {
                    return;
                }
                let Some(track) = self.queue_index.and_then(|i| self.queue.get(i)) else {
                    return;
                };
                let secs = secs.clamp(0.0, (track.duration_secs - 0.01).max(0.0));
                if self.loading_track_id.is_some() {
                    self.pending_seek = Some(secs);
                    return;
                }
                if let Some(ref p) = self.player {
                    p.seek(secs);
                    let st = p.state();
                    self.emit(&UiOutEvent::PlaybackTick {
                        position_secs: secs.max(0.0),
                        is_loaded: st.is_loaded,
                        is_paused: st.is_paused,
                        energy: st.energy,
                    });
                    self.sync_presence(false);
                }
            }
            IpcCommand::SetVolume { vol } => {
                let v = vol.clamp(0.0, 1.0);
                self.config.volume = v;
                if let Some(ref p) = self.player {
                    p.set_volume(v);
                }
                save_config(&self.config);
            }
            IpcCommand::ToggleLike { track_id } => {
                self.toggle_like_track(track_id);
            }
            IpcCommand::WaveDislike => {
                let Some(idx) = self.queue_index else {
                    return;
                };
                let Some(track) = self.queue.get(idx).cloned() else {
                    return;
                };
                if let Some(ref client) = self.client {
                    if self.queue_source == "wave" && !self.wave_batch_id.is_empty() {
                        let c = Arc::clone(client);
                        let bid = self.wave_batch_id.clone();
                        let tid = track.id.clone();
                        self.rt.spawn(async move {
                            let _ = c.wave_feedback(&bid, "dislike", Some(&tid), None).await;
                        });
                    }
                }
                if self.queue.len() > 1 {
                    self.queue.remove(idx);
                    self.queue_index = Some(idx % self.queue.len());
                    self.emit_queue();
                    self.start_current_track();
                } else {
                    self.fetch_wave(false, None);
                }
            }
            IpcCommand::LoadReleases { artist_id } => {
                let Some(client) = self.client.clone() else {
                    return;
                };
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    let (albums, error) = match client.artist_releases(&artist_id).await {
                        Ok(albums) => (albums, None),
                        Err(error) => (Vec::new(), Some(error)),
                    };
                    if let Ok(json) = serde_json::to_string(&UiOutEvent::Releases {
                        artist_id: &artist_id,
                        albums,
                        error,
                    }) {
                        let _ = proxy.send_event(AppEvent::PushUi(json));
                    }
                });
            }
            IpcCommand::LoadArtist { artist_id } => {
                let Some(client) = self.client.clone() else {
                    return;
                };
                let liked = self.liked_artist_ids.contains(&artist_id);
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    match client.artist_page(&artist_id).await {
                        Ok(artist) => {
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::ArtistPage { artist, liked })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                        Err(e) => {
                            let msg = format!("Не удалось загрузить исполнителя: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::LoadAlbum { album_id } => {
                let Some(client) = self.client.clone() else {
                    return;
                };
                let liked = self.liked_album_ids.contains(&album_id);
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    match client.album_with_tracks(&album_id).await {
                        Ok(album) => {
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::AlbumPage { album, liked })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                        Err(e) => {
                            let msg = format!("Не удалось загрузить альбом: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::PlayArtistWave { artist_id } => {
                let Some(client) = self.client.clone() else {
                    return;
                };
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    match client
                        .station_tracks(&format!("artist:{artist_id}"), None)
                        .await
                    {
                        Ok((batch_id, tracks)) => {
                            let views: Vec<TrackView> =
                                tracks.iter().map(api::Track::to_view).collect();
                            if !views.is_empty() {
                                let _ = proxy.send_event(AppEvent::StartCustomWave(
                                    format!("artist:{artist_id}"),
                                    batch_id,
                                    views,
                                ));
                            }
                        }
                        Err(e) => {
                            let msg = format!("Волна по артисту: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::PlayTrackWave { track_id } => {
                let Some(client) = self.client.clone() else {
                    return;
                };
                let station = format!("track:{track_id}");
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    match client.station_tracks(&station, None).await {
                        Ok((batch_id, tracks)) => {
                            let views: Vec<TrackView> =
                                tracks.iter().map(api::Track::to_view).collect();
                            if !views.is_empty() {
                                let _ = proxy.send_event(AppEvent::StartCustomWave(
                                    station, batch_id, views,
                                ));
                            }
                        }
                        Err(e) => {
                            let msg = format!("Волна по треку: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::PlayStation { station_id } => {
                let Some(client) = self.client.clone() else {
                    return;
                };
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    match client.station_tracks(&station_id, None).await {
                        Ok((batch_id, tracks)) => {
                            let views: Vec<TrackView> =
                                tracks.iter().map(api::Track::to_view).collect();
                            if !views.is_empty() {
                                let _ = proxy.send_event(AppEvent::StartCustomWave(
                                    format!("station:{station_id}"),
                                    batch_id,
                                    views,
                                ));
                            }
                        }
                        Err(e) => {
                            let msg = format!("Подборка: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::ToggleLikeArtist { artist_id } => {
                let (Some(client), Some(acc)) = (self.client.clone(), self.account.clone()) else {
                    return;
                };
                let currently_liked = self.liked_artist_ids.contains(&artist_id);
                let next_liked = !currently_liked;
                if next_liked {
                    self.liked_artist_ids.insert(artist_id.clone());
                } else {
                    self.liked_artist_ids.remove(&artist_id);
                }
                self.emit(&UiOutEvent::ArtistLikeToggled {
                    artist_id: &artist_id,
                    liked: next_liked,
                });

                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    let res = if currently_liked {
                        client.unlike_artist(acc.uid, &artist_id).await
                    } else {
                        client.like_artist(acc.uid, &artist_id).await
                    };
                    if let Err(e) = res {
                        let _ = proxy
                            .send_event(AppEvent::RollbackArtistLike(artist_id, currently_liked));
                        let msg = format!("Подписка на артиста: {e}");
                        if let Ok(json) =
                            serde_json::to_string(&UiOutEvent::Error { message: &msg })
                        {
                            let _ = proxy.send_event(AppEvent::PushUi(json));
                        }
                    } else {
                        let artists = client.liked_artists(acc.uid).await;
                        if let Ok(json) =
                            serde_json::to_string(&UiOutEvent::LikedArtists { artists })
                        {
                            let _ = proxy.send_event(AppEvent::PushUi(json));
                        }
                    }
                });
            }
            IpcCommand::ToggleLikeAlbum { album_id } => {
                let (Some(client), Some(acc)) = (self.client.clone(), self.account.clone()) else {
                    return;
                };
                let currently_liked = self.liked_album_ids.contains(&album_id);
                let next_liked = !currently_liked;
                if next_liked {
                    self.liked_album_ids.insert(album_id.clone());
                } else {
                    self.liked_album_ids.remove(&album_id);
                }
                self.emit(&UiOutEvent::AlbumLikeToggled {
                    album_id: &album_id,
                    liked: next_liked,
                });

                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    let res = if currently_liked {
                        client.unlike_album(acc.uid, &album_id).await
                    } else {
                        client.like_album(acc.uid, &album_id).await
                    };
                    if let Err(e) = res {
                        let _ = proxy
                            .send_event(AppEvent::RollbackAlbumLike(album_id, currently_liked));
                        let msg = format!("Альбом: {e}");
                        if let Ok(json) =
                            serde_json::to_string(&UiOutEvent::Error { message: &msg })
                        {
                            let _ = proxy.send_event(AppEvent::PushUi(json));
                        }
                    } else {
                        let albums = client.liked_albums(acc.uid).await;
                        if let Ok(json) = serde_json::to_string(&UiOutEvent::LikedAlbums { albums })
                        {
                            let _ = proxy.send_event(AppEvent::PushUi(json));
                        }
                    }
                });
            }
            IpcCommand::CreatePlaylist { title } => {
                let (Some(client), Some(acc)) = (self.client.clone(), self.account.clone()) else {
                    return;
                };
                let trimmed = title.trim().to_string();
                if trimmed.is_empty() {
                    return;
                }
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    match client.playlist_create(acc.uid, &trimmed).await {
                        Ok(playlist) => {
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::PlaylistCreated { playlist })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                            if let Ok(pls) = client.playlists(acc.uid).await {
                                let summaries: Vec<api::PlaylistSummary> =
                                    pls.iter().map(api::PlaylistSummary::from).collect();
                                if let Ok(json) = serde_json::to_string(&UiOutEvent::Playlists {
                                    playlists: summaries,
                                }) {
                                    let _ = proxy.send_event(AppEvent::PushUi(json));
                                }
                            }
                        }
                        Err(e) => {
                            let msg = format!("Не удалось создать плейлист: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::DeletePlaylist { kind } => {
                let (Some(client), Some(acc)) = (self.client.clone(), self.account.clone()) else {
                    return;
                };
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    match client.playlist_delete(acc.uid, kind).await {
                        Ok(()) => {
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::PlaylistDeleted { kind })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                            if let Ok(pls) = client.playlists(acc.uid).await {
                                let summaries: Vec<api::PlaylistSummary> =
                                    pls.iter().map(api::PlaylistSummary::from).collect();
                                if let Ok(json) = serde_json::to_string(&UiOutEvent::Playlists {
                                    playlists: summaries,
                                }) {
                                    let _ = proxy.send_event(AppEvent::PushUi(json));
                                }
                            }
                        }
                        Err(e) => {
                            let msg = format!("Не удалось удалить плейлист: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::RenamePlaylist { kind, title } => {
                let (Some(client), Some(acc)) = (self.client.clone(), self.account.clone()) else {
                    return;
                };
                let trimmed = title.trim().to_string();
                if trimmed.is_empty() {
                    return;
                }
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    match client.playlist_rename(acc.uid, kind, &trimmed).await {
                        Ok(pl) => {
                            if let Ok(json) = serde_json::to_string(&UiOutEvent::PlaylistRenamed {
                                kind,
                                title: pl.title,
                            }) {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                            if let Ok(pls) = client.playlists(acc.uid).await {
                                let summaries: Vec<api::PlaylistSummary> =
                                    pls.iter().map(api::PlaylistSummary::from).collect();
                                if let Ok(json) = serde_json::to_string(&UiOutEvent::Playlists {
                                    playlists: summaries,
                                }) {
                                    let _ = proxy.send_event(AppEvent::PushUi(json));
                                }
                            }
                        }
                        Err(e) => {
                            let msg = format!("Переименование плейлиста: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::AddTrackToPlaylist {
                kind,
                track_id,
                album_id,
            } => {
                let (Some(client), Some(acc)) = (self.client.clone(), self.account.clone()) else {
                    return;
                };
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    match client
                        .playlist_insert_track(acc.uid, kind, &track_id, album_id.as_deref())
                        .await
                    {
                        Ok(tracks) => {
                            let views: Vec<TrackView> =
                                tracks.iter().map(api::Track::to_view).collect();
                            let count = views.len();
                            if let Ok(json) = serde_json::to_string(&UiOutEvent::PlaylistTracks {
                                kind,
                                tracks: views,
                            }) {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::PlaylistTrackAdded {
                                    kind,
                                    track_count: count,
                                })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                            if let Ok(pls) = client.playlists(acc.uid).await {
                                let summaries: Vec<api::PlaylistSummary> =
                                    pls.iter().map(api::PlaylistSummary::from).collect();
                                if let Ok(json) = serde_json::to_string(&UiOutEvent::Playlists {
                                    playlists: summaries,
                                }) {
                                    let _ = proxy.send_event(AppEvent::PushUi(json));
                                }
                            }
                        }
                        Err(e) => {
                            let msg = format!("Добавление в плейлист: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::RemoveTrackFromPlaylist { kind, index } => {
                let (Some(client), Some(acc)) = (self.client.clone(), self.account.clone()) else {
                    return;
                };
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    match client.playlist_delete_track(acc.uid, kind, index).await {
                        Ok(tracks) => {
                            let views: Vec<TrackView> =
                                tracks.iter().map(api::Track::to_view).collect();
                            if let Ok(json) = serde_json::to_string(&UiOutEvent::PlaylistTracks {
                                kind,
                                tracks: views,
                            }) {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                            if let Ok(pls) = client.playlists(acc.uid).await {
                                let summaries: Vec<api::PlaylistSummary> =
                                    pls.iter().map(api::PlaylistSummary::from).collect();
                                if let Ok(json) = serde_json::to_string(&UiOutEvent::Playlists {
                                    playlists: summaries,
                                }) {
                                    let _ = proxy.send_event(AppEvent::PushUi(json));
                                }
                            }
                        }
                        Err(e) => {
                            let msg = format!("Удаление из плейлиста: {e}");
                            if let Ok(json) =
                                serde_json::to_string(&UiOutEvent::Error { message: &msg })
                            {
                                let _ = proxy.send_event(AppEvent::PushUi(json));
                            }
                        }
                    }
                });
            }
            IpcCommand::QueueInsertNext { track } => {
                if self.queue.is_empty() {
                    self.queue = vec![track];
                    self.queue_index = Some(0);
                    self.queue_source = "custom".to_string();
                    self.emit_queue();
                    self.start_current_track();
                } else {
                    let insert_at = self
                        .queue_index
                        .map(|i| (i + 1).min(self.queue.len()))
                        .unwrap_or(self.queue.len());
                    self.queue.insert(insert_at, track);
                    self.emit_queue();
                }
            }
            IpcCommand::QueueAppend { track } => {
                if self.queue.is_empty() {
                    self.queue = vec![track];
                    self.queue_index = Some(0);
                    self.queue_source = "custom".to_string();
                    self.emit_queue();
                    self.start_current_track();
                } else {
                    self.queue.push(track);
                    self.emit_queue();
                }
            }
            IpcCommand::QueueRemove { index } => {
                if index >= self.queue.len() {
                    return;
                }
                let removed_active = self.queue_index == Some(index);
                self.queue.remove(index);
                if self.queue.is_empty() {
                    self.queue_index = None;
                    if let Some(ref p) = self.player {
                        p.stop();
                    }
                    self.emit_queue();
                    self.sync_presence(true);
                    return;
                }
                if let Some(cur) = self.queue_index {
                    if index < cur {
                        self.queue_index = Some(cur - 1);
                    } else if cur >= self.queue.len() {
                        self.queue_index = Some(self.queue.len() - 1);
                    }
                }
                self.emit_queue();
                if removed_active {
                    self.start_current_track();
                }
            }
            IpcCommand::QueueMove { from, to } => {
                if from >= self.queue.len() || to >= self.queue.len() || from == to {
                    return;
                }
                let item = self.queue.remove(from);
                self.queue.insert(to, item);
                if let Some(cur) = self.queue_index {
                    let next_cur = if cur == from {
                        to
                    } else if from < cur && cur <= to {
                        cur - 1
                    } else if to <= cur && cur < from {
                        cur + 1
                    } else {
                        cur
                    };
                    self.queue_index = Some(next_cur);
                }
                self.emit_queue();
            }
            IpcCommand::QueueClearUpcoming => {
                if let Some(cur) = self.queue_index {
                    if cur + 1 < self.queue.len() {
                        self.queue.truncate(cur + 1);
                        self.emit_queue();
                    }
                }
            }
            IpcCommand::UpdateSettings {
                minimize_to_tray,
                discord_rpc,
                crossfade_secs,
                normalize_volume,
                inline_wave_lyrics,
                eq_bands,
                playback_speed,
                autostart,
            } => {
                if let Some(v) = minimize_to_tray {
                    self.config.minimize_to_tray = v;
                }
                if let Some(v) = discord_rpc {
                    self.config.discord_rpc = v;
                    self.discord.set_enabled(v, None);
                    if v {
                        self.sync_presence(false);
                    }
                }
                if let Some(v) = crossfade_secs {
                    let clamped = v.clamp(0.0, 8.0);
                    self.config.crossfade_secs = clamped;
                    if let Some(ref p) = self.player {
                        p.set_crossfade(clamped);
                    }
                }
                if let Some(v) = normalize_volume {
                    self.config.normalize_volume = v;
                    if let Some(ref p) = self.player {
                        p.set_normalize(v);
                    }
                }
                if let Some(v) = inline_wave_lyrics {
                    self.config.inline_wave_lyrics = v;
                }
                if let Some(bands) = eq_bands {
                    let clamped: [f32; 5] = bands.map(|db| db.clamp(-12.0, 12.0));
                    self.config.eq_bands = clamped;
                    if let Some(ref p) = self.player {
                        p.set_eq_bands(clamped);
                    }
                }
                if let Some(sp) = playback_speed {
                    let clamped = sp.clamp(0.75, 1.5);
                    self.config.playback_speed = clamped;
                    if let Some(ref p) = self.player {
                        p.set_speed(clamped);
                    }
                }
                if let Some(v) = autostart {
                    self.config.autostart = v;
                    smtc::set_windows_autostart(v);
                }
                save_config(&self.config);
                self.emit(&UiOutEvent::SettingsUpdated {
                    minimize_to_tray: self.config.minimize_to_tray,
                    discord_rpc: self.config.discord_rpc,
                    crossfade_secs: self.config.crossfade_secs,
                    normalize_volume: self.config.normalize_volume,
                    inline_wave_lyrics: self.config.inline_wave_lyrics,
                    eq_bands: self.config.eq_bands,
                    playback_speed: self.config.playback_speed,
                    autostart: self.config.autostart,
                });
            }
            IpcCommand::SetSleepTimer { mode } => {
                self.sleep_timer = match mode.as_str() {
                    "end_of_track" => SleepTimerMode::EndOfTrack,
                    "off" => SleepTimerMode::Off,
                    other => {
                        if let Ok(mins) = other.parse::<u64>() {
                            let clamped = mins.clamp(1, 240);
                            SleepTimerMode::Until(
                                Instant::now() + Duration::from_secs(clamped * 60),
                            )
                        } else {
                            SleepTimerMode::Off
                        }
                    }
                };
                self.emit_sleep_timer();
            }
            IpcCommand::WinDrag => {
                let _ = self.proxy.send_event(AppEvent::WinDrag);
            }
            IpcCommand::WinMinimize => {
                let _ = self.proxy.send_event(AppEvent::WinMinimize);
            }
            IpcCommand::WinToggleMaximize => {
                let _ = self.proxy.send_event(AppEvent::WinToggleMaximize);
            }
            IpcCommand::WinClose => {
                let _ = self.proxy.send_event(AppEvent::WinClose);
            }
            IpcCommand::OpenExternalUrl { url } => {
                if url == GITHUB_WEB_BASE {
                    open_url_in_system_browser(&url);
                }
            }
            IpcCommand::CheckUpdates { silent } => {
                self.spawn_update_check(silent);
            }
            IpcCommand::DownloadAndInstallUpdate { url, asset_name } => {
                if !is_allowed_github_download(&url) {
                    self.emit(&UiOutEvent::UpdateStatus {
                        status: "error",
                        latest_version: None,
                        asset_url: None,
                        asset_name: None,
                        notes: None,
                        progress: 0,
                        message: Some("Недопустимый источник загрузки обновления"),
                        silent: false,
                    });
                    return;
                }
                let proxy = self.proxy.clone();
                self.rt.spawn(async move {
                    let emit_prog = |status: &str, progress: u8, msg: Option<&str>| {
                        if let Ok(json) = serde_json::to_string(&UiOutEvent::UpdateStatus {
                            status,
                            latest_version: None,
                            asset_url: None,
                            asset_name: None,
                            notes: None,
                            progress,
                            message: msg,
                            silent: false,
                        }) {
                            let _ = proxy.send_event(AppEvent::PushUi(json));
                        }
                    };
                    emit_prog("downloading", 0, None);
                    let Ok(http) = reqwest::Client::builder()
                        .user_agent(format!("YamRust/{APP_VERSION}"))
                        .timeout(Duration::from_secs(180))
                        .build()
                    else {
                        emit_prog("error", 0, Some("Не удалось создать HTTP-клиент"));
                        return;
                    };
                    let Ok(mut resp) = http.get(&url).send().await else {
                        emit_prog("error", 0, Some("Ошибка скачивания обновления"));
                        return;
                    };
                    if !resp.status().is_success() {
                        emit_prog("error", 0, Some(&format!("HTTP {}", resp.status())));
                        return;
                    }
                    let total = resp.content_length().unwrap_or(0);
                    let upd_dir = local_data_dir().join("updates");
                    let _ = std::fs::create_dir_all(&upd_dir);
                    let safe_name = if asset_name.to_ascii_lowercase().ends_with(".exe")
                        && !asset_name.contains(['/', '\\'])
                    {
                        asset_name
                    } else {
                        "YamRust-Setup.exe".to_string()
                    };
                    let target = upd_dir.join(safe_name);
                    let mut buf: Vec<u8> = Vec::with_capacity(total.min(32 * 1024 * 1024) as usize);
                    let mut last_pct: u8 = 0;
                    while let Ok(Some(chunk)) = resp.chunk().await {
                        buf.extend_from_slice(&chunk);
                        if total > 0 {
                            let pct = ((buf.len() as u64 * 100) / total).min(100) as u8;
                            if pct >= last_pct.saturating_add(5) || pct == 100 {
                                last_pct = pct;
                                emit_prog("downloading", pct, None);
                            }
                        }
                    }
                    if buf.len() < 65536 || !buf.starts_with(b"MZ") {
                        emit_prog("error", 0, Some("Скачанный файл повреждён"));
                        return;
                    }
                    if std::fs::write(&target, &buf).is_err() {
                        emit_prog("error", 0, Some("Не удалось сохранить установщик на диск"));
                        return;
                    }
                    emit_prog("installing", 100, None);
                    let install_dir = std::env::current_exe()
                        .ok()
                        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                        .unwrap_or_else(|| {
                            local_data_dir()
                                .parent()
                                .unwrap_or_else(|| std::path::Path::new("."))
                                .join("Programs")
                                .join("YamRust")
                        });
                    let pid = std::process::id().to_string();
                    let spawn_res = std::process::Command::new(&target)
                        .args([
                            "--silent",
                            "--wait-pid",
                            &pid,
                            "--dir",
                            &install_dir.to_string_lossy(),
                            "--launch",
                        ])
                        .spawn();
                    match spawn_res {
                        Ok(_) => {
                            let _ = proxy.send_event(AppEvent::WinClose);
                        }
                        Err(e) => {
                            emit_prog(
                                "error",
                                0,
                                Some(&format!("Не удалось запустить установщик: {e}")),
                            );
                        }
                    }
                });
            }
        }
    }

    fn cancel_browser_login(&mut self) {
        if let Some(flag) = self.browser_login.take() {
            flag.store(true, std::sync::atomic::Ordering::Release);
        }
    }

    fn login_with_token(&mut self, token: &str) {
        let Ok(c) = YandexMusicClient::new(token.to_string()) else {
            self.emit(&UiOutEvent::LoginError {
                message: "Не удалось создать HTTP-клиент.",
            });
            return;
        };
        let client = Arc::new(c);
        let verified_token = token.to_owned();

        let proxy = self.proxy.clone();
        self.rt.spawn(async move {
            match client.account_status().await {
                Ok(info) => {
                    let _ = proxy.send_event(AppEvent::AccountVerified(
                        client.clone(),
                        verified_token,
                        info.clone(),
                    ));
                    // Load likes, playlists, artists, albums, My Wave, stations, and trends concurrently
                    let uid = info.uid;
                    spawn_collection_refresh(Arc::clone(&client), proxy.clone(), uid, true);

                    let c3 = Arc::clone(&client);
                    let p3 = proxy.clone();
                    tokio::spawn(async move {
                        match c3.wave_tracks(None).await {
                            Ok((batch_id, tracks)) => {
                                let views: Vec<TrackView> =
                                    tracks.iter().map(api::Track::to_view).collect();
                                if let Ok(json) = serde_json::to_string(&UiOutEvent::WaveTracks {
                                    batch_id: &batch_id,
                                    tracks: views,
                                    append: false,
                                }) {
                                    let _ = p3.send_event(AppEvent::PushUi(json));
                                }
                            }
                            Err(e) => {
                                let msg = format!("Моя волна: {e}");
                                if let Ok(json) =
                                    serde_json::to_string(&UiOutEvent::Error { message: &msg })
                                {
                                    let _ = p3.send_event(AppEvent::PushUi(json));
                                }
                            }
                        }
                    });

                    let c5 = Arc::clone(&client);
                    let p5 = proxy.clone();
                    tokio::spawn(async move {
                        let stations = c5.rotor_stations().await;
                        if let Ok(json) = serde_json::to_string(&UiOutEvent::Stations { stations })
                        {
                            let _ = p5.send_event(AppEvent::PushUi(json));
                        }
                    });

                    let c7 = Arc::clone(&client);
                    let p7 = proxy.clone();
                    tokio::spawn(async move {
                        let data = c7.home_feed().await;
                        if let Ok(json) = serde_json::to_string(&UiOutEvent::HomeFeed { data }) {
                            let _ = p7.send_event(AppEvent::PushUi(json));
                        }
                    });
                }
                Err(e) => {
                    let msg = format!("Ошибка входа: {e}");
                    if let Ok(json) =
                        serde_json::to_string(&UiOutEvent::LoginError { message: &msg })
                    {
                        let _ = proxy.send_event(AppEvent::PushUi(json));
                    }
                }
            }
        });
    }

    fn spawn_update_check(&self, silent: bool) {
        let proxy = self.proxy.clone();
        self.rt.spawn(async move {
            let emit_update = |status: &str,
                               latest: Option<&str>,
                               url: Option<&str>,
                               asset_name: Option<&str>,
                               notes: Option<&str>,
                               msg: Option<&str>| {
                if silent && status == "error" {
                    return;
                }
                if let Ok(json) = serde_json::to_string(&UiOutEvent::UpdateStatus {
                    status,
                    latest_version: latest,
                    asset_url: url,
                    asset_name,
                    notes,
                    progress: 0,
                    message: msg,
                    silent,
                }) {
                    let _ = proxy.send_event(AppEvent::PushUi(json));
                }
            };
            let Ok(http) = reqwest::Client::builder()
                .user_agent(format!("YamRust/{APP_VERSION}"))
                .timeout(Duration::from_secs(12))
                .build()
            else {
                emit_update(
                    "error",
                    None,
                    None,
                    None,
                    None,
                    Some("Не удалось создать HTTP-клиент"),
                );
                return;
            };
            let Ok(no_redir) = reqwest::Client::builder()
                .user_agent(format!("YamRust/{APP_VERSION}"))
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(12))
                .build()
            else {
                emit_update(
                    "error",
                    None,
                    None,
                    None,
                    None,
                    Some("Не удалось создать HTTP-клиент"),
                );
                return;
            };

            let latest_web_url = format!("{GITHUB_WEB_BASE}/releases/latest");
            let mut resolved_tag: Option<String> = None;
            let mut web_err: Option<String> = None;

            match no_redir.head(&latest_web_url).send().await {
                Ok(resp) => {
                    if let Some(loc) = resp
                        .headers()
                        .get(reqwest::header::LOCATION)
                        .and_then(|v| v.to_str().ok())
                    {
                        resolved_tag = extract_release_tag_from_url(loc);
                    }
                    if resolved_tag.is_none() {
                        resolved_tag = extract_release_tag_from_url(resp.url().as_str());
                    }
                }
                Err(e) => {
                    web_err = Some(e.to_string());
                }
            }

            if resolved_tag.is_none() {
                if let Ok(resp) = no_redir.get(&latest_web_url).send().await {
                    if let Some(loc) = resp
                        .headers()
                        .get(reqwest::header::LOCATION)
                        .and_then(|v| v.to_str().ok())
                    {
                        resolved_tag = extract_release_tag_from_url(loc);
                    }
                    if resolved_tag.is_none() {
                        resolved_tag = extract_release_tag_from_url(resp.url().as_str());
                    }
                }
            }

            let mut api_fallback_rel: Option<serde_json::Value> = None;
            if resolved_tag.is_none() {
                match http
                    .get(GITHUB_RELEASES_URL)
                    .header("Accept", "application/vnd.github+json")
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        if let Ok(rel) = resp.json::<serde_json::Value>().await {
                            resolved_tag = rel
                                .get("tag_name")
                                .and_then(|v| v.as_str())
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty());
                            api_fallback_rel = Some(rel);
                        }
                    }
                    Ok(resp) => {
                        emit_update(
                            "error",
                            None,
                            None,
                            None,
                            None,
                            Some(&format!(
                                "Не удалось проверить обновления (HTTP {})",
                                resp.status()
                            )),
                        );
                        return;
                    }
                    Err(_) => {
                        let msg = if web_err.is_some() {
                            "Не удалось подключиться к GitHub"
                        } else {
                            "Не удалось определить последнюю версию на GitHub"
                        };
                        emit_update("error", None, None, None, None, Some(msg));
                        return;
                    }
                }
            }

            let Some(tag) = resolved_tag else {
                emit_update(
                    "error",
                    None,
                    None,
                    None,
                    None,
                    Some("Релиз на GitHub ещё не опубликован"),
                );
                return;
            };

            let cur_ver = parse_semver(APP_VERSION);
            let lat_ver = parse_semver(&tag);
            let is_newer = matches!((cur_ver, lat_ver), (Some(c), Some(l)) if l > c);
            if !is_newer {
                emit_update("up_to_date", Some(&tag), None, None, None, None);
                return;
            }

            let mut chosen: Option<(String, String)> = None;
            let expanded_url = format!("{GITHUB_WEB_BASE}/releases/expanded_assets/{tag}");
            if let Ok(resp) = http.get(&expanded_url).send().await {
                if resp.status().is_success() {
                    if let Ok(html) = resp.text().await {
                        chosen = extract_exe_asset_from_expanded_html(&html);
                    }
                }
            }

            if chosen.is_none() {
                let direct_setup =
                    format!("{GITHUB_WEB_BASE}/releases/download/{tag}/YamRust-Setup.exe");
                if let Ok(resp) = no_redir.head(&direct_setup).send().await {
                    if resp.status().is_success() || resp.status().is_redirection() {
                        chosen = Some(("YamRust-Setup.exe".to_string(), direct_setup));
                    }
                }
            }

            if chosen.is_none() {
                if api_fallback_rel.is_none() {
                    if let Ok(resp) = http
                        .get(GITHUB_RELEASES_URL)
                        .header("Accept", "application/vnd.github+json")
                        .send()
                        .await
                    {
                        if resp.status().is_success() {
                            api_fallback_rel = resp.json::<serde_json::Value>().await.ok();
                        }
                    }
                }
                if let Some(rel) = api_fallback_rel.as_ref() {
                    if let Some(assets) = rel.get("assets").and_then(|v| v.as_array()) {
                        for a in assets {
                            let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
                            let dl = a
                                .get("browser_download_url")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if name.to_ascii_lowercase().ends_with(".exe") && !dl.is_empty() {
                                if name.to_ascii_lowercase().contains("setup") {
                                    chosen = Some((name.to_string(), dl.to_string()));
                                    break;
                                }
                                if chosen.is_none() {
                                    chosen = Some((name.to_string(), dl.to_string()));
                                }
                            }
                        }
                    }
                }
            }

            if let Some((aname, aurl)) = chosen {
                emit_update(
                    "available",
                    Some(&tag),
                    Some(&aurl),
                    Some(&aname),
                    None,
                    None,
                );
            } else {
                emit_update(
                    "error",
                    Some(&tag),
                    None,
                    None,
                    None,
                    Some("В релизе не найден установщик (.exe)"),
                );
            }
        });
    }

    fn fetch_wave(&self, append: bool, queue_tail: Option<String>) {
        self.fetch_station_wave("user:onyourwave".to_string(), append, queue_tail);
    }

    fn fetch_station_wave(&self, station_id: String, append: bool, queue_tail: Option<String>) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let proxy = self.proxy.clone();
        self.rt.spawn(async move {
            let res = client
                .station_tracks(&station_id, queue_tail.as_deref())
                .await;
            match res {
                Ok((batch_id, tracks)) => {
                    let views: Vec<TrackView> = tracks.iter().map(api::Track::to_view).collect();
                    if append {
                        let _ = proxy.send_event(AppEvent::RadioPage(
                            station_id,
                            queue_tail.unwrap_or_default(),
                            batch_id,
                            views,
                        ));
                    } else if let Ok(json) = serde_json::to_string(&UiOutEvent::WaveTracks {
                        batch_id: &batch_id,
                        tracks: views,
                        append: false,
                    }) {
                        let _ = proxy.send_event(AppEvent::PushUi(json));
                    }
                }
                Err(e) => {
                    let msg = format!("Моя волна: {e}");
                    if let Ok(json) = serde_json::to_string(&UiOutEvent::Error { message: &msg }) {
                        let _ = proxy.send_event(AppEvent::PushUi(json));
                    }
                }
            }
        });
    }

    fn start_current_track(&mut self) {
        self.waiting_for_radio = false;
        let Some(idx) = self.queue_index else {
            return;
        };
        let Some(track) = self.queue.get(idx).cloned() else {
            return;
        };
        let Some(client) = self.client.clone() else {
            return;
        };

        let tid = track.id.clone();
        self.pending_seek = None;
        self.play_generation += 1;
        let gen = self.play_generation;

        if self.queue_source == "wave" && !self.wave_batch_id.is_empty() {
            let c = Arc::clone(&client);
            let bid = self.wave_batch_id.clone();
            let track_id_fb = tid.clone();
            self.rt.spawn(async move {
                let _ = c
                    .wave_feedback(&bid, "trackStarted", Some(&track_id_fb), None)
                    .await;
            });
        }
        if idx + 2 >= self.queue.len() {
            if let Some(station) = radio_station(&self.queue_source) {
                self.fetch_station_wave(
                    station.to_owned(),
                    true,
                    self.queue.last().map(|t| t.id.clone()),
                );
            }
        }

        if track.artist_cover.is_none() {
            if let Some(aid) = track.artist_id.clone() {
                let c_art = Arc::clone(&client);
                let tid_art = tid.clone();
                let proxy_art = self.proxy.clone();
                self.rt.spawn(async move {
                    if let Some(cover_url) = c_art.artist_cover(&aid).await {
                        if let Ok(json) = serde_json::to_string(&UiOutEvent::ArtistVisual {
                            track_id: &tid_art,
                            artist_cover: &cover_url,
                        }) {
                            let _ = proxy_art.send_event(AppEvent::PushUi(json));
                        }
                    }
                });
            }
        }

        if let Some(cached_bytes) = self.get_cached_audio(&tid) {
            self.loading_track_id = None;
            let vol = self.config.volume;
            if let Some(ref p) = self.player {
                p.play_bytes_with_duration(cached_bytes, vol, track.duration_secs as f32);
            }
            self.emit(&UiOutEvent::NowPlaying {
                track: &track,
                index: idx,
                queue_len: self.queue.len(),
                loading: false,
            });
            self.emit(&UiOutEvent::PlaybackTick {
                position_secs: 0.0,
                is_loaded: true,
                is_paused: false,
                energy: 0.0,
            });
            self.sync_presence(true);
            self.prefetch_next_track();
            return;
        }

        let keep_old_for_crossfade = self.config.crossfade_secs > 0.05
            && self
                .player
                .as_ref()
                .map(|p| {
                    let s = p.state();
                    s.is_loaded && !s.is_paused
                })
                .unwrap_or(false);
        if !keep_old_for_crossfade {
            if let Some(ref p) = self.player {
                p.stop();
            }
        }
        self.loading_track_id = Some(tid.clone());
        self.emit(&UiOutEvent::NowPlaying {
            track: &track,
            index: idx,
            queue_len: self.queue.len(),
            loading: true,
        });
        self.emit(&UiOutEvent::PlaybackTick {
            position_secs: 0.0,
            is_loaded: false,
            is_paused: false,
            energy: 0.0,
        });
        self.sync_presence(true);

        let proxy = self.proxy.clone();
        self.rt.spawn(async move {
            match client.track_stream_url(&tid).await {
                Ok(url) => match client.download_bytes(&url).await {
                    Ok(bytes) => {
                        let _ = proxy.send_event(AppEvent::TrackAudioReady(gen, tid, bytes));
                    }
                    Err(e) => {
                        let _ = proxy.send_event(AppEvent::TrackLoadFailed(gen, e));
                    }
                },
                Err(e) => {
                    let _ = proxy.send_event(AppEvent::TrackLoadFailed(gen, e));
                }
            }
        });
    }

    fn next_rand_index(&mut self, len: usize, current: Option<usize>) -> usize {
        if len <= 1 {
            return 0;
        }
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x.max(1);
        let mut idx = (x as usize) % len;
        if Some(idx) == current {
            idx = (idx + 1) % len;
        }
        idx
    }

    fn next_track(&mut self, auto_advance: bool) {
        if self.queue.is_empty() {
            return;
        }
        if auto_advance && matches!(self.sleep_timer, SleepTimerMode::EndOfTrack) {
            self.sleep_timer = SleepTimerMode::Off;
            self.emit_sleep_timer();
            self.set_playback_paused(true);
            return;
        }
        if auto_advance && self.repeat == RepeatMode::One {
            self.start_current_track();
            return;
        }
        let next = if self.shuffle
            && self.queue.len() > 1
            && radio_station(&self.queue_source).is_none()
        {
            self.next_rand_index(self.queue.len(), self.queue_index)
        } else {
            match self.queue_index {
                Some(i) if i + 1 < self.queue.len() => i + 1,
                _ => {
                    if let Some(station) = radio_station(&self.queue_source) {
                        // Never wrap a radio stream back to the first buffered track.
                        self.waiting_for_radio = true;
                        self.fetch_station_wave(
                            station.to_owned(),
                            true,
                            self.queue.last().map(|t| t.id.clone()),
                        );
                        return;
                    }
                    if auto_advance && self.repeat == RepeatMode::Off {
                        return;
                    }
                    0
                }
            }
        };
        self.queue_index = Some(next);
        self.start_current_track();
    }

    fn prev_track(&mut self) {
        if self.queue.is_empty() {
            return;
        }
        let prev = match self.queue_index {
            Some(i) if i > 0 => i - 1,
            _ => self.queue.len().saturating_sub(1),
        };
        self.queue_index = Some(prev);
        self.start_current_track();
    }
}

fn radio_station(source: &str) -> Option<&str> {
    match source {
        "wave" => Some("user:onyourwave"),
        s if s.starts_with("track:") || s.starts_with("artist:") => Some(s),
        s => s.strip_prefix("station:"),
    }
}

fn extract_token(input: &str) -> String {
    let trimmed = input.trim();
    if let Some(idx) = trimmed.find("access_token=") {
        let rest = &trimmed[idx + "access_token=".len()..];
        let end = rest.find('&').unwrap_or(rest.len());
        return rest[..end].to_string();
    }
    trimmed.to_string()
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn extract_allowed_cover_url(query: Option<&str>) -> Option<String> {
    let q = query?;
    for pair in q.split('&') {
        if let Some(raw_val) = pair.strip_prefix("u=") {
            let decoded = percent_decode(raw_val);
            if decoded.starts_with("https://avatars.yandex.net/")
                || decoded.starts_with("https://avatars.mds.yandex.net/")
            {
                return Some(decoded);
            }
        }
    }
    None
}

fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let base = clean.split('-').next()?;
    let mut parts = base.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

fn is_allowed_github_download(url: &str) -> bool {
    url.starts_with("https://github.com/anderryy/yamrust/")
        || url.starts_with("https://objects.githubusercontent.com/")
        || url.starts_with("https://release-assets.githubusercontent.com/")
}

fn extract_release_tag_from_url(url: &str) -> Option<String> {
    let (_, tail) = url.split_once("/releases/tag/")?;
    let tag = tail.split(['?', '#', '/']).next()?.trim();
    if tag.is_empty() {
        None
    } else {
        Some(tag.to_string())
    }
}

fn extract_exe_asset_from_expanded_html(html: &str) -> Option<(String, String)> {
    let mut fallback: Option<(String, String)> = None;
    let mut rest = html;
    while let Some(pos) = rest.find("href=\"/anderryy/yamrust/releases/download/") {
        let after_key = &rest[pos + 6..];
        let Some(end) = after_key.find('"') else {
            break;
        };
        let rel_href = &after_key[..end];
        let clean_href = rel_href.split(['?', '#']).next().unwrap_or("");
        if clean_href.to_ascii_lowercase().ends_with(".exe") {
            let file_name = clean_href
                .rsplit('/')
                .next()
                .unwrap_or("YamRust-Setup.exe")
                .to_string();
            let full_url = format!("https://github.com{clean_href}");
            if file_name.to_ascii_lowercase().contains("setup") {
                return Some((file_name, full_url));
            }
            if fallback.is_none() {
                fallback = Some((file_name, full_url));
            }
        }
        rest = &after_key[end..];
    }
    fallback
}

fn mime_for_asset(rel: &str) -> &'static str {
    if rel.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if rel.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if rel.ends_with(".js") {
        "application/javascript; charset=utf-8"
    } else if rel.ends_with(".svg") {
        "image/svg+xml"
    } else if rel.ends_with(".png") {
        "image/png"
    } else {
        "application/octet-stream"
    }
}

fn serve_ui_asset(path: &str) -> Response<Cow<'static, [u8]>> {
    let clean = path.trim_start_matches('/');
    let rel = if clean.is_empty() {
        "index.html"
    } else {
        clean
    };

    if rel != "assets/icon_64.rgba" {
        if let Some(bytes) = read_disk_asset(rel) {
            return Response::builder()
                .status(200)
                .header(CONTENT_TYPE, mime_for_asset(rel))
                .body(Cow::Owned(bytes))
                .unwrap();
        }
    }

    if rel == "index.html" {
        let html = r#"<!doctype html>
<html lang="ru">
<head><meta charset="utf-8"><title>YamRust</title>
<style>
body{margin:0;background:#0a0a0c;color:#f4f4f6;font-family:"Segoe UI",sans-serif;display:grid;place-items:center;height:100vh;padding:24px;box-sizing:border-box}
.box{max-width:460px;background:#141418;border:1px solid rgba(255,255,255,.1);border-radius:16px;padding:24px;line-height:1.5}
h1{margin:0 0 10px;font-size:18px}
p{margin:0;font-size:13px;color:#b8b8c2}
code{color:#fff}
</style></head>
<body><div class="box">
<h1>Не найдены файлы интерфейса (ui/index.html)</h1>
<p>Рядом с <code>yamrust.exe</code> должны находиться папки <code>ui</code> и <code>assets</code>. Переустановите приложение через <code>YamRust-Setup.exe</code>.</p>
</div></body></html>"#;
        return Response::builder()
            .status(500)
            .header(CONTENT_TYPE, "text/html; charset=utf-8")
            .body(Cow::Borrowed(html.as_bytes()))
            .unwrap();
    }

    Response::builder()
        .status(404)
        .header(CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Cow::Borrowed(b"Not found".as_slice()))
        .unwrap()
}

#[cfg(target_os = "windows")]
fn apply_dark_titlebar(window: &Window) {
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            dw_attribute: u32,
            pv_attribute: *const u32,
            cb_attribute: u32,
        ) -> i32;
    }
    let hwnd = window.hwnd();
    let dark: u32 = 1;
    let round_corners: u32 = 2; // DWMWCP_ROUND on Windows 11
    let caption_color: u32 = 0x0007_0707;
    let border_color: u32 = 0x001c_1c1c;
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, 20, &dark, 4);
        let _ = DwmSetWindowAttribute(hwnd, 33, &round_corners, 4);
        let _ = DwmSetWindowAttribute(hwnd, 35, &caption_color, 4);
        let _ = DwmSetWindowAttribute(hwnd, 34, &border_color, 4);
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_dark_titlebar(_window: &Window) {}

fn spawn_collection_refresh(
    client: Arc<YandexMusicClient>,
    proxy: EventLoopProxy<AppEvent>,
    uid: u64,
    emit_errors: bool,
) {
    let c1 = Arc::clone(&client);
    let p1 = proxy.clone();
    tokio::spawn(async move {
        match c1.liked_tracks(uid).await {
            Ok((tracks, ids)) => {
                let views: Vec<TrackView> = tracks.iter().map(api::Track::to_view).collect();
                let liked_vec: Vec<String> = ids.into_iter().collect();
                if let Ok(json) = serde_json::to_string(&UiOutEvent::LikedTracks {
                    tracks: views,
                    liked_ids: liked_vec,
                }) {
                    let _ = p1.send_event(AppEvent::PushUi(json));
                }
            }
            Err(e) if emit_errors => {
                let msg = format!("Лайки: {e}");
                if let Ok(json) = serde_json::to_string(&UiOutEvent::Error { message: &msg }) {
                    let _ = p1.send_event(AppEvent::PushUi(json));
                }
            }
            Err(_) => {}
        }
    });

    let c2 = Arc::clone(&client);
    let p2 = proxy.clone();
    tokio::spawn(async move {
        match c2.playlists(uid).await {
            Ok(pls) => {
                let summaries: Vec<api::PlaylistSummary> =
                    pls.iter().map(api::PlaylistSummary::from).collect();
                if let Ok(json) = serde_json::to_string(&UiOutEvent::Playlists {
                    playlists: summaries,
                }) {
                    let _ = p2.send_event(AppEvent::PushUi(json));
                }
            }
            Err(e) if emit_errors => {
                let msg = format!("Плейлисты: {e}");
                if let Ok(json) = serde_json::to_string(&UiOutEvent::Error { message: &msg }) {
                    let _ = p2.send_event(AppEvent::PushUi(json));
                }
            }
            Err(_) => {}
        }
    });

    let c4 = Arc::clone(&client);
    let p4 = proxy.clone();
    tokio::spawn(async move {
        let artists = c4.liked_artists(uid).await;
        if let Ok(json) = serde_json::to_string(&UiOutEvent::LikedArtists { artists }) {
            let _ = p4.send_event(AppEvent::PushUi(json));
        }
    });

    let c6 = Arc::clone(&client);
    let p6 = proxy.clone();
    tokio::spawn(async move {
        let albums = c6.liked_albums(uid).await;
        if let Ok(json) = serde_json::to_string(&UiOutEvent::LikedAlbums { albums }) {
            let _ = p6.send_event(AppEvent::PushUi(json));
        }
    });
}

#[cfg(target_os = "windows")]
fn open_url_in_system_browser(url: &str) -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
    // ShellExecute opens the registered browser without cmd.exe parsing query parameters.
    unsafe { ShellExecuteW(None, None, PCWSTR(wide.as_ptr()), None, None, SW_SHOWNORMAL).0 > 32 }
}

#[cfg(not(target_os = "windows"))]
fn open_url_in_system_browser(url: &str) -> bool {
    std::process::Command::new("xdg-open")
        .arg(url)
        .spawn()
        .is_ok()
}

fn main() {
    #[cfg(bundled_webview_loader)]
    if !webview_loader::ready() {
        std::process::exit(1);
    }
    if std::env::args_os().any(|arg| arg == "--check-webview") {
        if wry::webview_version().is_err() {
            std::process::exit(2);
        }
        return;
    }
    let instance = match instance::Instance::claim(windows::core::w!("Local\\YamRust.Player.Show")) {
        Ok(Some(first)) => first,
        Ok(None) => return,
        Err(err) => {
            eprintln!("Не удалось открыть событие YamRust: {err}");
            std::process::exit(1);
        }
    };
    let data_dir = local_data_dir();
    smtc::register_windows_app_identity(&data_dir);

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let web_data_dir = data_dir.join("webview");
    let _ = std::fs::create_dir_all(&web_data_dir);
    let mut web_context = WebContext::new(Some(web_data_dir));

    let main_window = WindowBuilder::new()
        .with_title("YamRust")
        .with_decorations(false)
        .with_resizable(true)
        .with_window_icon(make_app_icon())
        .with_inner_size(LogicalSize::new(1180.0, 760.0))
        .with_min_inner_size(LogicalSize::new(820.0, 560.0))
        .build(&event_loop)
        .expect("Failed to create window");
    apply_dark_titlebar(&main_window);
    let main_window_id = main_window.id();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(2)
        .build()
        .expect("Failed to create tokio runtime");
    let rt_handle = rt.handle().clone();
    let cover_http = reqwest::Client::builder()
        .user_agent("Yandex-Music-API")
        .build()
        .ok();

    let config = load_config();
    let (player, player_error) = match AudioPlayer::new(
        config.crossfade_secs,
        config.normalize_volume,
        config.eq_bands,
        config.playback_speed,
    ) {
        Ok(p) => (Some(p), None),
        Err(e) => (None, Some(e)),
    };
    let discord = DiscordRpcClient::spawn(config.discord_rpc, None);

    let state = Arc::new(Mutex::new(AppState {
        rt,
        proxy: proxy.clone(),
        config,
        client: None,
        browser_login: None,
        account: None,
        player,
        player_error,
        discord,
        liked_ids: HashSet::new(),
        liked_artist_ids: HashSet::new(),
        liked_album_ids: HashSet::new(),
        queue: Vec::new(),
        queue_index: None,
        queue_source: String::new(),
        wave_batch_id: String::new(),
        loading_track_id: None,
        pending_seek: None,
        waiting_for_radio: false,
        play_generation: 0,
        audio_cache: VecDeque::with_capacity(4),
        prefetching_ids: HashSet::new(),
        shuffle: false,
        repeat: RepeatMode::Off,
        sleep_timer: SleepTimerMode::Off,
        rng_state: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64 | 1)
            .unwrap_or(0x9e37_79b9_7f4a_7c15),
    }));

    // Background playback progress & sleep timer ticker
    {
        let state_tick = Arc::clone(&state);
        let proxy_tick = proxy.clone();
        std::thread::spawn(move || {
            let mut tick_count: u64 = 0;
            loop {
                std::thread::sleep(Duration::from_millis(250));
                if instance.take_restore_request() {
                    let _ = proxy_tick.send_event(AppEvent::Tray(TrayAction::ShowOrRestore));
                }
                tick_count = tick_count.wrapping_add(1);
                if let Ok(mut st) = state_tick.lock() {
                    if let SleepTimerMode::Until(deadline) = st.sleep_timer {
                        if Instant::now() >= deadline {
                            st.sleep_timer = SleepTimerMode::Off;
                            let _ = proxy_tick.send_event(AppEvent::SleepTimerExpired);
                        } else if tick_count % 4 == 0 {
                            st.emit_sleep_timer();
                        }
                    }

                    if let Some(ref p) = st.player {
                        let audio = p.state();
                        if audio.track_finished {
                            p.clear_finished();
                            let _ = proxy_tick.send_event(AppEvent::AutoNextTrack);
                        } else if audio.is_loaded {
                            st.emit(&UiOutEvent::PlaybackTick {
                                position_secs: audio.position_secs,
                                is_loaded: audio.is_loaded,
                                is_paused: audio.is_paused,
                                energy: audio.energy,
                            });
                            if tick_count % 20 == 0 {
                                st.sync_presence(false);
                            }
                        }
                    }
                }
            }
        });
    }

    let ipc_state = Arc::clone(&state);
    let main_webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_asynchronous_custom_protocol("yamrust".into(), move |_id, request, responder| {
            let path = request.uri().path();
            if path == "/cover" {
                let target = extract_allowed_cover_url(request.uri().query());
                let Some(url) = target else {
                    responder.respond(
                        Response::builder()
                            .status(403)
                            .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                            .body(Cow::Borrowed(b"Forbidden cover host" as &[u8]))
                            .unwrap(),
                    );
                    return;
                };
                let Some(client) = cover_http.clone() else {
                    responder.respond(
                        Response::builder()
                            .status(500)
                            .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                            .body(Cow::Borrowed(b"HTTP client unavailable" as &[u8]))
                            .unwrap(),
                    );
                    return;
                };
                rt_handle.spawn(async move {
                    match client.get(&url).send().await {
                        Ok(resp) if resp.status().is_success() => {
                            let ctype = resp
                                .headers()
                                .get(reqwest::header::CONTENT_TYPE)
                                .and_then(|v| v.to_str().ok())
                                .unwrap_or("image/jpeg")
                                .to_string();
                            match resp.bytes().await {
                                Ok(bytes) => {
                                    responder.respond(
                                        Response::builder()
                                            .status(200)
                                            .header(CONTENT_TYPE, ctype)
                                            .header("Access-Control-Allow-Origin", "*")
                                            .header("Cache-Control", "public, max-age=3600")
                                            .body(Cow::Owned(bytes.to_vec()))
                                            .unwrap(),
                                    );
                                }
                                Err(_) => {
                                    responder.respond(
                                        Response::builder()
                                            .status(502)
                                            .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                                            .body(Cow::Borrowed(b"Failed reading cover" as &[u8]))
                                            .unwrap(),
                                    );
                                }
                            }
                        }
                        _ => {
                            responder.respond(
                                Response::builder()
                                    .status(502)
                                    .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                                    .body(Cow::Borrowed(b"Cover fetch failed" as &[u8]))
                                    .unwrap(),
                            );
                        }
                    }
                });
            } else {
                responder.respond(serve_ui_asset(path));
            }
        })
        .with_url("yamrust://localhost/index.html")
        .with_ipc_handler(move |req| {
            if let Ok(mut st) = ipc_state.lock() {
                st.handle_ipc(req.body());
            }
        })
        .build(&main_window)
        .expect("Failed to build WebView");

    let mut last_maximized = main_window.is_maximized();
    #[cfg(target_os = "windows")]
    let main_hwnd = main_window.hwnd() as isize;
    #[cfg(not(target_os = "windows"))]
    let main_hwnd = 0isize;
    smtc::bind_window_identity(main_hwnd, &data_dir);
    let mut smtc = {
        let smtc_proxy = proxy.clone();
        SmtcController::init(main_hwnd, move |act| {
            let _ = smtc_proxy.send_event(AppEvent::Smtc(act));
        })
    };
    let mut taskbar = {
        let tb_proxy = proxy.clone();
        TaskbarController::init(main_hwnd, move |act| {
            let _ = tb_proxy.send_event(AppEvent::Taskbar(act));
        })
    };
    let mut tray = {
        let tray_proxy = proxy.clone();
        TrayController::init(move |act| {
            let _ = tray_proxy.send_event(AppEvent::Tray(act));
        })
    };
    let mut last_smtc_track_id: Option<String> = None;

    event_loop.run(move |event, _elwt, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::LoopDestroyed => {
                // Remove the notification icon before Tao terminates the process.
                drop(tray.take());
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::Resized(_),
                ..
            } if window_id == main_window_id => {
                let maxed = main_window.is_maximized();
                if maxed != last_maximized {
                    last_maximized = maxed;
                    if let Ok(json) =
                        serde_json::to_string(&UiOutEvent::WindowState { maximized: maxed })
                    {
                        let js = format!("window.__yamEvent && window.__yamEvent({json});");
                        let _ = main_webview.evaluate_script(&js);
                    }
                }
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if window_id == main_window_id {
                    let minimize = state
                        .lock()
                        .map(|s| s.config.minimize_to_tray)
                        .unwrap_or(false);
                    if minimize && tray.is_some() {
                        main_window.set_visible(false);
                    } else {
                        if let Ok(mut st) = state.lock() {
                            st.cancel_browser_login();
                            if let Some(ref p) = st.player {
                                p.stop();
                            }
                            st.discord.set_presence(None);
                        }
                        *control_flow = ControlFlow::Exit;
                    }
                }
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::Destroyed,
                ..
            } => {
                if window_id == main_window_id {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(app_ev) => match app_ev {
                AppEvent::PushUi(json) => {
                    // Mirror collection and radio updates in the native playback queue.
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&json) {
                        if val.get("type").and_then(|v| v.as_str()) == Some("liked_tracks") {
                            if let Some(arr) = val.get("liked_ids").and_then(|v| v.as_array()) {
                                if let Ok(mut st) = state.lock() {
                                    st.liked_ids = arr
                                        .iter()
                                        .filter_map(|v| v.as_str().map(str::to_string))
                                        .collect();
                                }
                            }
                        } else if val.get("type").and_then(|v| v.as_str()) == Some("liked_artists")
                        {
                            if let Some(arr) = val.get("artists").and_then(|v| v.as_array()) {
                                if let Ok(mut st) = state.lock() {
                                    st.liked_artist_ids = arr
                                        .iter()
                                        .filter_map(|v| {
                                            v.get("id")
                                                .and_then(|id| id.as_str())
                                                .map(str::to_string)
                                        })
                                        .collect();
                                }
                            }
                        } else if val.get("type").and_then(|v| v.as_str()) == Some("liked_albums") {
                            if let Some(arr) = val.get("albums").and_then(|v| v.as_array()) {
                                if let Ok(mut st) = state.lock() {
                                    st.liked_album_ids = arr
                                        .iter()
                                        .filter_map(|v| {
                                            v.get("id")
                                                .and_then(|id| id.as_str())
                                                .map(str::to_string)
                                        })
                                        .collect();
                                }
                            }
                        } else if val["type"] == "wave_tracks" {
                            if let Ok(mut st) = state.lock() {
                                if radio_station(&st.queue_source).is_none() {
                                    st.wave_batch_id =
                                        val["batch_id"].as_str().unwrap_or_default().to_owned();
                                }
                            }
                        }
                    }
                    let js = format!("window.__yamEvent && window.__yamEvent({json});");
                    let _ = main_webview.evaluate_script(&js);
                }
                AppEvent::BrowserLogin(flag, result) => {
                    if let Ok(mut st) = state.lock() {
                        if st
                            .browser_login
                            .as_ref()
                            .is_some_and(|active| Arc::ptr_eq(active, &flag))
                        {
                            st.browser_login = None;
                            main_window.set_visible(true);
                            main_window.set_minimized(false);
                            main_window.set_focus();
                            match result {
                                Ok(token) => st.login_with_token(&token),
                                Err(message) => st.emit(&UiOutEvent::LoginError { message }),
                            }
                        }
                    }
                }
                AppEvent::AccountVerified(client, token, info) => {
                    if let Ok(mut st) = state.lock() {
                        st.config.token = Some(token);
                        save_config(&st.config);
                        st.client = Some(client);
                        st.account = Some(info.clone());
                        st.emit(&UiOutEvent::LoggedIn { account: &info });
                    }
                }
                AppEvent::WinDrag => {
                    let _ = main_window.drag_window();
                }
                AppEvent::WinMinimize => {
                    main_window.set_minimized(true);
                }
                AppEvent::WinToggleMaximize => {
                    let next = !main_window.is_maximized();
                    main_window.set_maximized(next);
                    if let Ok(json) =
                        serde_json::to_string(&UiOutEvent::WindowState { maximized: next })
                    {
                        let js = format!("window.__yamEvent && window.__yamEvent({json});");
                        let _ = main_webview.evaluate_script(&js);
                    }
                }
                AppEvent::WinClose => {
                    let minimize = state
                        .lock()
                        .map(|s| s.config.minimize_to_tray)
                        .unwrap_or(false);
                    if minimize && tray.is_some() {
                        main_window.set_visible(false);
                    } else {
                        if let Ok(mut st) = state.lock() {
                            st.cancel_browser_login();
                            if let Some(ref p) = st.player {
                                p.stop();
                            }
                            st.discord.set_presence(None);
                        }
                        *control_flow = ControlFlow::Exit;
                    }
                }
                AppEvent::PrefetchAudioReady(tid, bytes) => {
                    if let Ok(mut st) = state.lock() {
                        st.prefetching_ids.remove(&tid);
                        st.store_cached_audio(tid, bytes);
                    }
                }
                AppEvent::PrefetchDone(tid) => {
                    if let Ok(mut st) = state.lock() {
                        st.prefetching_ids.remove(&tid);
                    }
                }
                AppEvent::TrackAudioReady(gen, tid, bytes) => {
                    if let Ok(mut st) = state.lock() {
                        st.store_cached_audio(tid.clone(), bytes.clone());
                        if gen == st.play_generation && st.loading_track_id.as_deref() == Some(&tid)
                        {
                            st.loading_track_id = None;
                            let vol = st.config.volume;
                            let track_opt = st.queue_index.and_then(|i| st.queue.get(i).cloned());
                            let dur_hint = track_opt
                                .as_ref()
                                .map(|t| t.duration_secs as f32)
                                .unwrap_or(0.0);
                            let pending = st.pending_seek.take();
                            if let Some(ref p) = st.player {
                                p.play_bytes_with_duration(bytes, vol, dur_hint);
                                if let Some(pos) = pending {
                                    p.seek(pos);
                                }
                            }
                            if let (Some(idx), Some(track)) = (st.queue_index, track_opt) {
                                st.emit(&UiOutEvent::NowPlaying {
                                    track: &track,
                                    index: idx,
                                    queue_len: st.queue.len(),
                                    loading: false,
                                });
                                st.emit(&UiOutEvent::PlaybackTick {
                                    position_secs: pending.unwrap_or_default(),
                                    is_loaded: true,
                                    is_paused: false,
                                    energy: 0.0,
                                });
                                st.sync_presence(true);
                            }
                            st.prefetch_next_track();
                        }
                    }
                }
                AppEvent::TrackLoadFailed(gen, err) => {
                    if let Ok(mut st) = state.lock() {
                        if gen == st.play_generation {
                            st.loading_track_id = None;
                            let msg = format!("Не удалось воспроизвести трек: {err}");
                            st.emit(&UiOutEvent::Error { message: &msg });
                        }
                    }
                }
                AppEvent::AutoNextTrack => {
                    if let Ok(mut st) = state.lock() {
                        if st.loading_track_id.is_none() && !st.queue.is_empty() {
                            st.next_track(true);
                        }
                    }
                }
                AppEvent::StartPlaylistQueue(views) => {
                    if let Ok(mut st) = state.lock() {
                        if !views.is_empty() {
                            st.queue = views;
                            st.queue_index = Some(0);
                            st.queue_source = "playlist".to_string();
                            st.emit_queue();
                            st.start_current_track();
                        }
                    }
                }
                AppEvent::RadioPage(station, tail, batch, tracks) => {
                    if let Ok(mut st) = state.lock() {
                        if radio_station(&st.queue_source) == Some(station.as_str())
                            && st.queue.last().is_some_and(|t| t.id == tail)
                        {
                            let mut recent: HashSet<_> = st
                                .queue
                                .iter()
                                .rev()
                                .take(25)
                                .map(|t| t.id.clone())
                                .collect();
                            let before = st.queue.len();
                            st.queue
                                .extend(tracks.into_iter().filter(|t| recent.insert(t.id.clone())));
                            if st.queue.len() > before {
                                st.wave_batch_id = batch;
                                if st.waiting_for_radio {
                                    st.queue_index = Some(before);
                                    st.emit_queue();
                                    st.start_current_track();
                                } else {
                                    st.emit_queue();
                                    st.prefetch_next_track();
                                }
                            } else if st.waiting_for_radio {
                                st.waiting_for_radio = false;
                                st.emit(&UiOutEvent::Error {
                                    message: "Волна не вернула новых треков. Попробуйте ещё раз.",
                                });
                            }
                        }
                    }
                }
                AppEvent::StartCustomWave(source, batch, views) => {
                    if let Ok(mut st) = state.lock() {
                        if !views.is_empty() && st.account.is_some() {
                            st.wave_batch_id = batch;
                            st.queue = views;
                            st.queue_index = Some(0);
                            st.queue_source = source;
                            st.emit_queue();
                            st.start_current_track();
                        }
                    }
                }
                AppEvent::RollbackTrackLike(tid, prev_liked) => {
                    if let Ok(mut st) = state.lock() {
                        if prev_liked {
                            st.liked_ids.insert(tid.clone());
                        } else {
                            st.liked_ids.remove(&tid);
                        }
                        st.emit(&UiOutEvent::LikeToggled {
                            track_id: &tid,
                            liked: prev_liked,
                        });
                    }
                }
                AppEvent::RollbackArtistLike(aid, prev_liked) => {
                    if let Ok(mut st) = state.lock() {
                        if prev_liked {
                            st.liked_artist_ids.insert(aid.clone());
                        } else {
                            st.liked_artist_ids.remove(&aid);
                        }
                        st.emit(&UiOutEvent::ArtistLikeToggled {
                            artist_id: &aid,
                            liked: prev_liked,
                        });
                    }
                }
                AppEvent::RollbackAlbumLike(aid, prev_liked) => {
                    if let Ok(mut st) = state.lock() {
                        if prev_liked {
                            st.liked_album_ids.insert(aid.clone());
                        } else {
                            st.liked_album_ids.remove(&aid);
                        }
                        st.emit(&UiOutEvent::AlbumLikeToggled {
                            album_id: &aid,
                            liked: prev_liked,
                        });
                    }
                }
                AppEvent::Smtc(action) => {
                    if let Ok(mut st) = state.lock() {
                        match action {
                            SmtcAction::Play => st.set_playback_paused(false),
                            SmtcAction::Pause => st.set_playback_paused(true),
                            SmtcAction::Toggle => st.toggle_playback(),
                            SmtcAction::Next => st.next_track(false),
                            SmtcAction::Previous => st.prev_track(),
                            SmtcAction::Stop => {
                                if let Some(ref p) = st.player {
                                    p.stop();
                                }
                                st.emit(&UiOutEvent::PlaybackTick {
                                    position_secs: 0.0,
                                    is_loaded: false,
                                    is_paused: false,
                                    energy: 0.0,
                                });
                                st.sync_presence(false);
                            }
                            SmtcAction::SeekBySecs(delta) => {
                                let cur = st
                                    .player
                                    .as_ref()
                                    .map(|p| p.state().position_secs)
                                    .unwrap_or(0.0);
                                let next_pos = (cur as f64 + delta).max(0.0) as f32;
                                if let Some(ref p) = st.player {
                                    p.seek(next_pos);
                                    let ps = p.state();
                                    st.emit(&UiOutEvent::PlaybackTick {
                                        position_secs: next_pos,
                                        is_loaded: ps.is_loaded,
                                        is_paused: ps.is_paused,
                                        energy: ps.energy,
                                    });
                                    st.sync_presence(false);
                                }
                            }
                            SmtcAction::SetPositionSecs(pos) => {
                                let next_pos = pos.max(0.0) as f32;
                                if let Some(ref p) = st.player {
                                    p.seek(next_pos);
                                    let ps = p.state();
                                    st.emit(&UiOutEvent::PlaybackTick {
                                        position_secs: next_pos,
                                        is_loaded: ps.is_loaded,
                                        is_paused: ps.is_paused,
                                        energy: ps.energy,
                                    });
                                    st.sync_presence(false);
                                }
                            }
                        }
                    }
                }
                AppEvent::Taskbar(action) => {
                    if let Ok(mut st) = state.lock() {
                        match action {
                            TaskbarAction::Prev => st.prev_track(),
                            TaskbarAction::TogglePlay => st.toggle_playback(),
                            TaskbarAction::Next => st.next_track(false),
                        }
                    }
                }
                AppEvent::Tray(action) => match action {
                    TrayAction::ShowOrRestore => {
                        main_window.set_visible(true);
                        main_window.set_minimized(false);
                        main_window.set_focus();
                    }
                    TrayAction::Quit => {
                        if let Ok(mut st) = state.lock() {
                            st.cancel_browser_login();
                            if let Some(ref p) = st.player {
                                p.stop();
                            }
                            st.discord.set_presence(None);
                        }
                        *control_flow = ControlFlow::Exit;
                    }
                    TrayAction::TogglePlay => {
                        if let Ok(mut st) = state.lock() {
                            st.toggle_playback();
                        }
                    }
                    TrayAction::Next => {
                        if let Ok(mut st) = state.lock() {
                            st.next_track(false);
                        }
                    }
                    TrayAction::ToggleLike => {
                        if let Ok(mut st) = state.lock() {
                            if let Some(tid) = st
                                .queue_index
                                .and_then(|i| st.queue.get(i))
                                .map(|t| t.id.clone())
                            {
                                st.toggle_like_track(tid);
                            }
                        }
                    }
                },
                AppEvent::SleepTimerExpired => {
                    if let Ok(mut st) = state.lock() {
                        st.sleep_timer = SleepTimerMode::Off;
                        st.emit_sleep_timer();
                        st.set_playback_paused(true);
                    }
                }
                AppEvent::SyncIntegrations {
                    track,
                    is_playing,
                    is_paused,
                    is_liked,
                    position_secs,
                    metadata_changed,
                } => {
                    if let Some(ref mut tb_ctrl) = taskbar {
                        tb_ctrl.set_playing(is_playing);
                    }
                    if let Some(ref tray_ctrl) = tray {
                        tray_ctrl.update_state(
                            track.as_ref().map(|t| t.title.as_str()),
                            track.as_ref().map(|t| t.artists.as_str()),
                            is_playing,
                            is_liked,
                        );
                    }
                    if let Some(ref mut smtc_ctrl) = smtc {
                        if let Some(ref t) = track {
                            if metadata_changed || last_smtc_track_id.as_deref() != Some(&t.id) {
                                last_smtc_track_id = Some(t.id.clone());
                                smtc_ctrl.set_track(
                                    &t.title,
                                    &t.artists,
                                    &t.album,
                                    t.cover_lg.as_deref().or(t.cover_sm.as_deref()),
                                    t.duration_secs as f64,
                                );
                            }
                            if is_playing || is_paused {
                                smtc_ctrl.set_playback(is_playing, position_secs as f64);
                            } else {
                                smtc_ctrl.set_playback(false, position_secs as f64);
                            }
                        } else {
                            last_smtc_track_id = None;
                            smtc_ctrl.set_stopped();
                        }
                    }
                }
            },
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_and_radio_commands() {
        assert!(matches!(
            serde_json::from_str::<IpcCommand>(r#"{"cmd":"open_oauth"}"#).unwrap(),
            IpcCommand::OpenOAuth
        ));
        assert_eq!(radio_station("artist"), None);
        assert_eq!(radio_station("wave"), Some("user:onyourwave"));
        assert_eq!(radio_station("artist:42"), Some("artist:42"));
        assert_eq!(radio_station("likes"), None);
    }

    #[test]
    fn test_extract_token() {
        assert_eq!(extract_token("  y0_AgAAAA123  "), "y0_AgAAAA123");
        assert_eq!(
            extract_token("https://music.yandex.ru/#access_token=y0_AgAAAA123&token_type=bearer&expires_in=31536000"),
            "y0_AgAAAA123"
        );
    }

    #[test]
    fn test_extract_allowed_cover_url() {
        let valid = extract_allowed_cover_url(Some(
            "u=https%3A%2F%2Favatars.yandex.net%2Fget-music-content%2F123%2Fabc%2F100x100",
        ));
        assert_eq!(
            valid.as_deref(),
            Some("https://avatars.yandex.net/get-music-content/123/abc/100x100")
        );
        assert!(extract_allowed_cover_url(Some("u=https%3A%2F%2Fexample.com%2Fx.jpg")).is_none());
    }

    #[test]
    fn test_parse_semver() {
        assert_eq!(parse_semver("0.3.0"), Some((0, 3, 0)));
        assert_eq!(parse_semver("v1.2.4"), Some((1, 2, 4)));
        assert!(parse_semver("v0.3.1") > parse_semver("0.3.0"));
        assert!(parse_semver("v0.3.0") == parse_semver("0.3.0"));
    }

    #[test]
    fn test_extract_release_tag_and_asset() {
        assert_eq!(
            extract_release_tag_from_url("https://github.com/anderryy/yamrust/releases/tag/v0.3.1"),
            Some("v0.3.1".to_string())
        );
        assert_eq!(
            extract_release_tag_from_url("/anderryy/yamrust/releases/tag/v1.0.0?foo=bar"),
            Some("v1.0.0".to_string())
        );
        let sample = r#"<a href="/anderryy/yamrust/releases/download/v0.3.1/YamRust-Setup.exe" rel="nofollow">YamRust-Setup.exe</a>"#;
        assert_eq!(
            extract_exe_asset_from_expanded_html(sample),
            Some((
                "YamRust-Setup.exe".to_string(),
                "https://github.com/anderryy/yamrust/releases/download/v0.3.1/YamRust-Setup.exe"
                    .to_string()
            ))
        );
        let c1: IpcCommand = serde_json::from_str(r#"{"cmd":"check_updates"}"#).unwrap();
        assert!(matches!(c1, IpcCommand::CheckUpdates { silent: false }));
        let c2: IpcCommand =
            serde_json::from_str(r#"{"cmd":"check_updates","silent":true}"#).unwrap();
        assert!(matches!(c2, IpcCommand::CheckUpdates { silent: true }));
    }

    #[test]
    fn test_v040_ipc_and_config_compat() {
        let legacy: AppConfig = serde_json::from_str(r#"{"token":null,"volume":0.5}"#).unwrap();
        assert!(!legacy.minimize_to_tray);
        assert!(legacy.discord_rpc);
        assert_eq!(legacy.crossfade_secs, 2.0);
        assert!(!legacy.normalize_volume);
        assert!(!legacy.inline_wave_lyrics);
        assert_eq!(legacy.eq_bands, [0.0; 5]);
        assert_eq!(legacy.playback_speed, 1.0);
        assert!(!legacy.autostart);

        assert!(matches!(
            serde_json::from_str::<IpcCommand>(r#"{"cmd":"play_track_wave","track_id":"123"}"#).unwrap(),
            IpcCommand::PlayTrackWave { track_id } if track_id == "123"
        ));
        assert!(matches!(
            serde_json::from_str::<IpcCommand>(r#"{"cmd":"queue_move","from":1,"to":2}"#).unwrap(),
            IpcCommand::QueueMove { from: 1, to: 2 }
        ));
        assert!(matches!(
            serde_json::from_str::<IpcCommand>(r#"{"cmd":"queue_remove","index":3}"#).unwrap(),
            IpcCommand::QueueRemove { index: 3 }
        ));
        assert!(matches!(
            serde_json::from_str::<IpcCommand>(r#"{"cmd":"queue_clear_upcoming"}"#).unwrap(),
            IpcCommand::QueueClearUpcoming
        ));
        assert!(matches!(
            serde_json::from_str::<IpcCommand>(r#"{"cmd":"set_sleep_timer","mode":"30"}"#).unwrap(),
            IpcCommand::SetSleepTimer { mode } if mode == "30"
        ));
        assert!(matches!(
            serde_json::from_str::<IpcCommand>(r#"{"cmd":"update_settings","discord_rpc":true,"crossfade_secs":2}"#).unwrap(),
            IpcCommand::UpdateSettings { discord_rpc: Some(true), crossfade_secs: Some(v), .. } if (v - 2.0).abs() < 1e-5
        ));
    }
}
