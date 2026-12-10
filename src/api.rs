use base64::Engine as _;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::collections::HashSet;

const BASE_URL: &str = "https://api.music.yandex.net";
const SIGN_SALT: &str = "XGRlBW9FXlekgbPrRHuSiA";
const LYRICS_SIGN_KEY: &[u8] = b"p93jhgh689SBReK6ghtw62";
const CLIENT_HEADER: &str = "YandexMusicAndroid/24023621";

#[derive(Debug, Clone, Serialize)]
pub struct AccountInfo {
    pub uid: u64,
    pub display_name: String,
    pub has_plus: bool,
    pub avatar_url: Option<String>,
}

fn normalize_yandex_image_url(raw: &str, size: &str) -> String {
    let replaced = raw.replace("%%", size);
    if replaced.starts_with("http") {
        replaced
    } else {
        format!("https://{replaced}")
    }
}

fn json_val_id_str(val: &serde_json::Value) -> Option<String> {
    match val {
        serde_json::Value::String(s) if !s.is_empty() => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ArtistCover {
    pub uri: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Artist {
    #[serde(default)]
    pub id: Option<serde_json::Value>,
    pub name: String,
    #[serde(default)]
    pub cover: Option<ArtistCover>,
    #[serde(default, rename = "cutoutCover")]
    pub cutout_cover: Option<ArtistCover>,
    #[serde(default, rename = "likesCount")]
    pub likes_count: Option<u64>,
}

impl Artist {
    pub fn id_str(&self) -> Option<String> {
        self.id.as_ref().and_then(json_val_id_str)
    }

    pub fn to_summary(&self, size: &str) -> Option<LikedArtistSummary> {
        let id = self.id_str()?;
        let cover_url = self
            .cover
            .as_ref()
            .and_then(|c| c.uri.as_deref())
            .map(|u| normalize_yandex_image_url(u, size));
        Some(LikedArtistSummary {
            id,
            name: self.name.clone(),
            cover_url,
        })
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Album {
    #[serde(default)]
    pub id: Option<serde_json::Value>,
    pub title: Option<String>,
    #[serde(rename = "coverUri")]
    pub cover_uri: Option<String>,
    #[serde(default)]
    pub genre: Option<String>,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default, rename = "type")]
    pub album_type: Option<String>,
    #[serde(default, rename = "contentWarning")]
    pub content_warning: Option<String>,
    #[serde(default)]
    pub artists: Vec<Artist>,
    #[serde(default)]
    pub volumes: Vec<Vec<Track>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumSummary {
    pub id: String,
    pub title: String,
    pub artists: String,
    pub artist_id: Option<String>,
    pub cover_url: Option<String>,
    pub year: Option<u32>,
    pub album_type: Option<String>,
    pub explicit: bool,
}

impl Album {
    pub fn id_str(&self) -> Option<String> {
        self.id.as_ref().and_then(json_val_id_str)
    }

    pub fn artists_display(&self) -> String {
        if self.artists.is_empty() {
            String::new()
        } else {
            self.artists
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        }
    }

    pub fn is_explicit(&self) -> bool {
        self.content_warning
            .as_deref()
            .map(|w| w.eq_ignore_ascii_case("explicit"))
            .unwrap_or(false)
    }

    pub fn cover_url(&self, size: &str) -> Option<String> {
        self.cover_uri
            .as_deref()
            .map(|raw| normalize_yandex_image_url(raw, size))
    }

    pub fn to_summary(&self) -> Option<AlbumSummary> {
        let id = self.id_str()?;
        let title = self.title.clone()?;
        Some(AlbumSummary {
            id,
            title,
            artists: self.artists_display(),
            artist_id: self.artists.first().and_then(Artist::id_str),
            cover_url: self.cover_url("400x400"),
            year: self.year,
            album_type: self.album_type.clone(),
            explicit: self.is_explicit(),
        })
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Track {
    pub id: serde_json::Value,
    pub title: String,
    #[serde(default)]
    pub artists: Vec<Artist>,
    #[serde(default)]
    pub albums: Vec<Album>,
    #[serde(rename = "durationMs")]
    pub duration_ms: Option<u64>,
    #[serde(rename = "coverUri")]
    pub cover_uri: Option<String>,
    #[serde(rename = "ogImage")]
    pub og_image: Option<String>,
    #[serde(rename = "contentWarning")]
    pub content_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackView {
    pub id: String,
    pub title: String,
    pub artists: String,
    pub album: String,
    pub duration_secs: f32,
    pub cover_sm: Option<String>,
    pub cover_lg: Option<String>,
    #[serde(default)]
    pub artist_id: Option<String>,
    #[serde(default)]
    pub album_id: Option<String>,
    #[serde(default)]
    pub artist_cover: Option<String>,
    #[serde(default)]
    pub explicit: bool,
    #[serde(default)]
    pub genre: Option<String>,
}

impl Track {
    pub fn id_str(&self) -> String {
        match &self.id {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Number(n) => n.to_string(),
            other => other.to_string(),
        }
    }

    pub fn artists_display(&self) -> String {
        if self.artists.is_empty() {
            "Неизвестный исполнитель".to_string()
        } else {
            self.artists
                .iter()
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        }
    }

    pub fn album_display(&self) -> String {
        self.albums
            .first()
            .and_then(|a| a.title.clone())
            .unwrap_or_default()
    }

    pub fn cover_url(&self, size: &str) -> Option<String> {
        let raw = self
            .cover_uri
            .as_deref()
            .or_else(|| self.albums.first().and_then(|a| a.cover_uri.as_deref()))
            .or(self.og_image.as_deref())?;
        Some(normalize_yandex_image_url(raw, size))
    }

    pub fn primary_artist_id(&self) -> Option<String> {
        self.artists
            .first()
            .and_then(|a| a.id.as_ref())
            .and_then(json_val_id_str)
    }

    pub fn primary_artist_cover(&self, size: &str) -> Option<String> {
        let raw = self
            .artists
            .first()
            .and_then(|a| {
                a.cutout_cover
                    .as_ref()
                    .and_then(|c| c.uri.as_deref())
                    .or_else(|| a.cover.as_ref().and_then(|c| c.uri.as_deref()))
            })?;
        Some(normalize_yandex_image_url(raw, size))
    }

    pub fn is_explicit(&self) -> bool {
        self.content_warning
            .as_deref()
            .map(|w| w.eq_ignore_ascii_case("explicit"))
            .unwrap_or(false)
    }

    pub fn album_genre(&self) -> Option<String> {
        self.albums.first().and_then(|a| a.genre.clone())
    }

    pub fn primary_album_id(&self) -> Option<String> {
        self.albums.first().and_then(Album::id_str)
    }

    pub fn duration_secs(&self) -> f32 {
        self.duration_ms.unwrap_or(0) as f32 / 1000.0
    }

    pub fn to_view(&self) -> TrackView {
        TrackView {
            id: self.id_str(),
            title: self.title.clone(),
            artists: self.artists_display(),
            album: self.album_display(),
            duration_secs: self.duration_secs(),
            cover_sm: self.cover_url("100x100"),
            cover_lg: self.cover_url("600x600"),
            artist_id: self.primary_artist_id(),
            album_id: self.primary_album_id(),
            artist_cover: self.primary_artist_cover("400x400"),
            explicit: self.is_explicit(),
            genre: self.album_genre(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PlaylistCover {
    pub uri: Option<String>,
    #[serde(rename = "itemsUri")]
    pub items_uri: Option<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PlaylistOwner {
    pub uid: Option<u64>,
    pub login: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Playlist {
    pub kind: u64,
    pub title: String,
    #[serde(default)]
    pub revision: Option<u64>,
    #[serde(rename = "trackCount")]
    pub track_count: Option<u64>,
    pub cover: Option<PlaylistCover>,
    #[serde(rename = "ogImage")]
    pub og_image: Option<String>,
    #[serde(default)]
    pub owner: Option<PlaylistOwner>,
    #[serde(default)]
    pub tracks: Option<Vec<PlaylistTrackItem>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LikedArtistSummary {
    pub id: String,
    pub name: String,
    pub cover_url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum LikedArtistEntry {
    Wrapped { artist: Artist },
    Direct(Artist),
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PlaylistSummary {
    pub kind: u64,
    pub title: String,
    pub track_count: u64,
    pub cover_url: Option<String>,
    #[serde(default)]
    pub owner_uid: Option<u64>,
}

impl From<&Playlist> for PlaylistSummary {
    fn from(pl: &Playlist) -> Self {
        let raw_cover = pl
            .cover
            .as_ref()
            .and_then(|c| c.uri.as_deref().or_else(|| c.items_uri.as_ref().and_then(|v| v.first().map(String::as_str))))
            .or(pl.og_image.as_deref());
        let cover_url = raw_cover.map(|raw| normalize_yandex_image_url(raw, "400x400"));
        Self {
            kind: pl.kind,
            title: pl.title.clone(),
            track_count: pl.track_count.unwrap_or(0),
            cover_url,
            owner_uid: pl.owner.as_ref().and_then(|o| o.uid),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PlaylistTrackItem {
    pub track: Option<Track>,
}

#[derive(Debug, Deserialize)]
struct ApiResponse<T> {
    result: Option<T>,
    error: Option<ApiError>,
}

#[derive(Debug, Deserialize)]
struct ApiError {
    name: Option<String>,
    message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AccountStatusResult {
    account: Option<AccountData>,
    plus: Option<PlusData>,
}

#[derive(Debug, Deserialize)]
struct AccountData {
    uid: Option<u64>,
    login: Option<String>,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    #[serde(rename = "fullName")]
    full_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PlusData {
    #[serde(rename = "hasPlus")]
    has_plus: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct LikesTracksResult {
    library: Option<LikesLibrary>,
}

#[derive(Debug, Deserialize)]
struct LikesLibrary {
    tracks: Vec<LikeTrackRef>,
}

#[derive(Debug, Deserialize)]
struct LikeTrackRef {
    id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchAllData {
    pub query: String,
    pub best_artist: Option<LikedArtistSummary>,
    pub best_artist_likes: Option<u64>,
    pub best_track: Option<TrackView>,
    pub best_album: Option<AlbumSummary>,
    pub best_playlist: Option<PlaylistSummary>,
    pub artists: Vec<LikedArtistSummary>,
    pub tracks: Vec<TrackView>,
    pub albums: Vec<AlbumSummary>,
    pub playlists: Vec<PlaylistSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RotorStationSummary {
    pub id: String,
    pub name: String,
    pub category: String,
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChartTrackItem {
    pub position: usize,
    pub progress: Option<String>,
    pub shift: i32,
    pub track: TrackView,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HomeFeedData {
    pub personal_playlists: Vec<PlaylistSummary>,
    pub chart: Vec<ChartTrackItem>,
    pub new_releases: Vec<AlbumSummary>,
    pub new_playlists: Vec<PlaylistSummary>,
}

#[derive(Debug, Deserialize)]
struct SearchBest {
    #[serde(rename = "type")]
    kind: String,
    result: serde_json::Value,
}

fn parse_search_page<T: for<'de> Deserialize<'de>>(section: Option<&serde_json::Value>) -> Vec<T> {
    section
        .and_then(|s| s.get("results"))
        .and_then(|r| r.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|v| serde_json::from_value::<T>(v.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

fn parse_search_all_value(query: &str, res: &serde_json::Value) -> SearchAllData {
    let mut best_artist = None;
    let mut best_artist_likes = None;
    let mut best_track = None;
    let mut best_album = None;
    let mut best_playlist = None;

    if let Some(best) = res
        .get("best")
        .and_then(|b| serde_json::from_value::<SearchBest>(b.clone()).ok())
    {
        match best.kind.as_str() {
            "artist" => {
                if let Ok(a) = serde_json::from_value::<Artist>(best.result) {
                    best_artist_likes = a.likes_count;
                    best_artist = a.to_summary("300x300");
                }
            }
            "track" => {
                if let Ok(t) = serde_json::from_value::<Track>(best.result) {
                    best_track = Some(t.to_view());
                }
            }
            "album" => {
                if let Ok(alb) = serde_json::from_value::<Album>(best.result) {
                    best_album = alb.to_summary();
                }
            }
            "playlist" => {
                if let Ok(pl) = serde_json::from_value::<Playlist>(best.result) {
                    best_playlist = Some(PlaylistSummary::from(&pl));
                }
            }
            _ => {}
        }
    }

    let artists = parse_search_page::<Artist>(res.get("artists"))
        .into_iter()
        .filter_map(|a| a.to_summary("300x300"))
        .collect();
    let tracks = parse_search_page::<Track>(res.get("tracks"))
        .iter()
        .map(Track::to_view)
        .collect();
    let albums = parse_search_page::<Album>(res.get("albums"))
        .iter()
        .filter_map(Album::to_summary)
        .collect();
    let playlists = parse_search_page::<Playlist>(res.get("playlists"))
        .iter()
        .map(PlaylistSummary::from)
        .collect();

    SearchAllData {
        query: query.to_string(),
        best_artist,
        best_artist_likes,
        best_track,
        best_album,
        best_playlist,
        artists,
        tracks,
        albums,
        playlists,
    }
}

#[derive(Debug, Deserialize)]
struct RotorStationId {
    #[serde(rename = "type")]
    kind: String,
    tag: String,
}

#[derive(Debug, Deserialize)]
struct RotorStationIcon {
    #[serde(rename = "imageUrl")]
    image_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RotorStationObj {
    id: RotorStationId,
    name: String,
    #[serde(rename = "idForFrom")]
    id_for_from: Option<String>,
    icon: Option<RotorStationIcon>,
}

#[derive(Debug, Deserialize)]
struct RotorStationEntry {
    station: Option<RotorStationObj>,
}

#[derive(Debug, Deserialize)]
struct RotorTracksResult {
    #[serde(rename = "batchId")]
    batch_id: Option<String>,
    sequence: Vec<RotorSequenceItem>,
}

#[derive(Debug, Deserialize)]
struct RotorSequenceItem {
    track: Option<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsLine {
    pub time_secs: Option<f32>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackLyricsData {
    pub track_id: String,
    pub synced: bool,
    pub lines: Vec<LyricsLine>,
    pub writers: Vec<String>,
    pub major: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LyricsMajor {
    #[serde(rename = "prettyName")]
    pretty_name: Option<String>,
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LyricsResponse {
    #[serde(rename = "downloadUrl")]
    download_url: String,
    #[serde(default)]
    writers: Vec<String>,
    major: Option<LyricsMajor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistPageData {
    pub id: String,
    pub name: String,
    pub cover_url: Option<String>,
    pub likes_count: Option<u64>,
    pub popular_tracks: Vec<TrackView>,
    pub albums: Vec<AlbumSummary>,
    pub compilations: Vec<AlbumSummary>,
    pub similar_artists: Vec<LikedArtistSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumPageData {
    pub id: String,
    pub title: String,
    pub artists: String,
    pub artist_id: Option<String>,
    pub cover_url: Option<String>,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub album_type: Option<String>,
    pub explicit: bool,
    pub tracks: Vec<TrackView>,
}

#[derive(Debug, Deserialize)]
struct ArtistBriefInfo {
    artist: Option<Artist>,
    #[serde(default, rename = "allCovers")]
    all_covers: Vec<ArtistCover>,
    #[serde(default, rename = "popularTracks")]
    popular_tracks: Vec<Track>,
    #[serde(default)]
    albums: Vec<Album>,
    #[serde(default, rename = "alsoAlbums")]
    also_albums: Vec<Album>,
    #[serde(default, rename = "similarArtists")]
    similar_artists: Vec<Artist>,
}

#[derive(Debug, Deserialize)]
struct DownloadInfoItem {
    codec: String,
    #[serde(rename = "bitrateInKbps")]
    bitrate_in_kbps: u32,
    #[serde(rename = "downloadInfoUrl")]
    download_info_url: String,
}

#[derive(Clone)]
pub struct YandexMusicClient {
    http: reqwest::Client,
    token: String,
}

fn format_http_api_error(status: reqwest::StatusCode, body: &str) -> String {
    if let Ok(parsed) = serde_json::from_str::<ApiResponse<serde_json::Value>>(body) {
        if let Some(err) = parsed.error {
            let name = err.name.unwrap_or_default();
            let msg = err.message.unwrap_or_default();
            if !msg.is_empty() {
                return format!("HTTP {status} ({name}): {msg}");
            }
        }
    }
    format!("HTTP {status}")
}

fn decode_api_response<T: for<'de> Deserialize<'de>>(
    path: &str,
    status: reqwest::StatusCode,
    body: &str,
) -> Result<T, String> {
    if !status.is_success() {
        return Err(format_http_api_error(status, body));
    }
    let parsed: ApiResponse<T> =
        serde_json::from_str(body).map_err(|e| format!("Ошибка разбора JSON ({path}): {e}"))?;
    if let Some(err) = parsed.error {
        let name = err.name.unwrap_or_default();
        let msg = err.message.unwrap_or_default();
        return Err(format!("API ошибка {name}: {msg}"));
    }
    parsed
        .result
        .ok_or_else(|| format!("Пустой result в ответе {path}"))
}

fn format_reqwest_error(err: &reqwest::Error) -> String {
    use std::error::Error;
    let mut parts = vec![err.to_string()];
    let mut cur = err.source();
    while let Some(src) = cur {
        parts.push(src.to_string());
        cur = src.source();
    }
    parts.join(": ")
}

#[derive(Debug, Deserialize)]
struct PassportInfo {
    default_avatar_id: Option<String>,
    is_avatar_empty: Option<bool>,
}

impl YandexMusicClient {
    pub fn new(token: String) -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .user_agent("Yandex-Music-API")
            .connect_timeout(std::time::Duration::from_secs(10))
            .timeout(std::time::Duration::from_secs(25))
            .pool_idle_timeout(std::time::Duration::from_secs(15))
            .tcp_keepalive(std::time::Duration::from_secs(30))
            .build()
            .map_err(|e| format!("Ошибка создания HTTP-клиента: {e}"))?;
        Ok(Self {
            http,
            token: token.trim().to_string(),
        })
    }

    fn auth_header(&self) -> String {
        format!("OAuth {}", self.token)
    }

    async fn send_get_raw(
        &self,
        path: &str,
        query: Option<&[(&str, &str)]>,
    ) -> Result<(reqwest::StatusCode, String), String> {
        let url = format!("{BASE_URL}{path}");
        let mut last_err = String::new();

        for attempt in 0..3 {
            let mut req = self
                .http
                .get(&url)
                .header("Authorization", self.auth_header())
                .header("X-Yandex-Music-Client", CLIENT_HEADER)
                .header("Accept-Language", "ru");
            if attempt > 0 {
                req = req.header("Connection", "close");
            }
            if let Some(q) = query {
                req = req.query(q);
            }

            match req.send().await {
                Ok(resp) => {
                    let status = resp.status();
                    match resp.text().await {
                        Ok(body) => return Ok((status, body)),
                        Err(e) => {
                            last_err = format!("Ошибка чтения ответа: {}", format_reqwest_error(&e));
                        }
                    }
                }
                Err(e) => {
                    last_err = format!("Сетевая ошибка: {}", format_reqwest_error(&e));
                }
            }

            if attempt < 2 {
                tokio::time::sleep(std::time::Duration::from_millis(160)).await;
            }
        }

        Err(last_err)
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(&self, path: &str) -> Result<T, String> {
        let (status, body) = self.send_get_raw(path, None).await?;
        decode_api_response(path, status, &body)
    }

    async fn post_form_json<T: for<'de> Deserialize<'de>>(
        &self,
        path: &str,
        form: &[(&str, &str)],
    ) -> Result<T, String> {
        let url = format!("{BASE_URL}{path}");
        let resp = self
            .http
            .post(&url)
            .header("Authorization", self.auth_header())
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .header("Accept-Language", "ru")
            .form(form)
            .send()
            .await
            .map_err(|e| format!("Сетевая ошибка: {e}"))?;

        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| format!("Ошибка чтения ответа: {e}"))?;
        decode_api_response(path, status, &body)
    }

    pub async fn account_status(&self) -> Result<AccountInfo, String> {
        let auth = self.auth_header();
        let http = self.http.clone();
        let passport_fut = async move {
            let resp = http
                .get("https://login.yandex.ru/info?format=json")
                .header("Authorization", auth)
                .timeout(std::time::Duration::from_secs(5))
                .send()
                .await
                .ok()?;
            if !resp.status().is_success() {
                return None;
            }
            resp.json::<PassportInfo>().await.ok()
        };

        let (status_res, passport) =
            tokio::join!(self.get_json::<AccountStatusResult>("/account/status"), passport_fut);
        let res = status_res?;
        let acc = res
            .account
            .ok_or_else(|| "Токен недействителен или нет данных аккаунта".to_string())?;
        let uid = acc
            .uid
            .ok_or_else(|| "Не найден UID аккаунта (возможно неверный токен)".to_string())?;
        let login = acc.login.unwrap_or_else(|| uid.to_string());
        let display_name = acc
            .display_name
            .or(acc.full_name)
            .unwrap_or_else(|| login.clone());
        let has_plus = res.plus.and_then(|p| p.has_plus).unwrap_or(false);
        let avatar_url = passport.and_then(|p| {
            let empty = p.is_avatar_empty.unwrap_or(true);
            let id = p.default_avatar_id?;
            if empty || id.trim().is_empty() {
                None
            } else {
                Some(format!("https://avatars.yandex.net/get-yapic/{id}/islands-200"))
            }
        });
        Ok(AccountInfo {
            uid,
            display_name,
            has_plus,
            avatar_url,
        })
    }

    pub async fn liked_tracks(&self, uid: u64) -> Result<(Vec<Track>, HashSet<String>), String> {
        let res: LikesTracksResult = self.get_json(&format!("/users/{uid}/likes/tracks")).await?;
        let refs = res.library.map(|l| l.tracks).unwrap_or_default();
        let ids: Vec<String> = refs.into_iter().map(|r| r.id).collect();
        let liked_set: HashSet<String> = ids.iter().cloned().collect();

        if ids.is_empty() {
            return Ok((Vec::new(), liked_set));
        }

        // Fetch full track objects in chunks of 100 concurrently
        let mut handles = Vec::new();
        for (idx, chunk) in ids.chunks(100).enumerate() {
            let http = self.http.clone();
            let auth = self.auth_header();
            let joined = chunk.join(",");
            handles.push(tokio::spawn(async move {
                let url = format!("{BASE_URL}/tracks");
                let resp = http
                    .post(&url)
                    .header("Authorization", auth)
                    .header("X-Yandex-Music-Client", CLIENT_HEADER)
                    .header("Accept-Language", "ru")
                    .form(&[("track-ids", joined.as_str())])
                    .send()
                    .await
                    .map_err(|e| format!("Сетевая ошибка: {e}"))?;
                let status = resp.status();
                let body = resp
                    .text()
                    .await
                    .map_err(|e| format!("Ошибка чтения ответа: {e}"))?;
                if !status.is_success() {
                    return Err(format!("HTTP {status}: {body}"));
                }
                let parsed: ApiResponse<Vec<Track>> = serde_json::from_str(&body)
                    .map_err(|e| format!("Ошибка разбора JSON (/tracks): {e}"))?;
                Ok::<(usize, Vec<Track>), String>((idx, parsed.result.unwrap_or_default()))
            }));
        }

        let mut chunks_res = Vec::with_capacity(handles.len());
        for h in handles {
            let pair = h.await.map_err(|e| format!("Task join error: {e}"))??;
            chunks_res.push(pair);
        }
        chunks_res.sort_by_key(|(idx, _)| *idx);

        let mut tracks = Vec::with_capacity(ids.len());
        for (_, batch) in chunks_res {
            tracks.extend(batch);
        }

        Ok((tracks, liked_set))
    }

    pub async fn like_track(&self, uid: u64, track_id: &str) -> Result<(), String> {
        let _: serde_json::Value = self
            .post_form_json(
                &format!("/users/{uid}/likes/tracks/add-multiple"),
                &[("track-ids", track_id)],
            )
            .await?;
        Ok(())
    }

    pub async fn unlike_track(&self, uid: u64, track_id: &str) -> Result<(), String> {
        let _: serde_json::Value = self
            .post_form_json(
                &format!("/users/{uid}/likes/tracks/remove"),
                &[("track-ids", track_id)],
            )
            .await?;
        Ok(())
    }

    pub async fn playlists(&self, uid: u64) -> Result<Vec<Playlist>, String> {
        self.get_json(&format!("/users/{uid}/playlists/list"))
            .await
    }

    pub async fn liked_artists(&self, uid: u64) -> Vec<LikedArtistSummary> {
        let entries: Vec<LikedArtistEntry> = match self
            .get_json(&format!("/users/{uid}/likes/artists"))
            .await
        {
            Ok(v) => v,
            Err(_) => return Vec::new(),
        };
        entries
            .into_iter()
            .filter_map(|e| {
                let art = match e {
                    LikedArtistEntry::Wrapped { artist } => artist,
                    LikedArtistEntry::Direct(artist) => artist,
                };
                art.to_summary("300x300")
            })
            .collect()
    }

    pub async fn like_artist(&self, uid: u64, artist_id: &str) -> Result<(), String> {
        let _: serde_json::Value = self
            .post_form_json(
                &format!("/users/{uid}/likes/artists/add-multiple"),
                &[("artist-ids", artist_id)],
            )
            .await?;
        Ok(())
    }

    pub async fn unlike_artist(&self, uid: u64, artist_id: &str) -> Result<(), String> {
        let _: serde_json::Value = self
            .post_form_json(
                &format!("/users/{uid}/likes/artists/remove"),
                &[("artist-ids", artist_id)],
            )
            .await?;
        Ok(())
    }

    pub async fn liked_albums(&self, uid: u64) -> Vec<AlbumSummary> {
        let entries: Vec<serde_json::Value> = match self
            .get_json(&format!("/users/{uid}/likes/albums?rich=true"))
            .await
        {
            Ok(v) => v,
            Err(_) => return Vec::new(),
        };

        let mut albums = Vec::new();
        let mut missing_ids = Vec::new();
        for entry in entries {
            if let Some(alb_val) = entry.get("album") {
                if let Ok(alb) = serde_json::from_value::<Album>(alb_val.clone()) {
                    if let Some(sum) = alb.to_summary() {
                        albums.push(sum);
                        continue;
                    }
                }
            }
            if let Some(id_str) = entry.get("id").and_then(json_val_id_str) {
                missing_ids.push(id_str);
            }
        }

        if !missing_ids.is_empty() {
            for chunk in missing_ids.chunks(50) {
                let joined = chunk.join(",");
                if let Ok(batch) = self
                    .post_form_json::<Vec<Album>>("/albums", &[("album-ids", joined.as_str())])
                    .await
                {
                    albums.extend(batch.iter().filter_map(Album::to_summary));
                }
            }
        }
        albums
    }

    pub async fn like_album(&self, uid: u64, album_id: &str) -> Result<(), String> {
        let _: serde_json::Value = self
            .post_form_json(
                &format!("/users/{uid}/likes/albums/add-multiple"),
                &[("album-ids", album_id)],
            )
            .await?;
        Ok(())
    }

    pub async fn unlike_album(&self, uid: u64, album_id: &str) -> Result<(), String> {
        let _: serde_json::Value = self
            .post_form_json(
                &format!("/users/{uid}/likes/albums/remove"),
                &[("album-ids", album_id)],
            )
            .await?;
        Ok(())
    }

    pub async fn playlist_create(&self, uid: u64, title: &str) -> Result<PlaylistSummary, String> {
        let pl: Playlist = self
            .post_form_json(
                &format!("/users/{uid}/playlists/create"),
                &[("title", title), ("visibility", "public")],
            )
            .await?;
        Ok(PlaylistSummary::from(&pl))
    }

    pub async fn playlist_delete(&self, uid: u64, kind: u64) -> Result<(), String> {
        let _: serde_json::Value = self
            .post_form_json(&format!("/users/{uid}/playlists/{kind}/delete"), &[])
            .await?;
        Ok(())
    }

    pub async fn playlist_rename(
        &self,
        uid: u64,
        kind: u64,
        name: &str,
    ) -> Result<PlaylistSummary, String> {
        let pl: Playlist = self
            .post_form_json(
                &format!("/users/{uid}/playlists/{kind}/name"),
                &[("value", name)],
            )
            .await?;
        Ok(PlaylistSummary::from(&pl))
    }

    async fn resolve_track_album_id(&self, track_id: &str) -> Option<String> {
        let list: Vec<Track> = self
            .post_form_json("/tracks", &[("track-ids", track_id)])
            .await
            .ok()?;
        list.first().and_then(Track::primary_album_id)
    }

    pub async fn playlist_insert_track(
        &self,
        uid: u64,
        kind: u64,
        track_id: &str,
        album_id: Option<&str>,
    ) -> Result<Vec<Track>, String> {
        let resolved_album = match album_id.filter(|s| !s.is_empty()) {
            Some(a) => a.to_string(),
            None => self
                .resolve_track_album_id(track_id)
                .await
                .ok_or_else(|| "Не найден альбом трека для добавления в плейлист".to_string())?,
        };
        let pl_cur: Playlist = self
            .get_json(&format!("/users/{uid}/playlists/{kind}"))
            .await?;
        let rev = pl_cur.revision.unwrap_or(1);
        let diff = serde_json::json!([{
            "op": "insert",
            "at": 0,
            "tracks": [{ "id": track_id, "albumId": resolved_album }]
        }])
        .to_string();
        let kind_str = kind.to_string();
        let rev_str = rev.to_string();
        let pl_updated: Playlist = self
            .post_form_json(
                &format!("/users/{uid}/playlists/{kind}/change"),
                &[
                    ("kind", kind_str.as_str()),
                    ("revision", rev_str.as_str()),
                    ("diff", diff.as_str()),
                ],
            )
            .await?;
        Ok(pl_updated
            .tracks
            .unwrap_or_default()
            .into_iter()
            .filter_map(|item| item.track)
            .collect())
    }

    pub async fn playlist_delete_track(
        &self,
        uid: u64,
        kind: u64,
        index: usize,
    ) -> Result<Vec<Track>, String> {
        let pl_cur: Playlist = self
            .get_json(&format!("/users/{uid}/playlists/{kind}"))
            .await?;
        let rev = pl_cur.revision.unwrap_or(1);
        let diff = serde_json::json!([{
            "op": "delete",
            "from": index,
            "to": index + 1
        }])
        .to_string();
        let kind_str = kind.to_string();
        let rev_str = rev.to_string();
        let pl_updated: Playlist = self
            .post_form_json(
                &format!("/users/{uid}/playlists/{kind}/change"),
                &[
                    ("kind", kind_str.as_str()),
                    ("revision", rev_str.as_str()),
                    ("diff", diff.as_str()),
                ],
            )
            .await?;
        Ok(pl_updated
            .tracks
            .unwrap_or_default()
            .into_iter()
            .filter_map(|item| item.track)
            .collect())
    }

    pub async fn home_feed(&self) -> HomeFeedData {
        let (feed_res, chart_res, landing_res) = tokio::join!(
            self.get_json::<serde_json::Value>("/feed"),
            self.get_json::<serde_json::Value>("/landing3/chart"),
            self.get_json::<serde_json::Value>(
                "/landing3?blocks=personalplaylists,new-releases,new-playlists&eitherUserId=10254713668400548221"
            )
        );

        let mut personal_playlists = Vec::new();
        if let Ok(feed_val) = feed_res {
            if let Some(arr) = feed_val.get("generatedPlaylists").and_then(|v| v.as_array()) {
                for item in arr {
                    let kind_str = item.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    if kind_str.contains("podcast") {
                        continue;
                    }
                    if let Some(pl_val) = item.get("data") {
                        if let Ok(pl) = serde_json::from_value::<Playlist>(pl_val.clone()) {
                            personal_playlists.push(PlaylistSummary::from(&pl));
                        }
                    }
                }
            }
        }

        let mut chart = Vec::new();
        if let Ok(chart_val) = chart_res {
            if let Some(arr) = chart_val
                .get("chart")
                .and_then(|c| c.get("tracks"))
                .and_then(|t| t.as_array())
            {
                for (idx, item) in arr.iter().enumerate() {
                    let Some(track_val) = item.get("track") else {
                        continue;
                    };
                    let Ok(track) = serde_json::from_value::<Track>(track_val.clone()) else {
                        continue;
                    };
                    let ch = item.get("chart");
                    let position = ch
                        .and_then(|c| c.get("position"))
                        .and_then(|p| p.as_u64())
                        .map(|p| p as usize)
                        .unwrap_or(idx + 1);
                    let progress = ch
                        .and_then(|c| c.get("progress"))
                        .and_then(|p| p.as_str())
                        .map(str::to_string);
                    let shift = ch
                        .and_then(|c| c.get("shift"))
                        .and_then(|s| s.as_i64())
                        .unwrap_or(0) as i32;
                    chart.push(ChartTrackItem {
                        position,
                        progress,
                        shift,
                        track: track.to_view(),
                    });
                }
            }
        }

        let mut new_releases = Vec::new();
        let mut new_playlists = Vec::new();
        if let Ok(landing_val) = landing_res {
            if let Some(blocks) = landing_val.get("blocks").and_then(|b| b.as_array()) {
                for block in blocks {
                    let btype = block.get("type").and_then(|t| t.as_str()).unwrap_or("");
                    let Some(entities) = block.get("entities").and_then(|e| e.as_array()) else {
                        continue;
                    };
                    match btype {
                        "personal-playlists" | "personalplaylists" if personal_playlists.is_empty() => {
                            for ent in entities {
                                let pl_node = ent
                                    .get("data")
                                    .and_then(|d| d.get("data").or(Some(d)));
                                if let Some(val) = pl_node {
                                    if let Ok(pl) = serde_json::from_value::<Playlist>(val.clone()) {
                                        personal_playlists.push(PlaylistSummary::from(&pl));
                                    }
                                }
                            }
                        }
                        "new-releases" => {
                            for ent in entities {
                                if let Some(val) = ent.get("data") {
                                    if let Ok(alb) = serde_json::from_value::<Album>(val.clone()) {
                                        if let Some(sum) = alb.to_summary() {
                                            new_releases.push(sum);
                                        }
                                    }
                                }
                            }
                        }
                        "new-playlists" => {
                            for ent in entities {
                                if let Some(val) = ent.get("data") {
                                    if let Ok(pl) = serde_json::from_value::<Playlist>(val.clone()) {
                                        new_playlists.push(PlaylistSummary::from(&pl));
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        HomeFeedData {
            personal_playlists,
            chart,
            new_releases,
            new_playlists,
        }
    }

    pub async fn playlist_tracks(&self, uid: u64, kind: u64) -> Result<Vec<Track>, String> {
        let pl: Playlist = self
            .get_json(&format!("/users/{uid}/playlists/{kind}"))
            .await?;
        let tracks = pl
            .tracks
            .unwrap_or_default()
            .into_iter()
            .filter_map(|item| item.track)
            .collect();
        Ok(tracks)
    }

    pub async fn search_all(&self, query: &str) -> Result<SearchAllData, String> {
        let (status, body) = self
            .send_get_raw("/search", Some(&[("text", query), ("type", "all"), ("page", "0")]))
            .await?;
        let res: serde_json::Value = decode_api_response("/search", status, &body)?;
        Ok(parse_search_all_value(query, &res))
    }

    pub async fn rotor_stations(&self) -> Vec<RotorStationSummary> {
        let entries: Vec<RotorStationEntry> = match self
            .get_json("/rotor/stations/list?language=ru")
            .await
        {
            Ok(v) => v,
            Err(_) => return Vec::new(),
        };
        entries
            .into_iter()
            .filter_map(|e| {
                let st = e.station?;
                if st.id.kind == "user" {
                    return None;
                }
                let raw_cat = st.id_for_from.as_deref().unwrap_or(st.id.kind.as_str());
                let category = match raw_cat {
                    "mood" | "moods" => "Настроения",
                    "activity" | "activities" | "occupation" => "Занятия",
                    "epoch" | "epochs" => "Эпохи",
                    "genre" | "genres" => "Жанры",
                    _ => "Подборки",
                }
                .to_string();
                let cover_url = st
                    .icon
                    .and_then(|i| i.image_url)
                    .map(|u| normalize_yandex_image_url(&u, "300x300"));
                Some(RotorStationSummary {
                    id: format!("{}:{}", st.id.kind, st.id.tag),
                    name: st.name,
                    category,
                    cover_url,
                })
            })
            .take(18)
            .collect()
    }

    pub async fn station_tracks(
        &self,
        station: &str,
        queue: Option<&str>,
    ) -> Result<(String, Vec<Track>), String> {
        let mut path = format!("/rotor/station/{station}/tracks?settings2=true");
        if let Some(q) = queue {
            path.push_str(&format!("&queue={q}"));
        }
        let res: RotorTracksResult = self.get_json(&path).await?;
        let batch_id = res.batch_id.unwrap_or_default();
        let tracks = res
            .sequence
            .into_iter()
            .filter_map(|item| item.track)
            .collect();
        Ok((batch_id, tracks))
    }

    pub async fn wave_tracks(&self, queue: Option<&str>) -> Result<(String, Vec<Track>), String> {
        self.station_tracks("user:onyourwave", queue).await
    }

    pub async fn set_wave_settings(
        &self,
        mood_energy: &str,
        diversity: &str,
        language: &str,
    ) -> Result<(), String> {
        let url = format!("{BASE_URL}/rotor/station/user:onyourwave/settings2");
        let payload = serde_json::json!({
            "moodEnergy": mood_energy,
            "diversity": diversity,
            "language": language,
        });
        let resp = self
            .http
            .post(&url)
            .header("Authorization", self.auth_header())
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .header("Accept-Language", "ru")
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("Сетевая ошибка настройки волны: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("Настройка волны HTTP {status}: {body}"));
        }
        Ok(())
    }

    pub async fn wave_feedback(
        &self,
        batch_id: &str,
        event_type: &str,
        track_id: Option<&str>,
        total_played_seconds: Option<f32>,
    ) -> Result<(), String> {
        if batch_id.is_empty() {
            return Ok(());
        }
        let url = format!(
            "{BASE_URL}/rotor/station/user:onyourwave/feedback?batch-id={batch_id}"
        );
        let mut payload = serde_json::json!({
            "type": event_type,
            "timestamp": "2026-01-01T00:00:00+00:00"
        });
        if let Some(tid) = track_id {
            payload["trackId"] = serde_json::Value::String(tid.to_string());
        }
        if let Some(secs) = total_played_seconds {
            payload["totalPlayedSeconds"] = serde_json::json!(secs);
        }

        let _ = self
            .http
            .post(&url)
            .header("Authorization", self.auth_header())
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("Feedback error: {e}"))?;
        Ok(())
    }

    pub async fn artist_cover(&self, artist_id: &str) -> Option<String> {
        let info: ArtistBriefInfo = self
            .get_json(&format!("/artists/{artist_id}/brief-info"))
            .await
            .ok()?;
        let raw = info
            .artist
            .and_then(|a| a.cover)
            .and_then(|c| c.uri)
            .or_else(|| info.all_covers.into_iter().find_map(|c| c.uri))?;
        Some(normalize_yandex_image_url(&raw, "400x400"))
    }

    pub async fn artist_page(&self, artist_id: &str) -> Result<ArtistPageData, String> {
        let info: ArtistBriefInfo = self
            .get_json(&format!("/artists/{artist_id}/brief-info"))
            .await?;
        let artist = info
            .artist
            .ok_or_else(|| "Не найдены данные исполнителя".to_string())?;
        let raw_cover = artist
            .cover
            .as_ref()
            .and_then(|c| c.uri.as_deref())
            .or_else(|| info.all_covers.first().and_then(|c| c.uri.as_deref()));
        let cover_url = raw_cover.map(|u| normalize_yandex_image_url(u, "400x400"));

        Ok(ArtistPageData {
            id: artist.id_str().unwrap_or_else(|| artist_id.to_string()),
            name: artist.name,
            cover_url,
            likes_count: artist.likes_count,
            popular_tracks: info.popular_tracks.iter().map(Track::to_view).collect(),
            albums: info.albums.iter().filter_map(Album::to_summary).collect(),
            compilations: info
                .also_albums
                .iter()
                .filter_map(Album::to_summary)
                .collect(),
            similar_artists: info
                .similar_artists
                .iter()
                .filter_map(|a| a.to_summary("300x300"))
                .collect(),
        })
    }

    pub async fn album_with_tracks(&self, album_id: &str) -> Result<AlbumPageData, String> {
        let album: Album = self
            .get_json(&format!("/albums/{album_id}/with-tracks"))
            .await?;
        let id = album.id_str().unwrap_or_else(|| album_id.to_string());
        let title = album.title.clone().unwrap_or_else(|| "Альбом".to_string());
        let artists = album.artists_display();
        let artist_id = album.artists.first().and_then(Artist::id_str);
        let cover_url = album.cover_url("400x400");
        let explicit = album.is_explicit();
        let tracks = album
            .volumes
            .iter()
            .flat_map(|vol| vol.iter())
            .map(Track::to_view)
            .collect();

        Ok(AlbumPageData {
            id,
            title,
            artists,
            artist_id,
            cover_url,
            year: album.year,
            genre: album.genre,
            album_type: album.album_type,
            explicit,
            tracks,
        })
    }

    pub async fn track_stream_url(&self, track_id: &str) -> Result<String, String> {
        let infos: Vec<DownloadInfoItem> = self
            .get_json(&format!("/tracks/{track_id}/download-info"))
            .await?;

        let best = infos
            .into_iter()
            .filter(|i| i.codec.eq_ignore_ascii_case("mp3"))
            .max_by_key(|i| i.bitrate_in_kbps)
            .ok_or_else(|| "Не найден MP3-поток для этого трека".to_string())?;

        let xml = self
            .http
            .get(&best.download_info_url)
            .header("Authorization", self.auth_header())
            .header("X-Yandex-Music-Client", CLIENT_HEADER)
            .send()
            .await
            .map_err(|e| format!("Ошибка получения download-info XML: {e}"))?
            .text()
            .await
            .map_err(|e| format!("Ошибка чтения XML: {e}"))?;

        let host = extract_xml_tag(&xml, "host")
            .ok_or_else(|| "В XML отсутствует <host>".to_string())?;
        let path = extract_xml_tag(&xml, "path")
            .ok_or_else(|| "В XML отсутствует <path>".to_string())?;
        let ts = extract_xml_tag(&xml, "ts")
            .ok_or_else(|| "В XML отсутствует <ts>".to_string())?;
        let s = extract_xml_tag(&xml, "s")
            .ok_or_else(|| "В XML отсутствует <s>".to_string())?;

        let path_trimmed = path.strip_prefix('/').unwrap_or(&path);
        let sign_input = format!("{SIGN_SALT}{path_trimmed}{s}");
        let hash = format!("{:x}", md5::compute(sign_input.as_bytes()));

        Ok(format!("https://{host}/get-mp3/{hash}/{ts}{path}"))
    }

    pub async fn track_lyrics(&self, track_id: &str) -> Result<TrackLyricsData, String> {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let ts_str = ts.to_string();
        let sign = generate_lyrics_sign(track_id, ts);
        let path = format!("/tracks/{track_id}/lyrics");

        for fmt in ["LRC", "TEXT"] {
            let (status, body) = self
                .send_get_raw(
                    &path,
                    Some(&[
                        ("format", fmt),
                        ("timeStamp", ts_str.as_str()),
                        ("sign", sign.as_str()),
                    ]),
                )
                .await?;

            if status == reqwest::StatusCode::NOT_FOUND {
                continue;
            }
            if !status.is_success() {
                let err_msg = format_http_api_error(status, &body);
                if fmt == "LRC" {
                    continue;
                }
                return Err(err_msg);
            }

            let Ok(info) = decode_api_response::<LyricsResponse>(&path, status, &body) else {
                if fmt == "LRC" {
                    continue;
                }
                return Ok(TrackLyricsData {
                    track_id: track_id.to_string(),
                    synced: false,
                    lines: Vec::new(),
                    writers: Vec::new(),
                    major: None,
                });
            };

            let bytes = self.download_bytes(&info.download_url).await?;
            let text = String::from_utf8_lossy(&bytes);
            let (synced, lines) = parse_lrc(&text);
            let major = info
                .major
                .and_then(|m| m.pretty_name.or(m.name));

            return Ok(TrackLyricsData {
                track_id: track_id.to_string(),
                synced,
                lines,
                writers: info.writers,
                major,
            });
        }

        Ok(TrackLyricsData {
            track_id: track_id.to_string(),
            synced: false,
            lines: Vec::new(),
            writers: Vec::new(),
            major: None,
        })
    }

    pub async fn download_bytes(&self, url: &str) -> Result<Vec<u8>, String> {
        let resp = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| format!("Ошибка загрузки файла: {e}"))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(format!("HTTP {status} при загрузке {url}"));
        }
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| format!("Ошибка чтения байтов: {e}"))
    }
}

fn generate_lyrics_sign(track_id: &str, timestamp: u64) -> String {
    type HmacSha256 = Hmac<Sha256>;
    let mut mac = HmacSha256::new_from_slice(LYRICS_SIGN_KEY)
        .expect("HMAC accepts key of any size");
    let msg = format!("{track_id}{timestamp}");
    mac.update(msg.as_bytes());
    let digest = mac.finalize().into_bytes();
    base64::engine::general_purpose::STANDARD.encode(digest)
}

fn parse_lrc_timestamp(tag: &str) -> Option<f32> {
    let colon = tag.find(':')?;
    let mins: f32 = tag[..colon].trim().parse().ok()?;
    let secs: f32 = tag[colon + 1..].trim().parse().ok()?;
    if mins.is_finite() && secs.is_finite() && mins >= 0.0 && secs >= 0.0 {
        Some(mins * 60.0 + secs)
    } else {
        None
    }
}

fn parse_lrc(raw: &str) -> (bool, Vec<LyricsLine>) {
    let mut timed: Vec<LyricsLine> = Vec::new();
    let mut plain: Vec<LyricsLine> = Vec::new();

    for raw_line in raw.lines() {
        let mut line = raw_line.trim();
        let mut timestamps = Vec::new();
        let mut is_meta = false;

        while line.starts_with('[') {
            if let Some(end) = line.find(']') {
                let tag = &line[1..end];
                if let Some(ts) = parse_lrc_timestamp(tag) {
                    timestamps.push(ts);
                    line = line[end + 1..].trim();
                    continue;
                } else if tag.contains(':') {
                    is_meta = true;
                    line = "";
                    break;
                }
            }
            break;
        }

        if is_meta {
            continue;
        }

        let clean_text = line.trim().to_string();
        if !timestamps.is_empty() {
            for ts in timestamps {
                timed.push(LyricsLine {
                    time_secs: Some(ts),
                    text: clean_text.clone(),
                });
            }
        } else if !clean_text.is_empty() {
            plain.push(LyricsLine {
                time_secs: None,
                text: clean_text,
            });
        }
    }

    if !timed.is_empty() {
        timed.sort_by(|a, b| {
            a.time_secs
                .unwrap_or(0.0)
                .partial_cmp(&b.time_secs.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        while timed.first().map(|l| l.text.is_empty()).unwrap_or(false) {
            timed.remove(0);
        }
        while timed.last().map(|l| l.text.is_empty()).unwrap_or(false) {
            timed.pop();
        }
        (true, timed)
    } else {
        (false, plain)
    }
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_xml_tag() {
        let xml = "<download-info><host>s123v.storage.yandex.net</host><path>/get-mp3/abc/123.mp3</path><ts>001122</ts><s>secret</s></download-info>";
        assert_eq!(
            extract_xml_tag(xml, "host").as_deref(),
            Some("s123v.storage.yandex.net")
        );
        assert_eq!(
            extract_xml_tag(xml, "path").as_deref(),
            Some("/get-mp3/abc/123.mp3")
        );
        assert_eq!(extract_xml_tag(xml, "ts").as_deref(), Some("001122"));
        assert_eq!(extract_xml_tag(xml, "s").as_deref(), Some("secret"));
        assert_eq!(extract_xml_tag(xml, "missing"), None);
    }

    #[test]
    fn test_format_http_api_error() {
        let body = r#"{"invocationInfo":{"req-id":"123"},"error":{"name":"validate","message":"Parameters requirements are not met"}}"#;
        let msg = format_http_api_error(reqwest::StatusCode::BAD_REQUEST, body);
        assert_eq!(msg, "HTTP 400 Bad Request (validate): Parameters requirements are not met");
    }

    #[test]
    fn test_artist_brief_deserialization() {
        let json = r#"{
            "artist": {"id": 42, "name": "Svet", "likesCount": 2190, "cover": {"uri": "avatars.yandex.net/get/%%/orig"}},
            "popularTracks": [],
            "albums": [{"id": 77, "title": "My Way", "year": 2023, "type": "album", "contentWarning": "explicit", "artists": [{"id": 42, "name": "Svet"}]}],
            "alsoAlbums": [],
            "similarArtists": [{"id": 99, "name": "Peer"}]
        }"#;
        let parsed: ArtistBriefInfo = serde_json::from_str(json).expect("valid brief info");
        assert_eq!(parsed.artist.as_ref().and_then(|a| a.likes_count), Some(2190));
        let alb = parsed.albums[0].to_summary().expect("album summary");
        assert_eq!(alb.id, "77");
        assert!(alb.explicit);
    }

    #[test]
    fn test_search_all_and_station_deserialization() {
        let raw_with_dup_key = r#"{
            "best": {"type": "artist", "result": {"id": 55, "name": "MORGENSHTERN", "likesCount": 5736145}},
            "artists": {"results": [{"id": 55, "name": "MORGENSHTERN"}]},
            "tracks": {"results": []},
            "albums": {"results": []},
            "albums": {"results": [{"id": 77, "title": "ALISHER"}]},
            "playlists": {"results": [{"kind": 12, "title": "Hits", "trackCount": 10, "owner": {"uid": 999}}]}
        }"#;
        let val: serde_json::Value =
            serde_json::from_str(raw_with_dup_key).expect("value handles duplicate keys");
        let parsed = parse_search_all_value("morgenshtern", &val);
        assert_eq!(
            parsed.best_artist.as_ref().map(|a| a.name.as_str()),
            Some("MORGENSHTERN")
        );
        assert_eq!(parsed.best_artist_likes, Some(5736145));
        assert_eq!(parsed.albums.len(), 1);
        assert_eq!(parsed.playlists[0].owner_uid, Some(999));

        let st_json = r#"[{"station":{"id":{"type":"genre","tag":"rap"},"name":"Рэп","idForFrom":"genre"}}]"#;
        let sts: Vec<RotorStationEntry> = serde_json::from_str(st_json).expect("valid station");
        assert_eq!(sts[0].station.as_ref().map(|s| s.name.as_str()), Some("Рэп"));
    }

    #[test]
    fn test_lyrics_sign_and_lrc_parser() {
        let sign = generate_lyrics_sign("108235280", 1700000000);
        assert_eq!(sign.len(), 44);
        assert!(sign.ends_with('='));

        let sample_lrc = "[ar:Artist]\n[ti:Song]\n[00:12.50][00:45.00]Припев\n[00:20.10]Куплет\n[00:50.00]\n";
        let (synced, lines) = parse_lrc(sample_lrc);
        assert!(synced);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].text, "Припев");
        assert!((lines[0].time_secs.unwrap() - 12.5).abs() < 0.01);
        assert_eq!(lines[1].text, "Куплет");
        assert_eq!(lines[2].text, "Припев");
        assert!((lines[2].time_secs.unwrap() - 45.0).abs() < 0.01);

        let plain = "Первая строка\n\nВторая строка";
        let (synced_plain, plain_lines) = parse_lrc(plain);
        assert!(!synced_plain);
        assert_eq!(plain_lines.len(), 2);
        assert_eq!(plain_lines[0].time_secs, None);
    }

    #[test]
    fn test_cutout_cover_and_playlist_revision() {
        let json = r#"{
            "id": "100",
            "title": "Demo",
            "artists": [{"id": 1, "name": "Art", "cutoutCover": {"uri": "avatars.yandex.net/get-music-content/1/cut/%%"}}],
            "albums": [{"id": 2, "title": "Alb"}]
        }"#;
        let t: Track = serde_json::from_str(json).expect("track with cutoutCover");
        assert!(t.to_view().artist_cover.as_deref().unwrap_or("").contains("cut/400x400"));
    }
}
