(function () {
  "use strict";

  const CHUNK_SIZE = 60;

  function sendIpc(payload) {
    if (window.ipc && typeof window.ipc.postMessage === "function") {
      window.ipc.postMessage(JSON.stringify(payload));
    }
  }

  const PLAYLIST_HISTORY_KEY = "yamrust_play_history_v1";

  const state = {
    account: null,
    activeTab: "wave",
    activeMood: "all",
    activeWaveDiversity: "default",
    activeWaveLanguage: "any",
    activeStreamKey: "user:onyourwave",
    waveTracks: [],
    homeData: null,
    loadingHome: true,
    homeChartExpanded: false,
    inLikesDetail: false,
    likedTracks: [],
    likedFilter: "",
    likedGenre: "all",
    likedIds: new Set(),
    playlists: [],
    likedArtists: [],
    likedAlbums: [],
    likedAlbumIds: new Set(),
    playHistory: [],
    lastRecordedTrackId: "",
    activePlaylist: null,
    playlistTracks: [],
    playlistFilter: "",
    playlistGenre: "all",
    stations: [],
    searchData: null,
    searchCategory: "top",
    searchLandingTab: "popular",
    searchHistory: [],
    queue: [],
    queueIndex: -1,
    queueSource: "",
    focusOpen: false,
    focusTab: "queue",
    lyricsCache: new Map(),
    loadingLyricsTrackId: null,
    lastCollectionRefreshAt: 0,
    activeLyricIdx: -1,
    lyricLineWords: [],
    lyricsUserScrollUntil: 0,
    lyricsRafId: null,
    minimizeToTray: false,
    discordRpc: false,
    crossfadeSecs: 2,
    normalizeVolume: false,
    inlineWaveLyrics: false,
    eqBands: [0, 0, 0, 0, 0],
    playbackSpeed: 1,
    autostart: false,
    audioEnergy: 0,
    audioEnergySmooth: 0,
    ctxAnchor: null,
    sleepTimerMode: "off",
    sleepTimerRemainingSecs: null,
    ctxPlaylistFilter: "",
    currentTrack: null,
    isLoadingTrack: false,
    isLoaded: false,
    isPaused: true,
    positionSecs: 0,
    posAnchorSecs: 0,
    posAnchorPerf: 0,
    isSeeking: false,
    volume: 0.8,
    prevVolume: 0.8,
    shuffle: false,
    repeat: "off",
    loadingWave: false,
    loadingLikes: false,
    loadingPlaylist: false,
    loadingSearch: false,
    dirty: { wave: false, home: true, collection: true, likes: false, playlist: false, search: false },
    artistCoverCache: new Map(),
    artistPageCache: new Map(),
    albumPageCache: new Map(),
    showingEntity: false,
    entityOriginTab: "collection",
    entityHistory: [],
    currentArtistPage: null,
    currentAlbumPage: null,
    ctxTarget: null,
    plModalMode: null,
    appVersion: "0.5.1",
    pendingUpdate: null,
    updateBannerDismissed: false,
    lastRenderedTrackId: null,
  };

  const els = {
    authView: document.getElementById("auth-view"),
    appView: document.getElementById("app-view"),
    btnOAuth: document.getElementById("btn-oauth"),
    btnToggleToken: document.getElementById("btn-toggle-token"),
    authStatus: document.getElementById("auth-status"),
    tokenForm: document.getElementById("token-form"),
    tokenInput: document.getElementById("token-input"),
    btnTokenSubmit: document.getElementById("btn-token-submit"),

    navIndicator: document.getElementById("nav-indicator"),
    navTabs: Array.from(document.querySelectorAll(".nav-tab")),
    btnBrandHome: document.getElementById("btn-brand-home"),
    brandPopover: document.getElementById("brand-popover"),
    brandUpdateBadge: document.getElementById("brand-update-badge"),
    btnOpenGithub: document.getElementById("btn-open-github"),
    winDragZones: Array.from(document.querySelectorAll("[data-win-drag]")),
    btnWinMin: document.getElementById("btn-win-min"),
    btnWinMax: document.getElementById("btn-win-max"),
    btnWinClose: document.getElementById("btn-win-close"),
    authWinMin: document.getElementById("auth-win-min"),
    authWinMax: document.getElementById("auth-win-max"),
    authWinClose: document.getElementById("auth-win-close"),
    btnUserMenu: document.getElementById("btn-user-menu"),
    userPopover: document.getElementById("user-popover"),
    accountAvatar: document.getElementById("account-avatar"),
    accountAvatarLetter: document.getElementById("account-avatar-letter"),
    accountName: document.getElementById("account-name"),
    accountPlusBadge: document.getElementById("account-plus-badge"),
    popoverAvatar: document.getElementById("popover-avatar"),
    popoverAvatarLetter: document.getElementById("popover-avatar-letter"),
    popoverName: document.getElementById("popover-name"),
    popoverPlanBadge: document.getElementById("popover-plan-badge"),
    popoverPlan: document.getElementById("popover-plan"),
    appVersionLabel: document.getElementById("app-version-label"),
    btnCheckUpdates: document.getElementById("btn-check-updates"),
    updateStatusText: document.getElementById("update-status-text"),
    btnInstallUpdate: document.getElementById("btn-install-update"),
    updateBanner: document.getElementById("update-banner"),
    updateBannerText: document.getElementById("update-banner-text"),
    updateBannerVer: document.getElementById("update-banner-ver"),
    btnBannerUpdate: document.getElementById("btn-banner-update"),
    btnBannerDismiss: document.getElementById("btn-banner-dismiss"),
    btnLogout: document.getElementById("btn-logout"),
    btnOpenSettings: document.getElementById("btn-open-settings"),
    userSleepPill: document.getElementById("user-sleep-pill"),
    sleepTimerBadge: document.getElementById("sleep-timer-badge"),
    sleepChips: Array.from(document.querySelectorAll("[data-sleep-mode]")),
    settingsModal: document.getElementById("settings-modal"),
    settingsTabs: Array.from(document.querySelectorAll("[data-settings-tab]")),
    settingsPanes: {
      sound: document.getElementById("settings-pane-sound"),
      eq: document.getElementById("settings-pane-eq"),
      system: document.getElementById("settings-pane-system"),
      keys: document.getElementById("settings-pane-keys"),
    },
    btnCloseSettings: document.getElementById("btn-close-settings"),
    setMinimizeTray: document.getElementById("set-minimize-tray"),
    setDiscordRpc: document.getElementById("set-discord-rpc"),
    setNormalizeVolume: document.getElementById("set-normalize-volume"),
    setInlineLyrics: document.getElementById("set-inline-lyrics"),
    setAutostart: document.getElementById("set-autostart"),
    crossfadeBtns: Array.from(document.querySelectorAll("[data-crossfade]")),
    speedBtns: Array.from(document.querySelectorAll("[data-speed]")),
    eqPresetChips: Array.from(document.querySelectorAll("[data-eq-preset]")),
    eqBandInputs: Array.from(document.querySelectorAll("[data-eq-band]")),
    btnEqReset: document.getElementById("btn-eq-reset"),
    btnCopyLyrics: document.getElementById("btn-copy-lyrics"),

    errorBanner: document.getElementById("error-banner"),
    errorBannerText: document.getElementById("error-banner-text"),
    btnDismissError: document.getElementById("btn-dismiss-error"),

    tabWave: document.getElementById("tab-wave"),
    waveCanvas: document.getElementById("wave-canvas"),
    waveHeading: document.getElementById("wave-heading"),
    waveVisual: document.getElementById("wave-visual"),
    waveArtistBackdrop: document.getElementById("wave-artist-backdrop"),
    waveCover: document.getElementById("wave-cover"),
    waveCoverFallback: document.getElementById("wave-cover-fallback"),
    waveHeroTitle: document.getElementById("wave-hero-title"),
    waveExplicitBadge: document.getElementById("wave-explicit-badge"),
    waveHeroArtist: document.getElementById("wave-hero-artist"),
    btnWaveMore: document.getElementById("btn-wave-more"),
    btnWaveInfo: document.getElementById("btn-wave-info"),
    waveInfoPopover: document.getElementById("wave-info-popover"),
    infoTrackTitle: document.getElementById("info-track-title"),
    infoTrackArtist: document.getElementById("info-track-artist"),
    infoTrackMeta: document.getElementById("info-track-meta"),
    btnFindArtist: document.getElementById("btn-find-artist"),
    btnOpenAlbum: document.getElementById("btn-open-album"),
    waveTimeCurrent: document.getElementById("wave-time-current"),
    waveTimeTotal: document.getElementById("wave-time-total"),
    waveProgressFill: document.getElementById("wave-progress-fill"),
    waveSeekRange: document.getElementById("wave-seek-range"),

    btnWaveVol: document.getElementById("btn-wave-vol"),
    waveVolPopover: document.getElementById("wave-vol-popover"),
    waveVolumeFill: document.getElementById("wave-volume-fill"),
    waveVolumeRange: document.getElementById("wave-volume-range"),
    btnWaveMute: document.getElementById("btn-wave-mute"),
    btnWaveDislike: document.getElementById("btn-wave-dislike"),

    btnWaveLike: document.getElementById("btn-wave-like"),
    btnWaveQueue: document.getElementById("btn-wave-queue"),
    waveQueueDrawer: document.getElementById("wave-queue-drawer"),
    btnCloseQueue: document.getElementById("btn-close-queue"),
    btnRefreshWave: document.getElementById("btn-refresh-wave"),

    btnWavePrev: document.getElementById("btn-wave-prev"),
    btnWavePlay: document.getElementById("btn-wave-play"),
    btnWaveNext: document.getElementById("btn-wave-next"),

    btnWaveLyrics: document.getElementById("btn-wave-lyrics"),
    btnResetWaveTune: document.getElementById("btn-reset-wave-tune"),
    waveSettingChips: Array.from(document.querySelectorAll("[data-wave-axis]")),
    waveSubline: document.getElementById("wave-subline"),
    waveInlineLyric: document.getElementById("wave-inline-lyric"),

    waveLoading: document.getElementById("wave-loading"),
    waveEmpty: document.getElementById("wave-empty"),

    mainScroll: document.getElementById("main-scroll"),
    floatingDock: document.getElementById("floating-dock"),

    tabHome: document.getElementById("tab-home"),
    homeLoading: document.getElementById("home-loading"),
    homePersonalSection: document.getElementById("home-personal-section"),
    homePersonalGrid: document.getElementById("home-personal-grid"),
    homeChartSection: document.getElementById("home-chart-section"),
    homeChartGrid: document.getElementById("home-chart-grid"),
    btnHomeChartPlay: document.getElementById("btn-home-chart-play"),
    btnHomeChartToggle: document.getElementById("btn-home-chart-toggle"),
    homeReleasesSection: document.getElementById("home-releases-section"),
    homeReleasesGrid: document.getElementById("home-releases-grid"),
    homePlaylistsSection: document.getElementById("home-playlists-section"),
    homePlaylistsGrid: document.getElementById("home-playlists-grid"),

    tabCollection: document.getElementById("tab-collection"),
    collectionOverview: document.getElementById("collection-overview"),
    likesDetailView: document.getElementById("likes-detail-view"),
    btnCreatePlaylist: document.getElementById("btn-create-playlist"),
    colSecLikes: document.getElementById("col-sec-likes"),
    btnColOpenLikes: document.getElementById("btn-col-open-likes"),
    colLikesBadge: document.getElementById("col-likes-badge"),
    btnColLikesPlay: document.getElementById("btn-col-likes-play"),
    colLikesPreview: document.getElementById("col-likes-preview"),
    colSecPlaylists: document.getElementById("col-sec-playlists"),
    likedAlbumsSection: document.getElementById("liked-albums-section"),
    likedAlbumsGrid: document.getElementById("liked-albums-grid"),
    colSecHistory: document.getElementById("col-sec-history"),
    btnClearPlayHistory: document.getElementById("btn-clear-play-history"),
    colHistoryList: document.getElementById("col-history-list"),

    btnLikesBack: document.getElementById("btn-likes-back"),
    likesHeroOwner: document.getElementById("likes-hero-owner"),
    likesCountBadge: document.getElementById("likes-count-badge"),
    likesTotalTime: document.getElementById("likes-total-time"),
    likesFilter: document.getElementById("likes-filter"),
    btnLikesClear: document.getElementById("btn-likes-clear"),
    likesGenreChips: document.getElementById("likes-genre-chips"),
    btnLikesPlay: document.getElementById("btn-likes-play"),
    btnLikesShuffle: document.getElementById("btn-likes-shuffle"),
    likesLoading: document.getElementById("likes-loading"),
    likesEmpty: document.getElementById("likes-empty"),
    likesEmptyTitle: document.getElementById("likes-empty-title"),
    likesEmptyDesc: document.getElementById("likes-empty-desc"),
    btnLikesReset: document.getElementById("btn-likes-reset"),
    likesListWrap: document.getElementById("likes-list-wrap"),
    likesTracks: document.getElementById("likes-tracks"),

    playlistsEmpty: document.getElementById("playlists-empty"),
    playlistsGrid: document.getElementById("playlists-grid"),
    likedArtistsSection: document.getElementById("liked-artists-section"),
    likedArtistsGrid: document.getElementById("liked-artists-grid"),
    playlistDetailView: document.getElementById("playlist-detail-view"),
    btnPlaylistsBack: document.getElementById("btn-playlists-back"),
    playlistDetailArt: document.getElementById("playlist-detail-art"),
    playlistDetailFallback: document.getElementById("playlist-detail-fallback"),
    playlistDetailTitle: document.getElementById("playlist-detail-title"),
    playlistDetailCount: document.getElementById("playlist-detail-count"),
    playlistDetailTime: document.getElementById("playlist-detail-time"),
    btnPlaylistPlayAll: document.getElementById("btn-playlist-play-all"),
    btnPlaylistShuffle: document.getElementById("btn-playlist-shuffle"),
    btnPlaylistRename: document.getElementById("btn-playlist-rename"),
    btnPlaylistDelete: document.getElementById("btn-playlist-delete"),
    playlistFilter: document.getElementById("playlist-filter"),
    btnPlaylistClear: document.getElementById("btn-playlist-clear"),
    playlistGenreChips: document.getElementById("playlist-genre-chips"),
    playlistLoading: document.getElementById("playlist-loading"),
    playlistEmpty: document.getElementById("playlist-empty"),
    playlistEmptyTitle: document.getElementById("playlist-empty-title"),
    playlistEmptyDesc: document.getElementById("playlist-empty-desc"),
    btnPlaylistReset: document.getElementById("btn-playlist-reset"),
    playlistListWrap: document.getElementById("playlist-list-wrap"),
    playlistTracks: document.getElementById("playlist-tracks"),

    searchForm: document.getElementById("search-form"),
    searchInput: document.getElementById("search-input"),
    btnSearchClear: document.getElementById("btn-search-clear"),
    searchLanding: document.getElementById("search-landing"),
    vibePills: Array.from(document.querySelectorAll(".vibe-pill")),
    btnSearchPopular: document.getElementById("btn-search-popular"),
    btnSearchHistory: document.getElementById("btn-search-history"),
    searchPopularPane: document.getElementById("search-popular-pane"),
    searchStationsGrid: document.getElementById("search-stations-grid"),
    searchFeaturedSection: document.getElementById("search-featured-section"),
    searchFeaturedGrid: document.getElementById("search-featured-grid"),
    searchHistoryPane: document.getElementById("search-history-pane"),
    btnSearchClearHistory: document.getElementById("btn-search-clear-history"),
    searchHistoryEmpty: document.getElementById("search-history-empty"),
    searchHistoryList: document.getElementById("search-history-list"),
    searchLoading: document.getElementById("search-loading"),
    searchResultsView: document.getElementById("search-results-view"),
    searchCatChips: document.getElementById("search-cat-chips"),
    searchNoMatch: document.getElementById("search-no-match"),
    searchBestRow: document.getElementById("search-best-row"),
    searchBestCard: document.getElementById("search-best-card"),
    btnSearchBestLike: document.getElementById("btn-search-best-like"),
    searchBestWave: document.getElementById("search-best-wave"),
    searchBestWaveName: document.getElementById("search-best-wave-name"),
    searchTracksSection: document.getElementById("search-tracks-section"),
    searchTracksHead: document.getElementById("search-tracks-head"),
    btnSearchAllTracks: document.getElementById("btn-search-all-tracks"),
    searchTracks: document.getElementById("search-tracks"),
    searchArtistsSection: document.getElementById("search-artists-section"),
    searchArtistsGrid: document.getElementById("search-artists-grid"),
    searchAlbumsSection: document.getElementById("search-albums-section"),
    searchAlbumsGrid: document.getElementById("search-albums-grid"),
    searchPlaylistsSection: document.getElementById("search-playlists-section"),
    searchPlaylistsGrid: document.getElementById("search-playlists-grid"),

    viewEntity: document.getElementById("view-entity"),
    btnEntityBack: document.getElementById("btn-entity-back"),
    entityBackLabel: document.getElementById("entity-back-label"),
    entityLoading: document.getElementById("entity-loading"),
    entityError: document.getElementById("entity-error"),
    entityErrorTitle: document.getElementById("entity-error-title"),
    entityErrorDesc: document.getElementById("entity-error-desc"),

    artistPageView: document.getElementById("artist-page-view"),
    artistHeroAvatar: document.getElementById("artist-hero-avatar"),
    artistHeroFallback: document.getElementById("artist-hero-fallback"),
    artistPageName: document.getElementById("artist-page-name"),
    artistPageLikes: document.getElementById("artist-page-likes"),
    btnArtistPlayPopular: document.getElementById("btn-artist-play-popular"),
    btnArtistWave: document.getElementById("btn-artist-wave"),
    btnArtistLike: document.getElementById("btn-artist-like"),
    artistTracksSection: document.getElementById("artist-tracks-section"),
    artistPopularTracks: document.getElementById("artist-popular-tracks"),
    artistAlbumsSection: document.getElementById("artist-albums-section"),
    artistAlbumsGrid: document.getElementById("artist-albums-grid"),
    artistCompilationsSection: document.getElementById("artist-compilations-section"),
    artistCompilationsGrid: document.getElementById("artist-compilations-grid"),
    artistSimilarSection: document.getElementById("artist-similar-section"),
    artistSimilarGrid: document.getElementById("artist-similar-grid"),

    albumPageView: document.getElementById("album-page-view"),
    albumHeroArt: document.getElementById("album-hero-art"),
    albumHeroFallback: document.getElementById("album-hero-fallback"),
    albumPageKind: document.getElementById("album-page-kind"),
    albumPageTitle: document.getElementById("album-page-title"),
    albumExplicitBadge: document.getElementById("album-explicit-badge"),
    btnAlbumArtistLink: document.getElementById("btn-album-artist-link"),
    albumPageMeta: document.getElementById("album-page-meta"),
    albumPageTime: document.getElementById("album-page-time"),
    btnAlbumPlay: document.getElementById("btn-album-play"),
    btnAlbumShuffle: document.getElementById("btn-album-shuffle"),
    btnAlbumLike: document.getElementById("btn-album-like"),
    albumTracksWrap: document.getElementById("album-tracks-wrap"),
    albumTracks: document.getElementById("album-tracks"),

    dockThumb: document.getElementById("dock-thumb"),
    dockCoverFallback: document.getElementById("dock-cover-fallback"),
    dockTitle: document.getElementById("dock-title"),
    dockArtist: document.getElementById("dock-artist"),
    btnDockDislike: document.getElementById("btn-dock-dislike"),
    btnDockLike: document.getElementById("btn-dock-like"),
    btnDockMore: document.getElementById("btn-dock-more"),
    btnShuffle: document.getElementById("btn-shuffle"),
    btnPrev: document.getElementById("btn-prev"),
    btnPlay: document.getElementById("btn-play"),
    btnNext: document.getElementById("btn-next"),
    btnRepeat: document.getElementById("btn-repeat"),
    timeCurrent: document.getElementById("time-current"),
    timeTotal: document.getElementById("time-total"),
    progressFill: document.getElementById("progress-fill"),
    seekRange: document.getElementById("seek-range"),
    btnMute: document.getElementById("btn-mute"),
    dockVolWrap: document.getElementById("dock-vol-wrap"),
    volumeFill: document.getElementById("volume-fill"),
    volumeRange: document.getElementById("volume-range"),
    btnDockLyrics: document.getElementById("btn-dock-lyrics"),
    btnFocusDock: document.getElementById("btn-focus-dock"),

    trackCtxMenu: document.getElementById("track-ctx-menu"),
    ctxTrackTitle: document.getElementById("ctx-track-title"),
    ctxTrackArtist: document.getElementById("ctx-track-artist"),
    ctxShare: document.getElementById("ctx-share"),
    shareStatus: document.getElementById("share-status"),
    ctxPlayNext: document.getElementById("ctx-play-next"),
    ctxAddQueue: document.getElementById("ctx-add-queue"),
    ctxTrackWave: document.getElementById("ctx-track-wave"),
    ctxToggleLike: document.getElementById("ctx-toggle-like"),
    ctxOpenArtist: document.getElementById("ctx-open-artist"),
    ctxOpenAlbum: document.getElementById("ctx-open-album"),
    ctxRemoveFromPl: document.getElementById("ctx-remove-from-pl"),
    ctxPlaylistsWrap: document.getElementById("ctx-playlists-wrap"),
    ctxPlaylistFilter: document.getElementById("ctx-playlist-filter"),
    ctxPlaylistsList: document.getElementById("ctx-playlists-list"),

    plModal: document.getElementById("playlist-modal"),
    plModalForm: document.getElementById("pl-modal-form"),
    plModalTitle: document.getElementById("pl-modal-title"),
    plModalInput: document.getElementById("pl-modal-input"),
    btnPlModalCancel: document.getElementById("btn-pl-modal-cancel"),

    focusOverlay: document.getElementById("focus-overlay"),
    btnFocusClose: document.getElementById("btn-focus-close"),
    btnFocusTabQueue: document.getElementById("btn-focus-tab-queue"),
    btnFocusTabLyrics: document.getElementById("btn-focus-tab-lyrics"),
    focusCover: document.getElementById("focus-cover"),
    focusCoverFallback: document.getElementById("focus-cover-fallback"),
    focusTitle: document.getElementById("focus-title"),
    focusExplicitBadge: document.getElementById("focus-explicit-badge"),
    btnFocusArtist: document.getElementById("btn-focus-artist"),
    focusProgressFill: document.getElementById("focus-progress-fill"),
    focusSeekRange: document.getElementById("focus-seek-range"),
    focusTimeCurrent: document.getElementById("focus-time-current"),
    focusTimeTotal: document.getElementById("focus-time-total"),
    btnFocusShuffle: document.getElementById("btn-focus-shuffle"),
    btnFocusPrev: document.getElementById("btn-focus-prev"),
    btnFocusPlay: document.getElementById("btn-focus-play"),
    btnFocusNext: document.getElementById("btn-focus-next"),
    btnFocusRepeat: document.getElementById("btn-focus-repeat"),
    btnFocusLike: document.getElementById("btn-focus-like"),
    focusQueuePane: document.getElementById("focus-queue-pane"),
    focusQueuePrevWrap: document.getElementById("focus-queue-prev-wrap"),
    focusQueuePrev: document.getElementById("focus-queue-prev"),
    focusQueueSource: document.getElementById("focus-queue-source"),
    focusQueueCurrent: document.getElementById("focus-queue-current"),
    focusQueueNextWrap: document.getElementById("focus-queue-next-wrap"),
    btnFocusClearUpcoming: document.getElementById("btn-focus-clear-upcoming"),
    focusQueueNext: document.getElementById("focus-queue-next"),
    focusQueueEmpty: document.getElementById("focus-queue-empty"),
    focusLyricsPane: document.getElementById("focus-lyrics-pane"),
    focusLyricsLoading: document.getElementById("focus-lyrics-loading"),
    focusLyricsEmpty: document.getElementById("focus-lyrics-empty"),
    focusLyricsScroll: document.getElementById("focus-lyrics-scroll"),
    focusLyricsLines: document.getElementById("focus-lyrics-lines"),
    focusLyricsCredits: document.getElementById("focus-lyrics-credits"),
    progressBars: Array.from(document.querySelectorAll(".wave-track-capsule__seek .bar-bg, #floating-dock .progress-wrap .bar-bg, #focus-overlay .progress-wrap .bar-bg")),
  };

  // Cover Palette Extraction + Dynamic Smoked Atmospheric Wave
  const wavePalette = {
    lastUrl: "",
    hasInitialColor: false,
    // Restrained cool silver-obsidian baseline until cover tones arrive
    cur: [
      [188, 194, 206],
      [134, 140, 154],
      [220, 224, 232],
    ],
    target: [
      [188, 194, 206],
      [134, 140, 154],
      [220, 224, 232],
    ],
    sampleCanvas: null,
  };

  function rgbToHsl(r, g, b) {
    const rn = r / 255;
    const gn = g / 255;
    const bn = b / 255;
    const max = Math.max(rn, gn, bn);
    const min = Math.min(rn, gn, bn);
    const l = (max + min) * 0.5;
    if (max === min) return [0, 0, l];
    const d = max - min;
    const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    let h = 0;
    if (max === rn) h = (gn - bn) / d + (gn < bn ? 6 : 0);
    else if (max === gn) h = (bn - rn) / d + 2;
    else h = (rn - gn) / d + 4;
    return [h / 6, s, l];
  }

  function hslToRgb(h, s, l) {
    if (s === 0) {
      const v = Math.round(l * 255);
      return [v, v, v];
    }
    const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
    const p = 2 * l - q;
    function hue2rgb(t) {
      let tn = t;
      if (tn < 0) tn += 1;
      if (tn > 1) tn -= 1;
      if (tn < 1 / 6) return p + (q - p) * 6 * tn;
      if (tn < 1 / 2) return q;
      if (tn < 2 / 3) return p + (q - p) * (2 / 3 - tn) * 6;
      return p;
    }
    return [
      Math.round(hue2rgb(h + 1 / 3) * 255),
      Math.round(hue2rgb(h) * 255),
      Math.round(hue2rgb(h - 1 / 3) * 255),
    ];
  }

  // Keep extracted color atmospheric & smoked so it pairs cleanly with monochrome UI
  function clampToSmokedTone(r, g, b, lumBias) {
    const [h, s, l] = rgbToHsl(r, g, b);
    if (s < 0.08) {
      return [176, 182, 194];
    }
    const smokedS = Math.min(0.62, Math.max(0.32, s * 0.76));
    const smokedL = Math.min(0.52, Math.max(0.34, l * 0.52 + lumBias));
    const [cr, cg, cb] = hslToRgb(h, smokedS, smokedL);
    return [
      Math.round(cr * 0.94 + 16 * 0.06),
      Math.round(cg * 0.94 + 18 * 0.06),
      Math.round(cb * 0.94 + 22 * 0.06),
    ];
  }

  function applyWavePaletteTarget(c1, c2, c3) {
    wavePalette.target = [c1, c2, c3];
    if (!wavePalette.hasInitialColor) {
      wavePalette.cur = [c1.slice(), c2.slice(), c3.slice()];
      wavePalette.hasInitialColor = true;
    }
    const rgbVal = `${c1[0]}, ${c1[1]}, ${c1[2]}`;
    if (els.appView) {
      els.appView.style.setProperty("--wave-rgb", rgbVal);
    }
    if (els.tabWave) {
      els.tabWave.style.setProperty("--wave-rgb", rgbVal);
    }
    drawWaveFrame();
  }

  function resolveCoverSampleSrc(url) {
    if (!url) return null;
    if (
      (location.protocol === "yamrust:" || location.hostname === "yamrust.localhost") &&
      (url.startsWith("https://avatars.yandex.net/") || url.startsWith("https://avatars.mds.yandex.net/"))
    ) {
      return "./cover?u=" + encodeURIComponent(url);
    }
    return url;
  }

  function extractCoverPalette(url) {
    if (!url || url === wavePalette.lastUrl) return;
    wavePalette.lastUrl = url;
    const sampleSrc = resolveCoverSampleSrc(url);
    if (!sampleSrc) return;

    const img = new Image();
    if (!sampleSrc.startsWith("./cover")) {
      img.crossOrigin = "anonymous";
    }
    img.onload = () => {
      if (url !== wavePalette.lastUrl) return;
      try {
        if (!wavePalette.sampleCanvas) {
          wavePalette.sampleCanvas = document.createElement("canvas");
          wavePalette.sampleCanvas.width = 24;
          wavePalette.sampleCanvas.height = 24;
        }
        const sctx = wavePalette.sampleCanvas.getContext("2d", { willReadFrequently: true });
        if (!sctx) return;
        sctx.clearRect(0, 0, 24, 24);
        sctx.drawImage(img, 0, 0, 24, 24);
        const data = sctx.getImageData(0, 0, 24, 24).data;

        const bins = Array.from({ length: 12 }, () => ({ w: 0, r: 0, g: 0, b: 0 }));
        let sumR = 0;
        let sumG = 0;
        let sumB = 0;
        let totalPx = 0;

        for (let i = 0; i < data.length; i += 4) {
          if (data[i + 3] < 128) continue;
          const r = data[i];
          const g = data[i + 1];
          const b = data[i + 2];
          sumR += r;
          sumG += g;
          sumB += b;
          totalPx++;

          const max = Math.max(r, g, b);
          const min = Math.min(r, g, b);
          const luma = (max + min) / 510;
          const chroma = (max - min) / 255;
          if (luma < 0.08 || luma > 0.94 || chroma < 0.07) continue;

          const [h] = rgbToHsl(r, g, b);
          const idx = Math.floor(h * 12) % 12;
          const weight = chroma * (0.45 + luma);
          bins[idx].w += weight;
          bins[idx].r += r * weight;
          bins[idx].g += g * weight;
          bins[idx].b += b * weight;
        }

        const ranked = bins
          .map((bin, idx) => ({ bin, idx }))
          .filter((entry) => entry.bin.w > 0)
          .sort((a, b) => b.bin.w - a.bin.w);

        if (ranked.length === 0) {
          if (totalPx > 0) {
            const avgR = sumR / totalPx;
            const avgG = sumG / totalPx;
            const avgB = sumB / totalPx;
            const p1 = clampToSmokedTone(avgR, avgG, avgB, 0.22);
            applyWavePaletteTarget(p1, [126, 132, 144], [216, 220, 228]);
          }
          return;
        }

        const top = ranked[0];
        const topR = top.bin.r / top.bin.w;
        const topG = top.bin.g / top.bin.w;
        const topB = top.bin.b / top.bin.w;
        const p1 = clampToSmokedTone(topR, topG, topB, 0.2);

        let secEntry = ranked.find((entry) => {
          const dist = Math.abs(entry.idx - top.idx);
          return Math.min(dist, 12 - dist) >= 2 && entry.bin.w > top.bin.w * 0.22;
        });
        let p2;
        if (secEntry) {
          p2 = clampToSmokedTone(
            secEntry.bin.r / secEntry.bin.w,
            secEntry.bin.g / secEntry.bin.w,
            secEntry.bin.b / secEntry.bin.w,
            0.16
          );
        } else {
          // Shift companion hue subtly around color wheel for depth
          const [h, s, l] = rgbToHsl(p1[0], p1[1], p1[2]);
          p2 = hslToRgb((h + 0.08) % 1, s * 0.85, Math.max(0.32, l - 0.08));
        }
        const core = [
          Math.min(238, Math.round(p1[0] * 0.5 + 118)),
          Math.min(238, Math.round(p1[1] * 0.5 + 118)),
          Math.min(244, Math.round(p1[2] * 0.5 + 122)),
        ];
        applyWavePaletteTarget(p1, p2, core);
      } catch {
        // Fallback gently if image decoding or canvas access fails
      }
    };
    img.src = sampleSrc;
  }

  const waveAnim = {
    t: 0,
    rafId: null,
    buf: null,
    reduced: window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches,
  };

  function drawHarmonicBlob(ctx, cx, cy, rx, ry, phase, amp, rgb, alpha) {
    const steps = 48;
    const pts = [];
    for (let i = 0; i < steps; i++) {
      const th = (i / steps) * Math.PI * 2;
      const mod =
        1 +
        amp * Math.sin(th * 2 + phase * 1.15) +
        amp * 0.72 * Math.cos(th * 3 - phase * 0.85) +
        amp * 0.4 * Math.sin(th * 5 + phase * 1.6);
      pts.push({
        x: cx + Math.cos(th) * rx * mod,
        y: cy + Math.sin(th) * ry * mod,
      });
    }

    const r = Math.max(rx, ry) * (1 + amp * 1.9);
    const grad = ctx.createRadialGradient(cx, cy, r * 0.08, cx, cy, r);
    grad.addColorStop(0, `rgba(${rgb[0]}, ${rgb[1]}, ${rgb[2]}, ${alpha.toFixed(3)})`);
    grad.addColorStop(0.5, `rgba(${rgb[0]}, ${rgb[1]}, ${rgb[2]}, ${(alpha * 0.42).toFixed(3)})`);
    grad.addColorStop(1, "rgba(7, 7, 7, 0)");

    ctx.fillStyle = grad;
    ctx.beginPath();
    const last = pts[steps - 1];
    const first = pts[0];
    ctx.moveTo((last.x + first.x) * 0.5, (last.y + first.y) * 0.5);
    for (let i = 0; i < steps; i++) {
      const curr = pts[i];
      const next = pts[(i + 1) % steps];
      ctx.quadraticCurveTo(curr.x, curr.y, (curr.x + next.x) * 0.5, (curr.y + next.y) * 0.5);
    }
    ctx.closePath();
    ctx.fill();
  }

  function drawWaveFrame() {
    const canvas = els.waveCanvas;
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const dw = Math.max(1, Math.floor(rect.width));
    const dh = Math.max(1, Math.floor(rect.height));
    if (canvas.width !== dw || canvas.height !== dh) {
      canvas.width = dw;
      canvas.height = dh;
    }
    const mainCtx = canvas.getContext("2d");
    if (!mainCtx) return;

    // Smoothly approach target cover palette
    for (let c = 0; c < 3; c++) {
      for (let k = 0; k < 3; k++) {
        wavePalette.cur[c][k] += (wavePalette.target[c][k] - wavePalette.cur[c][k]) * 0.06;
      }
    }

    // Compact low-res volumetric buffer stretched smoothly gives natural zero-cost Gaussian glow
    const bw = 280;
    const bh = Math.max(150, Math.round((dh / dw) * bw));
    if (!waveAnim.buf) {
      waveAnim.buf = document.createElement("canvas");
    }
    if (waveAnim.buf.width !== bw || waveAnim.buf.height !== bh) {
      waveAnim.buf.width = bw;
      waveAnim.buf.height = bh;
    }
    const ctx = waveAnim.buf.getContext("2d");
    if (!ctx) return;

    ctx.filter = "none";
    ctx.globalCompositeOperation = "source-over";
    ctx.clearRect(0, 0, bw, bh);

    const playing = state.isLoaded && !state.isPaused;
    const activeTrack = Boolean(state.currentTrack);
    state.audioEnergySmooth += ((playing ? state.audioEnergy : 0) - state.audioEnergySmooth) * 0.14;
    const energy = playing
      ? (0.9 + state.audioEnergySmooth * 0.45)
      : activeTrack
        ? 0.72
        : 0.55;
    const cx = bw * 0.5;
    const cy = bh * 0.43;
    const base = Math.min(bw, bh);

    const c1 = wavePalette.cur[0].map(Math.round);
    const c2 = wavePalette.cur[1].map(Math.round);
    const c3 = wavePalette.cur[2].map(Math.round);

    // Moderate Gaussian blur preserves visible undulating wave lobes while removing hard seams
    ctx.filter = "blur(11px)";
    ctx.globalCompositeOperation = "lighter";

    // Outer broad smoked wave cloud
    drawHarmonicBlob(
      ctx,
      cx + Math.sin(waveAnim.t * 0.65) * 16,
      cy + Math.cos(waveAnim.t * 0.55) * 9,
      base * 0.40,
      base * 0.34,
      waveAnim.t,
      0.24,
      c1,
      0.56 * energy
    );

    // Counter-flowing secondary lobe for living color depth
    drawHarmonicBlob(
      ctx,
      cx + Math.cos(waveAnim.t * 0.8 + 1.8) * 20,
      cy + Math.sin(waveAnim.t * 0.75 + 0.9) * 12,
      base * 0.32,
      base * 0.28,
      -waveAnim.t * 0.85 + 2.1,
      0.26,
      c2,
      0.44 * energy
    );

    // Soft bright mist anchoring the artist heading and album cover
    drawHarmonicBlob(
      ctx,
      cx + Math.sin(waveAnim.t * 0.45 + 3.4) * 8,
      cy - base * 0.04,
      base * 0.23,
      base * 0.20,
      waveAnim.t * 0.55 + 4.0,
      0.16,
      c3,
      0.24 * energy
    );

    // Deep obsidian vignette fading seamlessly into #070707 edges
    ctx.filter = "none";
    ctx.globalCompositeOperation = "source-over";
    const vig = ctx.createRadialGradient(cx, cy, base * 0.26, cx, cy, Math.max(bw, bh) * 0.62);
    vig.addColorStop(0, "rgba(7, 7, 7, 0)");
    vig.addColorStop(0.7, "rgba(7, 7, 7, 0.32)");
    vig.addColorStop(1, "rgba(7, 7, 7, 0.96)");
    ctx.fillStyle = vig;
    ctx.fillRect(0, 0, bw, bh);

    mainCtx.clearRect(0, 0, dw, dh);
    mainCtx.imageSmoothingEnabled = true;
    mainCtx.imageSmoothingQuality = "high";
    mainCtx.drawImage(waveAnim.buf, 0, 0, dw, dh);
  }

  function startWaveLoop() {
    drawWaveFrame();
    if (waveAnim.reduced || waveAnim.rafId !== null) return;
    let last = 0;
    function tick(now) {
      if (state.activeTab !== "wave" || els.appView.hidden) {
        waveAnim.rafId = null;
        return;
      }
      if (now - last >= 33) {
        const playing = state.isLoaded && !state.isPaused;
        waveAnim.t += playing ? 0.028 : 0.008;
        drawWaveFrame();
        last = now;
      }
      waveAnim.rafId = requestAnimationFrame(tick);
    }
    waveAnim.rafId = requestAnimationFrame(tick);
  }

  function formatTime(secs) {
    const total = Math.max(0, Math.floor(secs || 0));
    const m = Math.floor(total / 60);
    const s = total % 60;
    return m + ":" + (s < 10 ? "0" + s : String(s));
  }

  let errorHideTimer = null;

  function showError(msg) {
    els.errorBannerText.textContent = msg;
    els.errorBanner.hidden = false;
    if (errorHideTimer) clearTimeout(errorHideTimer);
    errorHideTimer = setTimeout(hideError, 6000);
  }

  function hideError() {
    if (errorHideTimer) {
      clearTimeout(errorHideTimer);
      errorHideTimer = null;
    }
    els.errorBanner.hidden = true;
    els.errorBannerText.textContent = "";
  }

  function animateEnter(el) {
    if (!el) return;
    el.classList.remove("is-entering");
    void el.offsetWidth;
    el.classList.add("is-entering");
  }

  function triggerTrackSwap(elements) {
    const targets = elements.filter(Boolean);
    if (targets.length === 0) return;
    targets.forEach((el) => el.classList.remove("is-track-swap"));
    void targets[0].offsetWidth;
    targets.forEach((el) => el.classList.add("is-track-swap"));
  }

  function closeWavePopovers(except = "") {
    if (except !== "brand" && els.brandPopover && !els.brandPopover.hidden) {
      els.brandPopover.hidden = true;
      els.btnBrandHome.setAttribute("aria-expanded", "false");
    }
    if (except !== "user" && !els.userPopover.hidden) {
      els.userPopover.hidden = true;
      els.btnUserMenu.setAttribute("aria-expanded", "false");
    }
    if (except !== "vol" && !els.waveVolPopover.hidden) {
      els.waveVolPopover.hidden = true;
      els.btnWaveVol.setAttribute("aria-expanded", "false");
    }
    if (except !== "info" && !els.waveInfoPopover.hidden) {
      els.waveInfoPopover.hidden = true;
      els.btnWaveInfo.setAttribute("aria-expanded", "false");
    }
    if (except !== "queue" && !els.waveQueueDrawer.hidden) {
      els.waveQueueDrawer.hidden = true;
      els.btnWaveQueue.classList.remove("is-active");
      els.btnWaveQueue.setAttribute("aria-expanded", "false");
    }
  }

  function maybeRefreshCollection() {
    if (!state.account) return;
    const now = Date.now();
    if (now - state.lastCollectionRefreshAt < 1200) return;
    state.lastCollectionRefreshAt = now;
    if (state.likedTracks.length === 0) {
      state.loadingLikes = true;
    }
    sendIpc({ cmd: "load_collection" });
  }

  function findKnownTrackById(trackId) {
    if (!trackId) return null;
    if (state.currentTrack && state.currentTrack.id === trackId) return state.currentTrack;
    const pools = [state.queue, state.waveTracks, state.playlistTracks, state.likedTracks];
    for (const list of pools) {
      if (!Array.isArray(list)) continue;
      const found = list.find((t) => t && t.id === trackId);
      if (found) return found;
    }
    return null;
  }

  function moveNavIndicator(tabEl) {
    if (!tabEl) return;
    els.navIndicator.style.width = tabEl.offsetWidth + "px";
    els.navIndicator.style.transform = "translateX(" + tabEl.offsetLeft + "px)";
  }

  function switchTab(tabKey, opts = {}) {
    const settingsOpen = Boolean(els.settingsModal && !els.settingsModal.hidden);
    if (settingsOpen) {
      closeSettingsModal();
    }
    const inColSubDetail = tabKey === "collection" && !opts.keepDetail && (!els.likesDetailView.hidden || !els.playlistDetailView.hidden);
    if (!settingsOpen && state.activeTab === tabKey && !state.showingEntity && !inColSubDetail) return;
    closeWavePopovers();
    state.activeTab = tabKey;
    state.showingEntity = false;
    state.entityHistory = [];
    els.viewEntity.hidden = true;

    els.navTabs.forEach((btn) => {
      const active = btn.dataset.tab === tabKey;
      btn.classList.toggle("is-active", active);
      if (active) btn.setAttribute("aria-current", "page");
      else btn.removeAttribute("aria-current");
    });

    moveNavIndicator(els.navTabs.find(btn => btn.dataset.tab === tabKey));
    const isWave = tabKey === "wave";
    els.appView.classList.toggle("is-wave-tab", isWave);
    els.tabWave.hidden = !isWave;
    els.mainScroll.hidden = isWave;
    els.floatingDock.hidden = isWave;
    syncScope();

    ["home", "collection", "search"].forEach((k) => {
      document.getElementById("tab-" + k).hidden = k !== tabKey;
    });

    if (!isWave) {
      els.mainScroll.scrollTop = 0;
      animateEnter(document.getElementById("tab-" + tabKey));
    } else {
      startWaveLoop();
      animateEnter(els.tabWave.querySelector(".wave-center"));
    }

    if (tabKey === "wave") {
      if (state.dirty.wave) renderWave();
      if (state.inlineWaveLyrics && !state.focusOpen) {
        if (state.currentTrack && !state.lyricsCache.has(state.currentTrack.id)) {
          ensureFocusLyricsLoaded();
        } else {
          syncActiveLyricLine(state.positionSecs);
        }
        if (state.isLoaded && !state.isPaused) startLyricsRaf();
      }
    } else if (!state.focusOpen) {
      stopLyricsRaf();
    }
    if (tabKey === "home") {
      if (!state.homeData && !state.loadingHome && state.account) {
        state.loadingHome = true;
        renderHome();
        sendIpc({ cmd: "load_home" });
      } else if (state.dirty.home || !state.homeData) {
        renderHome();
      }
    }
    if (tabKey === "collection") {
      if (!opts.keepDetail) {
        state.inLikesDetail = false;
        state.activePlaylist = null;
        els.collectionOverview.hidden = false;
        els.likesDetailView.hidden = true;
        els.playlistDetailView.hidden = true;
      }
      if (state.dirty.collection) renderCollectionView();
      if (!els.likesDetailView.hidden && state.dirty.likes) renderLikes();
      if (!els.playlistDetailView.hidden && state.dirty.playlist) renderPlaylistDetail();
      maybeRefreshCollection();
    }
    if (tabKey === "search") {
      if (state.dirty.search || (!state.searchData && els.searchStationsGrid.children.length === 0)) {
        renderSearch();
      }
      els.searchInput.focus();
    }
  }

  function createSvgIcon(kind) {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    if (kind === "heart") {
      svg.setAttribute("width", "18");
      svg.setAttribute("height", "18");
      svg.setAttribute("fill", "none");
      svg.setAttribute("stroke", "currentColor");
      svg.setAttribute("stroke-width", "2.1");
      svg.setAttribute("stroke-linecap", "round");
      svg.setAttribute("stroke-linejoin", "round");
      const p = document.createElementNS("http://www.w3.org/2000/svg", "path");
      p.setAttribute("d", "M12 20.1C12 20.1 3.2 14.6 3.2 8.7 3.2 5.95 5.35 3.9 7.95 3.9c1.55 0 2.98.78 4.05 2.02C13.07 4.68 14.5 3.9 16.05 3.9c2.6 0 4.75 2.05 4.75 4.8 0 5.9-8.8 11.4-8.8 11.4z");
      svg.appendChild(p);
    } else if (kind === "play") {
      svg.setAttribute("width", "19");
      svg.setAttribute("height", "19");
      svg.setAttribute("fill", "currentColor");
      const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
      path.setAttribute("d", "M7.4 5.2v13.6a1.1 1.1 0 0 0 1.66.95l11-6.8a1.1 1.1 0 0 0 0-1.9l-11-6.8A1.1 1.1 0 0 0 7.4 5.2z");
      svg.appendChild(path);
    } else if (kind === "pause") {
      svg.setAttribute("width", "19");
      svg.setAttribute("height", "19");
      svg.setAttribute("fill", "currentColor");
      const r1 = document.createElementNS("http://www.w3.org/2000/svg", "rect");
      r1.setAttribute("x", "6.25"); r1.setAttribute("y", "4.5"); r1.setAttribute("width", "4.2"); r1.setAttribute("height", "15"); r1.setAttribute("rx", "1.8");
      const r2 = document.createElementNS("http://www.w3.org/2000/svg", "rect");
      r2.setAttribute("x", "13.55"); r2.setAttribute("y", "4.5"); r2.setAttribute("width", "4.2"); r2.setAttribute("height", "15"); r2.setAttribute("rx", "1.8");
      svg.appendChild(r1);
      svg.appendChild(r2);
    } else if (kind === "more") {
      svg.setAttribute("width", "16");
      svg.setAttribute("height", "16");
      svg.setAttribute("fill", "currentColor");
      [5, 12, 19].forEach((cx) => {
        const c = document.createElementNS("http://www.w3.org/2000/svg", "circle");
        c.setAttribute("cx", String(cx));
        c.setAttribute("cy", "12");
        c.setAttribute("r", "1.7");
        svg.appendChild(c);
      });
    }
    return svg;
  }

  function buildEqualizer(isPlaying) {
    const eq = document.createElement("div");
    eq.className = "eq" + (isPlaying ? "" : " is-paused");
    eq.setAttribute("aria-hidden", "true");
    eq.appendChild(document.createElement("span"));
    eq.appendChild(document.createElement("span"));
    eq.appendChild(document.createElement("span"));
    return eq;
  }

  function buildTrackNumContent(displayNum, chartProgress) {
    if (chartProgress === "up" || chartProgress === "down" || chartProgress === "new") {
      const wrap = document.createElement("div");
      wrap.className = "chart-rank-wrap";
      const num = document.createElement("span");
      num.className = "track-idx num";
      num.textContent = String(displayNum);
      wrap.appendChild(num);
      const shift = document.createElement("span");
      shift.className =
        "chart-shift" +
        (chartProgress === "up"
          ? " chart-shift--up"
          : chartProgress === "down"
            ? " chart-shift--down"
            : "");
      shift.textContent = chartProgress === "up" ? "▲" : chartProgress === "down" ? "▼" : "•";
      wrap.appendChild(shift);
      return wrap;
    }
    const num = document.createElement("span");
    num.className = "track-idx num";
    num.textContent = String(displayNum);
    return num;
  }

  // Names may contain commas. Use the service's artist IDs, never split display text.
  function renderCredits(container, item) {
    const artists = item.credits?.length ? item.credits :
      [{ id: item.artist_id, name: item.artists || "Исполнитель" }];
    container.replaceChildren();
    artists.forEach(({ id, name }, index) => {
      if (index) container.append(", ");
      if (!id) { container.append(name); return; }
      const link = document.createElement("button");
      link.type = "button";
      link.className = "credit";
      link.textContent = name;
      link.addEventListener("keydown", e => e.stopPropagation());
      link.addEventListener("click", e => {
        e.stopPropagation();
        closeWavePopovers();
        closeTrackContextMenu();
        openArtistPage(String(id), name);
      });
      container.append(link);
    });
  }

  function buildTrackRow(track, idx, fullList, source, opts = {}) {
    const playingId = state.currentTrack ? state.currentTrack.id : null;
    const isPlaying = state.isLoaded && !state.isPaused;
    const isCurrent = playingId === track.id;
    const displayNum = (opts.chartItem && opts.chartItem.position) || (idx + 1);
    const chartProgress = (opts.chartItem && opts.chartItem.progress) || "";

    const row = document.createElement("div");
    row.className = "track-row" + (isCurrent ? " is-playing" : "");
    row.setAttribute("role", "listitem");
    row.dataset.trackId = track.id;
    row.dataset.trackIndex = String(displayNum);
    if (chartProgress) row.dataset.chartProgress = chartProgress;
    row.tabIndex = 0;

    const numSlot = document.createElement("div");
    numSlot.className = "track-row__num-slot";
    if (isCurrent) {
      numSlot.appendChild(buildEqualizer(isPlaying));
    } else {
      numSlot.appendChild(buildTrackNumContent(displayNum, chartProgress));
    }
    row.appendChild(numSlot);

    const thumb = document.createElement("div");
    thumb.className = "track-cover";
    if (track.cover_sm) {
      const img = document.createElement("img");
      img.src = track.cover_sm;
      img.alt = "";
      img.width = 46;
      img.height = 46;
      img.loading = "lazy";
      thumb.appendChild(img);
    } else {
      const fb = document.createElement("div");
      fb.className = "cover-fallback";
      thumb.appendChild(fb);
    }
    const overlay = document.createElement("div");
    overlay.className = "track-cover__play play-toggle" + (isCurrent && isPlaying ? " is-playing" : "");
    const playSvg = createSvgIcon("play");
    playSvg.classList.add("glyph-play");
    const pauseSvg = createSvgIcon("pause");
    pauseSvg.classList.add("glyph-pause");
    overlay.appendChild(playSvg);
    overlay.appendChild(pauseSvg);
    thumb.appendChild(overlay);
    row.appendChild(thumb);

    const main = document.createElement("div");
    main.className = "track-main";
    const titleRow = document.createElement("div");
    titleRow.className = "track-title-row";
    const title = document.createElement("span");
    title.className = "track-title";
    title.textContent = track.title;
    titleRow.appendChild(title);
    if (track.explicit) {
      const exp = document.createElement("span");
      exp.className = "explicit-badge";
      exp.title = "Ненормативная лексика";
      exp.textContent = "E";
      titleRow.appendChild(exp);
    }
    const artist = document.createElement("span");
    artist.className = "track-artist";
    renderCredits(artist, track);
    main.appendChild(titleRow);
    main.appendChild(artist);
    row.appendChild(main);

    const album = document.createElement("span");
    album.className = "track-album" + (track.album_id && track.album ? " is-link" : "");
    album.textContent = track.album || "";
    if (track.album_id && track.album) {
      album.addEventListener("click", (e) => {
        e.stopPropagation();
        openAlbumPage(track.album_id, track.album);
      });
    }
    row.appendChild(album);

    const likeBtn = document.createElement("button");
    likeBtn.type = "button";
    likeBtn.className = "icon-btn like-btn";
    const isLiked = state.likedIds.has(track.id);
    likeBtn.classList.toggle("is-liked", isLiked);
    likeBtn.setAttribute("aria-label", isLiked ? "Убрать из Мне нравится" : "Добавить в Мне нравится");
    likeBtn.setAttribute("aria-pressed", isLiked ? "true" : "false");
    likeBtn.appendChild(createSvgIcon("heart"));
    likeBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      sendIpc({ cmd: "toggle_like", track_id: track.id });
    });
    row.appendChild(likeBtn);

    const isQueueRow = source === "focus_queue";
    if (isQueueRow) {
      row.classList.add("track-row--queue");
    }

    const dur = document.createElement("span");
    dur.className = "track-dur num";
    dur.textContent = formatTime(track.duration_secs);
    row.appendChild(dur);

    if (isQueueRow) {
      const qActs = document.createElement("div");
      qActs.className = "queue-row-actions";
      if (idx > 0) {
        const upBtn = document.createElement("button");
        upBtn.type = "button";
        upBtn.className = "queue-act-btn";
        upBtn.title = "Выше в очереди";
        upBtn.setAttribute("aria-label", "Переместить выше");
        upBtn.textContent = "↑";
        upBtn.addEventListener("click", (e) => {
          e.stopPropagation();
          sendIpc({ cmd: "queue_move", from: idx, to: idx - 1 });
        });
        qActs.appendChild(upBtn);
      }
      if (idx + 1 < fullList.length) {
        const downBtn = document.createElement("button");
        downBtn.type = "button";
        downBtn.className = "queue-act-btn";
        downBtn.title = "Ниже в очереди";
        downBtn.setAttribute("aria-label", "Переместить ниже");
        downBtn.textContent = "↓";
        downBtn.addEventListener("click", (e) => {
          e.stopPropagation();
          sendIpc({ cmd: "queue_move", from: idx, to: idx + 1 });
        });
        qActs.appendChild(downBtn);
      }
      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "queue-act-btn queue-act-btn--del";
      delBtn.title = "Убрать из очереди";
      delBtn.setAttribute("aria-label", "Убрать из очереди");
      delBtn.textContent = "×";
      delBtn.addEventListener("click", (e) => {
        e.stopPropagation();
        sendIpc({ cmd: "queue_remove", index: idx });
      });
      qActs.appendChild(delBtn);
      row.appendChild(qActs);
    }

    const ctxOpts = { source, playlistIndex: opts.playlistIndex };
    const moreBtn = document.createElement("button");
    moreBtn.type = "button";
    moreBtn.className = "icon-btn icon-btn--xs track-more-btn";
    moreBtn.setAttribute("aria-label", "Действия с треком");
    moreBtn.appendChild(createSvgIcon("more"));
    moreBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      const rect = moreBtn.getBoundingClientRect();
      openTrackContextMenu(track, rect.right, rect.bottom, { ...ctxOpts, anchor: moreBtn });
    });
    row.appendChild(moreBtn);

    const triggerPlay = () => {
      if (state.currentTrack && state.currentTrack.id === track.id && (state.isLoaded || state.isLoadingTrack)) {
        if (state.isLoaded) sendIpc({ cmd: "toggle_play" });
      } else if (source === "focus_queue") {
        sendIpc({ cmd: "play_queue_index", index: idx });
      } else {
        sendIpc({ cmd: "play_queue", tracks: fullList, index: idx, source });
      }
    };
    row.addEventListener("click", triggerPlay);
    row.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      openTrackContextMenu(track, e.clientX, e.clientY, ctxOpts);
    });
    row.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        triggerPlay();
      }
    });

    return row;
  }

  const activeObservers = new WeakMap();

  function renderTrackList(container, list, source, scrollRoot, opts = {}) {
    const prevObs = activeObservers.get(container);
    if (prevObs) {
      prevObs.disconnect();
      activeObservers.delete(container);
    }

    container.textContent = "";
    let rendered = 0;

    function appendChunk() {
      const end = Math.min(list.length, rendered + CHUNK_SIZE);
      const frag = document.createDocumentFragment();
      for (let i = rendered; i < end; i++) {
        const track = list[i];
        const rowOpts = {};
        if (opts.chartItems && opts.chartItems[i]) {
          rowOpts.chartItem = opts.chartItems[i];
        }
        if (opts.playlistIndexMap) {
          rowOpts.playlistIndex = opts.playlistIndexMap.get(track);
        }
        frag.appendChild(buildTrackRow(track, i, list, source, rowOpts));
      }
      container.appendChild(frag);
      rendered = end;

      if (rendered < list.length) {
        const sentinel = document.createElement("div");
        sentinel.style.height = "1px";
        container.appendChild(sentinel);
        const obs = new IntersectionObserver(
          (entries) => {
            if (entries.some((e) => e.isIntersecting)) {
              obs.disconnect();
              sentinel.remove();
              appendChunk();
            }
          },
          { root: scrollRoot, rootMargin: "320px" }
        );
        obs.observe(sentinel);
        activeObservers.set(container, obs);
      }
    }

    appendChunk();
  }

  function syncPlayingRows() {
    const playingId = state.currentTrack ? state.currentTrack.id : null;
    const isPlaying = state.isLoaded && !state.isPaused;

    document.querySelectorAll(".track-row.is-playing").forEach((row) => {
      if (row.dataset.trackId !== playingId) {
        row.classList.remove("is-playing");
        const slot = row.querySelector(".track-row__num-slot");
        if (slot) {
          slot.textContent = "";
          slot.appendChild(
            buildTrackNumContent(row.dataset.trackIndex || "", row.dataset.chartProgress || "")
          );
        }
        const overlay = row.querySelector(".track-cover__play");
        if (overlay) overlay.classList.remove("is-playing");
      }
    });

    if (playingId) {
      document.querySelectorAll(`.track-row[data-track-id="${CSS.escape(playingId)}"]`).forEach((row) => {
        row.classList.add("is-playing");
        const slot = row.querySelector(".track-row__num-slot");
        if (slot) {
          const existingEq = slot.querySelector(".eq");
          if (existingEq) {
            existingEq.classList.toggle("is-paused", !isPlaying);
          } else {
            slot.textContent = "";
            slot.appendChild(buildEqualizer(isPlaying));
          }
        }
        const overlay = row.querySelector(".track-cover__play");
        if (overlay) overlay.classList.toggle("is-playing", isPlaying);
      });
    }
  }

  function syncLikedRows(trackId, liked) {
    document.querySelectorAll(`.track-row[data-track-id="${CSS.escape(trackId)}"] .like-btn`).forEach((btn) => {
      btn.classList.toggle("is-liked", liked);
      btn.setAttribute("aria-pressed", liked ? "true" : "false");
      btn.setAttribute("aria-label", liked ? "Убрать из Мне нравится" : "Добавить в Мне нравится");
    });
  }

  function renderWave() {
    state.dirty.wave = false;
    els.waveLoading.hidden = !state.loadingWave;
    els.waveEmpty.hidden = state.loadingWave || state.waveTracks.length > 0;
    els.btnWavePlay.disabled = !state.currentTrack && state.loadingWave;
  }

  const GENRE_LABELS = {
    rap: "Рэп и хип-хоп",
    hiphop: "Рэп и хип-хоп",
    rusrap: "Русский рэп",
    foreignrap: "Зарубежный рэп",
    electronics: "Электроника",
    dance: "Танцевальная",
    pop: "Поп",
    ruspop: "Русский поп",
    rock: "Рок",
    rusrock: "Русский рок",
    allrock: "Рок",
    alternative: "Альтернатива",
    indie: "Инди",
    metal: "Метал",
    punk: "Панк",
    rnb: "R&B",
    soul: "Соул",
    jazz: "Джаз",
    classical: "Классика",
    soundtrack: "Саундтреки",
    phonk: "Фонк",
    hyperpop: "Хайперпоп",
    lofi: "Лоу-фай",
  };

  function getGenreDisplay(slug) {
    if (!slug) return "";
    const key = String(slug).toLowerCase().trim();
    if (!key || key === "none" || key === "unknown") return "";
    if (GENRE_LABELS[key]) return GENRE_LABELS[key];
    return key.charAt(0).toUpperCase() + key.slice(1);
  }

  function formatTrackCount(count) {
    const n = Math.abs(count);
    const mod100 = n % 100;
    const mod10 = n % 10;
    let word = "треков";
    if (mod100 < 11 || mod100 > 14) {
      if (mod10 === 1) word = "трек";
      else if (mod10 >= 2 && mod10 <= 4) word = "трека";
    }
    return count + " " + word;
  }

  function formatCollectionDuration(list) {
    const totalSecs = list.reduce((acc, t) => acc + Math.max(0, t.duration_secs || 0), 0);
    const mins = Math.round(totalSecs / 60);
    if (mins < 60) return mins + " мин";
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    return m > 0 ? h + " ч " + m + " мин" : h + " ч";
  }

  function filterTrackList(list, filterText, activeGenre) {
    const q = (filterText || "").trim().toLowerCase();
    const g = activeGenre || "all";
    return list.filter((t) => {
      if (g !== "all" && getGenreDisplay(t.genre) !== g) {
        return false;
      }
      if (!q) return true;
      return (
        t.title.toLowerCase().includes(q) ||
        t.artists.toLowerCase().includes(q) ||
        (t.album || "").toLowerCase().includes(q)
      );
    });
  }

  function buildGenreChipsInto(containerEl, list, activeGenre) {
    const counts = new Map();
    list.forEach((t) => {
      const label = getGenreDisplay(t.genre);
      if (!label) return;
      counts.set(label, (counts.get(label) || 0) + 1);
    });

    const topGenres = Array.from(counts.entries())
      .sort((a, b) => b[1] - a[1])
      .slice(0, 7)
      .map(([label]) => label);

    const nextActive = activeGenre !== "all" && !topGenres.includes(activeGenre) ? "all" : activeGenre;

    containerEl.textContent = "";
    const allChip = document.createElement("button");
    allChip.type = "button";
    allChip.className = "tag-chip" + (nextActive === "all" ? " is-active" : "");
    allChip.dataset.genre = "all";
    allChip.textContent = "Всё";
    containerEl.appendChild(allChip);

    topGenres.forEach((label) => {
      const chip = document.createElement("button");
      chip.type = "button";
      chip.className = "tag-chip" + (nextActive === label ? " is-active" : "");
      chip.dataset.genre = label;
      chip.textContent = label;
      containerEl.appendChild(chip);
    });

    containerEl.hidden = topGenres.length === 0;
    return nextActive;
  }

  function startShuffleQueue(list, source) {
    if (list.length === 0) return;
    if (!state.shuffle) {
      sendIpc({ cmd: "toggle_shuffle" });
    }
    const idx = Math.floor(Math.random() * list.length);
    sendIpc({ cmd: "play_queue", tracks: list, index: idx, source });
  }

  function renderLikesGenreChips() {
    state.likedGenre = buildGenreChipsInto(els.likesGenreChips, state.likedTracks, state.likedGenre);
  }

  function getFilteredLikes() {
    return filterTrackList(state.likedTracks, state.likedFilter, state.likedGenre);
  }

  function loadPlayHistory() {
    try {
      const raw = localStorage.getItem(PLAYLIST_HISTORY_KEY);
      const parsed = raw ? JSON.parse(raw) : [];
      state.playHistory = Array.isArray(parsed) ? parsed.slice(0, 30) : [];
    } catch {
      state.playHistory = [];
    }
  }

  function savePlayHistory() {
    try {
      localStorage.setItem(PLAYLIST_HISTORY_KEY, JSON.stringify(state.playHistory));
    } catch {
      // Ignore storage quota errors
    }
  }

  function recordTrackPlayHistory(track) {
    if (!track || !track.id) return;
    state.playHistory = [track, ...state.playHistory.filter((t) => t.id !== track.id)].slice(0, 30);
    savePlayHistory();
    if (state.activeTab === "collection" && !state.showingEntity && els.likesDetailView.hidden && els.playlistDetailView.hidden) {
      renderPlayHistoryGrid();
    } else {
      state.dirty.collection = true;
    }
  }

  function clearPlayHistory() {
    state.playHistory = [];
    savePlayHistory();
    renderPlayHistoryGrid();
  }

  function renderPlayHistoryGrid() {
    const list = state.playHistory || [];
    els.colSecHistory.hidden = list.length === 0;
    if (list.length === 0) {
      els.colHistoryList.textContent = "";
      return;
    }
    renderTrackList(els.colHistoryList, list.slice(0, 6), "history", els.mainScroll);
  }

  function renderLikedAlbums() {
    const list = state.likedAlbums || [];
    els.likedAlbumsSection.hidden = list.length === 0;
    if (list.length === 0) {
      els.likedAlbumsGrid.textContent = "";
      return;
    }
    renderAlbumCards(els.likedAlbumsGrid, list);
  }

  function renderCollectionOverview() {
    els.colLikesBadge.textContent = formatTrackCount(state.likedTracks.length);
    els.btnColLikesPlay.disabled = state.likedTracks.length === 0;
    if (state.likedTracks.length > 0) {
      renderTrackList(els.colLikesPreview, state.likedTracks.slice(0, 8), "likes", els.mainScroll);
    } else {
      els.colLikesPreview.textContent = "";
    }
    renderLikedArtists();
    renderPlaylistsGrid();
    renderLikedAlbums();
    renderPlayHistoryGrid();
  }

  function renderCollectionView() {
    state.dirty.collection = false;
    renderCollectionOverview();
  }

  function openLikesDetail() {
    if (state.activeTab !== "collection" || state.showingEntity) {
      switchTab("collection", { keepDetail: true });
    }
    state.inLikesDetail = true;
    state.activePlaylist = null;
    els.collectionOverview.hidden = true;
    els.playlistDetailView.hidden = true;
    els.likesDetailView.hidden = false;
    els.mainScroll.scrollTop = 0;
    animateEnter(els.likesDetailView);
    renderLikes();
    maybeRefreshCollection();
  }

  function closeLikesDetail() {
    state.inLikesDetail = false;
    els.likesDetailView.hidden = true;
    els.collectionOverview.hidden = false;
    els.mainScroll.scrollTop = 0;
    animateEnter(els.collectionOverview);
    renderCollectionView();
  }

  function renderHome() {
    state.dirty.home = false;
    const data = state.homeData;
    els.homeLoading.hidden = !state.loadingHome;
    if ((state.loadingHome && !data) || !data) {
      els.homePersonalSection.hidden = true;
      els.homeChartSection.hidden = true;
      els.homeReleasesSection.hidden = true;
      els.homePlaylistsSection.hidden = true;
      return;
    }

    const personal = data.personal_playlists || [];
    els.homePersonalSection.hidden = personal.length === 0;
    if (personal.length > 0) {
      renderPlaylistCards(els.homePersonalGrid, personal);
    }

    const chart = data.chart || [];
    els.homeChartSection.hidden = chart.length === 0;
    if (chart.length > 0) {
      const limit = state.homeChartExpanded ? chart.length : Math.min(10, chart.length);
      const items = chart.slice(0, limit);
      const tracks = items.map((c) => c.track);
      els.btnHomeChartToggle.hidden = chart.length <= 10;
      els.btnHomeChartToggle.textContent = state.homeChartExpanded ? "Свернуть" : "Все " + chart.length;
      renderTrackList(els.homeChartGrid, tracks, "chart", els.mainScroll, { chartItems: items });
    }

    const releases = data.new_releases || [];
    els.homeReleasesSection.hidden = releases.length === 0;
    if (releases.length > 0) {
      renderAlbumCards(els.homeReleasesGrid, releases);
    }

    const playlists = data.new_playlists || [];
    els.homePlaylistsSection.hidden = playlists.length === 0;
    if (playlists.length > 0) {
      renderPlaylistCards(els.homePlaylistsGrid, playlists);
    }
  }

  function renderLikes() {
    state.dirty.likes = false;
    els.likesLoading.hidden = !state.loadingLikes;
    els.likesCountBadge.textContent = formatTrackCount(state.likedTracks.length);
    els.likesTotalTime.textContent = formatCollectionDuration(state.likedTracks);
    els.btnLikesClear.hidden = state.likedFilter.length === 0;

    if (state.loadingLikes) {
      els.likesListWrap.hidden = true;
      els.likesEmpty.hidden = true;
      return;
    }

    const filtered = getFilteredLikes();
    const isFiltered = state.likedFilter.trim().length > 0 || state.likedGenre !== "all";
    els.btnLikesPlay.disabled = filtered.length === 0;
    els.btnLikesShuffle.disabled = filtered.length === 0;

    if (filtered.length === 0) {
      els.likesEmpty.hidden = false;
      els.likesListWrap.hidden = true;
      if (state.likedTracks.length > 0 && isFiltered) {
        els.likesEmptyTitle.textContent = "Ничего не найдено";
        els.likesEmptyDesc.textContent = "Попробуйте изменить запрос или выбрать другой жанр.";
        els.btnLikesReset.hidden = false;
      } else {
        els.likesEmptyTitle.textContent = "Коллекция пуста";
        els.likesEmptyDesc.textContent = "Здесь появятся треки, которые вы отметили сердечком.";
        els.btnLikesReset.hidden = true;
      }
      return;
    }

    els.likesEmpty.hidden = true;
    els.likesListWrap.hidden = false;
    renderTrackList(els.likesTracks, filtered, "likes", els.mainScroll);
  }

  function renderArtistCards(container, list) {
    container.textContent = "";
    const frag = document.createDocumentFragment();
    list.forEach((art) => {
      const card = document.createElement("div");
      card.className = "artist-card";
      card.setAttribute("role", "listitem");
      card.tabIndex = 0;

      const avatar = document.createElement("div");
      avatar.className = "artist-card__avatar";
      if (art.cover_url) {
        const img = document.createElement("img");
        img.src = art.cover_url;
        img.alt = "";
        img.width = 200;
        img.height = 200;
        img.loading = "lazy";
        avatar.appendChild(img);
      } else {
        const init = document.createElement("span");
        init.className = "artist-card__initial";
        init.textContent = (art.name || "A").charAt(0).toUpperCase();
        avatar.appendChild(init);
      }

      const name = document.createElement("div");
      name.className = "artist-card__name";
      name.textContent = art.name;

      card.appendChild(avatar);
      card.appendChild(name);

      const openArt = () => {
        if (art.id) openArtistPage(art.id, art.name);
      };
      card.addEventListener("click", openArt);
      card.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          openArt();
        }
      });

      frag.appendChild(card);
    });
    container.appendChild(frag);
  }

  function formatAlbumMeta(alb) {
    const parts = [];
    if (alb.artists) parts.push(alb.artists);
    if (alb.year) parts.push(String(alb.year));
    if (alb.album_type === "single") parts.push("сингл");
    return parts.join(" · ");
  }

  function renderAlbumCards(container, list) {
    container.textContent = "";
    const frag = document.createDocumentFragment();
    list.forEach((alb) => {
      const card = document.createElement("div");
      card.className = "pl-card";
      card.setAttribute("role", "listitem");
      card.tabIndex = 0;

      const art = document.createElement("div");
      art.className = "pl-card__art";
      if (alb.cover_url) {
        const img = document.createElement("img");
        img.src = alb.cover_url;
        img.alt = "";
        img.width = 240;
        img.height = 240;
        img.loading = "lazy";
        art.appendChild(img);
      } else {
        const fb = document.createElement("div");
        fb.className = "cover-fallback";
        art.appendChild(fb);
      }

      const titleRow = document.createElement("div");
      titleRow.className = "pl-card__title-row";
      const title = document.createElement("div");
      title.className = "pl-card__title";
      title.textContent = alb.title;
      titleRow.appendChild(title);
      if (alb.explicit) {
        const exp = document.createElement("span");
        exp.className = "explicit-badge";
        exp.title = "Ненормативная лексика";
        exp.textContent = "E";
        titleRow.appendChild(exp);
      }

      const meta = document.createElement("div");
      meta.className = "pl-card__count num";
      if (alb.credits?.length) {
        renderCredits(meta, alb);
        const details = formatAlbumMeta({ ...alb, artists: "" });
        if (details) meta.append(" · " + details);
      } else meta.textContent = formatAlbumMeta(alb) || "Альбом";

      card.appendChild(art);
      card.appendChild(titleRow);
      card.appendChild(meta);

      const openAlb = () => {
        if (alb.id) openAlbumPage(alb.id, alb.title);
      };
      card.addEventListener("click", openAlb);
      card.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          openAlb();
        }
      });

      frag.appendChild(card);
    });
    container.appendChild(frag);
  }

  function showEntityShell(backLabel) {
    if (state.focusOpen) closeFocusOverlay();
    document.getElementById("releases-view").hidden = true;
    if (!state.showingEntity) {
      state.entityOriginTab = state.activeTab || "collection";
    }
    state.showingEntity = true;
    els.appView.classList.remove("is-wave-tab");
    els.tabWave.hidden = true;
    els.mainScroll.hidden = false;
    els.floatingDock.hidden = false;
    ["home", "collection", "search"].forEach((k) => {
      document.getElementById("tab-" + k).hidden = true;
    });
    els.viewEntity.hidden = false;
    els.entityBackLabel.textContent = backLabel || "Назад";
    els.mainScroll.scrollTop = 0;
  }

  function updateEntityBackLabel() {
    const len = state.entityHistory.length;
    if (len >= 2) {
      els.entityBackLabel.textContent = state.entityHistory[len - 2].label || "Назад";
    } else {
      const tabLabels = {
        wave: "Моя волна",
        home: "Тренды",
        collection: "Коллекция",
        search: "Поиск",
      };
      els.entityBackLabel.textContent = tabLabels[state.entityOriginTab] || "Назад";
    }
  }

  function openArtistPage(artistId, artistName, pushHistory = true) {
    if (!artistId) return;
    if (pushHistory) {
      const top = state.entityHistory[state.entityHistory.length - 1];
      if (!top || top.kind !== "artist" || top.id !== artistId) {
        state.entityHistory.push({ kind: "artist", id: artistId, label: artistName || "Исполнитель" });
      }
    }
    showEntityShell();
    updateEntityBackLabel();

    const cached = state.artistPageCache.get(artistId);
    if (cached) {
      renderArtistPage(cached.artist, cached.liked);
      return;
    }

    els.artistPageView.hidden = true;
    els.albumPageView.hidden = true;
    els.entityError.hidden = true;
    els.entityLoading.hidden = false;
    sendIpc({ cmd: "load_artist", artist_id: artistId });
  }

  function openAlbumPage(albumId, albumTitle, pushHistory = true) {
    if (!albumId) return;
    if (pushHistory) {
      const top = state.entityHistory[state.entityHistory.length - 1];
      if (!top || top.kind !== "album" || top.id !== albumId) {
        state.entityHistory.push({ kind: "album", id: albumId, label: albumTitle || "Альбом" });
      }
    }
    showEntityShell();
    updateEntityBackLabel();

    const cached = state.albumPageCache.get(albumId);
    if (cached) {
      renderAlbumPage(cached.album, cached.liked);
      return;
    }

    els.artistPageView.hidden = true;
    els.albumPageView.hidden = true;
    els.entityError.hidden = true;
    els.entityLoading.hidden = false;
    sendIpc({ cmd: "load_album", album_id: albumId });
  }

  function goBackFromEntity() {
    state.entityHistory.pop();
    if (state.entityHistory.length > 0) {
      const prev = state.entityHistory[state.entityHistory.length - 1];
      if (prev.kind === "artist") openArtistPage(prev.id, prev.label, false);
      else if (prev.kind === "releases") openReleases(prev.id, prev.name, false);
      else openAlbumPage(prev.id, prev.label, false);
      return;
    }
    const targetTab = state.entityOriginTab || "collection";
    state.showingEntity = false;
    els.viewEntity.hidden = true;
    state.activeTab = "";
    switchTab(targetTab, { keepDetail: true });
  }

  const discographies = new Map();
  function openReleases(id, name, push = true) {
    if (push) state.entityHistory.push({ kind: "releases", id, label: "Все релизы", name });
    showEntityShell();
    updateEntityBackLabel();
    els.entityLoading.hidden = els.entityError.hidden = els.artistPageView.hidden = els.albumPageView.hidden = true;
    document.getElementById("releases-view").hidden = false;
    document.getElementById("releases-title").textContent = "Все релизы · " + name;
    const grid = document.getElementById("releases-grid");
    const status = document.getElementById("releases-status");
    const retry = document.getElementById("releases-retry");
    retry.hidden = true;
    grid.replaceChildren();
    const albums = discographies.get(id);
    if (albums) {
      renderAlbumCards(grid, albums);
      status.textContent = albums.length ? "" : "У артиста пока нет доступных релизов.";
    } else {
      status.textContent = "Загружаем дискографию…";
      sendIpc({ cmd: "load_releases", artist_id: id });
    }
  }

  document.getElementById("artist-releases").onclick = () => {
    const artist = state.currentArtistPage?.artist;
    if (artist) openReleases(artist.id, artist.name);
  };
  document.getElementById("releases-retry").onclick = () => {
    const page = state.entityHistory.at(-1);
    if (page?.kind === "releases") openReleases(page.id, page.name, false);
  };

  function renderArtistPage(artist, liked) {
    state.currentArtistPage = { artist, liked };
    els.entityLoading.hidden = true;
    els.entityError.hidden = true;
    els.albumPageView.hidden = true;
    els.artistPageView.hidden = false;
    animateEnter(els.artistPageView);

    els.artistPageName.textContent = artist.name;
    els.artistHeroFallback.textContent = (artist.name || "A").charAt(0).toUpperCase();
    setArtImage(els.artistHeroAvatar, els.artistHeroFallback, artist.cover_url, 156);

    if (artist.likes_count) {
      els.artistPageLikes.hidden = false;
      els.artistPageLikes.textContent = Number(artist.likes_count).toLocaleString("ru-RU") + " нравится";
    } else {
      els.artistPageLikes.hidden = true;
    }
    for (const [id, count, label] of [
      ["artist-listeners", artist.monthly_listeners, "слушателей за месяц"],
      ["artist-plays", artist.play_count, "прослушиваний"],
    ]) {
      const pill = document.getElementById(id);
      pill.hidden = !Number.isFinite(count);
      pill.textContent = pill.hidden ? "" : count.toLocaleString("ru-RU") + " " + label;
    }
    els.btnArtistLike.classList.toggle("is-liked", Boolean(liked));
    els.btnArtistLike.setAttribute("aria-pressed", liked ? "true" : "false");
    els.btnArtistPlayPopular.disabled = (artist.popular_tracks || []).length === 0;

    const tracks = artist.popular_tracks || [];
    els.artistTracksSection.hidden = tracks.length === 0;
    if (tracks.length > 0) {
      renderTrackList(els.artistPopularTracks, tracks, "artist", els.mainScroll);
    }

    const albums = artist.albums || [];
    els.artistAlbumsSection.hidden = albums.length === 0;
    if (albums.length > 0) renderAlbumCards(els.artistAlbumsGrid, albums);

    const comps = artist.compilations || [];
    els.artistCompilationsSection.hidden = comps.length === 0;
    if (comps.length > 0) renderAlbumCards(els.artistCompilationsGrid, comps);

    const similar = artist.similar_artists || [];
    els.artistSimilarSection.hidden = similar.length === 0;
    if (similar.length > 0) renderArtistCards(els.artistSimilarGrid, similar);
  }

  function renderAlbumPage(album, liked) {
    const isLiked = typeof liked === "boolean" ? liked : state.likedAlbumIds.has(String(album.id));
    state.currentAlbumPage = { album, liked: isLiked };
    els.entityLoading.hidden = true;
    els.entityError.hidden = true;
    els.artistPageView.hidden = true;
    els.albumPageView.hidden = false;
    animateEnter(els.albumPageView);

    els.albumPageKind.textContent = album.album_type === "single" ? "Сингл" : "Альбом";
    els.albumPageTitle.textContent = album.title;
    els.albumExplicitBadge.hidden = !album.explicit;
    setArtImage(els.albumHeroArt, els.albumHeroFallback, album.cover_url, 156);
    els.btnAlbumLike.classList.toggle("is-liked", isLiked);
    els.btnAlbumLike.setAttribute("aria-pressed", isLiked ? "true" : "false");

    if (album.artists) {
      els.btnAlbumArtistLink.hidden = false;
      renderCredits(els.btnAlbumArtistLink, album);
    } else {
      els.btnAlbumArtistLink.hidden = true;
    }

    const metaParts = [];
    if (album.year) metaParts.push(String(album.year));
    const genreName = getGenreDisplay(album.genre);
    if (genreName) metaParts.push(genreName);
    if (metaParts.length > 0) {
      els.albumPageMeta.hidden = false;
      els.albumPageMeta.textContent = metaParts.join(" · ");
    } else {
      els.albumPageMeta.hidden = true;
    }

    const tracks = album.tracks || [];
    els.albumPageTime.textContent = formatTrackCount(tracks.length) + " · " + formatCollectionDuration(tracks);
    els.btnAlbumPlay.disabled = tracks.length === 0;
    els.btnAlbumShuffle.disabled = tracks.length === 0;
    const label = document.getElementById("release-label");
    label.hidden = !album.labels?.length;
    label.textContent = label.hidden ? "" : (album.labels.length === 1 ? "Лейбл · " : "Лейблы · ") + album.labels.join(", ");
    els.albumTracksWrap.hidden = tracks.length === 0;
    if (tracks.length > 0) {
      renderTrackList(els.albumTracks, tracks, "album", els.mainScroll);
    }
  }

  function renderLikedArtists() {
    const list = state.likedArtists || [];
    els.likedArtistsSection.hidden = list.length === 0;
    if (list.length === 0) {
      els.likedArtistsGrid.textContent = "";
      return;
    }
    renderArtistCards(els.likedArtistsGrid, list);
  }

  function isOwnedPlaylist(pl) {
    if (!pl) return false;
    if (!pl.owner_uid || !state.account || !state.account.uid) return true;
    return Number(pl.owner_uid) === Number(state.account.uid);
  }

  function renderPlaylistCards(container, list, opts = {}) {
    container.textContent = "";
    const frag = document.createDocumentFragment();
    if (opts.prependEl) {
      frag.appendChild(opts.prependEl);
    }
    list.forEach((pl) => {
      const card = document.createElement("div");
      card.className = "pl-card";
      card.setAttribute("role", "listitem");
      card.tabIndex = 0;

      const art = document.createElement("div");
      art.className = "pl-card__art";
      if (pl.cover_url) {
        const img = document.createElement("img");
        img.src = pl.cover_url;
        img.alt = "";
        img.width = 240;
        img.height = 240;
        img.loading = "lazy";
        art.appendChild(img);
      } else {
        const fb = document.createElement("div");
        fb.className = "cover-fallback";
        art.appendChild(fb);
      }

      const fab = document.createElement("button");
      fab.type = "button";
      fab.className = "pl-card__fab";
      fab.setAttribute("aria-label", "Слушать плейлист " + pl.title);
      fab.appendChild(createSvgIcon("play"));
      fab.addEventListener("click", (e) => {
        e.stopPropagation();
        openPlaylistFromAnyTab(pl, true);
      });
      art.appendChild(fab);

      const title = document.createElement("div");
      title.className = "pl-card__title";
      title.textContent = pl.title;

      const count = document.createElement("div");
      count.className = "pl-card__count num";
      count.textContent = formatTrackCount(pl.track_count);

      card.appendChild(art);
      card.appendChild(title);
      card.appendChild(count);

      const openPl = () => openPlaylistFromAnyTab(pl, false);
      card.addEventListener("click", openPl);
      card.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          openPl();
        }
      });

      frag.appendChild(card);
    });
    container.appendChild(frag);
  }

  function openPlaylistFromAnyTab(pl, autoplay) {
    if (state.activeTab !== "collection" || state.showingEntity) {
      switchTab("collection", { keepDetail: true });
    }
    state.inLikesDetail = false;
    state.activePlaylist = pl;
    state.playlistTracks = [];
    state.playlistFilter = "";
    state.playlistGenre = "all";
    els.playlistFilter.value = "";
    state.loadingPlaylist = true;
    openPlaylistDetail(pl);
    sendIpc({
      cmd: autoplay ? "play_playlist" : "load_playlist",
      kind: pl.kind,
      owner_uid: pl.owner_uid || null,
    });
  }

  function renderPlaylistsGrid() {
    els.playlistsEmpty.hidden = state.playlists.length > 0;
    renderPlaylistCards(els.playlistsGrid, state.playlists);
    renderLikedArtists();
  }

  function renderPlaylistGenreChips() {
    state.playlistGenre = buildGenreChipsInto(
      els.playlistGenreChips,
      state.playlistTracks,
      state.playlistGenre
    );
  }

  function getFilteredPlaylistTracks() {
    return filterTrackList(state.playlistTracks, state.playlistFilter, state.playlistGenre);
  }

  function openPlaylistDetail(pl) {
    els.collectionOverview.hidden = true;
    els.likesDetailView.hidden = true;
    els.playlistDetailView.hidden = false;
    animateEnter(els.playlistDetailView);
    els.playlistDetailTitle.textContent = pl.title;
    const owned = isOwnedPlaylist(pl);
    els.btnPlaylistRename.hidden = !owned;
    els.btnPlaylistDelete.hidden = !owned;
    setArtImage(els.playlistDetailArt, els.playlistDetailFallback, pl.cover_url, 156);
    renderPlaylistGenreChips();
    renderPlaylistDetail();
  }

  function closePlaylistDetail() {
    state.activePlaylist = null;
    els.playlistDetailView.hidden = true;
    els.collectionOverview.hidden = false;
    els.mainScroll.scrollTop = 0;
    animateEnter(els.collectionOverview);
    renderCollectionView();
  }

  function renderPlaylistDetail() {
    state.dirty.playlist = false;
    els.playlistLoading.hidden = !state.loadingPlaylist;
    const countVal = state.loadingPlaylist && state.activePlaylist
      ? state.activePlaylist.track_count
      : state.playlistTracks.length;
    els.playlistDetailCount.textContent = formatTrackCount(countVal);
    els.playlistDetailTime.textContent = formatCollectionDuration(state.playlistTracks);
    els.btnPlaylistClear.hidden = state.playlistFilter.length === 0;

    if (state.loadingPlaylist) {
      els.playlistListWrap.hidden = true;
      els.playlistEmpty.hidden = true;
      return;
    }

    const filtered = getFilteredPlaylistTracks();
    const isFiltered = state.playlistFilter.trim().length > 0 || state.playlistGenre !== "all";
    els.btnPlaylistPlayAll.disabled = filtered.length === 0;
    els.btnPlaylistShuffle.disabled = filtered.length === 0;

    if (filtered.length === 0) {
      els.playlistEmpty.hidden = false;
      els.playlistListWrap.hidden = true;
      if (state.playlistTracks.length > 0 && isFiltered) {
        els.playlistEmptyTitle.textContent = "Ничего не найдено";
        els.playlistEmptyDesc.textContent = "Попробуйте изменить запрос или выбрать другой жанр.";
        els.btnPlaylistReset.hidden = false;
      } else {
        els.playlistEmptyTitle.textContent = "В плейлисте нет треков";
        els.playlistEmptyDesc.textContent = "Добавьте треки через кнопку ··· в любом списке.";
        els.btnPlaylistReset.hidden = true;
      }
      return;
    }

    els.playlistEmpty.hidden = true;
    els.playlistListWrap.hidden = false;
    const playlistIndexMap = new WeakMap();
    if (isOwnedPlaylist(state.activePlaylist)) {
      state.playlistTracks.forEach((tr, i) => playlistIndexMap.set(tr, i));
    }
    renderTrackList(els.playlistTracks, filtered, "playlist", els.mainScroll, { playlistIndexMap });
  }

  const HISTORY_STORAGE_KEY = "yamrust_search_history_v1";
  const DEFAULT_STATIONS = [
    { id: "genre:rap", name: "Рэп и хип-хоп", category: "Жанры", cover_url: null },
    { id: "genre:electronics", name: "Электроника", category: "Жанры", cover_url: null },
    { id: "genre:rock", name: "Рок", category: "Жанры", cover_url: null },
    { id: "genre:pop", name: "Поп", category: "Жанры", cover_url: null },
    { id: "genre:indie", name: "Инди", category: "Жанры", cover_url: null },
    { id: "mood:energetic", name: "Бодрое", category: "Настроения", cover_url: null },
    { id: "mood:calm", name: "Спокойное", category: "Настроения", cover_url: null },
    { id: "mood:sad", name: "Грустное", category: "Настроения", cover_url: null },
    { id: "activity:workout", name: "Тренировка", category: "Занятия", cover_url: null },
    { id: "activity:work-background", name: "Фон для дел", category: "Занятия", cover_url: null },
  ];

  function loadSearchHistory() {
    try {
      const raw = localStorage.getItem(HISTORY_STORAGE_KEY);
      const parsed = raw ? JSON.parse(raw) : [];
      state.searchHistory = Array.isArray(parsed) ? parsed.slice(0, 12) : [];
    } catch {
      state.searchHistory = [];
    }
  }

  function saveSearchHistory() {
    try {
      localStorage.setItem(HISTORY_STORAGE_KEY, JSON.stringify(state.searchHistory));
    } catch {
      // Ignore storage quota errors
    }
  }

  function pushSearchHistory(query) {
    const q = query.trim();
    if (!q) return;
    state.searchHistory = [q, ...state.searchHistory.filter((item) => item.toLowerCase() !== q.toLowerCase())].slice(0, 12);
    saveSearchHistory();
  }

  function performCatalogSearch(query) {
    const q = (query || "").trim();
    if (!q) return;
    els.searchInput.value = q;
    pushSearchHistory(q);
    state.searchCategory = "top";
    state.loadingSearch = true;
    renderSearch();
    sendIpc({ cmd: "search", query: q });
  }

  const STATION_CATEGORY_LABELS = {
    genre: "Жанр",
    genres: "Жанры",
    mood: "Настроение",
    moods: "Настроения",
    activity: "Занятия",
    activities: "Занятия",
    epoch: "Эпоха",
    epochs: "Эпохи",
    editorial: "Подборка",
    local: "Волна",
    all: "Волна",
  };

  function renderSearchStations() {
    const list = state.stations.length > 0 ? state.stations : DEFAULT_STATIONS;
    els.searchStationsGrid.textContent = "";
    const frag = document.createDocumentFragment();
    list.forEach((st, idx) => {
      const card = document.createElement("div");
      card.className = "station-card";
      card.setAttribute("role", "listitem");
      card.tabIndex = 0;

      const art = document.createElement("div");
      art.className = "station-card__art station-card__art--t" + (idx % 6);
      if (st.cover_url) {
        const img = document.createElement("img");
        img.src = st.cover_url;
        img.alt = "";
        img.width = 180;
        img.height = 180;
        img.loading = "lazy";
        art.appendChild(img);
      } else {
        const icon = document.createElementNS("http://www.w3.org/2000/svg", "svg");
        icon.setAttribute("viewBox", "0 0 24 24");
        icon.setAttribute("width", "32");
        icon.setAttribute("height", "32");
        icon.setAttribute("fill", "none");
        icon.setAttribute("stroke", "currentColor");
        icon.setAttribute("stroke-width", "1.7");
        icon.setAttribute("stroke-linecap", "round");
        icon.setAttribute("stroke-linejoin", "round");
        const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
        path.setAttribute("d", "M2 12h3l2.5-6 4 12 3.5-8 2.5 4H22");
        icon.appendChild(path);
        art.appendChild(icon);
      }

      const title = document.createElement("div");
      title.className = "station-card__title";
      title.textContent = st.name;

      const cat = document.createElement("div");
      cat.className = "station-card__cat";
      const rawCat = String(st.category || "").toLowerCase().trim();
      cat.textContent = STATION_CATEGORY_LABELS[rawCat] || st.category || "Волна";

      card.appendChild(art);
      card.appendChild(title);
      card.appendChild(cat);

      const startSt = () => {
        state.activeStreamKey = "station:" + st.id;
        sendIpc({ cmd: "play_station", station_id: st.id });
        switchTab("wave");
      };
      card.addEventListener("click", startSt);
      card.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          startSt();
        }
      });

      frag.appendChild(card);
    });
    els.searchStationsGrid.appendChild(frag);
  }

  function renderSearchHistoryList() {
    const items = state.searchHistory;
    els.searchHistoryList.textContent = "";
    els.searchHistoryEmpty.hidden = items.length > 0;
    els.btnSearchClearHistory.hidden = items.length === 0;
    if (items.length === 0) return;

    const frag = document.createDocumentFragment();
    items.forEach((q) => {
      const row = document.createElement("div");
      row.className = "history-item";
      row.setAttribute("role", "listitem");
      row.tabIndex = 0;

      const left = document.createElement("div");
      left.className = "history-item__query";
      const txt = document.createElement("span");
      txt.className = "history-item__text";
      txt.textContent = q;
      left.appendChild(txt);

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "icon-btn icon-btn--xs";
      delBtn.setAttribute("aria-label", "Удалить из истории");
      const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
      svg.setAttribute("viewBox", "0 0 24 24");
      svg.setAttribute("width", "14");
      svg.setAttribute("height", "14");
      svg.setAttribute("fill", "none");
      svg.setAttribute("stroke", "currentColor");
      svg.setAttribute("stroke-width", "2.2");
      svg.setAttribute("stroke-linecap", "round");
      const l1 = document.createElementNS("http://www.w3.org/2000/svg", "line");
      l1.setAttribute("x1", "18"); l1.setAttribute("y1", "6"); l1.setAttribute("x2", "6"); l1.setAttribute("y2", "18");
      const l2 = document.createElementNS("http://www.w3.org/2000/svg", "line");
      l2.setAttribute("x1", "6"); l2.setAttribute("y1", "6"); l2.setAttribute("x2", "18"); l2.setAttribute("y2", "18");
      svg.appendChild(l1);
      svg.appendChild(l2);
      delBtn.appendChild(svg);
      delBtn.addEventListener("click", (e) => {
        e.stopPropagation();
        state.searchHistory = state.searchHistory.filter((item) => item !== q);
        saveSearchHistory();
        renderSearchHistoryList();
      });

      row.appendChild(left);
      row.appendChild(delBtn);

      row.addEventListener("click", () => performCatalogSearch(q));
      row.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          performCatalogSearch(q);
        }
      });

      frag.appendChild(row);
    });
    els.searchHistoryList.appendChild(frag);
  }

  function renderBestMatchCard(data) {
    els.searchBestCard.textContent = "";
    els.searchBestWave.hidden = true;
    els.btnSearchBestLike.hidden = true;
    els.searchBestRow.hidden = true;
    if (state.searchCategory !== "top") return;

    const artWrap = document.createElement("div");
    artWrap.className = "search-best-card__art";
    const meta = document.createElement("div");
    meta.className = "search-best-card__meta";
    const title = document.createElement("div");
    title.className = "search-best-card__title";
    const sub = document.createElement("div");
    sub.className = "search-best-card__sub";

    let clickFn = null;
    if (data.best_artist) {
      const a = data.best_artist;
      artWrap.classList.add("search-best-card__art--round");
      if (a.cover_url) setArtImage(artWrap, null, a.cover_url, 72);
      else artWrap.textContent = (a.name || "A").charAt(0).toUpperCase();
      title.textContent = a.name;
      sub.textContent = data.best_artist_likes
        ? "Исполнитель · " + Number(data.best_artist_likes).toLocaleString("ru-RU") + " нравится"
        : "Исполнитель";
      clickFn = () => openArtistPage(a.id, a.name);

      const isArtLiked = (state.likedArtists || []).some((la) => String(la.id) === String(a.id));
      els.btnSearchBestLike.hidden = false;
      els.btnSearchBestLike.classList.toggle("is-liked", isArtLiked);
      els.btnSearchBestLike.setAttribute("aria-pressed", isArtLiked ? "true" : "false");
      els.btnSearchBestLike.onclick = (e) => {
        e.stopPropagation();
        sendIpc({ cmd: "toggle_like_artist", artist_id: a.id });
      };

      els.searchBestWave.hidden = false;
      els.searchBestWaveName.textContent = a.name;
      els.searchBestWave.onclick = () => sendIpc({ cmd: "play_artist_wave", artist_id: a.id });
    } else if (data.best_track) {
      const t = data.best_track;
      if (t.cover_sm) setArtImage(artWrap, null, t.cover_sm, 72);
      title.textContent = t.title;
      sub.textContent = "Трек · " + t.artists;
      clickFn = () => sendIpc({ cmd: "play_queue", tracks: [t], index: 0, source: "search" });
    } else if (data.best_album) {
      const alb = data.best_album;
      if (alb.cover_url) setArtImage(artWrap, null, alb.cover_url, 72);
      title.textContent = alb.title;
      sub.textContent = "Альбом · " + (alb.artists || "");
      clickFn = () => openAlbumPage(alb.id, alb.title);
    } else if (data.best_playlist) {
      const pl = data.best_playlist;
      if (pl.cover_url) setArtImage(artWrap, null, pl.cover_url, 72);
      title.textContent = pl.title;
      sub.textContent = "Плейлист · " + formatTrackCount(pl.track_count);
      clickFn = () => openPlaylistFromAnyTab(pl, false);
    } else {
      return;
    }

    const chev = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    chev.setAttribute("class", "search-best-card__chevron");
    chev.setAttribute("viewBox", "0 0 24 24");
    chev.setAttribute("width", "18");
    chev.setAttribute("height", "18");
    chev.setAttribute("fill", "none");
    chev.setAttribute("stroke", "currentColor");
    chev.setAttribute("stroke-width", "2");
    chev.setAttribute("stroke-linecap", "round");
    chev.setAttribute("stroke-linejoin", "round");
    chev.setAttribute("aria-hidden", "true");
    const cp = document.createElementNS("http://www.w3.org/2000/svg", "polyline");
    cp.setAttribute("points", "9 18 15 12 9 6");
    chev.appendChild(cp);

    meta.appendChild(title);
    meta.appendChild(sub);
    els.searchBestCard.appendChild(artWrap);
    els.searchBestCard.appendChild(meta);
    els.searchBestCard.appendChild(chev);
    els.searchBestCard.onclick = clickFn;
    els.searchBestRow.hidden = false;
  }

  function renderSearch() {
    state.dirty.search = false;
    els.btnSearchClear.hidden = els.searchInput.value.length === 0;
    els.searchLoading.hidden = !state.loadingSearch;

    if (state.loadingSearch) {
      els.searchLanding.hidden = true;
      els.searchResultsView.hidden = true;
      return;
    }

    const data = state.searchData;
    if (!data) {
      els.searchResultsView.hidden = true;
      els.searchLanding.hidden = false;
      const isPop = state.searchLandingTab === "popular";
      els.btnSearchPopular.classList.toggle("is-active", isPop);
      els.btnSearchPopular.setAttribute("aria-selected", isPop ? "true" : "false");
      els.btnSearchHistory.classList.toggle("is-active", !isPop);
      els.btnSearchHistory.setAttribute("aria-selected", !isPop ? "true" : "false");
      els.searchPopularPane.hidden = !isPop;
      els.searchHistoryPane.hidden = isPop;
      if (isPop) {
        renderSearchStations();
        const featured = (state.homeData && state.homeData.new_playlists) || [];
        els.searchFeaturedSection.hidden = featured.length === 0;
        if (featured.length > 0) {
          renderPlaylistCards(els.searchFeaturedGrid, featured.slice(0, 10));
        }
      } else {
        renderSearchHistoryList();
      }
      return;
    }

    els.searchLanding.hidden = true;
    els.searchResultsView.hidden = false;

    const cats = [
      { key: "top", label: "Топ", show: true },
      { key: "artists", label: "Исполнители", show: (data.artists || []).length > 0 },
      { key: "tracks", label: "Треки", show: (data.tracks || []).length > 0 },
      { key: "albums", label: "Альбомы", show: (data.albums || []).length > 0 },
      { key: "playlists", label: "Плейлисты", show: (data.playlists || []).length > 0 },
    ].filter((c) => c.show);

    if (!cats.some((c) => c.key === state.searchCategory)) {
      state.searchCategory = "top";
    }

    els.searchCatChips.textContent = "";
    cats.forEach((c) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "tag-chip" + (state.searchCategory === c.key ? " is-active" : "");
      btn.textContent = c.label;
      btn.addEventListener("click", () => {
        state.searchCategory = c.key;
        renderSearch();
      });
      els.searchCatChips.appendChild(btn);
    });

    const cat = state.searchCategory;
    const tracks = data.tracks || [];
    const artists = data.artists || [];
    const albums = data.albums || [];
    const playlists = data.playlists || [];
    const totalAny = tracks.length + artists.length + albums.length + playlists.length + (data.best_artist || data.best_track || data.best_album || data.best_playlist ? 1 : 0);

    els.searchNoMatch.hidden = totalAny > 0;
    renderBestMatchCard(data);

    const showTracks = (cat === "top" || cat === "tracks") && tracks.length > 0;
    els.searchTracksSection.hidden = !showTracks;
    if (showTracks) {
      const isTop = cat === "top";
      els.searchTracks.classList.toggle("tracks-grid-2col", isTop);
      const slice = isTop ? tracks.slice(0, 8) : tracks;
      els.btnSearchAllTracks.hidden = !(isTop && tracks.length > 8);
      renderTrackList(els.searchTracks, slice, "search", els.mainScroll);
    }

    const showArtists = (cat === "top" || cat === "artists") && artists.length > 0;
    els.searchArtistsSection.hidden = !showArtists;
    if (showArtists) {
      renderArtistCards(els.searchArtistsGrid, cat === "top" ? artists.slice(0, 5) : artists);
    }

    const showAlbums = (cat === "top" || cat === "albums") && albums.length > 0;
    els.searchAlbumsSection.hidden = !showAlbums;
    if (showAlbums) {
      renderAlbumCards(els.searchAlbumsGrid, cat === "top" ? albums.slice(0, 4) : albums);
    }

    const showPlaylists = (cat === "top" || cat === "playlists") && playlists.length > 0;
    els.searchPlaylistsSection.hidden = !showPlaylists;
    if (showPlaylists) {
      renderPlaylistCards(els.searchPlaylistsGrid, cat === "top" ? playlists.slice(0, 4) : playlists);
    }
  }

  function setArtImage(container, fallbackEl, url, size) {
    const prev = container.querySelector("img");
    if (url) {
      const img = prev || document.createElement("img");
      img.src = url;
      img.alt = "";
      img.width = size;
      img.height = size;
      if (!prev) container.prepend(img);
      if (fallbackEl) fallbackEl.hidden = true;
    } else {
      if (prev) prev.remove();
      if (fallbackEl) fallbackEl.hidden = false;
    }
  }

  function applyArtistBackdrop(url) {
    if (url) {
      setArtImage(els.waveArtistBackdrop, null, url, 260);
      els.waveArtistBackdrop.hidden = false;
      els.waveVisual.classList.add("has-artist");
    } else {
      els.waveVisual.classList.remove("has-artist");
      els.waveArtistBackdrop.hidden = true;
      setArtImage(els.waveArtistBackdrop, null, null, 260);
    }
  }

  function updateWaveSubline() {
    document.getElementById("start-my-wave").hidden = !state.queueSource || state.queueSource === "wave";
    const moodNames = {
      all: "Поток «Моя волна»",
      active: "Волна · Бодрое",
      fun: "Волна · Весёлое",
      calm: "Волна · Спокойное",
      sad: "Волна · Грустное",
    };
    const divNames = {
      favorite: "Любимое",
      discover: "Незнакомое",
      popular: "Популярное",
    };
    let prefix = "";
    if (state.queueSource && state.queueSource.startsWith("track:")) {
      prefix = "Волна по треку";
    } else {
      const parts = [moodNames[state.activeMood] || "Поток «Моя волна»"];
      if (divNames[state.activeWaveDiversity]) parts.push(divNames[state.activeWaveDiversity]);
      if (state.activeWaveLanguage === "russian") parts.push("Русский");
      else if (state.activeWaveLanguage === "not-russian") parts.push("Иностранный");
      prefix = parts.join(" · ");
    }
    if (state.queueSource && !isRadio()) prefix = formatQueueSource(state.queueSource);
    if (!state.currentTrack) {
      els.waveSubline.hidden = true;
      return;
    }
    els.waveSubline.hidden = false;
    if (state.isLoadingTrack) {
      els.waveSubline.textContent = `${prefix} · Загрузка трека…`;
    } else {
      els.waveSubline.textContent = prefix;
    }
  }

  function syncNowPlayingLikeButtons() {
    const tr = state.currentTrack;
    const liked = Boolean(tr && state.likedIds.has(tr.id));
    [els.btnWaveLike, els.btnDockLike, els.btnFocusLike].forEach((b) => {
      b.disabled = !tr;
      b.classList.toggle("is-liked", liked);
      b.setAttribute("aria-pressed", liked ? "true" : "false");
    });
  }

  function renderNowPlaying(opts = {}) {
    const tr = state.currentTrack;

    if (!tr) {
      state.lastRenderedTrackId = null;
      els.tabWave.classList.remove("has-track");
      els.waveHeading.textContent = "Моя волна";
      els.waveCover.classList.remove("is-clickable");
      applyArtistBackdrop(null);
      setArtImage(els.waveCover, els.waveCoverFallback, null, 214);
      setArtImage(els.dockThumb, els.dockCoverFallback, null, 48);
      setArtImage(els.focusCover, els.focusCoverFallback, null, 360);
      els.waveHeroTitle.textContent = "Поток готов к запуску";
      els.waveExplicitBadge.hidden = true;
      els.waveHeroArtist.hidden = false;
      els.waveHeroArtist.textContent = "Нажмите на кнопку воспроизведения";
      els.btnWaveDislike.disabled = true;
      els.btnWaveMore.disabled = true;
      els.btnWaveInfo.disabled = true;
      els.btnWaveInfo.setAttribute("aria-expanded", "false");
      els.waveInfoPopover.hidden = true;

      els.dockTitle.textContent = "Ничего не играет";
      els.dockArtist.textContent = "Выберите трек";
      els.btnDockDislike.disabled = true;
      els.btnDockMore.disabled = true;
      els.focusTitle.textContent = "Ничего не играет";
      els.focusExplicitBadge.hidden = true;
      els.btnFocusArtist.textContent = "Выберите трек";
      syncNowPlayingLikeButtons();
      updateWaveSubline();
      updatePlaybackControlsUi();
      if (state.focusOpen) {
        if (state.focusTab === "queue") renderFocusQueue();
        else renderFocusLyrics();
      }
      return;
    }

    const trackChanged = !state.lastRenderedTrackId || state.lastRenderedTrackId !== tr.id;
    state.lastRenderedTrackId = tr.id;

    if (tr.id !== state.lastRecordedTrackId) {
      state.lastRecordedTrackId = tr.id;
      recordTrackPlayHistory(tr);
    }

    const coverLg = tr.cover_lg || tr.cover_sm;
    els.tabWave.classList.add("has-track");
    renderCredits(els.waveHeading, tr);
    els.waveCover.classList.toggle("is-clickable", Boolean(tr.album_id));

    if (trackChanged || opts.artistVisualUpdated) {
      const artistCover =
        tr.artist_cover || (tr.artist_id ? state.artistCoverCache.get(tr.artist_id) : null) || null;
      applyArtistBackdrop(artistCover);
    }

    if (trackChanged) {
      setArtImage(els.waveCover, els.waveCoverFallback, coverLg, 214);
      setArtImage(els.dockThumb, els.dockCoverFallback, tr.cover_sm, 48);
      setArtImage(els.focusCover, els.focusCoverFallback, coverLg, 360);
      extractCoverPalette(tr.cover_sm || coverLg);

      triggerTrackSwap([
        els.waveCover,
        els.waveHeading,
        els.waveHeroTitle.closest(".wave-track-capsule__meta"),
        els.dockThumb,
        els.dockTitle.closest(".dock__meta"),
        state.focusOpen ? els.focusCover : null,
        state.focusOpen ? els.focusTitle.closest(".focus-meta") : null,
      ]);
    }

    els.waveHeroTitle.textContent = tr.title;
    els.waveExplicitBadge.hidden = !tr.explicit;
    const subAlbum = tr.album && tr.album !== tr.title ? tr.album : "";
    els.waveHeroArtist.hidden = !subAlbum;
    els.waveHeroArtist.textContent = subAlbum;

    els.btnWaveDislike.disabled = false;
    els.btnWaveMore.disabled = false;
    els.btnWaveInfo.disabled = false;
    els.btnOpenAlbum.hidden = !tr.album_id;
    els.infoTrackTitle.textContent = tr.title + (tr.explicit ? " [E]" : "");
    renderCredits(els.infoTrackArtist, tr);
    const metaParts = [];
    if (tr.album) metaParts.push("Альбом: " + tr.album);
    metaParts.push("Длительность: " + formatTime(tr.duration_secs));
    els.infoTrackMeta.textContent = metaParts.join(" · ");

    els.dockTitle.textContent = tr.title;
    renderCredits(els.dockArtist, tr);
    els.btnDockDislike.disabled = false;
    els.btnDockMore.disabled = false;
    els.focusTitle.textContent = tr.title;
    els.focusExplicitBadge.hidden = !tr.explicit;
    renderCredits(els.btnFocusArtist, tr);

    syncNowPlayingLikeButtons();

    const total = Math.max(1, tr.duration_secs || 0);
    els.seekRange.max = String(total);
    els.waveSeekRange.max = String(total);
    els.focusSeekRange.max = String(total);
    const totalStr = formatTime(total);
    els.timeTotal.textContent = totalStr;
    els.waveTimeTotal.textContent = totalStr;
    els.focusTimeTotal.textContent = totalStr;
    updateWaveSubline();
    updatePlaybackControlsUi();
    if (state.focusOpen && trackChanged) {
      if (state.focusTab === "queue") renderFocusQueue();
      else ensureFocusLyricsLoaded();
    } else if (state.inlineWaveLyrics && trackChanged) {
      ensureFocusLyricsLoaded();
    }
    if (trackChanged) {
      syncInlineWaveLyric(null);
    }
  }

  function updatePlaybackControlsUi() {
    const total = Math.max(1, state.currentTrack ? state.currentTrack.duration_secs : 1);
    const pos = Math.min(total, Math.max(0, state.positionSecs));
    const timeStr = formatTime(pos);

    els.timeCurrent.textContent = timeStr;
    els.waveTimeCurrent.textContent = timeStr;
    els.focusTimeCurrent.textContent = timeStr;

    if (!state.isSeeking) {
      els.seekRange.value = String(pos);
      els.waveSeekRange.value = String(pos);
      els.focusSeekRange.value = String(pos);
    }

    const ratio = Math.min(1, Math.max(0, pos / total)).toFixed(4);
    els.progressFill.style.setProperty("--progress", ratio);
    els.waveProgressFill.style.setProperty("--progress", ratio);
    els.focusProgressFill.style.setProperty("--progress", ratio);

    syncScope();
    const playing = state.isLoaded && !state.isPaused;
    els.focusOverlay.classList.toggle("is-paused", !playing);
    [els.btnPlay, els.btnWavePlay, els.btnFocusPlay].forEach((btn) => {
      btn.classList.toggle("is-playing", playing);
      btn.classList.toggle("is-loading", state.isLoadingTrack);
    });
    els.progressBars.forEach((bar) => {
      bar.classList.toggle("is-loading", state.isLoadingTrack);
    });

    const playLabel = playing ? "Пауза" : "Воспроизведение";
    els.btnPlay.setAttribute("aria-label", playLabel);
    els.btnWavePlay.setAttribute("aria-label", playLabel);
    els.btnFocusPlay.setAttribute("aria-label", playLabel);

    const shouldRunLyricsRaf =
      playing &&
      ((state.focusOpen && state.focusTab === "lyrics") ||
        (state.inlineWaveLyrics && state.activeTab === "wave" && !state.focusOpen));

    if ((state.focusOpen && state.focusTab === "lyrics") || state.inlineWaveLyrics) {
      syncActiveLyricLine(pos);
    }
    if (shouldRunLyricsRaf) startLyricsRaf();
    else stopLyricsRaf();
  }

  function updateVolumeUi() {
    syncScope();
    const vol = Math.min(1, Math.max(0, state.volume));
    els.volumeRange.value = String(vol);
    els.waveVolumeRange.value = String(vol);
    els.volumeFill.style.setProperty("--progress", vol.toFixed(2));
    els.waveVolumeFill.style.setProperty("--progress", vol.toFixed(2));
    const muted = vol === 0;
    els.btnWaveMute.classList.toggle("is-active", muted);
  }

  function updateModesUi() {
    [els.btnShuffle, els.btnFocusShuffle].forEach((b) => {
      b.classList.toggle("is-active", state.shuffle);
      b.setAttribute("aria-pressed", state.shuffle ? "true" : "false");
    });
    const repeatLabels = {
      off: "Повтор: выключен",
      all: "Повтор: вся очередь",
      one: "Повтор: один трек",
    };
    const rLabel = repeatLabels[state.repeat] || "Повтор";
    [els.btnRepeat, els.btnFocusRepeat].forEach((b) => {
      b.dataset.repeat = state.repeat;
      b.classList.toggle("is-active", state.repeat !== "off");
      b.setAttribute("aria-label", rLabel);
    });
  }

  function setAuthStatus(msg, isError = false) {
    els.authStatus.textContent = msg || "";
    els.authStatus.classList.toggle("is-error", Boolean(isError && msg));
  }

  // Event Bindings
  function setBrowserPending(pending) {
    els.btnOAuth.setAttribute("aria-busy", String(pending));
    els.btnOAuth.querySelector("span").textContent = pending ? "Отменить вход" : "Войти через Яндекс";
  }
  els.btnOAuth.addEventListener("click", () => {
    const cancel = els.btnOAuth.getAttribute("aria-busy") === "true";
    setBrowserPending(!cancel);
    setAuthStatus(cancel ? "" : "Завершите вход в браузере. YamRust откроется автоматически.", false);
    sendIpc({ cmd: cancel ? "cancel_oauth" : "open_oauth" });
  });

  els.btnToggleToken.addEventListener("click", () => {
    const nextHidden = !els.tokenForm.hidden;
    els.tokenForm.hidden = nextHidden;
    els.btnToggleToken.setAttribute("aria-expanded", nextHidden ? "false" : "true");
    if (!nextHidden) els.tokenInput.focus();
  });

  els.tokenForm.addEventListener("submit", (e) => {
    e.preventDefault();
    const tok = els.tokenInput.value.trim();
    if (!tok) {
      setAuthStatus("Введите токен или ссылку авторизации.", true);
      return;
    }
    setAuthStatus("Проверяю токен…", false);
    els.btnTokenSubmit.disabled = true;
    sendIpc({ cmd: "login_token", token: tok });
  });

  els.navTabs.forEach((tab) => {
    tab.addEventListener("click", () => switchTab(tab.dataset.tab));
  });

  if (els.btnBrandHome) {
    els.btnBrandHome.addEventListener("click", (e) => {
      e.stopPropagation();
      const nextHidden = !els.brandPopover.hidden;
      if (!nextHidden) closeWavePopovers("brand");
      els.brandPopover.hidden = nextHidden;
      els.btnBrandHome.setAttribute("aria-expanded", nextHidden ? "false" : "true");
    });
  }

  if (els.btnOpenGithub) {
    els.btnOpenGithub.addEventListener("click", () => {
      sendIpc({ cmd: "open_external_url", url: "https://github.com/anderryy/yamrust" });
    });
  }

  const DRAG_IGNORE_SELECTOR =
    "button, a, input, select, textarea, [role='button'], .brand-popover, .user-popover, .ctx-menu, .focus-drawer, .queue-drawer, .wave-track-capsule, .wave-vol-popover, .wave-tune-popover, .wave-art, .wave-dock, .auth-dock, .token-drawer, .nav-island, .settings-screen, .settings-shell, #settings-modal";

  els.winDragZones.forEach((zone) => {
    const isTopbar =
      zone.classList.contains("floating-top") || zone.classList.contains("auth-topbar");

    zone.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      if (e.target.closest(DRAG_IGNORE_SELECTOR)) return;
      sendIpc({ cmd: "win_drag" });
    });

    if (isTopbar) {
      zone.addEventListener("dblclick", (e) => {
        if (e.target.closest(DRAG_IGNORE_SELECTOR)) return;
        sendIpc({ cmd: "win_toggle_maximize" });
      });

      zone.addEventListener(
        "wheel",
        (e) => {
          if (state.activeTab === "wave" || e.target.closest(".user-popover, .brand-popover")) return;
          if (els.mainScroll) {
            els.mainScroll.scrollBy({ top: e.deltaY, left: e.deltaX, behavior: "auto" });
          }
        },
        { passive: true }
      );
    }
  });

  [els.btnWinMin, els.authWinMin].filter(Boolean).forEach((b) =>
    b.addEventListener("click", () => sendIpc({ cmd: "win_minimize" }))
  );
  [els.btnWinMax, els.authWinMax].filter(Boolean).forEach((b) =>
    b.addEventListener("click", () => sendIpc({ cmd: "win_toggle_maximize" }))
  );
  [els.btnWinClose, els.authWinClose].filter(Boolean).forEach((b) =>
    b.addEventListener("click", () => sendIpc({ cmd: "win_close" }))
  );


  els.waveCover.addEventListener("click", () => {
    const tr = state.currentTrack || (state.waveTracks && state.waveTracks[0]);
    if (tr && tr.album_id) {
      openAlbumPage(tr.album_id, tr.album || tr.title);
    }
  });

  function renderAccountProfile(acc) {
    const name = (acc && acc.display_name) || "Аккаунт";
    const letter = name.charAt(0).toUpperCase();
    const hasPlus = Boolean(acc && acc.has_plus);

    els.accountName.textContent = name;
    els.popoverName.textContent = name;
    els.likesHeroOwner.textContent = name;
    els.accountAvatarLetter.textContent = letter;
    els.popoverAvatarLetter.textContent = letter;

    els.accountAvatar.classList.toggle("is-plus", hasPlus);
    els.popoverAvatar.classList.toggle("is-plus", hasPlus);
    els.accountPlusBadge.hidden = !hasPlus;
    els.popoverPlanBadge.hidden = !hasPlus;
    els.popoverPlan.hidden = hasPlus;
    if (!hasPlus) {
      els.popoverPlan.textContent = "Базовый доступ";
    }

    const avatarSrc = acc && acc.avatar_url ? resolveCoverSampleSrc(acc.avatar_url) : null;
    [
      [els.accountAvatar, els.accountAvatarLetter, 32],
      [els.popoverAvatar, els.popoverAvatarLetter, 40],
    ].forEach(([boxEl, letterEl, size]) => {
      setArtImage(boxEl, letterEl, avatarSrc, size);
      const imgEl = boxEl.querySelector("img");
      if (imgEl) {
        imgEl.onerror = () => setArtImage(boxEl, letterEl, null, size);
      }
    });
  }

  let resizeRaf = 0;
  window.addEventListener("resize", () => {
    if (resizeRaf) cancelAnimationFrame(resizeRaf);
    resizeRaf = requestAnimationFrame(() => {
      resizeRaf = 0;
      const active = document.querySelector(".nav-tab.is-active");
      if (active) moveNavIndicator(active);
      if (state.activeTab === "wave") drawWaveFrame();
    });
  });

  els.btnUserMenu.addEventListener("click", (e) => {
    e.stopPropagation();
    const nextHidden = !els.userPopover.hidden;
    if (!nextHidden) closeWavePopovers("user");
    els.userPopover.hidden = nextHidden;
    els.btnUserMenu.setAttribute("aria-expanded", nextHidden ? "false" : "true");
  });

  els.btnWaveVol.addEventListener("click", (e) => {
    e.stopPropagation();
    const nextHidden = !els.waveVolPopover.hidden;
    if (!nextHidden) closeWavePopovers("vol");
    els.waveVolPopover.hidden = nextHidden;
    els.btnWaveVol.setAttribute("aria-expanded", nextHidden ? "false" : "true");
  });

  els.btnWaveInfo.addEventListener("click", (e) => {
    e.stopPropagation();
    if (els.btnWaveInfo.disabled) return;
    const nextHidden = !els.waveInfoPopover.hidden;
    if (!nextHidden) closeWavePopovers("info");
    els.waveInfoPopover.hidden = nextHidden;
    els.btnWaveInfo.setAttribute("aria-expanded", nextHidden ? "false" : "true");
  });

  els.btnFindArtist.addEventListener("click", () => {
    const tr = state.currentTrack;
    els.waveInfoPopover.hidden = true;
    els.btnWaveInfo.setAttribute("aria-expanded", "false");
    if (!tr) return;
    if (tr.artist_id) {
      openArtistPage(tr.artist_id, tr.artists);
      return;
    }
    if (!tr.artists) return;
    switchTab("search");
    performCatalogSearch(tr.artists);
  });

  els.btnOpenAlbum.addEventListener("click", () => {
    const tr = state.currentTrack;
    els.waveInfoPopover.hidden = true;
    els.btnWaveInfo.setAttribute("aria-expanded", "false");
    if (tr && tr.album_id) {
      openAlbumPage(tr.album_id, tr.album);
    }
  });

  els.btnEntityBack.addEventListener("click", goBackFromEntity);

  els.btnArtistPlayPopular.addEventListener("click", () => {
    const p = state.currentArtistPage;
    if (p && p.artist.popular_tracks && p.artist.popular_tracks.length > 0) {
      sendIpc({ cmd: "play_queue", tracks: p.artist.popular_tracks, index: 0, source: "artist" });
    }
  });

  els.btnArtistWave.addEventListener("click", () => {
    const p = state.currentArtistPage;
    if (p && p.artist.id) {
      sendIpc({ cmd: "play_artist_wave", artist_id: p.artist.id });
    }
  });

  els.btnArtistLike.addEventListener("click", () => {
    const p = state.currentArtistPage;
    if (p && p.artist.id) {
      sendIpc({ cmd: "toggle_like_artist", artist_id: p.artist.id });
    }
  });


  els.btnAlbumPlay.addEventListener("click", () => {
    const alb = state.currentAlbumPage && (state.currentAlbumPage.album || state.currentAlbumPage);
    if (alb && alb.tracks && alb.tracks.length > 0) {
      sendIpc({ cmd: "play_queue", tracks: alb.tracks, index: 0, source: "album" });
    }
  });

  els.btnAlbumShuffle.addEventListener("click", () => {
    const alb = state.currentAlbumPage && (state.currentAlbumPage.album || state.currentAlbumPage);
    if (alb && alb.tracks && alb.tracks.length > 0) {
      startShuffleQueue(alb.tracks, "album");
    }
  });

  els.btnAlbumLike.addEventListener("click", () => {
    const alb = state.currentAlbumPage && (state.currentAlbumPage.album || state.currentAlbumPage);
    if (alb && alb.id) {
      sendIpc({ cmd: "toggle_like_album", album_id: alb.id });
    }
  });

  function triggerDislikeCurrent() {
    if (!state.currentTrack) return;
    const dislikedId = state.currentTrack.id;
    state.waveTracks = state.waveTracks.filter((t) => t.id !== dislikedId);
    if (state.activeTab === "wave") renderWave();
    sendIpc({ cmd: "wave_dislike" });
  }

  els.btnWaveDislike.addEventListener("click", triggerDislikeCurrent);
  els.btnDockDislike.addEventListener("click", triggerDislikeCurrent);

  els.btnWaveMore.addEventListener("click", (e) => {
    e.stopPropagation();
    if (!state.currentTrack) return;
    const r = els.btnWaveMore.getBoundingClientRect();
    openTrackContextMenu(state.currentTrack, r.right, r.bottom, { source: "wave", anchor: els.btnWaveMore });
  });

  els.btnDockMore.addEventListener("click", (e) => {
    e.stopPropagation();
    if (!state.currentTrack) return;
    const r = els.btnDockMore.getBoundingClientRect();
    openTrackContextMenu(state.currentTrack, r.right, r.top, { source: state.queueSource || "dock", anchor: els.btnDockMore });
  });

  function closeTrackContextMenu() {
    els.trackCtxMenu.hidden = true;
    state.ctxTarget = null;
    state.ctxAnchor = null;
  }

  function renderCtxPlaylists(ownedPls) {
    els.ctxPlaylistsList.textContent = "";
    const q = (state.ctxPlaylistFilter || "").trim().toLowerCase();
    const list = q
      ? ownedPls.filter((p) => (p.title || "").toLowerCase().includes(q))
      : ownedPls;
    list.forEach((pl) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "ctx-menu__item";
      btn.setAttribute("role", "menuitem");
      btn.textContent = pl.title;
      btn.addEventListener("click", () => {
        if (!state.ctxTarget) return;
        const tr = state.ctxTarget.track;
        sendIpc({
          cmd: "add_track_to_playlist",
          kind: pl.kind,
          track_id: tr.id,
          album_id: tr.album_id || null,
        });
        closeTrackContextMenu();
      });
      els.ctxPlaylistsList.appendChild(btn);
    });
  }

  function openTrackContextMenu(track, clientX, clientY, opts = {}) {
    if (!track) return;
    if (opts.anchor && !els.trackCtxMenu.hidden && state.ctxAnchor === opts.anchor) {
      closeTrackContextMenu();
      return;
    }
    closeWavePopovers();
    state.ctxAnchor = opts.anchor || null;
    state.ctxTarget = { track, opts };
    els.ctxShare.hidden = !trackLink(track);
    els.ctxTrackTitle.textContent = track.title || "Трек";
    renderCredits(els.ctxTrackArtist, track);
    els.ctxAddQueue.hidden = els.ctxPlayNext.hidden = isRadio();
    els.ctxToggleLike.textContent = state.likedIds.has(track.id)
      ? "Убрать из Мне нравится"
      : "Добавить в Мне нравится";
    els.ctxOpenArtist.hidden = !track.artist_id;
    els.ctxOpenAlbum.hidden = !track.album_id;
    const canRemove = opts.source === "playlist" && typeof opts.playlistIndex === "number" && isOwnedPlaylist(state.activePlaylist);
    els.ctxRemoveFromPl.hidden = !canRemove;

    const ownedPls = (state.playlists || []).filter(isOwnedPlaylist);
    els.ctxPlaylistsWrap.hidden = ownedPls.length === 0;
    state.ctxPlaylistFilter = "";
    if (els.ctxPlaylistFilter) {
      els.ctxPlaylistFilter.value = "";
      els.ctxPlaylistFilter.hidden = ownedPls.length <= 4;
    }
    renderCtxPlaylists(ownedPls);

    const menu = els.trackCtxMenu;
    menu.hidden = false;
    menu.scrollTop = 0;
    menu.style.maxHeight = "";
    const width = menu.offsetWidth;
    const row = opts.anchor === els.btnWaveMore
      ? opts.anchor.closest(".wave-pill-row").getBoundingClientRect() : null;
    const sideRoom = row && innerWidth - width - 18 >= row.right + 8;
    if (row && !sideRoom) {
      menu.style.maxHeight = Math.max(130, row.top - 80) + "px";
    }
    const height = menu.offsetHeight;
    const anchor = opts.anchor?.getBoundingClientRect();
    const right = anchor?.right ?? clientX;
    const left = anchor?.left ?? clientX;
    const below = (anchor?.bottom ?? clientY) + 8;
    const above = (anchor?.top ?? clientY) - 8 - height;
    const clampX = x => Math.max(12, Math.min(x, innerWidth - width - 12));
    const clampY = y => Math.max(72, Math.min(y, innerHeight - height - 12));
    let x = clampX(right - width + 16);
    let y = below + height <= innerHeight - 12 ? below : above;
    if (row) {
      x = innerWidth - width - 18;
      y = sideRoom ? anchor.top - height / 2 : row.top - height - 8;
    } else if (above < 72 && below + height > innerHeight - 12) {
      x = right + width + 20 <= innerWidth ? right + 8 : left - width - 8;
      y = clientY - height / 2;
    }
    menu.style.left = Math.round(clampX(x)) + "px";
    menu.style.top = Math.round(clampY(y)) + "px";
  }

  // Capture before controls that stop propagation, including clicks on the drag area.
  function dismissTrackMenu(e) {
    if (els.trackCtxMenu.hidden || els.trackCtxMenu.contains(e.target) ||
        state.ctxAnchor?.contains(e.target)) return;
    closeTrackContextMenu();
  }
  document.addEventListener("pointerdown", dismissTrackMenu, true);
  document.addEventListener("click", dismissTrackMenu, true);
  window.addEventListener("blur", closeTrackContextMenu);
  window.addEventListener("resize", closeTrackContextMenu);

  function trackLink(track) {
    // The catalog can supply either a track ID or a track:album pair.
    const ids = /^([1-9][0-9]*)(?::([1-9][0-9]*))?$/.exec(String(track?.id ?? ""));
    if (!ids) return null;
    const album = String(track.album_id || ids[2] || "");
    const path = /^[1-9][0-9]*$/.test(album) ? "/album/" + album : "";
    return "https://music.yandex.ru" + path + "/track/" + ids[1];
  }

  async function copyTrackLink(url) {
    if (navigator.clipboard?.writeText) {
      try {
        await navigator.clipboard.writeText(url);
        return true;
      } catch {
        // WebView2 can restrict the Clipboard API on custom origins.
      }
    }
    const field = document.createElement("textarea");
    field.readOnly = true;
    field.value = url;
    field.style.cssText = "position:fixed;top:0;left:0;opacity:0;pointer-events:none";
    const previous = document.activeElement;
    document.body.append(field);
    try {
      field.focus();
      field.select();
      return document.execCommand("copy");
    } catch {
      return false;
    } finally {
      field.remove();
      previous?.focus({ preventScroll: true });
    }
  }

  let shareTimer;
  els.ctxShare.addEventListener("click", async () => {
    const url = trackLink(state.ctxTarget?.track);
    closeTrackContextMenu();
    clearTimeout(shareTimer);
    els.shareStatus.hidden = true;
    if (!url || !await copyTrackLink(url)) {
      showError("Не удалось скопировать ссылку на трек");
      return;
    }
    els.shareStatus.textContent = "Ссылка на трек скопирована";
    els.shareStatus.hidden = false;
    shareTimer = setTimeout(() => { els.shareStatus.hidden = true; }, 2200);
  });

  els.ctxPlayNext.addEventListener("click", () => {
    if (state.ctxTarget) sendIpc({ cmd: "queue_insert_next", track: state.ctxTarget.track });
    closeTrackContextMenu();
  });

  els.ctxAddQueue.addEventListener("click", () => {
    if (state.ctxTarget) sendIpc({ cmd: "queue_append", track: state.ctxTarget.track });
    closeTrackContextMenu();
  });

  if (els.ctxTrackWave) {
    els.ctxTrackWave.addEventListener("click", () => {
      const tr = state.ctxTarget && state.ctxTarget.track;
      closeTrackContextMenu();
      if (tr && tr.id) {
        sendIpc({ cmd: "play_track_wave", track_id: tr.id });
        switchTab("wave");
      }
    });
  }

  if (els.ctxPlaylistFilter) {
    els.ctxPlaylistFilter.addEventListener("input", () => {
      state.ctxPlaylistFilter = els.ctxPlaylistFilter.value;
      const ownedPls = (state.playlists || []).filter(isOwnedPlaylist);
      renderCtxPlaylists(ownedPls);
    });
  }

  els.ctxToggleLike.addEventListener("click", () => {
    if (state.ctxTarget) sendIpc({ cmd: "toggle_like", track_id: state.ctxTarget.track.id });
    closeTrackContextMenu();
  });

  els.ctxOpenArtist.addEventListener("click", () => {
    const t = state.ctxTarget && state.ctxTarget.track;
    closeTrackContextMenu();
    if (t && t.artist_id) openArtistPage(t.artist_id, t.artists);
  });

  els.ctxOpenAlbum.addEventListener("click", () => {
    const t = state.ctxTarget && state.ctxTarget.track;
    closeTrackContextMenu();
    if (t && t.album_id) openAlbumPage(t.album_id, t.album);
  });

  els.ctxRemoveFromPl.addEventListener("click", () => {
    const tgt = state.ctxTarget;
    closeTrackContextMenu();
    if (tgt && state.activePlaylist && typeof tgt.opts.playlistIndex === "number") {
      sendIpc({
        cmd: "remove_track_from_playlist",
        kind: state.activePlaylist.kind,
        index: tgt.opts.playlistIndex,
      });
    }
  });

  function openPlaylistModal(mode) {
    state.plModalMode = mode;
    els.plModalTitle.textContent = mode === "rename" ? "Переименовать плейлист" : "Новый плейлист";
    els.plModalInput.value = mode === "rename" && state.activePlaylist ? state.activePlaylist.title : "";
    els.plModal.hidden = false;
    requestAnimationFrame(() => {
      els.plModalInput.focus();
      els.plModalInput.select();
    });
  }

  function closePlaylistModal() {
    els.plModal.hidden = true;
    state.plModalMode = null;
  }

  els.btnPlModalCancel.addEventListener("click", closePlaylistModal);
  els.plModal.addEventListener("click", (e) => {
    if (e.target === els.plModal) closePlaylistModal();
  });
  els.plModalForm.addEventListener("submit", (e) => {
    e.preventDefault();
    const title = els.plModalInput.value.trim();
    if (!title) return;
    if (state.plModalMode === "rename" && state.activePlaylist) {
      sendIpc({ cmd: "rename_playlist", kind: state.activePlaylist.kind, title });
    } else {
      sendIpc({ cmd: "create_playlist", title });
    }
    closePlaylistModal();
  });

  document.addEventListener("click", (e) => {
    if (els.brandPopover && !els.brandPopover.hidden && !els.brandPopover.contains(e.target) && !els.btnBrandHome.contains(e.target)) {
      els.brandPopover.hidden = true;
      els.btnBrandHome.setAttribute("aria-expanded", "false");
    }
    if (!els.userPopover.hidden && !els.userPopover.contains(e.target) && !els.btnUserMenu.contains(e.target)) {
      els.userPopover.hidden = true;
      els.btnUserMenu.setAttribute("aria-expanded", "false");
    }
    if (!els.waveVolPopover.hidden && !els.waveVolPopover.contains(e.target) && !els.btnWaveVol.contains(e.target)) {
      els.waveVolPopover.hidden = true;
      els.btnWaveVol.setAttribute("aria-expanded", "false");
    }
    if (!els.waveInfoPopover.hidden && !els.waveInfoPopover.contains(e.target) && !els.btnWaveInfo.contains(e.target)) {
      els.waveInfoPopover.hidden = true;
      els.btnWaveInfo.setAttribute("aria-expanded", "false");
    }
    if (!els.waveQueueDrawer.hidden &&
      !els.waveQueueDrawer.contains(e.target) &&
      !els.btnWaveQueue.contains(e.target) &&
      !els.trackCtxMenu.contains(e.target)
    ) {
      els.waveQueueDrawer.hidden = true;
      els.btnWaveQueue.classList.remove("is-active");
      els.btnWaveQueue.setAttribute("aria-expanded", "false");
    }
  });

  els.mainScroll.addEventListener("scroll", () => {
    if (!els.trackCtxMenu.hidden) closeTrackContextMenu();
  }, { passive: true });

  function startPendingUpdateDownload() {
    if (!state.pendingUpdate || !state.pendingUpdate.url) return;
    els.btnInstallUpdate.disabled = true;
    els.btnCheckUpdates.disabled = true;
    els.btnBannerUpdate.disabled = true;
    els.updateStatusText.hidden = false;
    els.updateStatusText.textContent = "Подготовка к скачиванию…";
    els.updateBannerText.textContent = "Подготовка…";
    sendIpc({
      cmd: "download_and_install_update",
      url: state.pendingUpdate.url,
      asset_name: state.pendingUpdate.asset_name || "YamRust-Setup.exe",
    });
  }

  els.btnCheckUpdates.addEventListener("click", () => {
    state.updateBannerDismissed = false;
    els.btnCheckUpdates.disabled = true;
    els.btnInstallUpdate.hidden = true;
    els.updateStatusText.hidden = false;
    els.updateStatusText.textContent = "Проверяю обновления…";
    sendIpc({ cmd: "check_updates" });
  });

  els.btnInstallUpdate.addEventListener("click", startPendingUpdateDownload);
  els.btnBannerUpdate.addEventListener("click", startPendingUpdateDownload);
  els.btnBannerDismiss.addEventListener("click", () => {
    state.updateBannerDismissed = true;
    els.updateBanner.hidden = true;
  });

  els.btnLogout.addEventListener("click", () => {
    els.userPopover.hidden = true;
    sendIpc({ cmd: "logout" });
  });

  function syncWaveChipStates() {
    els.waveSettingChips.forEach((c) => {
      const axis = c.dataset.waveAxis;
      const val = c.dataset.waveVal;
      const match =
        (axis === "mood" && val === state.activeMood) ||
        (axis === "diversity" && val === state.activeWaveDiversity) ||
        (axis === "language" && val === state.activeWaveLanguage);
      c.classList.toggle("is-active", match);
      c.setAttribute("aria-pressed", String(match));
    });
    const isDefault =
      state.activeMood === "all" &&
      state.activeWaveDiversity === "default" &&
      state.activeWaveLanguage === "any";
    els.btnResetWaveTune.hidden = isDefault;
  }

  els.btnResetWaveTune.addEventListener("click", () => {
    state.activeMood = "all";
    state.activeWaveDiversity = "default";
    state.activeWaveLanguage = "any";
    applyWaveSettings();
  });

  let lastTune = ["all", "default", "any"];
  function finishTuning(failed = false) {
    state.loadingWave = state.tuning = false;
    if (failed) [state.activeMood, state.activeWaveDiversity, state.activeWaveLanguage] = lastTune;
    else lastTune = [state.activeMood, state.activeWaveDiversity, state.activeWaveLanguage];
    els.waveSettingChips.forEach(c => c.disabled = false);
    els.btnResetWaveTune.disabled = false;
    syncWaveChipStates();
    updateWaveSubline();
    renderWave();
  }

  function applyWaveSettings() {
    if (state.tuning) return;
    els.btnResetWaveTune.disabled = true;
    syncWaveChipStates();
    updateWaveSubline();
    state.loadingWave = true;
    state.tuning = true;
    els.waveSettingChips.forEach(c => c.disabled = true);
    renderWave();
    sendIpc({
      cmd: "set_wave_settings",
      mood_energy: state.activeMood,
      diversity: state.activeWaveDiversity,
      language: state.activeWaveLanguage,
    });
  }

  els.waveSettingChips.forEach((chip) => {
    chip.addEventListener("click", () => {
      const axis = chip.dataset.waveAxis;
      const val = chip.dataset.waveVal;
      if (axis === "mood") state.activeMood = val || "all";
      else if (axis === "diversity") state.activeWaveDiversity = val || "default";
      else if (axis === "language") state.activeWaveLanguage = val || "any";
      applyWaveSettings();
    });
  });

  els.btnWaveQueue.addEventListener("click", (e) => {
    e.stopPropagation();
    const nextHidden = !els.waveQueueDrawer.hidden;
    if (!nextHidden) closeWavePopovers("queue");
    els.waveQueueDrawer.hidden = nextHidden;
    els.btnWaveQueue.classList.toggle("is-active", !nextHidden);
    els.btnWaveQueue.setAttribute("aria-expanded", nextHidden ? "false" : "true");
  });

  els.btnCloseQueue.addEventListener("click", () => {
    els.waveQueueDrawer.hidden = true;
    els.btnWaveQueue.classList.remove("is-active");
    els.btnWaveQueue.setAttribute("aria-expanded", "false");
  });

  function playOrToggleWave() {
    if (state.isLoadingTrack) return;
    if (state.currentTrack && state.isLoaded) {
      sendIpc({ cmd: "toggle_play" });
    } else if (!state.waveTracks.length && !state.loadingWave) {
      refreshWaveQueue();
    } else if (state.waveTracks.length > 0) {
      sendIpc({ cmd: "play_queue", tracks: state.waveTracks, index: 0, source: "wave" });
    }
  }

  document.getElementById("start-my-wave").onclick = () => {
    if (!state.tuning) applyWaveSettings();
  };

  els.btnWavePlay.addEventListener("click", playOrToggleWave);
  els.btnWavePrev.addEventListener("click", () => {
    if (state.currentTrack) sendIpc({ cmd: "prev_track" });
  });
  els.btnWaveNext.addEventListener("click", () => {
    if (state.currentTrack) {
      sendIpc({ cmd: "next_track" });
    } else if (state.waveTracks.length > 0) {
      sendIpc({ cmd: "play_queue", tracks: state.waveTracks, index: 0, source: "wave" });
    }
  });

  function refreshWaveQueue() {
    state.loadingWave = true;
    renderWave();
    sendIpc({ cmd: "load_wave", append: false });
  }
  els.btnRefreshWave.addEventListener("click", refreshWaveQueue);

  els.btnHomeChartPlay.addEventListener("click", () => {
    const chart = (state.homeData && state.homeData.chart) || [];
    if (chart.length > 0) {
      sendIpc({ cmd: "play_queue", tracks: chart.map((c) => c.track), index: 0, source: "chart" });
    }
  });
  els.btnHomeChartToggle.addEventListener("click", () => {
    state.homeChartExpanded = !state.homeChartExpanded;
    renderHome();
  });

  els.btnColOpenLikes.addEventListener("click", openLikesDetail);
  els.btnColLikesPlay.addEventListener("click", () => {
    if (state.likedTracks.length > 0) {
      sendIpc({ cmd: "play_queue", tracks: state.likedTracks, index: 0, source: "likes" });
    }
  });
  els.btnLikesBack.addEventListener("click", closeLikesDetail);
  els.btnCreatePlaylist.addEventListener("click", () => openPlaylistModal("create"));
  els.btnClearPlayHistory.addEventListener("click", clearPlayHistory);

  els.likesFilter.addEventListener("input", () => {
    state.likedFilter = els.likesFilter.value;
    renderLikes();
  });

  els.btnLikesClear.addEventListener("click", () => {
    els.likesFilter.value = "";
    state.likedFilter = "";
    renderLikes();
    els.likesFilter.focus();
  });

  els.btnLikesReset.addEventListener("click", () => {
    els.likesFilter.value = "";
    state.likedFilter = "";
    state.likedGenre = "all";
    renderLikesGenreChips();
    renderLikes();
  });

  els.likesGenreChips.addEventListener("click", (e) => {
    const chip = e.target.closest(".tag-chip");
    if (!chip) return;
    const genre = chip.dataset.genre || "all";
    if (state.likedGenre === genre) return;
    state.likedGenre = genre;
    els.likesGenreChips.querySelectorAll(".tag-chip").forEach((c) => {
      c.classList.toggle("is-active", c === chip);
    });
    renderLikes();
  });

  els.btnLikesPlay.addEventListener("click", () => {
    const list = getFilteredLikes();
    if (list.length > 0) {
      sendIpc({ cmd: "play_queue", tracks: list, index: 0, source: "likes" });
    }
  });

  els.btnLikesShuffle.addEventListener("click", () => {
    startShuffleQueue(getFilteredLikes(), "likes");
  });

  els.btnPlaylistsBack.addEventListener("click", closePlaylistDetail);
  els.btnPlaylistRename.addEventListener("click", () => openPlaylistModal("rename"));
  els.btnPlaylistDelete.addEventListener("click", () => {
    if (!state.activePlaylist) return;
    const kind = state.activePlaylist.kind;
    closePlaylistDetail();
    sendIpc({ cmd: "delete_playlist", kind });
  });

  els.playlistFilter.addEventListener("input", () => {
    state.playlistFilter = els.playlistFilter.value;
    renderPlaylistDetail();
  });

  els.btnPlaylistClear.addEventListener("click", () => {
    els.playlistFilter.value = "";
    state.playlistFilter = "";
    renderPlaylistDetail();
    els.playlistFilter.focus();
  });

  els.btnPlaylistReset.addEventListener("click", () => {
    els.playlistFilter.value = "";
    state.playlistFilter = "";
    state.playlistGenre = "all";
    renderPlaylistGenreChips();
    renderPlaylistDetail();
  });

  els.playlistGenreChips.addEventListener("click", (e) => {
    const chip = e.target.closest(".tag-chip");
    if (!chip) return;
    const genre = chip.dataset.genre || "all";
    if (state.playlistGenre === genre) return;
    state.playlistGenre = genre;
    els.playlistGenreChips.querySelectorAll(".tag-chip").forEach((c) => {
      c.classList.toggle("is-active", c === chip);
    });
    renderPlaylistDetail();
  });

  els.btnPlaylistPlayAll.addEventListener("click", () => {
    const list = getFilteredPlaylistTracks();
    if (list.length > 0) {
      sendIpc({ cmd: "play_queue", tracks: list, index: 0, source: "playlist" });
    }
  });

  els.btnPlaylistShuffle.addEventListener("click", () => {
    startShuffleQueue(getFilteredPlaylistTracks(), "playlist");
  });

  els.searchForm.addEventListener("submit", (e) => {
    e.preventDefault();
    performCatalogSearch(els.searchInput.value);
  });

  els.searchInput.addEventListener("input", () => {
    els.btnSearchClear.hidden = els.searchInput.value.length === 0;
    if (els.searchInput.value.trim().length === 0 && state.searchData) {
      state.searchData = null;
      renderSearch();
    }
  });

  els.btnSearchClear.addEventListener("click", () => {
    els.searchInput.value = "";
    state.searchData = null;
    state.loadingSearch = false;
    renderSearch();
    els.searchInput.focus();
  });

  els.btnSearchPopular.addEventListener("click", () => {
    state.searchLandingTab = "popular";
    renderSearch();
  });

  els.btnSearchHistory.addEventListener("click", () => {
    state.searchLandingTab = "history";
    renderSearch();
  });

  els.btnSearchClearHistory.addEventListener("click", () => {
    state.searchHistory = [];
    saveSearchHistory();
    renderSearchHistoryList();
  });

  els.btnSearchAllTracks.addEventListener("click", () => {
    state.searchCategory = "tracks";
    renderSearch();
  });

  els.vibePills.forEach((pill) => {
    pill.addEventListener("click", () => {
      state.activeMood = pill.dataset.vibeMood || "all";
      state.activeWaveDiversity = pill.dataset.vibeDiv || "default";
      state.activeWaveLanguage = "any";
      state.activeStreamKey = "user:onyourwave";
      applyWaveSettings();
      switchTab("wave");
    });
  });

  loadSearchHistory();
  loadPlayHistory();

  els.btnDismissError.addEventListener("click", hideError);

  els.btnPlay.addEventListener("click", () => {
    if (state.currentTrack && state.isLoaded) sendIpc({ cmd: "toggle_play" });
    else playOrToggleWave();
  });
  els.btnNext.addEventListener("click", () => sendIpc({ cmd: "next_track" }));
  els.btnPrev.addEventListener("click", () => sendIpc({ cmd: "prev_track" }));
  els.btnShuffle.addEventListener("click", () => sendIpc({ cmd: "toggle_shuffle" }));
  els.btnRepeat.addEventListener("click", () => sendIpc({ cmd: "cycle_repeat" }));
  function formatQueueSource(src) {
    if (!src) return "Очередь воспроизведения";
    if (src === "wave") return "Моя волна";
    if (src === "chart") return "Чарт Яндекс Музыки";
    if (src === "history") return "Недавно слушали";
    if (src === "likes") return "Мне нравится";
    if (src === "playlist") {
      return state.activePlaylist ? state.activePlaylist.title : "Плейлист";
    }
    if (src === "album") {
      const alb = state.currentAlbumPage && (state.currentAlbumPage.album || state.currentAlbumPage);
      return alb ? alb.title : "Альбом";
    }
    if (src === "artist") {
      return "Треки исполнителя";
    }
    if (src.startsWith("artist:")) return "Волна по исполнителю";
    if (src === "search") return "Результаты поиска";
    if (src.startsWith("track:")) {
      return "Волна по треку";
    }
    if (src.startsWith("station:")) {
      const id = src.slice("station:".length);
      const found = (state.stations || []).find((s) => s.id === id);
      return found ? "Волна · " + found.name : "Волна по подборке";
    }
    return "Очередь воспроизведения";
  }

  function isRadio() {
    const source = state.queueSource;
    return source === "wave" || /^(artist|track|station):/.test(source);
  }

  function updateFocusSource() {
    const radio = isRadio();
    els.btnFocusTabQueue.textContent = radio ? "Моя волна" : "Очередь";
    els.focusOverlay.classList.toggle("no-visual", radio && scopeMode === "off" && state.focusTab === "queue");
    document.getElementById("focus-scope").hidden = !radio || scopeMode === "off";
    document.getElementById("focus-track-list").hidden = radio;
    syncScope();
  }

  // At most one frame in flight. All points come from the Rust output mixer.
  let scopeRequest = 0;
  let scopeFrame = 0;
  const scopeKey = "yamrust.scopeMode";
  const scopes = document.querySelectorAll("#wave-scope, #focus-scope");
  const scopeButtons = [...document.querySelectorAll("[data-scope]")];
  const scopeNames = Object.fromEntries(scopeButtons.map(btn => [btn.dataset.scope, btn.textContent.trim()]));
  const nextScope = { fl: "spectrum", spectrum: "waveform", waveform: "fl" };
  let scopeMode = "fl";
  try {
    const saved = localStorage.getItem(scopeKey);
    if (scopeButtons.some(btn => btn.dataset.scope === saved)) scopeMode = saved;
  } catch {}

  function showScopeMode() {
    const label = scopeMode === "off" ? "" :
      scopeNames[scopeMode] + " · Нажмите, чтобы включить «" + scopeNames[nextScope[scopeMode]] + "»";
    for (const btn of scopeButtons) {
      const selected = btn.dataset.scope === scopeMode;
      btn.classList.toggle("is-active", selected);
      btn.setAttribute("aria-pressed", String(selected));
    }
    for (const canvas of scopes) {
      canvas.dataset.mode = scopeMode;
      canvas.title = label;
      canvas.setAttribute("aria-label", label);
    }
    document.getElementById("wave-scope").hidden = scopeMode === "off";
  }
  function selectScope(mode) {
    spectrumLevels = null;
    scopeMode = mode;
    try { localStorage.setItem(scopeKey, mode); } catch {}
    showScopeMode();
    updateFocusSource();
  }
  showScopeMode();
  for (const btn of scopeButtons) {
    btn.addEventListener("click", () => selectScope(btn.dataset.scope));
  }
  for (const canvas of scopes) {
    canvas.addEventListener("click", () => {
      selectScope(nextScope[scopeMode]);
    });
    canvas.addEventListener("keydown", (e) => {
      if (e.key !== "Enter" && e.key !== " ") return;
      e.preventDefault();
      e.stopPropagation();
      if (!e.repeat) canvas.click();
    });
  }

  function activeScope() {
    if (scopeMode === "off" || document.hidden || els.appView.hidden || !els.settingsModal.hidden) return null;
    if (state.focusOpen) {
      return state.focusTab === "queue" && isRadio() ? document.getElementById("focus-scope") : null;
    }
    return els.tabWave.hidden ? null : document.getElementById("wave-scope");
  }

  // Time constants in ms keep the envelope independent of the display refresh rate.
  let spectrumLevels = null;
  let spectrumTime = 0;
  function followSpectrum(samples) {
    const now = performance.now();
    const dt = now - spectrumTime;
    spectrumTime = now;
    if (!spectrumLevels || spectrumLevels.length !== samples.length || dt > 160) {
      spectrumLevels = Float32Array.from(samples);
    } else {
      const fl = scopeMode === "fl";
      const attack = fl ? Math.exp(-dt / 16) : 0;
      const release = Math.exp(-dt / (fl ? 44 : 58));
      for (let i = 0; i < samples.length; i++) {
        const delta = spectrumLevels[i] - samples[i];
        spectrumLevels[i] = samples[i] + delta * (delta > 0 ? release : attack);
      }
    }
    return spectrumLevels;
  }

  function drawScope(canvas, samples) {
    const width = canvas.clientWidth, height = canvas.clientHeight;
    if (!width || !height) return;
    const scale = window.devicePixelRatio || 1;
    const w = Math.round(width * scale), h = Math.round(height * scale);
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    const ctx = canvas.getContext("2d");
    ctx.setTransform(scale, 0, 0, scale, 0, 0);
    ctx.clearRect(0, 0, width, height);
    ctx.strokeStyle = "#fff";
    ctx.lineWidth = 1;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.beginPath();
    const spectrum = scopeMode !== "waveform";
    const baseline = spectrum ? height - 2 : height / 2;
    if (!spectrum || !samples?.some(v => v > 0)) spectrumLevels = null;
    if (spectrum && samples?.length > 1) {
      const levels = followSpectrum(samples);
      const step = width / (levels.length - 1);
      const gain = (height - 4) / 32767;
      ctx.moveTo(0, baseline - levels[0] * gain);
      for (let i = 1; i < levels.length; i++) {
        ctx.lineTo(i * step, baseline - levels[i] * gain);
      }
    } else if (samples?.length > 1) {
      samples.forEach((value, i) => {
        const x = width * i / (samples.length - 1);
        const y = height * (0.5 - 0.47 * value / 32768);
        if (i) ctx.lineTo(x, y); else ctx.moveTo(x, y);
      });
    } else {
      ctx.moveTo(0, baseline);
      ctx.lineTo(width, baseline);
    }
    ctx.stroke();
  }

  function syncScope() {
    const canvas = activeScope();
    if (!canvas) return;
    if (!state.isLoaded || state.isPaused || !state.volume) {
      drawScope(canvas, null);
      return;
    }
    if (scopeFrame || (scopeRequest && performance.now() - scopeRequest < 250)) return;
    scopeFrame = requestAnimationFrame(() => {
      scopeFrame = 0;
      if (!activeScope() || !state.isLoaded || state.isPaused || !state.volume) return;
      scopeRequest = performance.now();
      sendIpc({ cmd: "scope", mode: scopeMode });
    });
  }
  window.addEventListener("resize", syncScope);
  document.addEventListener("visibilitychange", syncScope);

  function renderFocusQueue() {
    updateFocusSource();
    const scroller = document.getElementById("focus-track-list");
    scroller.onscroll = null;
    if (isRadio()) {
      els.focusQueuePrev.replaceChildren();
      els.focusQueueCurrent.replaceChildren();
      els.focusQueueNext.replaceChildren();
      return;
    }
    const q = state.queue.length > 0 ? state.queue : (state.currentTrack ? [state.currentTrack] : []);
    els.focusQueueSource.textContent = formatQueueSource(state.queueSource || (state.activeTab === "wave" ? "wave" : ""));
    els.focusQueuePrev.textContent = "";
    els.focusQueueCurrent.textContent = "";
    els.focusQueueNext.textContent = "";

    if (q.length === 0) {
      els.focusQueuePrevWrap.hidden = true;
      els.focusQueueNextWrap.hidden = true;
      els.focusQueueEmpty.hidden = false;
      return;
    }
    els.focusQueueEmpty.hidden = true;

    let curIdx = state.queueIndex;
    if ((curIdx < 0 || curIdx >= q.length) && state.currentTrack) {
      curIdx = q.findIndex((t) => t.id === state.currentTrack.id);
    }
    if (curIdx < 0) curIdx = 0;

    const prevStart = Math.max(0, curIdx - 4);
    const hasPrev = curIdx > 0;
    els.focusQueuePrevWrap.hidden = !hasPrev;
    if (hasPrev) {
      const frag = document.createDocumentFragment();
      for (let i = prevStart; i < curIdx; i++) {
        frag.appendChild(buildTrackRow(q[i], i, q, "focus_queue"));
      }
      els.focusQueuePrev.appendChild(frag);
    }

    els.focusQueueCurrent.appendChild(buildTrackRow(q[curIdx], curIdx, q, "focus_queue"));

    const nextEnd = q.length;
    const hasNext = curIdx + 1 < q.length;
    els.focusQueueNextWrap.hidden = !hasNext;
    if (hasNext) {
      let cursor = curIdx + 1;
      const more = () => {
        const frag = document.createDocumentFragment();
        const end = Math.min(nextEnd, cursor + CHUNK_SIZE);
        while (cursor < end) {
          frag.appendChild(buildTrackRow(q[cursor], cursor, q, "focus_queue"));
          cursor++;
        }
        els.focusQueueNext.appendChild(frag);
        scroller.onscroll = cursor === nextEnd ? null : () => {
          if (scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 250) more();
        };
      };
      more();
    }
  }

  function ensureFocusLyricsLoaded() {
    const tr = state.currentTrack;
    if (!tr) {
      renderFocusLyrics();
      return;
    }
    if (state.lyricsCache.has(tr.id)) {
      renderFocusLyrics();
      return;
    }
    if (state.loadingLyricsTrackId === tr.id) {
      els.focusLyricsLoading.hidden = false;
      els.focusLyricsEmpty.hidden = true;
      els.focusLyricsScroll.hidden = true;
      return;
    }
    state.loadingLyricsTrackId = tr.id;
    els.focusLyricsLoading.hidden = false;
    els.focusLyricsEmpty.hidden = true;
    els.focusLyricsScroll.hidden = true;
    sendIpc({
      cmd: "load_lyrics",
      track_id: tr.id,
      title: tr.title || "",
      artists: tr.artists || "",
      album: tr.album || null,
      duration_secs: tr.duration_secs || 0,
    });
  }

  function stopLyricsRaf() {
    if (state.lyricsRafId) {
      cancelAnimationFrame(state.lyricsRafId);
      state.lyricsRafId = null;
    }
  }

  function syncInlineWaveLyric(text) {
    if (!els.waveInlineLyric) return;
    const clean = typeof text === "string" ? text.trim() : "";
    const show = Boolean(
      state.inlineWaveLyrics && state.currentTrack && clean && clean !== "♪"
    );
    els.waveInlineLyric.hidden = !show;
    if (show && els.waveInlineLyric.textContent !== clean) {
      els.waveInlineLyric.textContent = clean;
    }
  }

  function startLyricsRaf() {
    const wantFocus = state.focusOpen && state.focusTab === "lyrics";
    const wantInline = state.inlineWaveLyrics && state.activeTab === "wave" && !state.focusOpen;
    if (state.lyricsRafId || (!wantFocus && !wantInline) || !state.isLoaded || state.isPaused) {
      return;
    }
    const tick = () => {
      state.lyricsRafId = null;
      const focusNow = state.focusOpen && state.focusTab === "lyrics";
      const inlineNow = state.inlineWaveLyrics && state.activeTab === "wave" && !state.focusOpen;
      if ((!focusNow && !inlineNow) || !state.isLoaded || state.isPaused) return;
      const elapsed = state.posAnchorPerf > 0
        ? Math.min(0.6, Math.max(0, (performance.now() - state.posAnchorPerf) / 1000))
        : 0;
      const livePos = state.isSeeking ? state.positionSecs : state.posAnchorSecs + elapsed;
      syncActiveLyricLine(livePos, false);
      state.lyricsRafId = requestAnimationFrame(tick);
    };
    state.lyricsRafId = requestAnimationFrame(tick);
  }

  function buildInterpolatedWords(text, lineStart, lineEnd) {
    const clean = (text || "").trim();
    if (!clean) return [];
    const tokens = clean.split(/(\s+)/);
    const entries = [];
    let totalWeight = 0;
    for (let i = 0; i < tokens.length; i++) {
      const tok = tokens[i];
      if (!tok || /^\s+$/.test(tok)) continue;
      const trail = tokens[i + 1] && /^\s+$/.test(tokens[i + 1]) ? tokens[i + 1] : "";
      const coreLen = tok.replace(/[^\p{L}\p{N}]/gu, "").length;
      let weight = Math.max(2, coreLen || tok.length);
      if (/[,;:.!?—-]$/.test(tok)) weight += 1.5;
      totalWeight += weight;
      entries.push({ text: tok, trail, weight });
    }
    if (entries.length === 0) return [];
    const span = Math.max(0.25, lineEnd - lineStart);
    let cursor = lineStart;
    return entries.map((e, i) => {
      const dur = (span * e.weight) / totalWeight;
      const start = cursor;
      const end = i === entries.length - 1 ? lineEnd : Math.min(lineEnd, cursor + dur);
      cursor = end;
      return { text: e.text, trail: e.trail, start_secs: start, end_secs: Math.max(start + 0.06, end) };
    });
  }

  function resetLineWords(lineIdx) {
    const entry = state.lyricLineWords[lineIdx];
    if (!entry) return;
    entry.words.forEach((w) => {
      w.el.classList.remove("is-word-done");
      w.el.style.removeProperty("--w");
    });
  }

  function updateLineWordProgress(lineIdx, posSecs) {
    const entry = state.lyricLineWords[lineIdx];
    if (!entry) return;
    entry.words.forEach((w) => {
      if (posSecs >= w.end) {
        if (!w.el.classList.contains("is-word-done")) {
          w.el.classList.add("is-word-done");
          w.el.style.setProperty("--w", "1");
        }
      } else if (posSecs <= w.start) {
        w.el.classList.remove("is-word-done");
        w.el.style.setProperty("--w", "0");
      } else {
        w.el.classList.remove("is-word-done");
        const ratio = Math.min(1, Math.max(0, (posSecs - w.start) / (w.end - w.start)));
        w.el.style.setProperty("--w", ratio.toFixed(3));
      }
    });
  }

  function renderFocusLyrics() {
    const tr = state.currentTrack;
    els.focusLyricsLines.textContent = "";
    els.focusLyricsCredits.hidden = true;
    state.activeLyricIdx = -1;
    state.lyricLineWords = [];
    stopLyricsRaf();

    if (!tr) {
      els.focusLyricsLoading.hidden = true;
      els.focusLyricsScroll.hidden = true;
      els.focusLyricsEmpty.hidden = false;
      return;
    }

    if (state.loadingLyricsTrackId === tr.id && !state.lyricsCache.has(tr.id)) {
      els.focusLyricsLoading.hidden = false;
      els.focusLyricsEmpty.hidden = true;
      els.focusLyricsScroll.hidden = true;
      return;
    }

    els.focusLyricsLoading.hidden = true;
    const data = state.lyricsCache.get(tr.id);
    if (!data || !data.lines || data.lines.length === 0) {
      els.focusLyricsScroll.hidden = true;
      els.focusLyricsEmpty.hidden = false;
      return;
    }

    els.focusLyricsEmpty.hidden = true;
    els.focusLyricsScroll.hidden = false;

    const frag = document.createDocumentFragment();
    data.lines.forEach((line, idx) => {
      if (data.synced && typeof line.time_secs === "number") {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "lyric-line lyric-line--synced" + (!line.text ? " lyric-line--interlude" : "");
        btn.dataset.lyricIndex = String(idx);

        const nextLine = data.lines[idx + 1];
        const fallbackEnd =
          nextLine && typeof nextLine.time_secs === "number" && nextLine.time_secs > line.time_secs
            ? nextLine.time_secs
            : line.time_secs + Math.min(5.5, Math.max(1.8, (line.text || "").length * 0.065));
        const lineEnd =
          typeof line.end_secs === "number" && line.end_secs > line.time_secs
            ? line.end_secs
            : fallbackEnd;

        const wordItems = [];
        if (line.text) {
          const rawWords =
            Array.isArray(line.words) && line.words.length > 0
              ? line.words.map((w) => {
                  const full = w.text || "";
                  const trimmed = full.trimEnd();
                  return {
                    text: trimmed,
                    trail: full.slice(trimmed.length),
                    start_secs: w.start_secs,
                    end_secs: Math.max(w.start_secs + 0.06, w.end_secs),
                  };
                })
              : buildInterpolatedWords(line.text, line.time_secs, lineEnd);

          rawWords.forEach((w) => {
            if (!w.text) {
              if (w.trail) btn.appendChild(document.createTextNode(w.trail));
              return;
            }
            const span = document.createElement("span");
            span.className = "lyric-word";
            span.textContent = w.text;
            span.dataset.wordStart = String(w.start_secs);
            btn.appendChild(span);
            if (w.trail) {
              btn.appendChild(document.createTextNode(w.trail));
            }
            wordItems.push({ el: span, start: w.start_secs, end: w.end_secs });
          });
        } else {
          btn.textContent = "•••";
        }

        state.lyricLineWords[idx] = { start: line.time_secs, end: lineEnd, words: wordItems };

        btn.addEventListener("click", (e) => {
          const wordEl = e.target.closest(".lyric-word");
          const wStart = wordEl && wordEl.dataset.wordStart ? parseFloat(wordEl.dataset.wordStart) : NaN;
          const targetSecs = Number.isFinite(wStart) && data.word_synced ? wStart : line.time_secs;
          state.lyricsUserScrollUntil = 0;
          state.positionSecs = targetSecs;
          state.posAnchorSecs = targetSecs;
          state.posAnchorPerf = performance.now();
          updatePlaybackControlsUi();
          sendIpc({ cmd: "seek", secs: targetSecs });
        });
        frag.appendChild(btn);
      } else {
        const p = document.createElement("p");
        p.className = "lyric-line lyric-line--plain";
        p.textContent = line.text;
        frag.appendChild(p);
      }
    });
    els.focusLyricsLines.appendChild(frag);

    const creditParts = [];
    if (data.writers && data.writers.length > 0) {
      creditParts.push("Авторы: " + data.writers.join(", "));
    }
    if (data.major) {
      creditParts.push(data.major);
    }
    if (data.source) {
      creditParts.push((data.word_synced ? "Пословная синхронизация: " : "Текст: ") + data.source);
    }
    if (creditParts.length > 0) {
      els.focusLyricsCredits.textContent = creditParts.join(" · ");
      els.focusLyricsCredits.hidden = false;
    }

    if (data.synced) {
      syncActiveLyricLine(state.positionSecs, true);
      startLyricsRaf();
    } else {
      els.focusLyricsScroll.scrollTop = 0;
    }
  }

  function syncActiveLyricLine(posSecs, forceCenter = false) {
    const tr = state.currentTrack;
    if (!tr) {
      syncInlineWaveLyric(null);
      return;
    }
    const data = state.lyricsCache.get(tr.id);
    if (!data || !data.synced || !data.lines || data.lines.length === 0) {
      syncInlineWaveLyric(null);
      return;
    }

    const lookahead = data.word_synced ? 0.04 : 0.15;
    const target = posSecs + lookahead;
    let nextIdx = -1;
    for (let i = 0; i < data.lines.length; i++) {
      const t = data.lines[i].time_secs;
      if (typeof t === "number" && t <= target) {
        nextIdx = i;
      } else if (typeof t === "number" && t > target) {
        break;
      }
    }

    const inlineLine = nextIdx >= 0 && data.lines[nextIdx] ? data.lines[nextIdx].text : "";
    syncInlineWaveLyric(inlineLine);

    if (!state.focusOpen || state.focusTab !== "lyrics") {
      state.activeLyricIdx = nextIdx;
      return;
    }

    const lineChanged = nextIdx !== state.activeLyricIdx;
    if (lineChanged || forceCenter) {
      const prevIdx = state.activeLyricIdx;
      state.activeLyricIdx = nextIdx;

      const children = els.focusLyricsLines.children;
      for (let i = 0; i < children.length; i++) {
        const el = children[i];
        el.classList.toggle("is-active", i === nextIdx);
        el.classList.toggle("is-passed", nextIdx >= 0 && i < nextIdx);
      }
      if (prevIdx >= 0 && prevIdx !== nextIdx) {
        resetLineWords(prevIdx);
      }

      if (nextIdx >= 0 && (forceCenter || Date.now() > state.lyricsUserScrollUntil)) {
        const activeEl = children[nextIdx];
        const scroller = els.focusLyricsScroll;
        if (activeEl && scroller) {
          const destTop = Math.max(0, activeEl.offsetTop - scroller.clientHeight * 0.4 + activeEl.clientHeight * 0.5);
          scroller.scrollTo({ top: destTop, behavior: forceCenter ? "auto" : "smooth" });
        }
      }
    }

    if (nextIdx >= 0) {
      updateLineWordProgress(nextIdx, posSecs);
    }
  }

  function setFocusTab(tab) {
    state.focusTab = tab === "lyrics" ? "lyrics" : "queue";
    const isQ = state.focusTab === "queue";
    updateFocusSource();
    els.btnFocusTabQueue.classList.toggle("is-active", isQ);
    els.btnFocusTabQueue.setAttribute("aria-selected", isQ ? "true" : "false");
    els.btnFocusTabLyrics.classList.toggle("is-active", !isQ);
    els.btnFocusTabLyrics.setAttribute("aria-selected", !isQ ? "true" : "false");
    els.focusQueuePane.hidden = !isQ;
    els.focusLyricsPane.hidden = isQ;
    if (isQ) {
      stopLyricsRaf();
      renderFocusQueue();
    } else {
      ensureFocusLyricsLoaded();
      startLyricsRaf();
    }
  }

  function openFocusOverlay(preferredTab) {
    state.focusOpen = true;
    els.focusOverlay.hidden = false;
    state.lyricsUserScrollUntil = 0;
    setFocusTab(preferredTab || state.focusTab || "queue");
    document.getElementById("focus-track-list").scrollTop = 0;
  }

  function closeFocusOverlay() {
    if (!state.focusOpen) return;
    stopLyricsRaf();
    state.focusOpen = false;
    els.focusOverlay.hidden = true;
    syncScope();
    if (state.inlineWaveLyrics && state.activeTab === "wave" && state.isLoaded && !state.isPaused) {
      startLyricsRaf();
    }
  }

  function updateSettingsUi() {
    if (els.setMinimizeTray) {
      els.setMinimizeTray.setAttribute("aria-checked", state.minimizeToTray ? "true" : "false");
    }
    if (els.setDiscordRpc) {
      els.setDiscordRpc.setAttribute("aria-checked", state.discordRpc ? "true" : "false");
    }
    if (els.setNormalizeVolume) {
      els.setNormalizeVolume.setAttribute("aria-checked", state.normalizeVolume ? "true" : "false");
    }
    if (els.setInlineLyrics) {
      els.setInlineLyrics.setAttribute("aria-checked", state.inlineWaveLyrics ? "true" : "false");
    }
    if (els.setAutostart) {
      els.setAutostart.setAttribute("aria-checked", state.autostart ? "true" : "false");
    }
    const cfRounded = Math.round(state.crossfadeSecs || 0);
    els.crossfadeBtns.forEach((btn) => {
      const val = Number(btn.dataset.crossfade || 0);
      btn.classList.toggle("is-active", val === cfRounded);
      btn.setAttribute("aria-pressed", String(val === cfRounded));
    });
    els.speedBtns.forEach((btn) => {
      const val = Number(btn.dataset.speed || 1);
      btn.classList.toggle("is-active", Math.abs(val - (state.playbackSpeed || 1)) < 0.03);
    });
    const bands = Array.isArray(state.eqBands) && state.eqBands.length === 5 ? state.eqBands : [0, 0, 0, 0, 0];
    els.eqBandInputs.forEach((inp) => {
      const idx = Number(inp.dataset.eqBand || 0);
      const val = Math.round(Number(bands[idx] || 0));
      inp.value = String(val);
      const badge = document.getElementById("eq-val-" + idx);
      if (badge) badge.textContent = (val > 0 ? "+" : "") + val + " дБ";
      const pctFromTop = ((9 - val) / 18) * 100;
      const thumb = document.getElementById("eq-thumb-" + idx);
      if (thumb) thumb.style.top = pctFromTop.toFixed(1) + "%";
      const fill = document.getElementById("eq-fill-" + idx);
      if (fill) {
        if (val >= 0) {
          fill.style.top = pctFromTop.toFixed(1) + "%";
          fill.style.height = (50 - pctFromTop).toFixed(1) + "%";
        } else {
          fill.style.top = "50%";
          fill.style.height = (pctFromTop - 50).toFixed(1) + "%";
        }
      }
    });
    const EQ_PRESETS = {
      flat: [0, 0, 0, 0, 0],
      bass: [6, 4, 0, -1, 1],
      club: [5, 3, 1, 3, 4],
      vocal: [-2, 1, 5, 4, 1],
      rock: [4, 2, -1, 3, 5],
    };
    els.eqPresetChips.forEach((chip) => {
      const p = EQ_PRESETS[chip.dataset.eqPreset] || null;
      const matches = p ? p.every((v, i) => Math.abs(v - Math.round(bands[i] || 0)) === 0) : false;
      chip.classList.toggle("is-active", matches);
    });
    if (!state.inlineWaveLyrics) {
      syncInlineWaveLyric(null);
    }
  }

  function formatSleepRemaining(secs) {
    const total = Math.max(0, Math.floor(secs || 0));
    const m = Math.floor(total / 60);
    const s = total % 60;
    return m + ":" + (s < 10 ? "0" + s : String(s));
  }

  function updateSleepTimerUi() {
    const mode = state.sleepTimerMode || "off";
    const rem = state.sleepTimerRemainingSecs;
    els.sleepChips.forEach((chip) => {
      const m = chip.dataset.sleepMode;
      let active = false;
      if (mode === "off") active = m === "off";
      else if (mode === "end_of_track") active = m === "end_of_track";
      else if (mode === "timer" && typeof rem === "number") {
        // Highlight closest chip only if no custom tracking, or keep off from lighting all
        active = false;
      }
      chip.classList.toggle("is-active", active);
    });
    const isActive = mode !== "off";
    const label = mode === "end_of_track"
      ? "До конца"
      : mode === "timer" && typeof rem === "number"
        ? formatSleepRemaining(rem)
        : "";
    if (els.sleepTimerBadge) {
      els.sleepTimerBadge.hidden = !isActive;
      els.sleepTimerBadge.textContent = label;
    }
    if (els.userSleepPill) {
      els.userSleepPill.hidden = !isActive;
      els.userSleepPill.textContent = mode === "end_of_track" ? "Трек" : label;
    }
  }

  function setSettingsTab(tabKey) {
    const target = els.settingsPanes[tabKey] ? tabKey : "sound";
    els.settingsTabs.forEach((btn) => {
      const active = btn.dataset.settingsTab === target;
      btn.classList.toggle("is-active", active);
      btn.setAttribute("aria-selected", active ? "true" : "false");
    });
    Object.entries(els.settingsPanes).forEach(([key, pane]) => {
      if (pane) pane.hidden = key !== target;
    });
  }

  els.settingsTabs.forEach((btn) => {
    btn.addEventListener("click", () => {
      setSettingsTab(btn.dataset.settingsTab || "sound");
    });
  });

  function openSettingsModal() {
    closeWavePopovers();
    if (els.settingsModal) {
      updateSettingsUi();
      els.settingsModal.hidden = false;
      els.appView.classList.add("is-settings-open");
    }
  }

  function closeSettingsModal() {
    if (els.settingsModal) els.settingsModal.hidden = true;
    els.appView.classList.remove("is-settings-open");
    syncScope();
  }

  if (els.btnOpenSettings) {
    els.btnOpenSettings.addEventListener("click", openSettingsModal);
  }
  if (els.btnCloseSettings) {
    els.btnCloseSettings.addEventListener("click", closeSettingsModal);
  }
  if (els.settingsModal) {
    els.settingsModal.addEventListener("click", (e) => {
      if (e.target === els.settingsModal) closeSettingsModal();
    });
  }
  if (els.setMinimizeTray) {
    els.setMinimizeTray.addEventListener("click", () => {
      sendIpc({ cmd: "update_settings", minimize_to_tray: !state.minimizeToTray });
    });
  }
  if (els.setDiscordRpc) {
    els.setDiscordRpc.addEventListener("click", () => {
      sendIpc({ cmd: "update_settings", discord_rpc: !state.discordRpc });
    });
  }
  if (els.setNormalizeVolume) {
    els.setNormalizeVolume.addEventListener("click", () => {
      sendIpc({ cmd: "update_settings", normalize_volume: !state.normalizeVolume });
    });
  }
  if (els.setInlineLyrics) {
    els.setInlineLyrics.addEventListener("click", () => {
      sendIpc({ cmd: "update_settings", inline_wave_lyrics: !state.inlineWaveLyrics });
    });
  }
  if (els.setAutostart) {
    els.setAutostart.addEventListener("click", () => {
      sendIpc({ cmd: "update_settings", autostart: !state.autostart });
    });
  }
  els.crossfadeBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      const secs = Number(btn.dataset.crossfade || 0);
      sendIpc({ cmd: "update_settings", crossfade_secs: secs });
    });
  });
  els.speedBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      const speed = Number(btn.dataset.speed || 1);
      sendIpc({ cmd: "update_settings", playback_speed: speed });
    });
  });
  const EQ_PRESET_VALUES = {
    flat: [0, 0, 0, 0, 0],
    bass: [6, 4, 0, -1, 1],
    club: [5, 3, 1, 3, 4],
    vocal: [-2, 1, 5, 4, 1],
    rock: [4, 2, -1, 3, 5],
  };
  els.eqPresetChips.forEach((chip) => {
    chip.addEventListener("click", () => {
      const next = EQ_PRESET_VALUES[chip.dataset.eqPreset];
      if (next) {
        state.eqBands = next.slice();
        updateSettingsUi();
        sendIpc({ cmd: "update_settings", eq_bands: state.eqBands });
      }
    });
  });
  els.eqBandInputs.forEach((inp) => {
    inp.addEventListener("input", () => {
      const idx = Number(inp.dataset.eqBand || 0);
      const val = Number(inp.value || 0);
      const next = (Array.isArray(state.eqBands) && state.eqBands.length === 5 ? state.eqBands : [0, 0, 0, 0, 0]).slice();
      next[idx] = val;
      state.eqBands = next;
      updateSettingsUi();
      sendIpc({ cmd: "update_settings", eq_bands: next });
    });
  });
  if (els.btnEqReset) {
    els.btnEqReset.addEventListener("click", () => {
      state.eqBands = [0, 0, 0, 0, 0];
      updateSettingsUi();
      sendIpc({ cmd: "update_settings", eq_bands: state.eqBands });
    });
  }
  if (els.btnCopyLyrics) {
    els.btnCopyLyrics.addEventListener("click", () => {
      const tr = state.currentTrack;
      const data = tr ? state.lyricsCache.get(tr.id) : null;
      if (!data || !Array.isArray(data.lines) || data.lines.length === 0) return;
      const text = data.lines
        .map((l) => (l.text || "").trim())
        .filter((s) => s && s !== "♪")
        .join("\n");
      if (text && navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
        navigator.clipboard.writeText(text).then(() => {
          els.btnCopyLyrics.textContent = "Скопировано";
          setTimeout(() => {
            if (els.btnCopyLyrics) els.btnCopyLyrics.textContent = "Копировать текст";
          }, 1600);
        }).catch(() => {});
      }
    });
  }

  els.sleepChips.forEach((chip) => {
    chip.addEventListener("click", () => {
      const mode = chip.dataset.sleepMode || "off";
      sendIpc({ cmd: "set_sleep_timer", mode });
    });
  });

  els.btnFocusClearUpcoming.addEventListener("click", () => sendIpc({ cmd: "queue_clear_upcoming" }));

  if (els.waveInlineLyric) {
    els.waveInlineLyric.addEventListener("click", () => openFocusOverlay("lyrics"));
  }

  els.btnFocusDock.addEventListener("click", () => openFocusOverlay("queue"));
  document.getElementById("btn-wave-expand").onclick = () => {
    closeWavePopovers();
    openFocusOverlay("queue");
  };
  els.dockThumb.addEventListener("click", () => openFocusOverlay("queue"));
  els.btnDockLyrics.addEventListener("click", () => openFocusOverlay("lyrics"));
  els.btnWaveLyrics.addEventListener("click", () => openFocusOverlay("lyrics"));
  els.btnFocusClose.addEventListener("click", closeFocusOverlay);
  els.btnFocusTabQueue.addEventListener("click", () => setFocusTab("queue"));
  els.btnFocusTabLyrics.addEventListener("click", () => setFocusTab("lyrics"));

  els.btnFocusPlay.addEventListener("click", () => {
    if (state.currentTrack && state.isLoaded) sendIpc({ cmd: "toggle_play" });
    else playOrToggleWave();
  });
  els.btnFocusNext.addEventListener("click", () => sendIpc({ cmd: "next_track" }));
  els.btnFocusPrev.addEventListener("click", () => sendIpc({ cmd: "prev_track" }));
  els.btnFocusShuffle.addEventListener("click", () => sendIpc({ cmd: "toggle_shuffle" }));
  els.btnFocusRepeat.addEventListener("click", () => sendIpc({ cmd: "cycle_repeat" }));

  ["wheel", "touchstart", "pointerdown"].forEach((evt) => {
    els.focusLyricsScroll.addEventListener(
      evt,
      () => {
        state.lyricsUserScrollUntil = Date.now() + 3500;
      },
      { passive: true }
    );
  });

  [els.btnWaveLike, els.btnDockLike, els.btnFocusLike].forEach((b) =>
    b.addEventListener("click", () => {
      if (state.currentTrack) {
        sendIpc({ cmd: "toggle_like", track_id: state.currentTrack.id });
      }
    })
  );

  function bindSeek(rangeEl) {
    const tip = document.createElement("output");
    tip.className = "seek-tip";
    tip.hidden = true;
    tip.setAttribute("aria-hidden", "true");
    rangeEl.parentElement.append(tip);
    rangeEl.step = "0.01";
    let lastSent = -1;
    let lastTime = -Infinity;
    function preview(event) {
      if (!state.currentTrack) return;
      const rect = rangeEl.getBoundingClientRect();
      const p = Math.min(1, Math.max(0, (event.clientX - rect.left - 4) / Math.max(1, rect.width - 8)));
      tip.value = formatTime(p * Number(rangeEl.max));
      tip.style.left = (4 + p * (rect.width - 8)) + "px";
      tip.hidden = false;
    }
    rangeEl.addEventListener("pointermove", preview);
    rangeEl.addEventListener("pointerdown", preview);
    rangeEl.addEventListener("pointerleave", () => tip.hidden = true);
    function seek(final) {
      if (!state.currentTrack) return;
      const secs = rangeEl.valueAsNumber || 0;
      state.isSeeking = !final;
      state.positionSecs = state.posAnchorSecs = secs;
      state.posAnchorPerf = performance.now();
      updatePlaybackControlsUi();
      if (lastSent !== secs && (final || performance.now() - lastTime >= 45)) {
        lastSent = secs;
        lastTime = performance.now();
        sendIpc({ cmd: "seek", secs });
      }
      if (final) { lastSent = -1; lastTime = -Infinity; }
    }
    rangeEl.addEventListener("input", () => seek(false));
    rangeEl.addEventListener("change", () => seek(true));
    rangeEl.addEventListener("pointercancel", () => { tip.hidden = true; seek(true); });
    rangeEl.addEventListener("pointerup", () => {
      if (state.isSeeking) requestAnimationFrame(() => { if (state.isSeeking) seek(true); });
    });
  }
  bindSeek(els.seekRange);
  bindSeek(els.waveSeekRange);
  bindSeek(els.focusSeekRange);

  function bindVolume(rangeEl) {
    rangeEl.addEventListener("input", () => {
      const vol = parseFloat(rangeEl.value);
      state.volume = vol;
      if (vol > 0) state.prevVolume = vol;
      updateVolumeUi();
      sendIpc({ cmd: "set_volume", vol });
    });
  }
  bindVolume(els.volumeRange);
  bindVolume(els.waveVolumeRange);

  function toggleMute() {
    if (state.volume > 0) {
      state.prevVolume = state.volume;
      state.volume = 0;
    } else {
      state.volume = state.prevVolume > 0 ? state.prevVolume : 0.8;
    }
    updateVolumeUi();
    sendIpc({ cmd: "set_volume", vol: state.volume });
  }
  els.btnMute.addEventListener("click", toggleMute);
  els.btnWaveMute.addEventListener("click", toggleMute);

  els.dockVolWrap.addEventListener("wheel", (e) => {
    e.preventDefault();
    const delta = e.deltaY < 0 ? 0.05 : -0.05;
    const nextVol = Math.round(Math.min(1, Math.max(0, state.volume + delta)) * 100) / 100;
    state.volume = nextVol;
    if (nextVol > 0) state.prevVolume = nextVol;
    updateVolumeUi();
    sendIpc({ cmd: "set_volume", vol: nextVol });
  }, { passive: false });

  document.addEventListener(
    "contextmenu",
    (e) => {
      e.preventDefault();
    },
    true
  );

  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      if (els.settingsModal && !els.settingsModal.hidden) {
        closeSettingsModal();
        return;
      }
      if (!els.plModal.hidden) {
        closePlaylistModal();
        return;
      }
      if (!els.trackCtxMenu.hidden) {
        closeTrackContextMenu();
        return;
      }
      if (state.focusOpen) {
        closeFocusOverlay();
        return;
      }
      if (els.brandPopover && !els.brandPopover.hidden) {
        els.brandPopover.hidden = true;
        els.btnBrandHome.setAttribute("aria-expanded", "false");
        return;
      }
      if (!els.userPopover.hidden) {
        els.userPopover.hidden = true;
        els.btnUserMenu.setAttribute("aria-expanded", "false");
        return;
      }
      if (!els.waveQueueDrawer.hidden) {
        els.waveQueueDrawer.hidden = true;
        els.btnWaveQueue.classList.remove("is-active");
        els.btnWaveQueue.setAttribute("aria-expanded", "false");
        return;
      }
    }
    const tag = document.activeElement && document.activeElement.tagName;
    if (tag === "INPUT" || tag === "TEXTAREA") return;
    if (els.appView.hidden) return;
    if (e.code === "Space") {
      e.preventDefault();
      if (state.activeTab === "wave") {
        playOrToggleWave();
      } else {
        sendIpc({ cmd: "toggle_play" });
      }
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      if (e.ctrlKey) {
        sendIpc({ cmd: "next_track" });
      } else if (state.currentTrack && state.isLoaded) {
        const total = Math.max(1, state.currentTrack.duration_secs || 0);
        const secs = Math.min(total, state.positionSecs + 5);
        state.positionSecs = secs;
        state.posAnchorSecs = secs;
        state.posAnchorPerf = performance.now();
        updatePlaybackControlsUi();
        sendIpc({ cmd: "seek", secs });
      }
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      if (e.ctrlKey) {
        sendIpc({ cmd: "prev_track" });
      } else if (state.currentTrack && state.isLoaded) {
        const secs = Math.max(0, state.positionSecs - 5);
        state.positionSecs = secs;
        state.posAnchorSecs = secs;
        state.posAnchorPerf = performance.now();
        updatePlaybackControlsUi();
        sendIpc({ cmd: "seek", secs });
      }
    } else if (e.key === "/") {
      e.preventDefault();
      switchTab("search");
    } else if ((e.key === "f" || e.key === "F" || e.key === "а" || e.key === "А") && state.currentTrack) {
      e.preventDefault();
      if (state.focusOpen) closeFocusOverlay();
      else openFocusOverlay(state.focusTab || "queue");
    } else if ((e.key === "l" || e.key === "L" || e.key === "д" || e.key === "Д") && state.currentTrack) {
      e.preventDefault();
      sendIpc({ cmd: "toggle_like", track_id: state.currentTrack.id });
    }
  });

  // Incoming Events from Rust Backend
  window.__yamEvent = function (ev) {
    if (!ev || !ev.type) return;

    switch (ev.type) {
      case "scope": {
        scopeRequest = 0;
        const canvas = activeScope();
        if (canvas && ev.mode === scopeMode && state.isLoaded && !state.isPaused && state.volume) {
          drawScope(canvas, ev.samples);
        }
        syncScope();
        break;
      }
      case "ready":
        els.authView.classList.toggle("is-starting", !!ev.has_token);
        if (ev.version) {
          state.appVersion = ev.version;
          if (els.appVersionLabel) els.appVersionLabel.textContent = "v" + ev.version;
        }
        state.volume = ev.volume ?? 0.8;
        state.prevVolume = state.volume > 0 ? state.volume : 0.8;
        updateVolumeUi();
        state.shuffle = Boolean(ev.shuffle);
        state.repeat = ev.repeat || "off";
        updateModesUi();
        state.minimizeToTray = Boolean(ev.minimize_to_tray);
        state.discordRpc = Boolean(ev.discord_rpc);
        state.crossfadeSecs = Number(ev.crossfade_secs ?? 2);
        state.normalizeVolume = Boolean(ev.normalize_volume);
        state.inlineWaveLyrics = Boolean(ev.inline_wave_lyrics);
        state.eqBands = Array.isArray(ev.eq_bands) && ev.eq_bands.length === 5 ? ev.eq_bands : [0, 0, 0, 0, 0];
        state.playbackSpeed = Number(ev.playback_speed || 1);
        state.autostart = Boolean(ev.autostart);
        updateSettingsUi();
        state.sleepTimerMode = ev.sleep_timer_mode || "off";
        state.sleepTimerRemainingSecs = typeof ev.sleep_timer_remaining_secs === "number" ? ev.sleep_timer_remaining_secs : null;
        updateSleepTimerUi();
        if (ev.player_error) showError(ev.player_error);
        if (ev.has_token) {
          setAuthStatus("Выполняю вход…", false);
        }
        break;

      case "window_state": {
        const maxed = Boolean(ev.maximized);
        [els.btnWinMax, els.authWinMax].filter(Boolean).forEach((b) => {
          b.classList.toggle("is-maximized", maxed);
          b.setAttribute("aria-label", maxed ? "Восстановить окно" : "Развернуть окно");
        });
        break;
      }

      case "update_status":
        if (ev.silent && ev.status === "error") break;
        els.updateStatusText.hidden = false;
        if (ev.status === "up_to_date") {
          els.btnCheckUpdates.disabled = false;
          els.btnInstallUpdate.hidden = true;
          if (els.brandUpdateBadge) els.brandUpdateBadge.hidden = true;
          els.updateBanner.hidden = true;
          state.pendingUpdate = null;
          els.updateStatusText.textContent = "Установлена актуальная версия (v" + state.appVersion + ")";
        } else if (ev.status === "available") {
          const verStr = ev.latest_version || "";
          els.btnCheckUpdates.disabled = false;
          state.pendingUpdate = { url: ev.asset_url, asset_name: ev.asset_name || "YamRust-Setup.exe" };
          els.btnInstallUpdate.hidden = false;
          els.btnInstallUpdate.disabled = false;
          if (els.brandUpdateBadge) els.brandUpdateBadge.hidden = false;
          els.updateStatusText.textContent = "Доступна версия " + verStr;
          els.updateBannerText.textContent = "Доступно обновление";
          els.updateBannerVer.textContent = verStr;
          els.updateBannerVer.hidden = !verStr;
          els.btnBannerUpdate.disabled = false;
          if (!state.updateBannerDismissed) {
            els.updateBanner.hidden = false;
          }
        } else if (ev.status === "downloading") {
          const pct = ev.progress || 0;
          els.updateStatusText.textContent = "Скачивание установщика: " + pct + "%";
          els.updateBannerText.textContent = "Скачивание: " + pct + "%";
        } else if (ev.status === "installing") {
          els.updateStatusText.textContent = "Запускаю установщик…";
          els.updateBannerText.textContent = "Запускаю установщик…";
        } else if (ev.status === "error") {
          els.btnCheckUpdates.disabled = false;
          if (state.pendingUpdate) {
            els.btnInstallUpdate.disabled = false;
            els.btnBannerUpdate.disabled = false;
          }
          els.updateStatusText.textContent = ev.message || "Ошибка обновления";
        }
        break;

      case "auth_required":
        els.authView.classList.remove("is-starting");
        state.account = null;
        state.currentTrack = null;
        state.queue = [];
        state.queueIndex = -1;
        state.queueSource = "";
        state.lyricsCache.clear();
        state.waveTracks = [];
        state.activeMood = "all";
        state.activeWaveDiversity = "default";
        state.activeWaveLanguage = "any";
        finishTuning();
        updateWaveSubline();
        setBrowserPending(false);
        state.lastCollectionRefreshAt = 0;
        state.isLoaded = false;
        state.isPaused = true;
        closeFocusOverlay();
        els.appView.hidden = true;
        els.authView.hidden = false;
        setAuthStatus("", false);
        els.btnTokenSubmit.disabled = false;
        break;

      case "logged_in": {
        setBrowserPending(false);
        els.tokenInput.value = "";
        state.account = ev.account;
        els.authView.hidden = true;
        els.appView.hidden = false;
        els.btnTokenSubmit.disabled = false;
        renderAccountProfile(ev.account);
        state.loadingWave = true;
        state.loadingLikes = true;
        state.loadingHome = true;
        renderWave();
        state.dirty.home = true;
        state.dirty.collection = true;
        state.dirty.likes = true;
        state.activeTab = "";
        switchTab("wave");
        requestAnimationFrame(() => {
          const active = document.querySelector(".nav-tab.is-active");
          if (active) moveNavIndicator(active);
        });
        break;
      }

      case "login_error":
        els.authView.classList.remove("is-starting");
        els.btnTokenSubmit.disabled = false;
        setAuthStatus(ev.message || "", Boolean(ev.message));
        setBrowserPending(false);
        break;

      case "home_feed":
        state.homeData = ev.data || null;
        state.loadingHome = false;
        if (state.activeTab === "home") {
          renderHome();
        } else {
          state.dirty.home = true;
        }
        if (state.activeTab === "search" && !state.searchData && state.searchLandingTab === "popular") {
          renderSearch();
        } else {
          state.dirty.search = true;
        }
        break;

      case "liked_tracks":
        state.likedTracks = ev.tracks || [];
        state.likedIds = new Set(ev.liked_ids || []);
        state.loadingLikes = false;
        renderLikesGenreChips();
        els.likesCountBadge.textContent = formatTrackCount(state.likedTracks.length);
        els.likesTotalTime.textContent = formatCollectionDuration(state.likedTracks);
        if (state.activeTab === "collection") {
          renderCollectionView();
          if (!els.likesDetailView.hidden) renderLikes();
        } else {
          state.dirty.collection = true;
          state.dirty.likes = true;
        }
        state.likedIds.forEach((id) => syncLikedRows(id, true));
        syncNowPlayingLikeButtons();
        break;

      case "playlists":
        state.playlists = ev.playlists || [];
        if (state.activeTab === "collection") {
          renderPlaylistsGrid();
        } else {
          state.dirty.collection = true;
        }
        break;

      case "liked_artists":
        state.likedArtists = ev.artists || [];
        if (state.activeTab === "collection") {
          renderLikedArtists();
        } else {
          state.dirty.collection = true;
        }
        break;

      case "liked_albums":
        state.likedAlbums = ev.albums || [];
        state.likedAlbumIds = new Set(state.likedAlbums.map((a) => String(a.id)));
        if (state.activeTab === "collection") {
          renderLikedAlbums();
        } else {
          state.dirty.collection = true;
        }
        break;

      case "playlist_tracks":
        if (state.activePlaylist && state.activePlaylist.kind === ev.kind) {
          state.playlistTracks = ev.tracks || [];
          state.loadingPlaylist = false;
          renderPlaylistGenreChips();
          if (state.activeTab === "collection" && !els.playlistDetailView.hidden) {
            renderPlaylistDetail();
          } else {
            state.dirty.playlist = true;
          }
        }
        break;

      case "playlist_created":
        if (ev.playlist) {
          openPlaylistFromAnyTab(ev.playlist, false);
        }
        break;

      case "playlist_deleted":
        if (state.activePlaylist && state.activePlaylist.kind === ev.kind) {
          closePlaylistDetail();
        }
        break;

      case "playlist_renamed":
        if (state.activePlaylist && state.activePlaylist.kind === ev.kind) {
          state.activePlaylist.title = ev.title || state.activePlaylist.title;
          els.playlistDetailTitle.textContent = state.activePlaylist.title;
        }
        break;

      case "playlist_track_added":
        if (state.activePlaylist && state.activePlaylist.kind === ev.kind) {
          state.activePlaylist.track_count = ev.track_count;
          els.playlistDetailCount.textContent = formatTrackCount(ev.track_count);
        }
        break;

      case "search_all":
        state.searchData = ev.data || null;
        state.loadingSearch = false;
        if (state.activeTab === "search" && !state.showingEntity) {
          renderSearch();
        } else {
          state.dirty.search = true;
        }
        break;

      case "stations":
        state.stations = ev.stations || [];
        if (state.activeTab === "search" && !state.searchData && state.searchLandingTab === "popular") {
          renderSearchStations();
        } else {
          state.dirty.search = true;
        }
        break;

      case "wave_tracks":
        {
          state.waveTracks = ev.tracks || [];
          state.loadingWave = false;
          if (state.activeTab === "wave") {
            renderWave();
          } else {
            state.dirty.wave = true;
          }
          updateWaveSubline();
          if (!state.currentTrack && state.waveTracks.length > 0) {
            const first = state.waveTracks[0];
            renderCredits(els.waveHeading, first);
            els.waveCover.classList.toggle("is-clickable", Boolean(first.album_id));
            applyArtistBackdrop(first.artist_cover || null);
            setArtImage(els.waveCover, els.waveCoverFallback, first.cover_lg || first.cover_sm, 214);
            extractCoverPalette(first.cover_sm || first.cover_lg);
            els.waveHeroTitle.textContent = first.title;
            els.waveExplicitBadge.hidden = !first.explicit;
            const subAlb = first.album && first.album !== first.title ? first.album : "";
            els.waveHeroArtist.hidden = !subAlb;
            els.waveHeroArtist.textContent = subAlb;
          }
        }
        break;

      case "artist_visual":
        if (ev.track_id && ev.artist_cover) {
          if (state.currentTrack && state.currentTrack.id === ev.track_id) {
            state.currentTrack.artist_cover = ev.artist_cover;
            if (state.currentTrack.artist_id) {
              state.artistCoverCache.set(state.currentTrack.artist_id, ev.artist_cover);
            }
            applyArtistBackdrop(ev.artist_cover);
          }
        }
        break;

      case "queue_updated":
        state.queue = ev.tracks || [];
        state.queueIndex = typeof ev.index === "number" ? ev.index : -1;
        state.queueSource = ev.source || "";
        if (state.tuning && state.queueSource === "wave") {
          state.waveTracks = state.queue;
          finishTuning();
        }
        if (state.focusOpen) updateFocusSource();
        updateWaveSubline();
        if (state.activeTab === "wave") {
          renderWave();
        } else {
          state.dirty.wave = true;
        }
        if (state.focusOpen && state.focusTab === "queue") {
          renderFocusQueue();
        }
        break;

      case "settings_updated":
        state.minimizeToTray = Boolean(ev.minimize_to_tray);
        state.discordRpc = Boolean(ev.discord_rpc);
        state.crossfadeSecs = Number(ev.crossfade_secs ?? 2);
        state.normalizeVolume = Boolean(ev.normalize_volume);
        state.inlineWaveLyrics = Boolean(ev.inline_wave_lyrics);
        if (Array.isArray(ev.eq_bands) && ev.eq_bands.length === 5) state.eqBands = ev.eq_bands;
        if (typeof ev.playback_speed === "number") state.playbackSpeed = ev.playback_speed;
        state.autostart = Boolean(ev.autostart);
        updateSettingsUi();
        if (state.inlineWaveLyrics && state.currentTrack) {
          if (!state.lyricsCache.has(state.currentTrack.id)) {
            ensureFocusLyricsLoaded();
          } else {
            syncActiveLyricLine(state.positionSecs);
          }
          if (state.activeTab === "wave" && !state.focusOpen && state.isLoaded && !state.isPaused) {
            startLyricsRaf();
          }
        }
        break;

      case "sleep_timer_state":
        state.sleepTimerMode = ev.mode || "off";
        state.sleepTimerRemainingSecs = typeof ev.remaining_secs === "number" ? ev.remaining_secs : null;
        updateSleepTimerUi();
        break;

      case "track_lyrics":
        if (ev.lyrics && ev.lyrics.track_id) {
          state.lyricsCache.set(ev.lyrics.track_id, ev.lyrics);
          if (state.loadingLyricsTrackId === ev.lyrics.track_id) {
            state.loadingLyricsTrackId = null;
          }
          if (
            state.focusOpen &&
            state.focusTab === "lyrics" &&
            state.currentTrack &&
            state.currentTrack.id === ev.lyrics.track_id
          ) {
            renderFocusLyrics();
          } else if (
            state.inlineWaveLyrics &&
            state.currentTrack &&
            state.currentTrack.id === ev.lyrics.track_id
          ) {
            syncActiveLyricLine(state.positionSecs);
            if (state.activeTab === "wave" && !state.focusOpen && state.isLoaded && !state.isPaused) {
              startLyricsRaf();
            }
          }
        }
        break;

      case "now_playing":
        if (state.currentTrack?.id !== ev.track?.id) state.isSeeking = false;
        state.currentTrack = ev.track;
        if (typeof ev.index === "number") {
          state.queueIndex = ev.index;
        }
        state.isLoadingTrack = Boolean(ev.loading);
        if (ev.loading) {
          state.positionSecs = 0;
          state.posAnchorSecs = 0;
          state.posAnchorPerf = performance.now();
        }
        renderNowPlaying();
        syncPlayingRows();
        break;

      case "playback_tick": {
        const wasPlaying = state.isLoaded && !state.isPaused;
        state.isLoaded = Boolean(ev.is_loaded);
        state.isPaused = Boolean(ev.is_paused);
        state.audioEnergy = typeof ev.energy === "number" ? ev.energy : 0;
        const nowPlaying = state.isLoaded && !state.isPaused;
        if (!state.isSeeking) {
          state.positionSecs = ev.position_secs || 0;
          state.posAnchorSecs = state.positionSecs;
          state.posAnchorPerf = performance.now();
        }
        updatePlaybackControlsUi();
        if (wasPlaying !== nowPlaying) {
          syncPlayingRows();
        }
        break;
      }

      case "modes_updated":
        state.shuffle = Boolean(ev.shuffle);
        state.repeat = ev.repeat || "off";
        updateModesUi();
        break;

      case "like_toggled":
        if (ev.liked) {
          state.likedIds.add(ev.track_id);
          if (!state.likedTracks.some((t) => t && t.id === ev.track_id)) {
            const added = findKnownTrackById(ev.track_id);
            if (added) {
              state.likedTracks = [added, ...state.likedTracks];
            }
          }
        } else {
          state.likedIds.delete(ev.track_id);
          state.likedTracks = state.likedTracks.filter((t) => t && t.id !== ev.track_id);
        }
        syncLikedRows(ev.track_id, ev.liked);
        if (state.currentTrack && state.currentTrack.id === ev.track_id) {
          syncNowPlayingLikeButtons();
        }
        els.colLikesBadge.textContent = formatTrackCount(state.likedTracks.length);
        els.likesCountBadge.textContent = formatTrackCount(state.likedTracks.length);
        els.likesTotalTime.textContent = formatCollectionDuration(state.likedTracks);
        if (state.activeTab === "collection" && !state.showingEntity) {
          renderCollectionView();
          if (!els.likesDetailView.hidden) renderLikes();
        } else {
          state.dirty.collection = true;
          state.dirty.likes = true;
        }
        break;

      case "releases": {
        const top = state.entityHistory.at(-1);
        if (!ev.error) discographies.set(ev.artist_id, ev.albums || []);
        if (state.showingEntity && top?.kind === "releases" && top.id === ev.artist_id) {
          if (ev.error) {
            document.getElementById("releases-status").textContent = "Не удалось загрузить дискографию.";
            document.getElementById("releases-retry").hidden = false;
          } else openReleases(top.id, top.name, false);
        }
        break;
      }
      case "artist_page":
        if (ev.artist) {
          state.artistPageCache.set(ev.artist.id, { artist: ev.artist, liked: Boolean(ev.liked) });
          const top = state.entityHistory[state.entityHistory.length - 1];
          if (state.showingEntity && top && top.kind === "artist" && top.id === ev.artist.id) {
            renderArtistPage(ev.artist, Boolean(ev.liked));
          }
        }
        break;

      case "album_page":
        if (ev.album) {
          const isLiked = Boolean(ev.liked);
          if (isLiked) state.likedAlbumIds.add(String(ev.album.id));
          state.albumPageCache.set(ev.album.id, { album: ev.album, liked: isLiked });
          const top = state.entityHistory[state.entityHistory.length - 1];
          if (state.showingEntity && top && top.kind === "album" && top.id === ev.album.id) {
            renderAlbumPage(ev.album, isLiked);
          }
        }
        break;

      case "album_like_toggled":
        if (ev.album_id) {
          if (ev.liked) state.likedAlbumIds.add(String(ev.album_id));
          else state.likedAlbumIds.delete(String(ev.album_id));
          const cached = state.albumPageCache.get(ev.album_id);
          if (cached) cached.liked = Boolean(ev.liked);
          const curAlb = state.currentAlbumPage && (state.currentAlbumPage.album || state.currentAlbumPage);
          if (curAlb && String(curAlb.id) === String(ev.album_id)) {
            state.currentAlbumPage.liked = Boolean(ev.liked);
            els.btnAlbumLike.classList.toggle("is-liked", Boolean(ev.liked));
            els.btnAlbumLike.setAttribute("aria-pressed", ev.liked ? "true" : "false");
          }
        }
        break;

      case "artist_like_toggled":
        if (ev.artist_id) {
          const cached = state.artistPageCache.get(ev.artist_id);
          if (cached) cached.liked = Boolean(ev.liked);
          if (state.currentArtistPage && state.currentArtistPage.artist.id === ev.artist_id) {
            state.currentArtistPage.liked = Boolean(ev.liked);
            els.btnArtistLike.classList.toggle("is-liked", Boolean(ev.liked));
            els.btnArtistLike.setAttribute("aria-pressed", ev.liked ? "true" : "false");
          }
          if (state.searchData && state.searchData.best_artist && state.searchData.best_artist.id === ev.artist_id) {
            els.btnSearchBestLike.classList.toggle("is-liked", Boolean(ev.liked));
            els.btnSearchBestLike.setAttribute("aria-pressed", ev.liked ? "true" : "false");
          }
        }
        break;

      case "error":
        if (state.tuning && /волны|волна/i.test(ev.message)) finishTuning(true);
        state.loadingWave = false;
        state.loadingHome = false;
        state.loadingLikes = false;
        state.loadingPlaylist = false;
        state.loadingSearch = false;
        state.isLoadingTrack = false;
        if (state.showingEntity && !els.entityLoading.hidden) {
          els.entityLoading.hidden = true;
          els.entityError.hidden = false;
          els.entityErrorDesc.textContent = ev.message || "Не удалось загрузить страницу.";
        }
        showError(ev.message || "Неизвестная ошибка");
        if (state.activeTab === "wave") renderWave();
        if (state.activeTab === "home") renderHome();
        if (state.activeTab === "collection") {
          renderCollectionView();
          if (!els.likesDetailView.hidden) renderLikes();
          if (!els.playlistDetailView.hidden) renderPlaylistDetail();
        }
        if (state.activeTab === "search") renderSearch();
        updatePlaybackControlsUi();
        break;
    }
  };

  sendIpc({ cmd: "init" });

  // Load external fonts asynchronously after UI scripts initialize so slow/blocked CDNs never stall buttons.
  const fontLink = document.createElement("link");
  fontLink.rel = "stylesheet";
  fontLink.href =
    "https://fonts.googleapis.com/css2?family=Golos+Text:wght@400;500;600;700&family=JetBrains+Mono:wght@400;500&display=swap";
  document.head.appendChild(fontLink);
})();
