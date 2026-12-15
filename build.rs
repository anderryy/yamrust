use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(bundled_webview_loader)");
    println!("cargo:rerun-if-env-changed=YAMRUST_WEBVIEW2_LOADER");
    // webview2-com-sys links the loader statically on MSVC, dynamically on GNU.
    // The LLVM-MinGW release script supplies the matching Microsoft binary.
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        if let Ok(path) = env::var("YAMRUST_WEBVIEW2_LOADER") {
            assert!(
                std::path::Path::new(&path).is_file(),
                "Missing WebView2 loader"
            );
            println!("cargo:rerun-if-changed={path}");
            println!("cargo:rustc-cfg=bundled_webview_loader");
            println!("cargo:rustc-link-arg=-Wl,--delayload=WebView2Loader.dll");
            println!("cargo:rustc-link-arg=-ldelayimp");
        }
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-env-changed=YAMRUST_SETUP_PAYLOAD");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let fallback = out_dir.join("empty_payload.bin");
    if !fallback.exists() {
        let _ = fs::write(&fallback, []);
    }

    let payload_path = env::var("YAMRUST_SETUP_PAYLOAD")
        .ok()
        .filter(|p| !p.trim().is_empty() && PathBuf::from(p).exists())
        .unwrap_or_else(|| fallback.to_string_lossy().into_owned());
    println!("cargo:rustc-env=YAMRUST_SETUP_PAYLOAD_PATH={payload_path}");
    if env::var_os("YAMRUST_SETUP_PAYLOAD").is_some() {
        println!("cargo:rerun-if-changed={payload_path}");
    }

    #[cfg(target_os = "windows")]
    {
        if std::path::Path::new("assets/icon.ico").exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/icon.ico");
            res.set("ProductName", "YamRust");
            res.set("FileDescription", "YamRust");
            res.set("CompanyName", "anderryy");
            let _ = res.compile();
        }
    }
}
