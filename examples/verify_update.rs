use serde_json::Value;
use std::{env, error::Error, fs, path::PathBuf, process::Command};
use tauri::test::{mock_builder, mock_context, noop_assets};
use tauri_plugin_updater::UpdaterExt;

fn main() -> Result<(), Box<dyn Error>> {
    if !cfg!(target_os = "macos") {
        return Err("Run the macOS installer check on a Mac.".into());
    }
    let stage = PathBuf::from(env::args_os().nth(1).ok_or("Missing release directory")?);
    let manifest: Value = serde_json::from_slice(&fs::read(stage.join("latest.json"))?)?;
    if manifest["version"] != env!("CARGO_PKG_VERSION") {
        return Err("The update version must match Cargo.toml".into());
    }
    let archive = fs::read(stage.join("Launchpad.app.tar.gz"))?;
    let mut config: Value = serde_json::from_str(include_str!("../tauri.production.conf.json"))?;
    let mut updater_config = config["plugins"]["updater"].take();
    updater_config["pubkey"] = fs::read_to_string("release.pub")?.trim().into();
    let mut context = mock_context(noop_assets());
    context.package_info_mut().version = "0.0.0-qa".parse()?;
    context
        .config_mut()
        .plugins
        .0
        .insert("updater".into(), updater_config);
    let app = mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)?;

    // Restrict the installer's replacement operation to a disposable app.
    let sandbox = tempfile::tempdir()?;
    let bundle = sandbox.path().join("Launchpad.app");
    let executable = bundle.join("Contents/MacOS/launchpad");
    fs::create_dir_all(executable.parent().unwrap())?;
    fs::write(&executable, "old version")?;
    for target in ["darwin-x86_64", "darwin-aarch64"] {
        let updater = app
            .updater_builder()
            .executable_path(&executable)
            .target(target)
            .build()?;
        let update = updater
            .restore_update(manifest.clone())?
            .ok_or("Expected a newer release")?;
        update.verify(&archive)?;
        if update.verify(b"invalid archive").is_ok() {
            return Err("The updater accepted a modified package".into());
        }
        if target == "darwin-aarch64" {
            update.install(&archive)?;
        }
    }
    if !Command::new("codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(&bundle)
        .status()?
        .success()
    {
        return Err("Invalid signature after installing the update".into());
    }
    if !Command::new("lipo")
        .arg(&executable)
        .args(["-verify_arch", "arm64", "x86_64"])
        .status()?
        .success()
    {
        return Err("The installed update must be universal".into());
    }
    Ok(())
}
