fn main() {
    println!("cargo:rerun-if-changed=migrations");
    println!("cargo:rustc-check-cfg=cfg(google_calendar)");
    if cfg!(all(
        feature = "google-calendar",
        not(feature = "production")
    )) {
        println!("cargo:rustc-cfg=google_calendar");
    }
    tauri_build::build()
}
