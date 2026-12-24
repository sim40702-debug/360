fn main() {
    // triplo di destinazione, usato per trovare il sidecar ffmpeg in sviluppo
    println!("cargo:rustc-env=TARGET_TRIPLE={}", std::env::var("TARGET").unwrap());
    tauri_build::build()
}
