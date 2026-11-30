use super::{digest_scheme, summary::Summary, valid_id, InstallSource};
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    fs,
    io::{ErrorKind, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::Arc,
};
use tauri::{
    menu::{Menu, MenuItem},
    App, WebviewWindowBuilder, Wry,
};
use windows::Win32::{
    Storage::EnhancedStorage::PKEY_AppUserModel_ID, System::Com::StructuredStorage::PROPVARIANT,
};
use windows::{
    core::{Interface, GUID, HSTRING},
    Win32::{
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ,
        },
        UI::Shell::{
            FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW,
            PropertiesSystem::IPropertyStore, SHGetKnownFolderPath,
            SetCurrentProcessExplicitAppUserModelID, ShellLink, KF_FLAG_DEFAULT,
        },
    },
};

fn identity(id: &str) -> String {
    format!("Relic.App.{id}")
}
pub fn set_process_identity(id: &str) -> Result<()> {
    unsafe {
        SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(identity(id)))?;
    }
    Ok(())
}

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn known_folder(id: &GUID) -> Result<PathBuf> {
    unsafe {
        let ptr = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let path = ptr.to_string();
        CoTaskMemFree(Some(ptr.0.cast()));
        Ok(PathBuf::from(path?))
    }
}

// Menu actions use the GUI apartment. CLI installation initializes its own.
struct Apartment;
impl Apartment {
    fn enter() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

fn is_hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The installed state of one app, stored as `app.json` beside its builds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    /// Digest of the build that the Start shortcut launches.
    pub current: String,
    /// Scheme that scopes the app's browser storage. It stays fixed across updates.
    pub origin: String,
}

impl Record {
    fn is_valid(&self) -> bool {
        is_hex(&self.current, 64)
            && self
                .origin
                .strip_prefix("relic-")
                .is_some_and(|rest| is_hex(rest, 32))
    }
}

#[derive(Debug, PartialEq)]
enum Shortcut {
    Missing,
    ById {
        icon: PathBuf,
    },
    /// Written by an earlier host, which passed the stored package path.
    Legacy {
        digest: String,
    },
    Other,
}

pub struct Location {
    id: String,
    versions: PathBuf,
    shortcut: PathBuf,
}

impl Location {
    pub fn for_id(id: &str) -> Result<Self> {
        if !valid_id(id) {
            return Err("Expected a Relic app ID.".into());
        }
        Ok(Self::within(
            id,
            &known_folder(&FOLDERID_LocalAppData)?,
            &known_folder(&FOLDERID_Programs)?,
        ))
    }

    fn within(id: &str, local_data: &Path, programs: &Path) -> Self {
        let versions = local_data
            .join("Relic")
            .join("Apps")
            .join(format!("app-{id}"));
        // IDs are unique and format-validated. Reserve device-name stems on Windows.
        let mut label = id.to_owned();
        label[..1].make_ascii_uppercase();
        let upper = label.to_ascii_uppercase();
        if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ((upper.starts_with("COM") || upper.starts_with("LPT"))
                && upper.len() == 4
                && upper.as_bytes()[3].is_ascii_digit())
        {
            label.push_str(" (Relic)");
        }
        let shortcut = programs.join("Relic Apps").join(format!("{label}.lnk"));
        Self {
            id: id.to_owned(),
            versions,
            shortcut,
        }
    }

    fn package(&self, digest: &str) -> PathBuf {
        self.versions.join(format!("{digest}.relic"))
    }

    pub fn summary_grant(&self, digest: &str) -> PathBuf {
        self.versions.join(format!("{digest}.summary.json"))
    }

    fn icon(&self, digest: &str) -> PathBuf {
        // A new path also makes Explorer pick up the icon on a same-build reinstall.
        self.versions.join(format!("{digest}-app.ico"))
    }

    fn arguments(&self) -> String {
        format!("--run {}", self.id)
    }

    fn record(&self) -> Result<Option<Record>> {
        let path = self.versions.join("app.json");
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        // Guessing a replacement origin would hide the saved data, so stop here.
        serde_json::from_slice(&bytes)
            .ok()
            .filter(Record::is_valid)
            .map(Some)
            .ok_or_else(|| format!("The install record is damaged: {}", path.display()).into())
    }

    fn write_record(&self, record: &Record) -> Result<()> {
        let mut staged = tempfile::NamedTempFile::new_in(&self.versions)?;
        staged.write_all(&serde_json::to_vec(record)?)?;
        staged.as_file().sync_all()?;
        staged.persist(self.versions.join("app.json"))?;
        Ok(())
    }

    /// The package and record that a launch by ID should open.
    pub fn installed(&self) -> Result<(PathBuf, Record)> {
        let record = self.record()?.ok_or_else(|| {
            format!(
                "{} is not installed. Open its .relic file and choose Install as app.",
                self.id
            )
        })?;
        Ok((self.package(&record.current), record))
    }

    /// The storage scheme for a package opened from a file. Only the exact installed
    /// build shares the app's saved data; sharing an ID is not enough.
    pub fn origin_for(&self, digest: &str) -> Result<String> {
        Ok(match self.record()? {
            Some(record) if record.current == digest => record.origin,
            // The first build named the app's origin. Once replaced, previewing that
            // file again must not run old code against the newer build's data.
            Some(record) if record.origin == digest_scheme(digest) => {
                format!("relic-preview-{}", &digest[..32])
            }
            _ => digest_scheme(digest),
        })
    }

    fn legacy_digest(&self, arguments: &str) -> Option<String> {
        let path = Path::new(arguments.strip_prefix('"')?.strip_suffix('"')?);
        if path.parent()? != self.versions || path.extension()? != "relic" {
            return None;
        }
        let digest = path.file_stem()?.to_str()?;
        is_hex(digest, 64).then(|| digest.to_owned())
    }

    fn shortcut(&self) -> Result<Shortcut> {
        if !self.shortcut.is_file() {
            return Ok(Shortcut::Missing);
        }
        let _apartment = Apartment::enter()?;
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.cast::<IPersistFile>()?
                .Load(&HSTRING::from(self.shortcut.as_os_str()), STGM_READ)?;
            let mut args = vec![0u16; 32768];
            link.GetArguments(&mut args)?;
            let end = args
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(args.len());
            let arguments = String::from_utf16(&args[..end])?;
            if arguments == self.arguments() {
                let mut icon = vec![0u16; 32768];
                let mut index = 0;
                link.GetIconLocation(&mut icon, &mut index)?;
                let end = icon.iter().position(|&c| c == 0).unwrap_or(icon.len());
                let icon = PathBuf::from(String::from_utf16(&icon[..end])?);
                return Ok(Shortcut::ById { icon });
            }
            Ok(match self.legacy_digest(&arguments) {
                Some(digest) => Shortcut::Legacy { digest },
                None => Shortcut::Other,
            })
        }
    }

    fn is_current(&self, shortcut: &Shortcut, record: Option<&Record>, digest: &str) -> bool {
        let expected = self.icon(digest);
        record.is_some_and(|record| record.current == digest)
            && self.package(digest).is_file()
            && expected.is_file()
            && matches!(shortcut, Shortcut::ById { icon } if *icon == expected)
    }

    pub fn is_installed(&self, digest: &str) -> bool {
        match (self.shortcut(), self.record()) {
            (Ok(shortcut), Ok(record)) => self.is_current(&shortcut, record.as_ref(), digest),
            _ => false,
        }
    }

    // Stage the versioned files first. The shortcut launches by ID, so replacing
    // app.json is what switches builds. A failure before that keeps the previous one.
    // Returns None when the user declines to replace an installed build.
    pub fn install(
        &self,
        source: &InstallSource,
        confirm: impl FnOnce() -> bool,
    ) -> Result<Option<Record>> {
        fs::create_dir_all(&self.versions)?;
        let _lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .share_mode(0)
            .open(self.versions.join("install.lock"))?;
        let shortcut = self.shortcut()?;
        let previous = match (self.record()?, &shortcut) {
            (Some(record), _) => Some(record),
            // An earlier host kept this install's data under the build's own origin.
            (None, Shortcut::Legacy { digest }) => Some(Record {
                current: digest.clone(),
                origin: digest_scheme(digest),
            }),
            (None, _) => None,
        };
        let next = Record {
            current: source.digest.clone(),
            origin: previous.as_ref().map_or_else(
                || digest_scheme(&source.digest),
                |record| record.origin.clone(),
            ),
        };
        if self.is_current(&shortcut, previous.as_ref(), &source.digest) {
            return Ok(Some(next));
        }
        // A record outlives a deleted shortcut, and its data still needs consent.
        let replacing = match &shortcut {
            Shortcut::Other => true,
            Shortcut::ById { .. } if previous.is_none() => true,
            Shortcut::Legacy { digest } if *digest != source.digest => true,
            _ => previous
                .as_ref()
                .is_some_and(|record| record.current != source.digest),
        };
        if replacing && !confirm() {
            return Ok(None);
        }

        let package = self.package(&source.digest);
        let mut staged = tempfile::NamedTempFile::new_in(&self.versions)?;
        staged.write_all(&source.bytes)?;
        staged.as_file().sync_all()?;
        staged.persist(&package)?;
        let icon = self.icon(&source.digest);
        let mut staged_icon = tempfile::NamedTempFile::new_in(&self.versions)?;
        staged_icon.write_all(&source.icon.ico()?)?;
        staged_icon.persist(&icon)?;

        match previous {
            Some(previous) => {
                // Point the shortcut at the ID while the record still names the old build.
                self.write_record(&previous)?;
                self.publish_shortcut(&icon)?;
                self.write_record(&next)?;
            }
            None => {
                self.write_record(&next)?;
                self.publish_shortcut(&icon)?;
            }
        }
        Ok(Some(next))
    }

    fn publish_shortcut(&self, icon: &Path) -> Result<()> {
        let programs = self.shortcut.parent().unwrap();
        fs::create_dir_all(programs)?;
        let staged = tempfile::Builder::new()
            .suffix(".lnk")
            .tempfile_in(programs)?
            .into_temp_path();
        self.write_shortcut(staged.as_ref(), &self.arguments(), icon)?;
        staged.persist(&self.shortcut)?;
        Ok(())
    }

    fn write_shortcut(&self, path: &Path, arguments: &str, icon: &Path) -> Result<()> {
        let _apartment = Apartment::enter()?;
        let host = std::env::current_exe()?;
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(host.as_os_str()))?;
            link.SetArguments(&HSTRING::from(arguments))?;
            link.SetIconLocation(&HSTRING::from(icon.as_os_str()), 0)?;
            let properties: IPropertyStore = link.cast()?;
            properties.SetValue(
                &PKEY_AppUserModel_ID,
                &PROPVARIANT::from(identity(&self.id).as_str()),
            )?;
            properties.Commit()?;
            link.cast::<IPersistFile>()?
                .Save(&HSTRING::from(path.as_os_str()), true)?;
        }
        Ok(())
    }

    fn label(&self) -> String {
        self.shortcut
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    pub fn confirm_replacement(&self) -> bool {
        rfd::MessageDialog::new()
            .set_title("Update installed app?")
            .set_description(format!(
                "Replace the installed build of {} with this one?\n\nThe new build can read and change the app's saved data. Continue only if you trust where this file came from.",
                self.label()
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes
    }
}

pub fn with_action<'a>(
    app: &'a App,
    builder: WebviewWindowBuilder<'a, Wry, App>,
    source: InstallSource,
    window_scheme: String,
    summary: Option<Arc<Summary>>,
) -> Result<WebviewWindowBuilder<'a, Wry, App>> {
    let location = Location::for_id(&source.id)?;
    let installed = location.is_installed(&source.digest);
    let done = "Installed in Start";
    let item = MenuItem::with_id(
        app,
        "install",
        if installed { done } else { "Install as app" },
        !installed,
        None::<&str>,
    )?;
    let menu = Menu::with_items(app, &[&item])?;
    if summary.is_some() {
        menu.append(&MenuItem::with_id(
            app,
            "choose-summary",
            "Connect summary file…",
            true,
            None::<&str>,
        )?)?;
        menu.append(&MenuItem::with_id(
            app,
            "disconnect-summary",
            "Disconnect summary file",
            true,
            None::<&str>,
        )?)?;
    }
    Ok(builder.menu(menu).on_menu_event(move |_, event| {
        if event.id() != "install" {
            if let Some(summary) = &summary {
                let result = match event.id().as_ref() {
                    "choose-summary" => rfd::FileDialog::new()
                        .set_title("Choose a summary JSON file to share with this app")
                        .add_filter("JSON summary", &["json"])
                        .pick_file()
                        .map_or(Ok(()), |path| summary.choose(&path)),
                    "disconnect-summary" => summary.disconnect().map_err(Into::into),
                    _ => Ok(()),
                };
                if let Err(error) = result {
                    rfd::MessageDialog::new()
                        .set_title("Could not change the summary file")
                        .set_description(error.to_string())
                        .set_level(rfd::MessageLevel::Error)
                        .show();
                }
            }
            return;
        }
        match location.install(&source, || location.confirm_replacement()) {
            Ok(Some(record)) => {
                let _ = item.set_text(done);
                let _ = item.set_enabled(false);
                if record.origin != window_scheme {
                    rfd::MessageDialog::new()
                        .set_title("Installed in Start")
                        .set_description(format!(
                            "This preview window keeps its own data. Close it and open {} from Start to use the app's saved data.",
                            location.label()
                        ))
                        .show();
                }
            }
            Ok(None) => {}
            Err(error) => {
                rfd::MessageDialog::new()
                    .set_title("Installation failed")
                    .set_description(error.to_string())
                    .set_level(rfd::MessageLevel::Error)
                    .show();
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icon::Icon;
    use sha2::{Digest, Sha256};
    use tempfile::TempDir;

    fn location() -> (TempDir, Location) {
        let root = tempfile::tempdir().unwrap();
        let location = Location::within(
            "notes",
            &root.path().join("local"),
            &root.path().join("programs"),
        );
        (root, location)
    }

    fn build(contents: &str) -> InstallSource {
        InstallSource {
            id: "notes".into(),
            digest: format!("{:x}", Sha256::digest(contents)),
            bytes: contents.into(),
            icon: Icon::initial("Notes", "notes"),
        }
    }

    fn accept(location: &Location, source: &InstallSource) -> Record {
        location.install(source, || true).unwrap().unwrap()
    }

    fn unprompted(location: &Location, source: &InstallSource) -> Record {
        location
            .install(source, || panic!("unexpected confirmation"))
            .unwrap()
            .unwrap()
    }

    // Reproduce what the earlier host left on disk: a package and a path shortcut.
    fn install_legacy(location: &Location, source: &InstallSource) {
        let package = location.package(&source.digest);
        fs::create_dir_all(&location.versions).unwrap();
        fs::create_dir_all(location.shortcut.parent().unwrap()).unwrap();
        fs::write(&package, &source.bytes).unwrap();
        let arguments = format!("\"{}\"", package.display());
        location
            .write_shortcut(
                &location.shortcut,
                &arguments,
                &package.with_extension("ico"),
            )
            .unwrap();
    }

    fn set_readonly(path: &Path, readonly: bool) {
        let mut permissions = fs::metadata(path).unwrap().permissions();
        permissions.set_readonly(readonly);
        fs::set_permissions(path, permissions).unwrap();
    }

    #[test]
    fn first_install_keeps_the_preview_origin_and_launches_by_id() {
        let (_root, location) = location();
        let first = build("first");
        let preview = location.origin_for(&first.digest).unwrap();

        let record = unprompted(&location, &first);

        assert_eq!(record.origin, preview);
        assert_eq!(location.origin_for(&first.digest).unwrap(), preview);
        assert_eq!(
            location.installed().unwrap(),
            (location.package(&first.digest), record)
        );
        assert!(matches!(
            location.shortcut().unwrap(),
            Shortcut::ById { .. }
        ));
        assert!(location.is_installed(&first.digest));
        unprompted(&location, &first);
    }

    #[test]
    fn update_keeps_the_origin_and_switches_the_build() {
        let (_root, location) = location();
        let (first, second) = (build("first"), build("second"));
        let origin = accept(&location, &first).origin;

        let updated = accept(&location, &second);

        assert_eq!(updated.origin, origin);
        assert_eq!(updated.current, second.digest);
        assert_eq!(location.installed().unwrap().1, updated);
        assert_eq!(location.origin_for(&second.digest).unwrap(), origin);
        assert!(location.is_installed(&second.digest));
        assert!(!location.is_installed(&first.digest));
        assert!(location.package(&first.digest).is_file());
        // Rolling back is another confirmed update that keeps the same data.
        assert_eq!(accept(&location, &first).origin, origin);
    }

    #[test]
    fn declined_update_changes_nothing() {
        let (_root, location) = location();
        let (first, second) = (build("first"), build("second"));
        let record = accept(&location, &first);
        let link = fs::read(&location.shortcut).unwrap();

        assert_eq!(location.install(&second, || false).unwrap(), None);

        assert_eq!(location.installed().unwrap().1, record);
        assert_eq!(fs::read(&location.shortcut).unwrap(), link);
        assert!(!location.package(&second.digest).exists());
    }

    #[test]
    fn legacy_install_carries_its_data_into_the_next_build() {
        let (_root, location) = location();
        let (first, second) = (build("first"), build("second"));
        install_legacy(&location, &first);
        assert_eq!(
            location.shortcut().unwrap(),
            Shortcut::Legacy {
                digest: first.digest.clone()
            }
        );

        let updated = accept(&location, &second);

        assert_eq!(updated.origin, digest_scheme(&first.digest));
        assert_eq!(location.installed().unwrap().1, updated);
        assert!(location.is_installed(&second.digest));
    }

    #[test]
    fn legacy_install_of_the_same_build_is_refreshed_without_asking() {
        let (_root, location) = location();
        let first = build("first");
        install_legacy(&location, &first);
        assert!(!location.is_installed(&first.digest));

        let record = unprompted(&location, &first);

        assert_eq!(record.origin, digest_scheme(&first.digest));
        assert!(location.is_installed(&first.digest));
    }

    #[test]
    fn declined_legacy_update_leaves_the_old_shortcut() {
        let (_root, location) = location();
        let (first, second) = (build("first"), build("second"));
        install_legacy(&location, &first);

        assert_eq!(location.install(&second, || false).unwrap(), None);

        assert!(matches!(
            location.shortcut().unwrap(),
            Shortcut::Legacy { .. }
        ));
        assert_eq!(location.record().unwrap(), None);
    }

    #[test]
    fn failed_shortcut_publish_keeps_the_previous_build() {
        let (_root, location) = location();
        let (first, second) = (build("first"), build("second"));
        let record = accept(&location, &first);
        set_readonly(&location.shortcut, true);

        let result = location.install(&second, || true);

        set_readonly(&location.shortcut, false);
        assert!(result.is_err());
        assert_eq!(location.installed().unwrap().1, record);
        assert!(location.is_installed(&first.digest));
    }

    #[test]
    fn failed_legacy_update_still_opens_the_old_data() {
        let (_root, location) = location();
        let (first, second) = (build("first"), build("second"));
        install_legacy(&location, &first);
        set_readonly(&location.shortcut, true);

        let result = location.install(&second, || true);

        set_readonly(&location.shortcut, false);
        assert!(result.is_err());
        assert_eq!(
            location.origin_for(&first.digest).unwrap(),
            digest_scheme(&first.digest)
        );
    }

    #[test]
    fn deleting_the_shortcut_does_not_release_the_data_without_consent() {
        let (_root, location) = location();
        let (first, other) = (build("first"), build("other publisher"));
        let origin = accept(&location, &first).origin;
        fs::remove_file(&location.shortcut).unwrap();

        assert_eq!(location.install(&other, || false).unwrap(), None);
        assert_ne!(location.origin_for(&other.digest).unwrap(), origin);
    }

    #[test]
    fn other_builds_cannot_open_the_saved_data() {
        let (_root, location) = location();
        let (first, second, third) = (build("first"), build("second"), build("third"));
        let origin = accept(&location, &first).origin;
        accept(&location, &second);

        // Neither an uninstalled build nor the replaced first build gets the data.
        assert_ne!(location.origin_for(&third.digest).unwrap(), origin);
        assert_ne!(location.origin_for(&first.digest).unwrap(), origin);
    }

    #[test]
    fn damaged_record_is_reported_and_kept() {
        let (_root, location) = location();
        let (first, second) = (build("first"), build("second"));
        accept(&location, &first);
        let path = location.versions.join("app.json");
        let damaged = br#"{"current":"..\\..\\elsewhere","origin":"relic-x"}"#;
        fs::write(&path, damaged).unwrap();

        assert!(location.installed().is_err());
        assert!(location.origin_for(&first.digest).is_err());
        assert!(location.install(&second, || true).is_err());
        assert_eq!(fs::read(&path).unwrap(), damaged);
    }

    #[test]
    fn launch_by_id_rejects_anything_that_is_not_an_app_id() {
        for id in ["", "..", "a/b", r"a\b", "Notes", "1notes", "a b"] {
            assert!(Location::for_id(id).is_err(), "{id:?}");
        }
    }
}
