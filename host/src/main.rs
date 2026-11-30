#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use percent_encoding::percent_decode_str;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs::File,
    io::{Cursor, Read},
    path::Path,
};
#[cfg(not(target_os = "macos"))]
use std::{ffi::OsStr, path::PathBuf};
use tauri::{http::Response, webview::NewWindowResponse, WebviewUrl, WebviewWindowBuilder};
mod icon;
#[cfg(windows)]
mod install;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(windows, target_os = "macos"))]
mod summary;
#[cfg(target_os = "macos")]
use macos as install;

const MAX_BYTES: u64 = 128 * 1024 * 1024;

// An installed app keeps one origin across builds, so a service worker could go on
// serving an old build. A page under a worker's control is stopped before its own
// scripts run, released from the worker and loaded again from the package.
const RELEASE_SERVICE_WORKERS: &str = "
if (navigator.serviceWorker && navigator.serviceWorker.controller) {
    window.stop();
    navigator.serviceWorker.getRegistrations()
        .then(all => Promise.all(all.map(registration => registration.unregister())))
        .then(() => location.reload());
}
";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    format_version: u32,
    id: String,
    name: String,
    entry: String,
    icon: Option<String>,
    #[serde(default)]
    summary_feed: bool,
}

struct Package {
    title: String,
    scheme: String,
    assets: HashMap<String, Vec<u8>>,
    installation: InstallSource,
    summary_feed: bool,
}

struct InstallSource {
    id: String,
    digest: String,
    bytes: Vec<u8>,
    icon: icon::Icon,
}

fn valid_id(id: &str) -> bool {
    id.len() <= 64
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The storage scheme that belongs to one exact build.
fn digest_scheme(digest: &str) -> String {
    format!("relic-{}", &digest[..32])
}

/// Counts the central directory records that start at `start`.
fn directory_records(bytes: &[u8], start: usize) -> usize {
    let mut rest = bytes.get(start..).unwrap_or_default();
    let mut count = 0;
    while rest.len() >= 46 && rest.starts_with(b"PK\x01\x02") {
        // The fixed header is followed by a name, an extra field and a comment.
        let length = |at: usize| usize::from(u16::from_le_bytes([rest[at], rest[at + 1]]));
        let record = 46 + length(28) + length(30) + length(32);
        rest = rest.get(record..).unwrap_or_default();
        count += 1;
    }
    count
}

fn load(path: &Path) -> Result<Package, Box<dyn Error>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("This package exceeds the 128 MiB limit.".into());
    }
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let mut zip = zip::ZipArchive::new(Cursor::new(&bytes))?;
    if zip.len() > 8192 {
        return Err("Too many files in this package.".into());
    }
    // The ZIP reader keeps one entry per name, so a repeated name would vanish before
    // the path checks below. Every directory record must survive as its own entry.
    if directory_records(&bytes, zip.central_directory_start() as usize) != zip.len() {
        return Err("The package contains an invalid or duplicate path.".into());
    }
    let mut assets = HashMap::new();
    let mut seen = HashSet::new();
    let mut remaining = MAX_BYTES;
    for i in 0..zip.len() {
        let file = zip.by_index(i)?;
        let name = file.name().trim_end_matches('/').to_owned();
        if name != "relic.json" && name != "web" && !name.starts_with("web/") {
            return Err("Every app file must be under web/.".into());
        }
        if file.is_symlink()
            || name.contains(['\\', ':'])
            || name.split('/').any(|part| matches!(part, "" | "." | ".."))
            || !seen.insert(name.to_lowercase())
        {
            return Err("The package contains an invalid or duplicate path.".into());
        }
        if file.is_dir() {
            continue;
        }
        if file.size() > remaining {
            return Err("The unpacked app exceeds the 128 MiB limit.".into());
        }
        let mut data = Vec::new();
        file.take(remaining + 1).read_to_end(&mut data)?;
        remaining = remaining
            .checked_sub(data.len() as u64)
            .ok_or("Package too large.")?;
        assets.insert(name, data);
    }
    let manifest: Manifest =
        serde_json::from_slice(&assets.remove("relic.json").ok_or("Missing relic.json.")?)?;
    if manifest.format_version != 1
        || manifest.entry != "web/index.html"
        || !assets.contains_key(&manifest.entry)
        || manifest.name.trim().is_empty()
        || !valid_id(&manifest.id)
    {
        return Err("Expected a Relic v1 manifest and web/index.html.".into());
    }
    drop(zip);
    let icon = match &manifest.icon {
        Some(key) => icon::Icon::decode(assets.get(key).ok_or("Missing app icon asset.")?)?,
        None => icon::Icon::initial(&manifest.name, &manifest.id),
    };
    Ok(Package {
        title: manifest.name,
        scheme: digest_scheme(&digest),
        assets,
        summary_feed: manifest.summary_feed,
        installation: InstallSource {
            id: manifest.id,
            digest,
            bytes,
            icon,
        },
    })
}

#[derive(Debug, PartialEq)]
enum Route<'a> {
    File(&'a str),
    /// A folder requested without its trailing slash, which relative links depend on.
    Folder,
    Missing,
}

/// Chooses the packaged file that answers a decoded request path.
fn route<'a>(assets: &'a HashMap<String, Vec<u8>>, path: &str, navigation: bool) -> Route<'a> {
    let found = |key: String| assets.get_key_value(&key).map(|(key, _)| key.as_str());
    let folder = path.ends_with('/');
    let index = if folder { "index.html" } else { "" };
    if let Some(key) = found(format!("web{path}{index}")) {
        return Route::File(key);
    }
    if !folder && found(format!("web{path}/index.html")).is_some() {
        return Route::Folder;
    }
    // An app that routes in the browser needs its entry page for addresses that have no
    // file. Missing scripts, images and data still report that they are missing.
    let names_a_file = path
        .rsplit('/')
        .next()
        .is_some_and(|last| last.contains('.'));
    match found("web/index.html".into()) {
        Some(entry) if navigation && !names_a_file => Route::File(entry),
        _ => Route::Missing,
    }
}

// Custom schemes have opaque URL origins. Compare the actual scheme, host and port;
// comparing origin().ascii_serialization() would accept every opaque origin ("null").
fn same_origin(target: &tauri::Url, origin: &str) -> bool {
    let expected = tauri::Url::parse(origin).expect("host-created package origin");
    target.scheme() == expected.scheme()
        && target.host_str() == expected.host_str()
        && target.port_or_known_default() == expected.port_or_known_default()
        && target.username().is_empty()
        && target.password().is_none()
}

#[cfg(target_os = "macos")]
fn main() {
    report("Relic", macos::main());
}

fn open(package: Package) -> Result<(), Box<dyn Error>> {
    let Package {
        title,
        scheme,
        assets,
        installation,
        summary_feed,
    } = package;
    #[cfg(not(target_os = "macos"))]
    let origin = format!("http://{scheme}.localhost");
    #[cfg(target_os = "macos")]
    let origin = format!("{scheme}://localhost");
    let url = format!("{origin}/index.html").parse()?;
    #[cfg(any(windows, target_os = "macos"))]
    let window_scheme = scheme.clone();
    #[cfg(any(windows, target_os = "macos"))]
    let (summary, menu_summary) = {
        let summary = summary_feed
            .then(|| install::Location::for_id(&installation.id))
            .transpose()?
            .map(|location| {
                std::sync::Arc::new(summary::Summary::new(
                    location.summary_grant(&installation.digest),
                ))
            });
        (summary.clone(), summary)
    };
    tauri::Builder::default()
        .register_uri_scheme_protocol(scheme, move |_, request| {
            let path = percent_decode_str(request.uri().path()).decode_utf8_lossy();
            // Browsers ask for HTML when loading a page, not when loading its resources.
            let navigation = request
                .headers()
                .get("Accept")
                .and_then(|value| value.to_str().ok())
                .is_some_and(|accept| accept.contains("text/html"));
            let response = Response::builder()
                // An installed app keeps one origin, so a cached asset could outlive its build.
                .header("Cache-Control", "no-store")
                .header("X-Content-Type-Options", "nosniff")
                .header("Content-Security-Policy", "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src 'self'; object-src 'none'; frame-src 'none'; form-action 'none'; base-uri 'none'");
            #[cfg(any(windows, target_os = "macos"))]
            if let Some(feed) = summary.as_ref().filter(|_| path == summary::ROUTE) {
                if request.method() != tauri::http::Method::GET || request.uri().query().is_some() {
                    return response.status(400).body(Vec::new()).unwrap();
                }
                return match feed.response() {
                    Ok(bytes) => response.header("Content-Type", "application/json").body(bytes).unwrap(),
                    Err(status) => response.status(status).body(Vec::new()).unwrap(),
                };
            }
            match route(&assets, &path, navigation) {
                Route::File(key) => response.header("Content-Type", mime_guess::from_path(key).first_or_octet_stream().as_ref())
                    .body(assets[key].clone()).unwrap(),
                Route::Folder => {
                    let query = request.uri().query().map(|query| format!("?{query}")).unwrap_or_default();
                    response.status(302).header("Location", format!("{}/{query}", request.uri().path()))
                        .body(Vec::new()).unwrap()
                }
                Route::Missing => response.status(404).body(Vec::new()).unwrap(),
            }
        })
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            { use tauri::Manager; app.manage(macos::ArtifactTitle(title.clone())); }
            #[cfg(windows)]
            install::set_process_identity(&installation.id)?;
            let window = WebviewWindowBuilder::new(app, "package", WebviewUrl::External(url))
                .icon(tauri::image::Image::new_owned(installation.icon.rgba.clone(), installation.icon.size, installation.icon.size))?
                .title(&title)
                .inner_size(1120.0, 780.0)
                .initialization_script(RELEASE_SERVICE_WORKERS)
                .on_navigation(move |target| same_origin(target, &origin))
                .on_new_window(|_, _| NewWindowResponse::Deny);
            #[cfg(target_os = "macos")]
            let window = window.data_store_identifier(macos::storage_id(&window_scheme));
            #[cfg(any(windows, target_os = "macos"))]
            let window = install::with_action(app, window, installation, window_scheme, menu_summary)?;
            window.build()?;
            Ok(())
        })
        .build(tauri::generate_context!())?
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            macos::file_event(app, event);
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn open_file(path: &Path) -> Result<(), Box<dyn Error>> {
    #[allow(unused_mut)]
    let mut package = load(path)?;
    #[cfg(windows)]
    {
        let source = &package.installation;
        package.scheme = install::Location::for_id(&source.id)?.origin_for(&source.digest)?;
    }
    open(package)
}

#[cfg(windows)]
fn open_installed(id: &str) -> Result<(), Box<dyn Error>> {
    let (path, record) = install::Location::for_id(id)?.installed()?;
    let mut package = load(&path)?;
    if package.installation.id != id || package.installation.digest != record.current {
        return Err(format!(
            "The installed package has changed. Delete it, then install the app again:\n{}",
            path.display()
        )
        .into());
    }
    package.scheme = record.origin;
    open(package)
}

#[cfg(windows)]
fn install_file(path: &Path) -> Result<(), Box<dyn Error>> {
    let source = load(path)?.installation;
    let location = install::Location::for_id(&source.id)?;
    location.install(&source, || location.confirm_replacement())?;
    Ok(())
}

fn report(subject: &str, result: Result<(), Box<dyn Error>>) {
    if let Err(error) = result {
        rfd::MessageDialog::new()
            .set_title("Relic could not open this app")
            .set_description(format!("{subject}\n\n{error}"))
            .set_level(rfd::MessageLevel::Error)
            .show();
        std::process::exit(1);
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    let mut args = std::env::args_os().skip(1);
    let mut first = args.next();
    #[cfg(windows)]
    if first.as_deref() == Some(OsStr::new("--run")) {
        let id = args.next().unwrap_or_default();
        let id = id.to_string_lossy();
        return report(&id, open_installed(&id));
    }
    let install_only = first.as_deref() == Some(OsStr::new("--install"));
    if install_only {
        first = args.next();
    }
    let path = first.map(PathBuf::from).or_else(|| {
        rfd::FileDialog::new()
            .add_filter("Relic package", &["relic"])
            .pick_file()
    });
    if let Some(path) = path {
        #[cfg(windows)]
        let result = if install_only {
            install_file(&path)
        } else {
            open_file(&path)
        };
        #[cfg(not(windows))]
        let result = open_file(&path);
        report(&path.display().to_string(), result);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assets(names: &[&str]) -> HashMap<String, Vec<u8>> {
        names
            .iter()
            .map(|name| (name.to_string(), Vec::new()))
            .collect()
    }

    #[test]
    fn files_and_folder_pages_are_served() {
        let assets = assets(&["web/index.html", "web/app.js", "web/docs/index.html"]);
        for (path, key) in [
            ("/index.html", "web/index.html"),
            ("/app.js", "web/app.js"),
            ("/", "web/index.html"),
            ("/docs/", "web/docs/index.html"),
        ] {
            assert_eq!(route(&assets, path, false), Route::File(key), "{path}");
        }
        assert_eq!(route(&assets, "/docs", true), Route::Folder);
    }

    #[test]
    fn page_loads_of_app_routes_get_the_entry_page() {
        let assets = assets(&["web/index.html", "web/app.js"]);
        for path in ["/settings", "/settings/", "/users/42", "/v1.0/about"] {
            assert_eq!(
                route(&assets, path, true),
                Route::File("web/index.html"),
                "{path}"
            );
        }
    }

    #[test]
    fn missing_resources_stay_missing() {
        let assets = assets(&["web/index.html"]);
        // A fetch or script request for an absent path must not receive HTML.
        assert_eq!(route(&assets, "/api/items", false), Route::Missing);
        assert_eq!(route(&assets, "/lost.js", false), Route::Missing);
        // Neither must a page load that names a file.
        assert_eq!(route(&assets, "/lost.html", true), Route::Missing);
    }

    mod packages {
        use super::*;
        use std::io::Write;
        use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

        const MANIFEST: &str =
            r#"{"formatVersion":1,"id":"notes","name":"Notes","entry":"web/index.html"}"#;

        fn package(extra: &[&str]) -> Vec<u8> {
            let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
            let options =
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            for name in ["relic.json", "web/index.html"].iter().chain(extra) {
                zip.start_file(*name, options).unwrap();
                zip.write_all(MANIFEST.as_bytes()).unwrap();
            }
            zip.finish().unwrap().into_inner()
        }

        // The ZIP writer refuses repeated names, so create them by renaming afterwards.
        fn rename(mut bytes: Vec<u8>, from: &str, to: &str) -> Vec<u8> {
            assert_eq!(from.len(), to.len());
            let matches: Vec<usize> = (0..=bytes.len() - from.len())
                .filter(|&at| bytes[at..].starts_with(from.as_bytes()))
                .collect();
            assert_eq!(
                matches.len(),
                2,
                "one local header and one directory record"
            );
            for at in matches {
                bytes[at..at + to.len()].copy_from_slice(to.as_bytes());
            }
            bytes
        }

        fn rejection(bytes: &[u8]) -> Option<String> {
            let mut file = tempfile::NamedTempFile::new().unwrap();
            file.write_all(bytes).unwrap();
            load(file.path()).err().map(|error| error.to_string())
        }

        fn assert_duplicate(bytes: &[u8]) {
            let error = rejection(bytes).expect("the package was accepted");
            assert!(error.contains("duplicate"), "{error}");
        }

        #[test]
        fn unique_paths_are_accepted() {
            assert_eq!(rejection(&package(&["web/a.js", "web/b.js"])), None);
        }

        #[test]
        fn a_repeated_path_is_rejected() {
            let bytes = package(&["web/a.js", "web/b.js"]);
            assert_duplicate(&rename(bytes, "web/b.js", "web/a.js"));
        }

        #[test]
        fn a_second_manifest_is_rejected() {
            let bytes = package(&["relic.jso_"]);
            assert_duplicate(&rename(bytes, "relic.jso_", "relic.json"));
        }

        #[test]
        fn paths_that_differ_only_in_case_are_rejected() {
            assert_duplicate(&package(&["web/a.js", "web/A.js"]));
        }

        #[test]
        fn a_record_left_out_of_the_entry_count_is_rejected() {
            let mut bytes = package(&["web/a.js"]);
            // The end record holds the entry counts at offsets 8 and 10.
            let end = bytes.len() - 22;
            assert!(bytes[end..].starts_with(b"PK\x05\x06"));
            for at in [end + 8, end + 10] {
                bytes[at] -= 1;
            }
            assert_duplicate(&bytes);
        }
    }
}
