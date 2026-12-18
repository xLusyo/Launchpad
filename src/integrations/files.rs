use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

pub(super) fn read_bounded(path: &Path, max_bytes: usize) -> Result<Vec<u8>, String> {
    let metadata = fs::metadata(path)
        .map_err(|failure| format!("Could not read the selected file: {failure}"))?;
    if !metadata.is_file() {
        return Err("Choose a regular file.".into());
    }
    if metadata.len() > max_bytes as u64 {
        return Err(format!(
            "The selected file exceeds the {} MB limit.",
            max_bytes / (1024 * 1024)
        ));
    }
    let mut contents = Vec::new();
    File::open(path)
        .and_then(|file| file.take(max_bytes as u64 + 1).read_to_end(&mut contents))
        .map_err(|failure| format!("Could not read the selected file: {failure}"))?;
    if contents.len() > max_bytes {
        return Err(format!(
            "The selected file exceeds the {} MB limit.",
            max_bytes / (1024 * 1024)
        ));
    }
    Ok(contents)
}

fn write_new(path: &Path, contents: &[u8]) -> Result<(), String> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).map_err(|failure| {
        if failure.kind() == io::ErrorKind::AlreadyExists {
            "Choose a new filename so an existing file stays intact.".into()
        } else {
            format!("Could not create the output file: {failure}")
        }
    })?;
    if let Err(failure) = file.write_all(contents).and_then(|_| file.sync_all()) {
        drop(file);
        let cleanup = fs::remove_file(path);
        return Err(match cleanup {
            Ok(()) => format!("Could not save the output file: {failure}"),
            Err(cleanup) => format!("Could not save the output file: {failure}. Removing the partial file failed: {cleanup}"),
        });
    }
    Ok(())
}

pub(super) async fn pick_and_read(
    app: AppHandle,
    title: &str,
    extension: Option<&'static str>,
    max_bytes: usize,
) -> Result<Option<(PathBuf, Vec<u8>)>, String> {
    let dialog = app.dialog().file().set_title(title);
    let dialog = if let Some(extension) = extension {
        dialog.add_filter(extension.to_uppercase(), &[extension])
    } else {
        dialog
    };
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = dialog.blocking_pick_file() else {
            return Ok(None);
        };
        let path = selected
            .into_path()
            .map_err(|failure| format!("Could not open the selected path: {failure}"))?;
        read_bounded(&path, max_bytes).map(|contents| Some((path, contents)))
    })
    .await
    .map_err(|failure| format!("Could not open the file picker: {failure}"))?
}

pub(super) async fn pick_and_write(
    app: AppHandle,
    name: &str,
    contents: Vec<u8>,
) -> Result<bool, String> {
    let dialog = app
        .dialog()
        .file()
        .set_title("Save a copy")
        .set_file_name(name);
    tauri::async_runtime::spawn_blocking(move || {
        let Some(selected) = dialog.blocking_save_file() else {
            return Ok(false);
        };
        let path = selected
            .into_path()
            .map_err(|failure| format!("Could not save to the selected path: {failure}"))?;
        write_new(&path, &contents).map(|()| true)
    })
    .await
    .map_err(|failure| format!("Could not open the save dialog: {failure}"))?
}
