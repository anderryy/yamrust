//! LLVM-MinGW distribution only. Prepare the Microsoft loader before Wry runs.
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use windows::core::PCWSTR;
use windows::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};

const LOADER: &[u8] = include_bytes!(env!("YAMRUST_WEBVIEW2_LOADER"));

fn prepare() -> io::Result<()> {
    let dir = dirs::data_local_dir()
        .ok_or_else(|| io::Error::other("Не найдена папка LocalAppData"))?
        .join("YamRust")
        .join("runtime")
        .join(format!("{:x}", Sha256::digest(LOADER)));
    fs::create_dir_all(&dir)?;
    let file = dir.join("WebView2Loader.dll");
    if !file.exists() {
        let tmp = dir.join(format!("loader-{}.tmp", std::process::id()));
        let mut writer = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        let result = writer.write_all(LOADER);
        drop(writer);
        // Another instance may have finished the same installation first.
        if let Err(e) = result.and_then(|_| fs::rename(&tmp, &file)) {
            let _ = fs::remove_file(&tmp);
            if !file.exists() {
                return Err(e);
            }
        }
    }

    // Deny writes and deletion while verifying and loading the exact SDK file.
    let mut reader = OpenOptions::new().read(true).share_mode(1).open(&file)?;
    let mut bytes = vec![0; LOADER.len()];
    reader.read_exact(&mut bytes)?;
    if bytes != LOADER || reader.metadata()?.len() != LOADER.len() as u64 {
        return Err(io::Error::other(
            "Неверная версия WebView2Loader.dll в кэше YamRust",
        ));
    }
    let path: Vec<u16> = file.as_os_str().encode_wide().chain(Some(0)).collect();
    // Keep this module loaded for all later WebView2 calls, including shutdown.
    unsafe { LoadLibraryExW(PCWSTR(path.as_ptr()), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
        .map_err(io::Error::other)?;
    Ok(())
}

pub fn ready() -> bool {
    if let Err(e) = prepare() {
        let msg: Vec<u16> = format!("Не удалось подготовить WebView2 для YamRust.\n{e}")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        unsafe {
            MessageBoxW(
                None,
                PCWSTR(msg.as_ptr()),
                windows::core::w!("YamRust"),
                MB_ICONERROR,
            );
        }
        return false;
    }
    true
}
