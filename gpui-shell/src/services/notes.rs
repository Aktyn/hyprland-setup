use std::{fs, path::PathBuf, process::Command};

pub(crate) fn notes_path() -> PathBuf {
    std::env::var_os("HOME")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join(".local/share/aktyn-shell/notes.txt")
}

pub(crate) fn open_notes() {
    let path = notes_path();
    if let Some(parent) = path.parent()
        && let Err(error) = fs::create_dir_all(parent)
    {
        tracing::warn!("Could not create notes directory: {error}");
        return;
    }
    if !path.exists()
        && let Err(error) = fs::write(&path, "")
    {
        tracing::warn!("Could not create notes file: {error}");
        return;
    }
    if let Err(error) = Command::new("xdg-open").arg(path).spawn() {
        tracing::warn!("Could not open notes: {error}");
    }
}
