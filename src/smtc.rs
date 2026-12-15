use std::ffi::c_void;
use std::path::Path;
use std::time::Duration;

use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};

#[cfg(target_os = "windows")]
const ICON_ICO_BYTES: &[u8] = include_bytes!("../assets/icon.ico");
#[cfg(target_os = "windows")]
const AUMID: &str = "YamRust.Desktop";

#[derive(Debug, Clone)]
pub enum SmtcAction {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    SeekBySecs(f64),
    SetPositionSecs(f64),
}

pub struct SmtcController {
    controls: MediaControls,
}

#[cfg(target_os = "windows")]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(target_os = "windows")]
fn write_hkcu_sz(subkey: &str, value_name: &str, data: &str) {
    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    const KEY_WRITE: u32 = 0x20006;
    const REG_SZ: u32 = 1;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegCreateKeyExW(
            hkey: isize,
            sub_key: *const u16,
            reserved: u32,
            class: *const u16,
            options: u32,
            sam_desired: u32,
            security_attrs: *const c_void,
            result: *mut isize,
            disposition: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            hkey: isize,
            value_name: *const u16,
            reserved: u32,
            value_type: u32,
            data: *const u8,
            cb_data: u32,
        ) -> i32;
        fn RegCloseKey(hkey: isize) -> i32;
    }

    let subkey_w = to_wide(subkey);
    let name_w = to_wide(value_name);
    let val_w = to_wide(data);
    unsafe {
        let mut hkey: isize = 0;
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey_w.as_ptr(),
            0,
            std::ptr::null(),
            0,
            KEY_WRITE,
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        ) == 0
        {
            let _ = RegSetValueExW(
                hkey,
                name_w.as_ptr(),
                0,
                REG_SZ,
                val_w.as_ptr() as *const u8,
                (val_w.len() * 2) as u32,
            );
            let _ = RegCloseKey(hkey);
        }
    }
}

#[cfg(target_os = "windows")]
unsafe fn set_prop_lpwstr(
    store: &windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore,
    key: &windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY,
    value: &str,
) {
    use std::mem::ManuallyDrop;
    use windows::core::PWSTR;
    use windows::Win32::System::Com::StructuredStorage::{
        PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
    };
    use windows::Win32::System::Com::VARENUM;

    let mut wide = to_wide(value);
    let pv = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VARENUM(31),
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 {
                    pwszVal: PWSTR(wide.as_mut_ptr()),
                },
            }),
        },
    });
    let _ = store.SetValue(key, &*pv);
}

#[cfg(target_os = "windows")]
fn ensure_start_menu_shortcut(icon_path: &Path) {
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    let Ok(exe_path) = std::env::current_exe() else {
        return;
    };
    let Some(appdata) = dirs::data_dir() else {
        return;
    };
    let programs_dir = appdata
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs");
    let _ = std::fs::create_dir_all(&programs_dir);
    let lnk_path = programs_dir.join("YamRust.lnk");

    let exe_w = to_wide(&exe_path.to_string_lossy());
    let work_w = exe_path
        .parent()
        .map(|p| to_wide(&p.to_string_lossy()))
        .unwrap_or_else(|| to_wide(""));
    let ico_w = to_wide(&icon_path.to_string_lossy());
    let lnk_w = to_wide(&lnk_path.to_string_lossy());

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let Ok(link): windows::core::Result<IShellLinkW> =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
        else {
            return;
        };
        let _ = link.SetPath(PCWSTR(exe_w.as_ptr()));
        let _ = link.SetWorkingDirectory(PCWSTR(work_w.as_ptr()));
        let _ = link.SetIconLocation(PCWSTR(ico_w.as_ptr()), 0);

        if let Ok(store) = link.cast::<IPropertyStore>() {
            set_prop_lpwstr(&store, &PKEY_AppUserModel_ID, AUMID);
            let _ = store.Commit();
        }
        if let Ok(pf) = link.cast::<IPersistFile>() {
            let _ = pf.Save(PCWSTR(lnk_w.as_ptr()), true);
        }
    }
}

/// Registers YamRust's AppUserModelID, HKCU AUMID metadata and Start Menu shortcut
/// before window creation so Windows 11 SMTC identifies the app as "YamRust".
#[cfg(target_os = "windows")]
pub fn register_windows_app_identity(data_dir: &Path) {
    #[link(name = "shell32")]
    extern "system" {
        fn SetCurrentProcessExplicitAppUserModelID(app_id: *const u16) -> i32;
    }

    let _ = std::fs::create_dir_all(data_dir);
    let icon_path = data_dir.join("yamrust.ico");
    if !icon_path.exists() {
        let _ = std::fs::write(&icon_path, ICON_ICO_BYTES);
    }

    let aumid_w = to_wide(AUMID);
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(aumid_w.as_ptr());
    }

    let subkey = format!(r"Software\Classes\AppUserModelId\{AUMID}");
    write_hkcu_sz(&subkey, "DisplayName", "YamRust");
    if icon_path.exists() {
        write_hkcu_sz(&subkey, "IconUri", &icon_path.to_string_lossy());
    }
    ensure_start_menu_shortcut(&icon_path);
}

#[cfg(not(target_os = "windows"))]
pub fn register_windows_app_identity(_data_dir: &Path) {}

/// Binds AppUserModelID + RelaunchDisplayName directly on the main window property store.
#[cfg(target_os = "windows")]
pub fn bind_window_identity(hwnd: isize, data_dir: &Path) {
    use windows::core::{Interface, Vtable};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Storage::EnhancedStorage::{
        PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchDisplayNameResource,
        PKEY_AppUserModel_RelaunchIconResource,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};

    if hwnd == 0 {
        return;
    }
    let icon_path = data_dir.join("yamrust.ico");
    unsafe {
        let mut raw: *mut c_void = std::ptr::null_mut();
        if SHGetPropertyStoreForWindow(HWND(hwnd), &IPropertyStore::IID, &mut raw).is_ok()
            && !raw.is_null()
        {
            let store = IPropertyStore::from_raw(raw);
            set_prop_lpwstr(&store, &PKEY_AppUserModel_ID, AUMID);
            set_prop_lpwstr(
                &store,
                &PKEY_AppUserModel_RelaunchDisplayNameResource,
                "YamRust",
            );
            if icon_path.exists() {
                set_prop_lpwstr(
                    &store,
                    &PKEY_AppUserModel_RelaunchIconResource,
                    &format!("{},0", icon_path.to_string_lossy()),
                );
            }
            let _ = store.Commit();
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn bind_window_identity(_hwnd: isize, _data_dir: &Path) {}

/// Adds or removes YamRust from Windows user startup (`HKCU\...\Run`).
#[cfg(target_os = "windows")]
pub fn set_windows_autostart(enabled: bool) {
    const HKEY_CURRENT_USER: isize = 0x8000_0001u32 as i32 as isize;
    const KEY_WRITE: u32 = 0x20006;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            hkey: isize,
            sub_key: *const u16,
            options: u32,
            sam_desired: u32,
            result: *mut isize,
        ) -> i32;
        fn RegDeleteValueW(hkey: isize, value_name: *const u16) -> i32;
        fn RegCloseKey(hkey: isize) -> i32;
    }

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    if enabled {
        if let Ok(exe) = std::env::current_exe() {
            let cmd = format!("\"{}\"", exe.to_string_lossy());
            write_hkcu_sz(RUN_KEY, "YamRust", &cmd);
        }
    } else {
        let sub_w = to_wide(RUN_KEY);
        let name_w = to_wide("YamRust");
        unsafe {
            let mut hkey: isize = 0;
            if RegOpenKeyExW(HKEY_CURRENT_USER, sub_w.as_ptr(), 0, KEY_WRITE, &mut hkey) == 0 {
                let _ = RegDeleteValueW(hkey, name_w.as_ptr());
                let _ = RegCloseKey(hkey);
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn set_windows_autostart(_enabled: bool) {}

impl SmtcController {
    pub fn init<F>(hwnd: isize, on_event: F) -> Option<Self>
    where
        F: Fn(SmtcAction) + Send + 'static,
    {
        if hwnd == 0 {
            return None;
        }
        let config = PlatformConfig {
            display_name: "YamRust",
            dbus_name: "yamrust",
            hwnd: Some(hwnd as *mut c_void),
        };
        let mut controls = match MediaControls::new(config) {
            Ok(c) => c,
            Err(err) => {
                eprintln!("[smtc] init failed: {err}");
                return None;
            }
        };

        if let Err(err) = controls.attach(move |ev| {
            let action = match ev {
                MediaControlEvent::Play => Some(SmtcAction::Play),
                MediaControlEvent::Pause => Some(SmtcAction::Pause),
                MediaControlEvent::Toggle => Some(SmtcAction::Toggle),
                MediaControlEvent::Next => Some(SmtcAction::Next),
                MediaControlEvent::Previous => Some(SmtcAction::Previous),
                MediaControlEvent::Stop => Some(SmtcAction::Stop),
                MediaControlEvent::Seek(SeekDirection::Forward) => Some(SmtcAction::SeekBySecs(10.0)),
                MediaControlEvent::Seek(SeekDirection::Backward) => Some(SmtcAction::SeekBySecs(-10.0)),
                MediaControlEvent::SeekBy(SeekDirection::Forward, d) => {
                    Some(SmtcAction::SeekBySecs(d.as_secs_f64()))
                }
                MediaControlEvent::SeekBy(SeekDirection::Backward, d) => {
                    Some(SmtcAction::SeekBySecs(-d.as_secs_f64()))
                }
                MediaControlEvent::SetPosition(MediaPosition(pos)) => {
                    Some(SmtcAction::SetPositionSecs(pos.as_secs_f64()))
                }
                _ => None,
            };
            if let Some(action) = action {
                on_event(action);
            }
        }) {
            eprintln!("[smtc] attach failed: {err}");
            return None;
        }

        Some(Self { controls })
    }

    pub fn set_track(
        &mut self,
        title: &str,
        artist: &str,
        album: &str,
        cover_url: Option<&str>,
        duration_secs: f64,
    ) {
        let metadata = MediaMetadata {
            title: Some(title),
            artist: Some(artist),
            album: (!album.trim().is_empty()).then_some(album),
            cover_url: cover_url.filter(|u| !u.trim().is_empty()),
            duration: (duration_secs > 0.0)
                .then(|| Duration::from_secs_f64(duration_secs.max(0.0))),
        };
        if let Err(err) = self.controls.set_metadata(metadata) {
            eprintln!("[smtc] set_metadata failed: {err}");
        }
    }

    pub fn set_playback(&mut self, is_playing: bool, position_secs: f64) {
        let progress = Some(MediaPosition(Duration::from_secs_f64(
            position_secs.max(0.0),
        )));
        let status = if is_playing {
            MediaPlayback::Playing { progress }
        } else {
            MediaPlayback::Paused { progress }
        };
        if let Err(err) = self.controls.set_playback(status) {
            eprintln!("[smtc] set_playback failed: {err}");
        }
    }

    pub fn set_stopped(&mut self) {
        if let Err(err) = self.controls.set_playback(MediaPlayback::Stopped) {
            eprintln!("[smtc] set_stopped failed: {err}");
        }
    }
}
