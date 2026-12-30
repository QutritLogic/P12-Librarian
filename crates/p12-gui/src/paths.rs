//! Where the app keeps its files. The folders are the same as in versions up to
//! 1.1.2 (identifier `app.p12librarian`), so settings, tags, themes and the init
//! template carry over when updating, also from when the app was called P12 Librarian.

use std::path::PathBuf;

const IDENTIFIER: &str = "app.p12librarian";

/// settings.json, tags.json and the themes folder.
pub fn config_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join(IDENTIFIER))
}

/// The init template.
pub fn data_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|dir| dir.join(IDENTIFIER))
}

/// Restore points and the default folder for saved files.
pub fn backup_dir() -> Result<PathBuf, String> {
    dirs::document_dir()
        .or_else(dirs::home_dir)
        .map(|base| base.join("Prophet 12 Backups"))
        .ok_or_else(|| "No documents or home folder for backups".to_string())
}

/// The folder of the user's themes.
pub fn themes_dir() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("themes"))
}
