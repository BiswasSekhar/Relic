//! A build-scoped, read-only grant to one JSON summary selected in the native window.

#[cfg(target_os = "macos")]
use std::os::unix::fs::OpenOptionsExt;
use std::{
    error::Error,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
#[cfg(windows)]
use std::{
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Prefix},
};
use tauri::http::StatusCode;

pub const ROUTE: &str = "/__relic/summary.json";
const MAX_REPORT_BYTES: u64 = 1024 * 1024;
const MAX_GRANT_BYTES: u64 = 256 * 1024;
#[cfg(windows)]
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
#[cfg(windows)]
const ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub struct Summary {
    grant: PathBuf,
}

impl Summary {
    pub fn new(grant: PathBuf) -> Self {
        Self { grant }
    }

    fn local_json(path: &Path) -> bool {
        #[cfg(windows)]
        let local = matches!(path.components().next(),
            Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)));
        #[cfg(target_os = "macos")]
        let local = path.is_absolute();
        local
            && path.is_absolute()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
    }

    fn read(path: &Path) -> Result<Vec<u8>> {
        if !Self::local_json(path) || path.canonicalize()? != path {
            return Err("Choose a local JSON file.".into());
        }
        let mut options = OpenOptions::new();
        options.read(true);
        #[cfg(windows)]
        options.custom_flags(OPEN_REPARSE_POINT);
        #[cfg(target_os = "macos")]
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        let file = options.open(path)?;
        let metadata = file.metadata()?;
        #[cfg(windows)]
        let reparse = metadata.file_attributes() & ATTRIBUTE_REPARSE_POINT != 0;
        #[cfg(target_os = "macos")]
        let reparse = false;
        if !metadata.is_file() || reparse {
            return Err("Choose a regular JSON file.".into());
        }
        let mut bytes = Vec::new();
        file.take(MAX_REPORT_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_REPORT_BYTES {
            return Err("The summary exceeds 1 MiB.".into());
        }
        serde_json::from_slice::<serde_json::Value>(&bytes)?;
        Ok(bytes)
    }

    pub fn choose(&self, path: &Path) -> Result<()> {
        if !Self::local_json(path) {
            return Err("Choose a local JSON file.".into());
        }
        let path = path.canonicalize()?;
        Self::read(&path)?;
        let folder = self.grant.parent().ok_or("Missing grant directory.")?;
        fs::create_dir_all(folder)?;
        let mut staged = tempfile::NamedTempFile::new_in(folder)?;
        staged.write_all(&serde_json::to_vec(&path)?)?;
        staged.persist(&self.grant)?;
        Ok(())
    }

    pub fn disconnect(&self) -> io::Result<()> {
        match fs::remove_file(&self.grant) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }

    /// Status only on errors so local paths never reach artifact JavaScript.
    pub fn response(&self) -> std::result::Result<Vec<u8>, StatusCode> {
        let file = File::open(&self.grant).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => StatusCode::NOT_FOUND,
            _ => StatusCode::UNPROCESSABLE_ENTITY,
        })?;
        let invalid = |_| StatusCode::UNPROCESSABLE_ENTITY;
        let mut bytes = Vec::new();
        file.take(MAX_GRANT_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(invalid)?;
        if bytes.len() as u64 > MAX_GRANT_BYTES {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        let path: PathBuf =
            serde_json::from_slice(&bytes).map_err(|_| StatusCode::UNPROCESSABLE_ENTITY)?;
        Self::read(&path).map_err(|_| StatusCode::UNPROCESSABLE_ENTITY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_file_can_change_and_be_disconnected() {
        let dir = tempfile::tempdir().unwrap();
        let report = dir.path().join("report.json");
        let grant = dir.path().join("grant.json");
        let summary = Summary::new(grant.clone());
        assert_eq!(summary.response(), Err(StatusCode::NOT_FOUND));
        fs::write(&report, b"{\"run\":1}").unwrap();
        summary.choose(&report).unwrap();
        assert_eq!(Summary::new(grant).response().unwrap(), b"{\"run\":1}");
        fs::write(&report, b"{\"run\":2}").unwrap();
        assert_eq!(summary.response().unwrap(), b"{\"run\":2}");
        fs::write(&report, b"{").unwrap();
        assert_eq!(summary.response(), Err(StatusCode::UNPROCESSABLE_ENTITY));
        summary.disconnect().unwrap();
        assert_eq!(summary.response(), Err(StatusCode::NOT_FOUND));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn atomic_replacement_refreshes_and_symlinks_are_not_followed() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let report = dir.path().join("report.json");
        let replacement = dir.path().join("next.json");
        let summary = Summary::new(dir.path().join("grant.json"));
        fs::write(&report, b"{\"run\":1}").unwrap();
        summary.choose(&report).unwrap();
        fs::write(&replacement, b"{\"run\":2}").unwrap();
        fs::rename(&replacement, &report).unwrap();
        assert_eq!(summary.response().unwrap(), b"{\"run\":2}");
        fs::rename(&report, &replacement).unwrap();
        symlink(&replacement, &report).unwrap();
        assert_eq!(summary.response(), Err(StatusCode::UNPROCESSABLE_ENTITY));
        let other_build = Summary::new(dir.path().join("other-build.json"));
        assert_eq!(other_build.response(), Err(StatusCode::NOT_FOUND));
    }

    #[test]
    fn unsupported_selection_leaves_existing_grant_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let report = dir.path().join("report.json");
        let other = dir.path().join("other.json");
        let summary = Summary::new(dir.path().join("grant.json"));
        fs::write(&report, b"[]").unwrap();
        summary.choose(&report).unwrap();
        fs::write(&other, b"invalid").unwrap();
        assert!(summary.choose(&other).is_err());
        File::create(&other)
            .unwrap()
            .set_len(MAX_REPORT_BYTES + 1)
            .unwrap();
        assert!(summary.choose(&other).is_err());
        assert!(summary
            .choose(Path::new(r"\\server\share\report.json"))
            .is_err());
        assert_eq!(summary.response().unwrap(), b"[]");
    }
}
