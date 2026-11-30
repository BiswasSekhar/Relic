//! Finder dispatch and per-user app bundles. No artifact-callable native commands.
use super::{digest_scheme, load, open, summary::Summary, valid_id, InstallSource, Package};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    error::Error,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::fd::AsRawFd,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem, Submenu},
    App, AppHandle, RunEvent, WebviewWindowBuilder, Wry,
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Debug, Serialize, Deserialize)]
pub struct Record {
    pub current: String,
    pub origin: String,
    launcher: PathBuf,
}
fn hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
impl Record {
    fn valid(&self) -> bool {
        hex(&self.current, 64)
            && self
                .origin
                .strip_prefix("relic-")
                .is_some_and(|s| hex(s, 32))
            && self.launcher.is_absolute()
            && self.launcher.extension().is_some_and(|s| s == "app")
    }
}
#[derive(Serialize, Deserialize)]
struct Launcher {
    id: String,
    package: Option<PathBuf>,
}

fn home() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("Missing home directory.".into())
}
pub struct Location {
    id: String,
    versions: PathBuf,
    applications: PathBuf,
}
impl Location {
    pub fn for_id(id: &str) -> Result<Self> {
        let home = home()?;
        Self::within(
            id,
            &home.join("Library/Application Support/Relic/Apps"),
            &home.join("Applications/Relic Apps"),
        )
    }
    fn within(id: &str, root: &Path, applications: &Path) -> Result<Self> {
        if !valid_id(id) {
            return Err("Expected a Relic app ID.".into());
        }
        Ok(Self {
            id: id.into(),
            versions: root.join(format!("app-{id}")),
            applications: applications.into(),
        })
    }
    fn package(&self, digest: &str) -> PathBuf {
        self.versions.join(format!("{digest}.relic"))
    }
    pub fn summary_grant(&self, digest: &str) -> PathBuf {
        self.versions.join(format!("{digest}.summary.json"))
    }
    fn record(&self) -> Result<Option<Record>> {
        let bytes = match fs::read(self.versions.join("app.json")) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let record: Record = serde_json::from_slice(&bytes)?;
        if !record.valid() || record.launcher.parent() != Some(&self.applications) {
            return Err(
                "The install record is damaged. Restore it before updating this app.".into(),
            );
        }
        Ok(Some(record))
    }
    pub fn installed(&self) -> Result<(PathBuf, Record)> {
        let record = self
            .record()?
            .ok_or("This app is not installed. Open its .relic file first.")?;
        Ok((self.package(&record.current), record))
    }
    pub fn origin_for(&self, digest: &str) -> Result<String> {
        Ok(match self.record()? {
            Some(record) if record.current == digest => record.origin,
            Some(record) if record.origin == digest_scheme(digest) => {
                format!("relic-preview-{}", &digest[..32])
            }
            _ => digest_scheme(digest),
        })
    }
    pub fn confirm_replacement(&self) -> bool {
        rfd::MessageDialog::new().set_title("Update installed app?")
            .set_description(format!("Replace the installed build of {}?\n\nThe new build can read and change its saved data. Continue only if you trust this package.", self.id))
            .set_buttons(rfd::MessageButtons::YesNo).show() == rfd::MessageDialogResult::Yes
    }
    fn install(
        &self,
        package: &InstallSource,
        title: &str,
        confirm: impl FnOnce() -> bool,
    ) -> Result<Option<Record>> {
        fs::create_dir_all(&self.versions)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.versions.join("install.lock"))?;
        // flock is released when the descriptor closes, including on process failure.
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err("Another installation is in progress. Try again after it finishes.".into());
        }
        let previous = self.record()?;
        if previous
            .as_ref()
            .is_some_and(|r| r.current != package.digest)
            && !confirm()
        {
            return Ok(None);
        }
        let launcher = previous
            .as_ref()
            .map(|r| r.launcher.clone())
            .unwrap_or_else(|| {
                let title: String = title
                    .chars()
                    .filter(|c| !c.is_control() && !matches!(c, '/' | ':'))
                    .take(80)
                    .collect();
                self.applications
                    .join(format!("{} ({}).app", title.trim(), self.id))
            });
        let record = Record {
            current: package.digest.clone(),
            origin: previous.map_or_else(|| digest_scheme(&package.digest), |r| r.origin),
            launcher,
        };
        atomic_write(&self.package(&package.digest), &package.bytes)?;
        write_bundle(
            &record.launcher,
            title,
            &package.icon,
            &Launcher {
                id: self.id.clone(),
                package: None,
            },
        )?;
        atomic_write(
            &self.versions.join("app.json"),
            &serde_json::to_vec(&record)?,
        )?;
        Ok(Some(record))
    }
}
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut staged =
        tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing parent directory")?)?;
    staged.write_all(bytes)?;
    staged.as_file().sync_all()?;
    staged.persist(path)?;
    Ok(())
}
fn checked(command: &mut Command) -> Result<()> {
    let output = command.output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(())
}
fn write_bundle(
    destination: &Path,
    title: &str,
    icon: &super::icon::Icon,
    launcher: &Launcher,
) -> Result<()> {
    let parent = destination.parent().ok_or("Missing launcher directory")?;
    fs::create_dir_all(parent)?;
    let stage = tempfile::Builder::new()
        .prefix(".relic-stage-")
        .tempdir_in(parent)?;
    let bundle = stage.path().join("Launcher.app");
    fs::create_dir_all(bundle.join("Contents/MacOS"))?;
    fs::create_dir_all(bundle.join("Contents/Resources"))?;
    fs::copy(
        std::env::current_exe()?,
        bundle.join("Contents/MacOS/relic-opener"),
    )?;
    fs::write(
        bundle.join("Contents/Resources/launcher.json"),
        serde_json::to_vec(launcher)?,
    )?;
    fs::write(
        bundle.join("Contents/Resources/artifact.icns"),
        icon.icns()?,
    )?;
    let mut info = plist::Dictionary::new();
    for (key, value) in [
        ("CFBundleExecutable", "relic-opener"),
        ("CFBundleName", title),
        ("CFBundleDisplayName", title),
        (
            "CFBundleIdentifier",
            &format!("app.relic.artifact.{}", launcher.id),
        ),
        ("CFBundlePackageType", "APPL"),
        ("CFBundleVersion", "1"),
        ("CFBundleShortVersionString", "0.1.0"),
        ("CFBundleIconFile", "artifact.icns"),
        ("LSMinimumSystemVersion", "14.0"),
    ] {
        info.insert(key.into(), plist::Value::String(value.into()));
    }
    info.insert(
        "NSHighResolutionCapable".into(),
        plist::Value::Boolean(true),
    );
    plist::Value::Dictionary(info).to_file_xml(bundle.join("Contents/Info.plist"))?;
    checked(
        Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&bundle),
    )?;
    // A staged bundle is complete and locally signed before publishing it.
    let backup = stage.path().join("Previous.app");
    if destination.exists() {
        fs::rename(destination, &backup)?;
    }
    if let Err(error) = fs::rename(&bundle, destination) {
        if backup.exists() {
            let _ = fs::rename(&backup, destination);
        }
        return Err(error.into());
    }
    Ok(())
}
fn installed_package(id: &str) -> Result<Package> {
    let (path, record) = Location::for_id(id)?.installed()?;
    let mut package = load(&path)?;
    if package.installation.id != id || package.installation.digest != record.current {
        return Err("The installed package has changed.".into());
    }
    package.scheme = record.origin;
    Ok(package)
}
fn selected_package(path: &Path) -> Result<Package> {
    let mut package = load(path)?;
    package.scheme =
        Location::for_id(&package.installation.id)?.origin_for(&package.installation.digest)?;
    Ok(package)
}
fn launch(path: &Path) -> Result<()> {
    let path = path.canonicalize()?;
    let package = selected_package(&path)?;
    // Include the host's digest so a newly built host never reuses an older binary.
    let mut hasher = Sha256::new();
    let mut file = File::open(std::env::current_exe()?)?;
    let mut buf = [0u8; 65536];
    loop {
        let count = file.read(&mut buf)?;
        if count == 0 {
            break;
        }
        hasher.update(&buf[..count]);
    }
    let host_digest = format!("{:x}", hasher.finalize());
    let folder = home()?
        .join("Library/Caches/Relic/Launchers")
        .join(&host_digest[..16])
        .join(&package.installation.digest);
    let bundle = folder.join(format!("{}.app", package.installation.id));
    if !bundle.exists() {
        write_bundle(
            &bundle,
            &package.title,
            &package.installation.icon,
            &Launcher {
                id: package.installation.id,
                package: Some(path.clone()),
            },
        )?;
    }
    checked(
        Command::new("/usr/bin/open")
            .args(["-n", "-a"])
            .arg(bundle)
            .arg("--args")
            .arg("--mac-package")
            .arg(path),
    )
}
fn show_error(result: Result<()>) {
    if let Err(error) = result {
        rfd::MessageDialog::new()
            .set_title("Relic could not open this app")
            .set_description(error.to_string())
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}
fn pick() {
    if let Some(path) = rfd::FileDialog::new()
        .add_filter("Relic package", &["relic"])
        .pick_file()
    {
        show_error(launch(&path));
    }
}
pub fn file_event(_app: &AppHandle, event: RunEvent) {
    if let RunEvent::Opened { urls } = event {
        for url in urls {
            if let Ok(path) = url.to_file_path() {
                show_error(launch(&path));
            }
        }
    }
}
fn menu(app: &App, install: Option<&MenuItem<Wry>>, summary: bool) -> Result<Menu<Wry>> {
    let application = Submenu::with_items(
        app,
        "Relic",
        true,
        &[
            &PredefinedMenuItem::about(app, None, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;
    let file = Submenu::with_items(
        app,
        "File",
        true,
        &[&MenuItem::with_id(
            app,
            "open",
            "Open package…",
            true,
            Some("CmdOrCtrl+O"),
        )?],
    )?;
    if let Some(install) = install {
        file.append(install)?;
    }
    if summary {
        file.append(&MenuItem::with_id(
            app,
            "choose-summary",
            "Connect summary file…",
            true,
            None::<&str>,
        )?)?;
        file.append(&MenuItem::with_id(
            app,
            "disconnect-summary",
            "Disconnect summary file",
            true,
            None::<&str>,
        )?)?;
    }
    file.append(&PredefinedMenuItem::close_window(app, None)?)?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    Ok(Menu::with_items(app, &[&application, &file, &edit])?)
}
pub fn with_action<'a>(
    app: &'a App,
    builder: WebviewWindowBuilder<'a, Wry, App>,
    source: InstallSource,
    scheme: String,
    summary: Option<Arc<Summary>>,
) -> Result<WebviewWindowBuilder<'a, Wry, App>> {
    let location = Location::for_id(&source.id)?;
    let title = app.state::<ArtifactTitle>().0.clone();
    let item = MenuItem::with_id(app, "install", "Install as app", true, None::<&str>)?;
    let menu = menu(app, Some(&item), summary.is_some())?;
    app.set_menu(menu.clone())?;
    Ok(builder.menu(menu).on_menu_event(move |_, event| {
        let result = match event.id().as_ref() {
            "open" => { pick(); Ok(()) },
            "install" => location.install(&source, &title, || location.confirm_replacement()).map(|record| {
                if let Some(record) = record {
                    let _ = item.set_text("Installed in Applications → Relic Apps");
                    if record.origin != scheme {
                        rfd::MessageDialog::new().set_title("App updated").set_description("Open the installed launcher to continue with its saved data. This preview keeps separate storage.").show();
                    }
                }
            }),
            "choose-summary" => summary.as_ref().map_or(Ok(()), |feed| rfd::FileDialog::new().set_title("Choose a summary JSON file to share with this build").add_filter("JSON summary", &["json"]).pick_file().map_or(Ok(()), |p| feed.choose(&p))),
            "disconnect-summary" => summary.as_ref().map_or(Ok(()), |feed| feed.disconnect().map_err(Into::into)),
            _ => Ok(()),
        };
        show_error(result);
    }))
}
use tauri::Manager;
pub struct ArtifactTitle(pub String);

pub fn storage_id(scheme: &str) -> [u8; 16] {
    Sha256::digest(scheme.as_bytes())[..16].try_into().unwrap()
}

pub fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_deref() == Some(std::ffi::OsStr::new("--install")) {
        let path = args.next().ok_or("Pass a .relic package to --install")?;
        let package = load(Path::new(&path))?;
        let location = Location::for_id(&package.installation.id)?;
        location.install(&package.installation, &package.title, || {
            location.confirm_replacement()
        })?;
        return Ok(());
    }
    if first.as_deref() == Some(std::ffi::OsStr::new("--mac-package")) {
        let path = args.next().ok_or("Missing package")?;
        return open(selected_package(Path::new(&path))?);
    }
    if first.as_deref() == Some(std::ffi::OsStr::new("--run")) {
        let id = args.next().ok_or("Missing app ID")?;
        return open(installed_package(&id.to_string_lossy())?);
    }
    if let Some(path) = first.filter(|p| !p.to_string_lossy().starts_with("-psn_")) {
        return launch(Path::new(&path));
    }
    let config = std::env::current_exe()?
        .parent()
        .and_then(Path::parent)
        .ok_or("Missing bundle")?
        .join("Resources/launcher.json");
    if config.is_file() {
        let launcher: Launcher = serde_json::from_slice(&fs::read(config)?)?;
        return open(match launcher.package {
            Some(path) => selected_package(&path)?,
            None => installed_package(&launcher.id)?,
        });
    }
    let received = Arc::new(AtomicBool::new(false));
    let ready = received.clone();
    tauri::Builder::default()
        .setup(|app| {
            app.set_menu(menu(app, None, false)?)?;
            app.on_menu_event(|_, event| {
                if event.id() == "open" {
                    pick();
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())?
        .run(move |app, event| match event {
            RunEvent::Opened { urls } => {
                received.store(true, Ordering::SeqCst);
                for url in urls {
                    if let Ok(path) = url.to_file_path() {
                        show_error(launch(&path));
                    }
                }
            }
            RunEvent::Ready => {
                let ready = ready.clone();
                let handle = app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(600));
                    let _ = handle.run_on_main_thread(move || {
                        if !ready.swap(true, Ordering::SeqCst) {
                            pick();
                        }
                    });
                });
            }
            _ => {}
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::same_origin;
    #[test]
    fn origins_reject_opaque_navigation_and_other_packages() {
        for url in [
            "data:text/html,hello",
            "file:///tmp/index.html",
            "relic-else://localhost/a",
            "relic-one://evil/a",
            "relic-one://localhost:4/a",
        ] {
            assert!(
                !same_origin(&url.parse().unwrap(), "relic-one://localhost"),
                "{url}"
            );
        }
        assert!(same_origin(
            &"relic-one://localhost/docs/?a=1".parse().unwrap(),
            "relic-one://localhost"
        ));
    }
    #[test]
    fn installed_origin_and_preview_are_separate() {
        let root = tempfile::tempdir().unwrap();
        let location =
            Location::within("counter", root.path(), &root.path().join("Applications")).unwrap();
        fs::create_dir_all(&location.versions).unwrap();
        let first = "a".repeat(64);
        let second = "b".repeat(64);
        assert_eq!(location.origin_for(&first).unwrap(), digest_scheme(&first));
        let record = Record {
            current: second.clone(),
            origin: digest_scheme(&first),
            launcher: location.applications.join("Counter.app"),
        };
        atomic_write(
            &location.versions.join("app.json"),
            &serde_json::to_vec(&record).unwrap(),
        )
        .unwrap();
        assert_eq!(location.origin_for(&second).unwrap(), record.origin);
        assert_eq!(
            location.origin_for(&first).unwrap(),
            format!("relic-preview-{}", &first[..32])
        );
        fs::write(location.versions.join("app.json"), b"{}").unwrap();
        assert!(location.origin_for(&first).is_err());
        assert_ne!(
            storage_id(&digest_scheme(&first)),
            storage_id(&digest_scheme(&second))
        );
    }
}
