//! Saving files without losing what they replace.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

/// Writes a file through a temporary one beside it, so a failure part way (a
/// full disk, a crash) leaves the old file as it was.
pub fn write(path: &Path, data: &[u8]) -> io::Result<()> {
    static COUNT: AtomicU32 = AtomicU32::new(0);

    // Through a link, the file it points to is replaced, not the link.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let permissions = fs::metadata(&path).ok().map(|m| m.permissions());
    // Renaming over a read-only file would get round its protection.
    if permissions.as_ref().is_some_and(|p| p.readonly()) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "the file is read-only",
        ));
    }
    let temporary = path.with_file_name(format!(
        ".p12-{}-{}.tmp",
        std::process::id(),
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let result = File::create(&temporary)
        .and_then(|mut file| {
            file.write_all(data)?;
            if let Some(permissions) = permissions {
                file.set_permissions(permissions)?;
            }
            file.sync_all()
        })
        .and_then(|()| fs::rename(&temporary, &path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// An empty folder for one test.
#[cfg(test)]
pub fn test_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("p12-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn writes_and_replaces_leaving_nothing_behind() {
        let dir = test_dir("write");
        let path = dir.join("a.syx");
        write(&path, b"one").unwrap();
        write(&path, b"two").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        assert_eq!(names(&dir), ["a.syx"]);

        // A rename that fails (here onto a folder) cleans up after itself.
        fs::create_dir(dir.join("b")).unwrap();
        assert!(write(&dir.join("b"), b"three").is_err());
        assert_eq!(names(&dir), ["a.syx", "b"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn keeps_links_permissions_and_read_only_files() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let dir = test_dir("links");
        let (target, link) = (dir.join("target"), dir.join("link"));
        fs::write(&target, "old").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
        symlink(&target, &link).unwrap();

        write(&link, b"new").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read(&target).unwrap(), b"new");
        let mode = fs::metadata(&target).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);

        fs::set_permissions(&target, fs::Permissions::from_mode(0o400)).unwrap();
        assert!(write(&target, b"newer").is_err());
        assert_eq!(fs::read(&target).unwrap(), b"new");
        fs::remove_dir_all(dir).unwrap();
    }
}
