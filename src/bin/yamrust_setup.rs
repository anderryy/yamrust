#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(bundled_webview_loader)]
#[path = "../webview_loader.rs"]
mod webview_loader;

use flate2::read::DeflateDecoder;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
#[cfg(target_os = "windows")]
use tao::platform::windows::WindowExtWindows;
use tao::window::{Icon, Window, WindowBuilder};
use wry::http::{header::CONTENT_TYPE, Response};
use wry::{WebContext, WebViewBuilder};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const APP_ICON_RGBA: &[u8] = include_bytes!("../../assets/icon_64.rgba");
const LOGO_SVG: &str = include_str!("../../assets/logo.svg");
const PAYLOAD_BYTES: &[u8] = include_bytes!(env!("YAMRUST_SETUP_PAYLOAD_PATH"));

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn make_app_icon() -> Option<Icon> {
    Icon::from_rgba(APP_ICON_RGBA.to_vec(), 64, 64).ok()
}

fn default_install_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Programs")
        .join("YamRust")
}

#[cfg(target_os = "windows")]
fn wait_for_pid(pid: u32) {
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn WaitForSingleObject(handle: isize, ms: u32) -> u32;
        fn CloseHandle(handle: isize) -> i32;
    }
    const SYNCHRONIZE: u32 = 0x0010_0000;
    unsafe {
        let h = OpenProcess(SYNCHRONIZE, 0, pid);
        if h != 0 {
            let _ = WaitForSingleObject(h, 15_000);
            let _ = CloseHandle(h);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn wait_for_pid(_pid: u32) {}

fn run_quiet_cmd(program: &str, args: &[&str]) {
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let _ = cmd.output();
}

fn sanitize_rel_path(raw: &str) -> Option<PathBuf> {
    let p = Path::new(raw);
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(seg) => out.push(seg),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

fn extract_payload(dest_dir: &Path) -> Result<usize, String> {
    if PAYLOAD_BYTES.is_empty() {
        return Err("В установщик не встроен архив сборки (payload пуст)".to_string());
    }
    let mut dec = DeflateDecoder::new(PAYLOAD_BYTES);
    let mut raw = Vec::new();
    dec.read_to_end(&mut raw)
        .map_err(|e| format!("Ошибка распаковки архива: {e}"))?;

    if raw.len() < 4 {
        return Err("Некорректный заголовок архива".to_string());
    }
    let mut cursor = 0usize;
    let count = u32::from_le_bytes(raw[cursor..cursor + 4].try_into().unwrap()) as usize;
    cursor += 4;

    fs::create_dir_all(dest_dir).map_err(|e| format!("Не удалось создать папку установки: {e}"))?;

    for _ in 0..count {
        if cursor + 2 > raw.len() {
            return Err("Повреждённый архив (длина пути)".to_string());
        }
        let path_len = u16::from_le_bytes(raw[cursor..cursor + 2].try_into().unwrap()) as usize;
        cursor += 2;
        if cursor + path_len + 8 > raw.len() {
            return Err("Повреждённый архив (заголовок файла)".to_string());
        }
        let rel_str = std::str::from_utf8(&raw[cursor..cursor + path_len])
            .map_err(|_| "Некорректная кодировка пути".to_string())?;
        cursor += path_len;
        let data_len = u64::from_le_bytes(raw[cursor..cursor + 8].try_into().unwrap()) as usize;
        cursor += 8;
        if cursor + data_len > raw.len() {
            return Err("Повреждённый архив (данные файла)".to_string());
        }
        let rel = sanitize_rel_path(rel_str)
            .ok_or_else(|| format!("Небезопасный путь в архиве: {rel_str}"))?;
        let target = dest_dir.join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Не удалось создать подпапку: {e}"))?;
        }
        fs::write(&target, &raw[cursor..cursor + data_len])
            .map_err(|e| format!("Не удалось записать {}: {e}", target.display()))?;
        cursor += data_len;
    }

    Ok(count)
}

fn ensure_data_dirs() {
    if let Some(cfg_dir) = dirs::config_dir() {
        let _ = fs::create_dir_all(cfg_dir.join("YamRust"));
    }
    if let Some(local_dir) = dirs::data_local_dir() {
        let _ = fs::create_dir_all(local_dir.join("YamRust").join("webview"));
        let _ = fs::create_dir_all(local_dir.join("YamRust").join("updates"));
    }
}

fn desktop_shortcut_path() -> Option<PathBuf> {
    dirs::desktop_dir().map(|d| d.join("YamRust.lnk"))
}

fn start_menu_shortcut_path() -> Option<PathBuf> {
    dirs::data_dir().map(|d| {
        d.join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("YamRust.lnk")
    })
}

fn create_shortcut(lnk_path: &Path, target_exe: &Path, work_dir: &Path, icon_path: &Path) {
    if let Some(parent) = lnk_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let esc = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $sc = $ws.CreateShortcut('{}'); \
         $sc.TargetPath = '{}'; \
         $sc.WorkingDirectory = '{}'; \
         $sc.IconLocation = '{}'; \
         $sc.Description = 'YamRust — Яндекс Музыка'; \
         $sc.Save()",
        esc(lnk_path),
        esc(target_exe),
        esc(work_dir),
        esc(icon_path)
    );
    run_quiet_cmd("powershell.exe", &["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]);
}

fn write_uninstall_registry(install_dir: &Path, uninstall_exe: &Path, icon_path: &Path) {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\YamRust";
    let dir_s = install_dir.to_string_lossy().into_owned();
    let uninst_cmd = format!("\"{}\" --uninstall", uninstall_exe.to_string_lossy());
    let icon_s = icon_path.to_string_lossy().into_owned();
    let entries = [
        ("DisplayName", "REG_SZ", "YamRust"),
        ("DisplayVersion", "REG_SZ", APP_VERSION),
        ("Publisher", "REG_SZ", "YamRust (anderryy)"),
        ("InstallLocation", "REG_SZ", &dir_s),
        ("UninstallString", "REG_SZ", &uninst_cmd),
        ("DisplayIcon", "REG_SZ", &icon_s),
        ("NoModify", "REG_DWORD", "1"),
        ("NoRepair", "REG_DWORD", "1"),
    ];
    for (name, kind, val) in entries {
        run_quiet_cmd(
            "reg.exe",
            &["add", key, "/v", name, "/t", kind, "/d", val, "/f"],
        );
    }
}

fn perform_install(install_dir: &Path, create_desktop_shortcut: bool) -> Result<PathBuf, String> {
    // Terminate running yamrust.exe before overwriting binary
    run_quiet_cmd("taskkill.exe", &["/IM", "yamrust.exe", "/F"]);
    std::thread::sleep(std::time::Duration::from_millis(250));

    extract_payload(install_dir)?;
    ensure_data_dirs();

    let exe_target = install_dir.join("yamrust.exe");
    let icon_path = install_dir.join("assets").join("icon.ico");
    let uninstall_exe = install_dir.join("uninstall.exe");
    if let Ok(cur) = std::env::current_exe() {
        if cur != uninstall_exe {
            let _ = fs::copy(&cur, &uninstall_exe);
        }
    }

    if let Some(sm) = start_menu_shortcut_path() {
        create_shortcut(&sm, &exe_target, install_dir, &icon_path);
    }
    if create_desktop_shortcut {
        if let Some(dk) = desktop_shortcut_path() {
            create_shortcut(&dk, &exe_target, install_dir, &icon_path);
        }
    }

    write_uninstall_registry(install_dir, &uninstall_exe, &icon_path);
    Ok(exe_target)
}

fn perform_uninstall(install_dir: &Path, wipe_user_data: bool) {
    run_quiet_cmd("taskkill.exe", &["/IM", "yamrust.exe", "/F"]);
    std::thread::sleep(std::time::Duration::from_millis(250));

    if let Some(dk) = desktop_shortcut_path() {
        let _ = fs::remove_file(dk);
    }
    if let Some(sm) = start_menu_shortcut_path() {
        let _ = fs::remove_file(sm);
    }
    run_quiet_cmd(
        "reg.exe",
        &[
            "delete",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\YamRust",
            "/f",
        ],
    );

    if wipe_user_data {
        if let Some(cfg_dir) = dirs::config_dir() {
            let _ = fs::remove_dir_all(cfg_dir.join("YamRust"));
        }
        if let Some(local_dir) = dirs::data_local_dir() {
            let _ = fs::remove_dir_all(local_dir.join("YamRust"));
        }
    }

    let _ = fs::remove_file(install_dir.join("yamrust.exe"));
    let _ = fs::remove_dir_all(install_dir.join("ui"));
    let _ = fs::remove_dir_all(install_dir.join("assets"));

    // Schedule delayed self-removal of uninstall.exe & install directory
    let dir_escaped = install_dir.to_string_lossy().replace('"', "");
    let mut cmd = Command::new("cmd.exe");
    cmd.args([
        "/C",
        &format!("ping 127.0.0.1 -n 3 >nul & rmdir /S /Q \"{dir_escaped}\""),
    ]);
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let _ = cmd.spawn();
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum SetupIpc {
    Init,
    Drag,
    Minimize,
    Close,
    BrowseDir { current: String },
    Install { path: String, desktop: bool, launch: bool },
    LaunchInstalled { path: String },
    Uninstall { remove_data: bool },
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum SetupOut<'a> {
    Ready {
        mode: &'a str,
        version: &'a str,
        default_dir: &'a str,
        has_payload: bool,
    },
    DirPicked { path: String },
    Done { message: &'a str, installed_exe: Option<&'a str> },
    Error { message: &'a str },
}

#[derive(Debug)]
enum SetupEvent {
    PushUi(String),
    Drag,
    Minimize,
    Close,
}

#[cfg(target_os = "windows")]
fn apply_round_corners(window: &Window) {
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
    let round_corners: u32 = 2;
    let border_color: u32 = 0x0024_2424;
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, 20, &dark, 4);
        let _ = DwmSetWindowAttribute(hwnd, 33, &round_corners, 4);
        let _ = DwmSetWindowAttribute(hwnd, 34, &border_color, 4);
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_round_corners(_window: &Window) {}

fn setup_html() -> String {
    let tpl = r#"<!doctype html>
<html lang="ru">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Установка YamRust</title>
<meta name="description" content="Установщик минималистичного чёрно-белого клиента Яндекс Музыки YamRust.">
<style>
/* Hallmark · shape: app screen · genre: atmospheric · theme: custom · idea: "Monochrome YamRust setup window matching floating iOS glass pills and clean hierarchy" · vibe: "monochrome glass pill setup pure black white"
 * nav: floating-topbar · signature: floating glass path capsule and monochrome toggles anchored over an atmospheric bloom · states: install, uninstall, busy, done, error
 * axes: dark/grotesk-sans/neutral · posture: restrained · contrast: pass · v2.0.0 */
/* Hallmark · pre-emit critique: P5 H5 E5 S5 R5 V5 · weakest: none, distilled installer into YamRust's own monochrome glass language */
/* Hallmark · waive 22 · zero-chroma monochrome paper and ink tokens in :root · strict black-and-white palette matches YamRust client tokens.css */
/* Hallmark · dismissed 29 · translucent backdrop blur on floating glass bars · approved YamRust floating island UI style */

  :root {
    color-scheme: dark;
    --color-paper: oklch(11% 0 0);
    --color-paper-2: oklch(16% 0 0);
    --color-paper-4: oklch(26% 0 0);
    --color-ink: oklch(96% 0 0);
    --color-ink-2: oklch(72% 0 0);
    --color-muted: oklch(52% 0 0);
    --color-rule: oklch(100% 0 0 / 0.1);
    --color-rule-2: oklch(100% 0 0 / 0.24);
    --color-accent: oklch(96% 0 0);
    --color-accent-deep: oklch(99% 0 0);
    --color-accent-ink: oklch(11% 0 0);
    --color-focus: oklch(96% 0 0);
    --color-error: oklch(72% 0.16 25);
    --color-glass: oklch(17% 0 0 / 0.78);
    --color-glass-hover: oklch(25% 0 0 / 0.88);
    --color-glass-top: inset 0 1px 0 oklch(100% 0 0 / 0.12);
    --color-row-hover: oklch(100% 0 0 / 0.055);
    --color-row-active: oklch(100% 0 0 / 0.1);
    --color-track-rail: oklch(100% 0 0 / 0.16);
    --color-bloom: oklch(100% 0 0 / 0.045);
    --color-accent-glow: oklch(100% 0 0 / 0.18);
    --font-display: "Golos Text", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif;
    --font-body: "Golos Text", "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif;
    --font-mono: "JetBrains Mono", "Cascadia Mono", Consolas, monospace;
    --ease-out: cubic-bezier(0.22, 1, 0.36, 1);
    --dur-micro: 150ms;
    --dur-short: 240ms;
    --dur-long: 420ms;
    --radius-island: 24px;
    --radius-pill: 999px;
    --radius-thumb: 9px;
    --shadow-float: 0 20px 50px oklch(0% 0 0 / 0.72), 0 4px 14px oklch(0% 0 0 / 0.45);
    --shadow-accent: 0 8px 24px var(--color-accent-glow);
  }

  [hidden] { display: none !important; }
  *, *::before, *::after { box-sizing: border-box; }
  ::selection { background: var(--color-accent); color: var(--color-accent-ink); }

  html {
    scrollbar-color: var(--color-rule-2) transparent;
    caret-color: var(--color-ink);
  }

  html, body {
    margin: 0;
    height: 100%;
    overflow-x: clip;
    overflow-y: hidden;
    background: radial-gradient(64% 50% at 50% 24%, var(--color-bloom), transparent 72%), var(--color-paper);
    color: var(--color-ink);
    font-family: var(--font-body);
    font-size: 14px;
    line-height: 1.45;
    -webkit-font-smoothing: antialiased;
    user-select: none;
  }

  @keyframes fade-up {
    from { opacity: 0; transform: translateY(8px); }
    to { opacity: 1; transform: translateY(0); }
  }

  @keyframes progress-sweep {
    0% { transform: translateX(-110%) scaleX(0.35); }
    50% { transform: translateX(40%) scaleX(0.55); }
    100% { transform: translateX(130%) scaleX(0.35); }
  }

  .setup-shell {
    height: 100%;
    max-width: 560px;
    margin: 0 auto;
    padding: 20px 24px 24px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 16px;
  }

  .glass-pill {
    background: var(--color-glass);
    color: var(--color-ink);
    backdrop-filter: blur(18px) saturate(1.2);
    -webkit-backdrop-filter: blur(18px) saturate(1.2);
    box-shadow: 0 0 0 1px var(--color-rule), var(--color-glass-top), var(--shadow-float);
  }

  /* Floating Top Bar */
  .topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-shrink: 0;
  }

  .brand-pill {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 40px;
    padding: 0 12px 0 8px;
    border-radius: var(--radius-pill);
    font-family: var(--font-display);
    font-size: 13px;
    font-weight: 600;
    color: var(--color-ink);
  }

  .brand-logo {
    width: 24px;
    height: 24px;
    border-radius: var(--radius-thumb);
    background: var(--color-paper);
    color: var(--color-ink);
    border: 1px solid var(--color-rule-2);
    padding: 4px;
    display: inline-grid;
    place-items: center;
    flex-shrink: 0;
  }

  .brand-logo svg { width: 100%; height: 100%; display: block; }

  .version-tag {
    padding: 2px 8px;
    border-radius: var(--radius-pill);
    background: var(--color-row-active);
    color: var(--color-ink-2);
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 500;
    line-height: 1.4;
  }

  .win-controls {
    height: 40px;
    padding: 0 4px;
    border-radius: var(--radius-pill);
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .win-btn {
    width: 32px;
    height: 32px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: var(--color-ink-2);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition:
      background-color var(--dur-micro) var(--ease-out),
      color var(--dur-micro) var(--ease-out),
      transform var(--dur-micro) var(--ease-out);
  }

  .win-btn:hover { background: var(--color-row-active); color: var(--color-ink); }
  .win-btn:active { transform: scale(0.92); }
  .win-btn--close:hover { background: var(--color-paper-4); color: var(--color-ink); }

  /* Center Content */
  .setup-main {
    display: flex;
    flex-direction: column;
    gap: 16px;
    animation: fade-up var(--dur-long) var(--ease-out) both;
  }

  .hero-head {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .hero-head h1 {
    margin: 0;
    min-width: 0;
    overflow-wrap: break-word;
    text-wrap: balance;
    font-family: var(--font-display);
    font-size: 26px;
    font-weight: 600;
    line-height: 1.15;
    letter-spacing: -0.03em;
    color: var(--color-ink);
  }

  .hero-sub {
    margin: 0;
    font-size: 13.5px;
    color: var(--color-ink-2);
  }

  .section-group {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .field-wrap {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .field-label {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--color-ink-2);
    padding-left: 4px;
  }

  .path-capsule {
    padding: 4px 4px 4px 12px;
    border-radius: var(--radius-island);
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px;
    transition: box-shadow var(--dur-short) var(--ease-out);
  }

  .path-capsule:focus-within {
    box-shadow: 0 0 0 1px var(--color-rule-2), var(--color-glass-top), var(--shadow-float);
  }

  .path-icon {
    color: var(--color-muted);
    display: inline-flex;
    flex-shrink: 0;
  }

  .path-input {
    min-width: 0;
    height: 36px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--color-ink);
    font-family: var(--font-mono);
    font-size: 12px;
    outline: 0;
    user-select: text;
  }

  .path-input:disabled { color: var(--color-muted); cursor: not-allowed; }

  .notice-pill {
    padding: 16px;
    border-radius: var(--radius-island);
    font-size: 13px;
    color: var(--color-ink-2);
    line-height: 1.5;
  }

  /* Monochrome iOS Switch Rows */
  .toggles {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .toggle-row {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 12px;
    border-radius: 14px;
    cursor: pointer;
    transition: background-color var(--dur-micro) var(--ease-out);
  }

  .toggle-row:hover { background: var(--color-row-hover); }

  .toggle-label {
    font-size: 13.5px;
    color: var(--color-ink);
    line-height: 1.3;
  }

  .toggle-input {
    position: absolute;
    opacity: 0;
    width: 1px;
    height: 1px;
    margin: 0;
  }

  .toggle-track {
    position: relative;
    width: 40px;
    height: 22px;
    border-radius: var(--radius-pill);
    background: var(--color-track-rail);
    box-shadow: inset 0 0 0 1px var(--color-rule);
    flex-shrink: 0;
    transition:
      background-color var(--dur-short) var(--ease-out),
      box-shadow var(--dur-short) var(--ease-out);
  }

  .toggle-thumb {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--color-ink-2);
    transform: translateX(0);
    transition:
      transform var(--dur-short) var(--ease-out),
      background-color var(--dur-short) var(--ease-out);
  }

  .toggle-input:checked + .toggle-track {
    background: var(--color-accent);
    box-shadow: 0 2px 10px var(--color-accent-glow);
  }

  .toggle-input:checked + .toggle-track .toggle-thumb {
    background: var(--color-accent-ink);
    transform: translateX(18px);
  }

  .toggle-input:disabled + .toggle-track {
    background: var(--color-paper-2);
    box-shadow: inset 0 0 0 1px var(--color-rule);
    cursor: not-allowed;
  }

  .toggle-input:disabled + .toggle-track .toggle-thumb {
    background: var(--color-muted);
  }

  /* Buttons */
  .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    height: 40px;
    padding: 0 20px;
    border: 0;
    border-radius: var(--radius-pill);
    font-family: var(--font-display);
    font-size: 13px;
    font-weight: 500;
    line-height: 1;
    white-space: nowrap;
    cursor: pointer;
    background: transparent;
    color: var(--color-ink);
    transition:
      background-color var(--dur-short) var(--ease-out),
      color var(--dur-short) var(--ease-out),
      box-shadow var(--dur-short) var(--ease-out),
      transform var(--dur-micro) var(--ease-out);
  }

  .btn--sm {
    height: 34px;
    padding: 0 16px;
    font-size: 12.5px;
  }

  .btn--glass {
    background: transparent;
    color: var(--color-ink);
    box-shadow: inset 0 0 0 1px var(--color-rule-2);
  }

  .btn--glass:hover:not(:disabled) {
    background: var(--color-row-active);
    box-shadow: inset 0 0 0 1px var(--color-ink-2);
  }

  .btn--ghost {
    color: var(--color-ink-2);
    padding: 0 16px;
  }

  .btn--ghost:hover:not(:disabled) {
    background: var(--color-row-hover);
    color: var(--color-ink);
  }

  .btn--primary {
    background: var(--color-accent);
    color: var(--color-accent-ink);
    font-weight: 600;
    box-shadow: var(--shadow-accent);
  }

  .btn--primary:hover:not(:disabled) {
    background: var(--color-accent-deep);
    transform: translateY(-1px) scale(1.02);
  }

  .btn:active:not(:disabled) { transform: scale(0.96); }

  .btn:disabled {
    background: var(--color-paper-2);
    color: var(--color-ink-2);
    box-shadow: inset 0 0 0 1px var(--color-rule);
    cursor: not-allowed;
  }

  .btn__arrow {
    display: inline-flex;
    transition: transform var(--dur-short) var(--ease-out);
  }

  .btn__arrow[hidden] { display: none; }

  .btn--primary:hover:not(:disabled) .btn__arrow { transform: translateX(3px); }

  /* Focus Visible (instant) */
  .win-btn:focus-visible,
  .btn:focus-visible,
  .path-input:focus-visible {
    outline: 2px solid var(--color-focus);
    outline-offset: 2px;
    transition-duration: 0ms;
  }

  .toggle-input:focus-visible + .toggle-track {
    outline: 2px solid var(--color-focus);
    outline-offset: 3px;
    transition-duration: 0ms;
  }

  /* Bottom Status + Floating Action Dock */
  .bottom-bar {
    display: flex;
    flex-direction: column;
    gap: 12px;
    flex-shrink: 0;
  }

  .progress-wrap {
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    gap: 8px;
    min-height: 32px;
    padding: 0 4px;
  }

  .status-line {
    font-size: 12.5px;
    color: var(--color-ink-2);
    min-height: 20px;
  }

  .status-line.is-err { color: var(--color-error); }
  .status-line.is-ok { color: var(--color-ink); font-weight: 500; }

  .progress-track {
    position: relative;
    height: 2px;
    border-radius: var(--radius-pill);
    background: var(--color-track-rail);
    overflow: hidden;
    opacity: 0;
    transition: opacity var(--dur-short) var(--ease-out);
  }

  .progress-track.is-active { opacity: 1; }

  .progress-fill {
    position: absolute;
    inset: 0;
    border-radius: var(--radius-pill);
    background: var(--color-ink);
    transform-origin: left center;
    animation: progress-sweep 1.25s var(--ease-out) infinite;
  }

  .dock-row {
    display: flex;
    justify-content: flex-end;
  }

  .action-dock {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 4px;
    border-radius: var(--radius-pill);
  }

  @media (prefers-reduced-motion: reduce) {
    .setup-main, .progress-fill { animation: none !important; }
    * { transition: none !important; }
  }
</style>
</head>
<body>
<div class="setup-shell">
  <header class="topbar" id="drag-bar">
    <div class="brand-pill glass-pill">
      <span class="brand-logo" aria-hidden="true">__LOGO_SVG__</span>
      <span>YamRust</span>
      <span class="version-tag">v__APP_VERSION__</span>
    </div>
    <div class="win-controls glass-pill" role="group" aria-label="Управление окном">
      <button class="win-btn" id="btn-min" type="button" aria-label="Свернуть">
        <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true">
          <line x1="3" y1="8.5" x2="13" y2="8.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>
        </svg>
      </button>
      <button class="win-btn win-btn--close" id="btn-close" type="button" aria-label="Закрыть">
        <svg width="12" height="12" viewBox="0 0 16 16" aria-hidden="true">
          <line x1="3.5" y1="3.5" x2="12.5" y2="12.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>
          <line x1="12.5" y1="3.5" x2="3.5" y2="12.5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>
        </svg>
      </button>
    </div>
  </header>

  <main class="setup-main">
    <div class="hero-head">
      <h1 id="title">Установка YamRust</h1>
      <p class="hero-sub" id="subtitle">Распакуем клиент, настроим папки данных и ярлыки.</p>
    </div>

    <div class="section-group" id="install-section">
      <div class="field-wrap">
        <label class="field-label" for="path-input">Папка установки</label>
        <div class="path-capsule glass-pill">
          <span class="path-icon" aria-hidden="true">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
              <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>
            </svg>
          </span>
          <input id="path-input" class="path-input" type="text" autocomplete="off" spellcheck="false" value="C:\Users\User\AppData\Local\Programs\YamRust">
          <button class="btn btn--glass btn--sm" id="btn-browse" type="button">Обзор</button>
        </div>
      </div>

      <div class="toggles">
        <label class="toggle-row" for="chk-desktop">
          <span class="toggle-label">Ярлык на рабочем столе</span>
          <input id="chk-desktop" class="toggle-input" type="checkbox" checked>
          <span class="toggle-track" aria-hidden="true"><span class="toggle-thumb"></span></span>
        </label>
        <label class="toggle-row" for="chk-launch">
          <span class="toggle-label">Запустить YamRust после установки</span>
          <input id="chk-launch" class="toggle-input" type="checkbox" checked>
          <span class="toggle-track" aria-hidden="true"><span class="toggle-thumb"></span></span>
        </label>
      </div>
    </div>

    <div class="section-group" id="uninstall-section" hidden>
      <div class="notice-pill glass-pill">
        Клиент YamRust, ярлыки и запись в списке программ Windows будут удалены.
      </div>
      <div class="toggles">
        <label class="toggle-row" for="chk-wipe-data">
          <span class="toggle-label">Удалить сохранённую сессию и кеш</span>
          <input id="chk-wipe-data" class="toggle-input" type="checkbox">
          <span class="toggle-track" aria-hidden="true"><span class="toggle-thumb"></span></span>
        </label>
      </div>
    </div>
  </main>

  <footer class="bottom-bar">
    <div class="progress-wrap">
      <div class="status-line" id="status"></div>
      <div class="progress-track" id="progress-track" aria-hidden="true">
        <div class="progress-fill"></div>
      </div>
    </div>
    <div class="dock-row">
      <div class="action-dock glass-pill">
        <button class="btn btn--ghost" id="btn-cancel" type="button">Отмена</button>
        <button class="btn btn--primary" id="btn-action" type="button">
          <span id="btn-action-text">Установить</span>
          <span class="btn__arrow" id="btn-action-arrow" aria-hidden="true">
            <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
              <line x1="3" y1="8" x2="12.5" y2="8"/>
              <polyline points="8.5 4 12.5 8 8.5 12"/>
            </svg>
          </span>
        </button>
      </div>
    </div>
  </footer>
</div>
<script>
(function() {
  function send(p) { window.ipc && window.ipc.postMessage(JSON.stringify(p)); }
  var dragShell = document.querySelector(".setup-shell");
  dragShell.addEventListener("mousedown", function(e) {
    if (e.button === 0 && !e.target.closest("button, a, input, label, .path-capsule, .toggle-row")) {
      send({ cmd: "drag" });
    }
  });
  document.getElementById("btn-min").onclick = function() { send({ cmd: "minimize" }); };
  document.getElementById("btn-close").onclick = function() { send({ cmd: "close" }); };
  document.getElementById("btn-cancel").onclick = function() { send({ cmd: "close" }); };

  var pathInp = document.getElementById("path-input");
  var browseBtn = document.getElementById("btn-browse");
  var chkDesktop = document.getElementById("chk-desktop");
  var chkLaunch = document.getElementById("chk-launch");
  var chkWipe = document.getElementById("chk-wipe-data");
  var installSec = document.getElementById("install-section");
  var uninstallSec = document.getElementById("uninstall-section");
  var statusEl = document.getElementById("status");
  var progressEl = document.getElementById("progress-track");
  var btnAction = document.getElementById("btn-action");
  var btnActionText = document.getElementById("btn-action-text");
  var btnActionArrow = document.getElementById("btn-action-arrow");
  var btnCancel = document.getElementById("btn-cancel");
  var mode = "install";
  var doneExe = null;
  var finishedUninstall = false;

  function setBusy(busy) {
    btnAction.disabled = busy;
    btnCancel.disabled = busy;
    browseBtn.disabled = busy;
    pathInp.disabled = busy;
    chkDesktop.disabled = busy;
    chkLaunch.disabled = busy;
    chkWipe.disabled = busy;
    btnActionArrow.hidden = busy || finishedUninstall;
    if (busy) {
      btnActionText.textContent = mode === "uninstall" ? "Удаление…" : "Установка…";
    }
    progressEl.classList.toggle("is-active", busy);
  }

  browseBtn.onclick = function() {
    send({ cmd: "browse_dir", current: pathInp.value });
  };

  btnAction.onclick = function() {
    if (finishedUninstall) {
      send({ cmd: "close" });
      return;
    }
    if (doneExe) {
      send({ cmd: "launch_installed", path: doneExe });
      return;
    }
    setBusy(true);
    statusEl.className = "status-line";
    if (mode === "uninstall") {
      statusEl.textContent = "Удаление файлов и ярлыков…";
      send({ cmd: "uninstall", remove_data: chkWipe.checked });
    } else {
      statusEl.textContent = "Распаковка файлов и настройка ярлыков…";
      send({
        cmd: "install",
        path: pathInp.value,
        desktop: chkDesktop.checked,
        launch: chkLaunch.checked
      });
    }
  };

  window.__setupEvent = function(ev) {
    if (!ev) return;
    if (ev.type === "ready") {
      mode = ev.mode;
      if (ev.default_dir) {
        pathInp.value = ev.default_dir;
        pathInp.title = ev.default_dir;
      }
      if (mode === "uninstall") {
        document.title = "Удаление YamRust";
        document.getElementById("title").textContent = "Удаление YamRust";
        document.getElementById("subtitle").textContent = "Удалим приложение с этого компьютера.";
        installSec.hidden = true;
        uninstallSec.hidden = false;
        btnActionText.textContent = "Удалить";
      } else if (!ev.has_payload) {
        statusEl.className = "status-line is-err";
        statusEl.textContent = "В бинарник не встроен архив сборки.";
        btnAction.disabled = true;
      }
    } else if (ev.type === "dir_picked") {
      pathInp.value = ev.path;
      pathInp.title = ev.path;
    } else if (ev.type === "done") {
      setBusy(false);
      statusEl.className = "status-line is-ok";
      statusEl.textContent = ev.message;
      if (ev.installed_exe) {
        doneExe = ev.installed_exe;
        btnActionText.textContent = "Запустить";
        btnActionArrow.hidden = false;
        btnCancel.textContent = "Закрыть";
      } else {
        finishedUninstall = true;
        btnActionText.textContent = "Готово";
        btnActionArrow.hidden = true;
        btnCancel.hidden = true;
      }
    } else if (ev.type === "error") {
      setBusy(false);
      btnActionText.textContent = mode === "uninstall" ? "Удалить" : "Установить";
      statusEl.className = "status-line is-err";
      statusEl.textContent = ev.message || "Ошибка установки";
    }
  };
  send({ cmd: "init" });
})();
</script>
</body>
</html>"#;
    tpl.replace("__LOGO_SVG__", LOGO_SVG)
        .replace("__APP_VERSION__", APP_VERSION)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let silent = args.iter().any(|a| a == "--silent");
    let uninstall = args.iter().any(|a| a == "--uninstall");
    let launch_after = args.iter().any(|a| a == "--launch");

    let mut wait_pid: Option<u32> = None;
    let mut dir_arg: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--wait-pid" && i + 1 < args.len() {
            wait_pid = args[i + 1].parse::<u32>().ok();
            i += 2;
        } else if args[i] == "--dir" && i + 1 < args.len() {
            dir_arg = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else {
            i += 1;
        }
    }

    if let Some(pid) = wait_pid {
        wait_for_pid(pid);
    }

    let install_dir = dir_arg.unwrap_or_else(|| {
        if uninstall {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                .unwrap_or_else(default_install_dir)
        } else {
            default_install_dir()
        }
    });

    if silent {
        if uninstall {
            perform_uninstall(&install_dir, false);
        } else {
            let is_existing_install = install_dir.join("uninstall.exe").exists();
            let create_desktop = if is_existing_install {
                desktop_shortcut_path().map(|p| p.exists()).unwrap_or(false)
            } else {
                true
            };
            if let Ok(exe) = perform_install(&install_dir, create_desktop) {
                if launch_after {
                    let _ = Command::new(exe).spawn();
                }
            }
        }
        return;
    }

    #[cfg(bundled_webview_loader)]
    if !webview_loader::ready() {
        std::process::exit(1);
    }
    if args.iter().any(|arg| arg == "--check-webview") {
        if PAYLOAD_BYTES.is_empty() || wry::webview_version().is_err() {
            std::process::exit(2);
        }
        return;
    }
    let event_loop = EventLoopBuilder::<SetupEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let web_dir = std::env::temp_dir().join("YamRustSetupWeb");
    let _ = fs::create_dir_all(&web_dir);
    let mut web_context = WebContext::new(Some(web_dir));

    let window = WindowBuilder::new()
        .with_title(if uninstall {
            "Удаление YamRust"
        } else {
            "Установка YamRust"
        })
        .with_decorations(false)
        .with_resizable(false)
        .with_window_icon(make_app_icon())
        .with_inner_size(LogicalSize::new(500.0, 480.0))
        .build(&event_loop)
        .expect("Failed to create setup window");
    apply_round_corners(&window);

    let html = setup_html();
    let ipc_proxy = proxy.clone();
    let def_dir_str = install_dir.to_string_lossy().into_owned();
    let mode_str = if uninstall { "uninstall" } else { "install" };

    let webview = WebViewBuilder::with_web_context(&mut web_context)
        .with_asynchronous_custom_protocol("setup".into(), move |_id, _req, responder| {
            responder.respond(
                Response::builder()
                    .status(200)
                    .header(CONTENT_TYPE, "text/html; charset=utf-8")
                    .body(Cow::Owned(html.as_bytes().to_vec()))
                    .unwrap(),
            );
        })
        .with_url("setup://localhost/index.html")
        .with_ipc_handler(move |req| {
            let Ok(cmd) = serde_json::from_str::<SetupIpc>(req.body()) else {
                return;
            };
            match cmd {
                SetupIpc::Init => {
                    if let Ok(json) = serde_json::to_string(&SetupOut::Ready {
                        mode: mode_str,
                        version: APP_VERSION,
                        default_dir: &def_dir_str,
                        has_payload: !PAYLOAD_BYTES.is_empty(),
                    }) {
                        let _ = ipc_proxy.send_event(SetupEvent::PushUi(json));
                    }
                }
                SetupIpc::Drag => {
                    let _ = ipc_proxy.send_event(SetupEvent::Drag);
                }
                SetupIpc::Minimize => {
                    let _ = ipc_proxy.send_event(SetupEvent::Minimize);
                }
                SetupIpc::Close => {
                    let _ = ipc_proxy.send_event(SetupEvent::Close);
                }
                SetupIpc::BrowseDir { current } => {
                    let p = ipc_proxy.clone();
                    std::thread::spawn(move || {
                        let script = format!(
                            "Add-Type -AssemblyName System.Windows.Forms; \
                             $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
                             $d.Description = 'Выберите папку установки YamRust'; \
                             $d.SelectedPath = '{}'; \
                             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.SelectedPath }}",
                            current.replace('\'', "''")
                        );
                        let mut c = Command::new("powershell.exe");
                        c.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]);
                        #[cfg(target_os = "windows")]
                        c.creation_flags(CREATE_NO_WINDOW);
                        if let Ok(out) = c.output() {
                            let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
                            if !chosen.is_empty() {
                                let final_p = PathBuf::from(&chosen);
                                let suggested = if final_p
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .map(|s| s.eq_ignore_ascii_case("YamRust"))
                                    .unwrap_or(false)
                                {
                                    chosen
                                } else {
                                    final_p.join("YamRust").to_string_lossy().into_owned()
                                };
                                if let Ok(json) = serde_json::to_string(&SetupOut::DirPicked {
                                    path: suggested,
                                }) {
                                    let _ = p.send_event(SetupEvent::PushUi(json));
                                }
                            }
                        }
                    });
                }
                SetupIpc::Install {
                    path,
                    desktop,
                    launch,
                } => {
                    let p = ipc_proxy.clone();
                    std::thread::spawn(move || {
                        let dir = PathBuf::from(path.trim());
                        match perform_install(&dir, desktop) {
                            Ok(exe) => {
                                if launch {
                                    let _ = Command::new(&exe).spawn();
                                    let _ = p.send_event(SetupEvent::Close);
                                    return;
                                }
                                let exe_s = exe.to_string_lossy().into_owned();
                                if let Ok(json) = serde_json::to_string(&SetupOut::Done {
                                    message: "YamRust успешно установлен.",
                                    installed_exe: Some(&exe_s),
                                }) {
                                    let _ = p.send_event(SetupEvent::PushUi(json));
                                }
                            }
                            Err(e) => {
                                if let Ok(json) = serde_json::to_string(&SetupOut::Error {
                                    message: &e,
                                }) {
                                    let _ = p.send_event(SetupEvent::PushUi(json));
                                }
                            }
                        }
                    });
                }
                SetupIpc::LaunchInstalled { path } => {
                    let _ = Command::new(path).spawn();
                    let _ = ipc_proxy.send_event(SetupEvent::Close);
                }
                SetupIpc::Uninstall { remove_data } => {
                    let dir = install_dir.clone();
                    let p = ipc_proxy.clone();
                    std::thread::spawn(move || {
                        perform_uninstall(&dir, remove_data);
                        if let Ok(json) = serde_json::to_string(&SetupOut::Done {
                            message: "YamRust удалён с компьютера.",
                            installed_exe: None,
                        }) {
                            let _ = p.send_event(SetupEvent::PushUi(json));
                        }
                    });
                }
            }
        })
        .build(&window)
        .expect("Failed to build setup WebView");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            Event::UserEvent(ev) => match ev {
                SetupEvent::PushUi(json) => {
                    let js = format!("window.__setupEvent && window.__setupEvent({json});");
                    let _ = webview.evaluate_script(&js);
                }
                SetupEvent::Drag => {
                    let _ = window.drag_window();
                }
                SetupEvent::Minimize => {
                    window.set_minimized(true);
                }
                SetupEvent::Close => {
                    *control_flow = ControlFlow::Exit;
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
    fn test_sanitize_rel_path() {
        assert!(sanitize_rel_path("../evil.exe").is_none());
        assert!(sanitize_rel_path("/abs/path").is_none());
        assert_eq!(
            sanitize_rel_path("ui/index.html"),
            Some(PathBuf::from("ui").join("index.html"))
        );
    }

    #[test]
    fn test_setup_html_structure() {
        let html = setup_html();
        assert!(!html.contains("__LOGO_SVG__"));
        assert!(!html.contains("__APP_VERSION__"));
        assert!(html.contains("[hidden] { display: none !important; }"));
        assert!(html.contains("id=\"install-section\""));
        assert!(html.contains("id=\"uninstall-section\" hidden"));
    }
}
