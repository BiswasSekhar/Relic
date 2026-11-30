# Build and install Relic on macOS

The macOS host requires macOS 14 or later. It uses WKWebView and runs on Intel and Apple Silicon. Windows continues to use WebView2 and the existing setup workflow.

## One-command GitHub installation

Paste this command into Terminal on an Intel or Apple Silicon Mac running macOS 14 or later to install the `v0.5.0-macos-preview` release:

```sh
curl -fsSL https://github.com/BiswasSekhar/Relic/releases/download/v0.5.0-macos-preview/install-macos.sh | /bin/bash
```

No Git checkout, manual download, Homebrew, Node, Rust, or Python is needed to install the host and skills. The command downloads the prebuilt universal app, checks its SHA-256 and local code signature, installs `~/Applications/Relic.app`, registers Finder opening, and installs user-level Claude Code and Codex skills. It then opens Relic. Start a new agent session and use `/relic` in Claude Code or `$relic` in Codex from any project. Coding-agent applications themselves are not installed by this command. Python 3 is needed when an agent packages a new web build; existing `.relic` files open without Python.

The default install needs no administrator password. `CLAUDE_CONFIG_DIR` is honored. Earlier host and skill copies are backed up under `~/Library/Application Support/Relic/Backups/`, outside skill discovery directories. Artifact packages, records, summary grants, and browser data are preserved. The installer does not disable Gatekeeper or remove quarantine attributes. If macOS blocks a downloaded development build, follow the operating system's approval flow; Developer ID signing and notarization are separate release work.

For unattended setup, download and inspect the release script and run it with `--no-open`. Re-running the installer refreshes the host and skills. Reinstall an artifact to refresh the host binary in its launcher.

## Build prerequisites

The remaining instructions are for contributors building Relic from source.

Install Xcode Command Line Tools (`xcode-select --install`) or select an installed Xcode. Complete Apple's installer and license prompt if presented. Install Python 3, Rust through https://rustup.rs, and Tauri CLI v2:

```sh
. "$HOME/.cargo/env"
rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo install tauri-cli --version '^2' --locked
```

Python's standard library is sufficient for packaging and setup. Relic does not require Node or a frontend build for its host.

## Build and check

From the repository root:

```sh
cargo fmt --manifest-path host/Cargo.toml -- --check
cargo test --locked --manifest-path host/Cargo.toml
python3 -B tests/test_pack.py
python3 skills/relic/scripts/pack.py examples/inkplate inkplate.relic --id inkplate --name Inkplate
python3 skills/relic/scripts/pack.py examples/team-brief/web team-brief.relic --id team-brief --name 'Team Brief' --summary-feed
```

Build Intel first and smoke-test on an Intel Mac. Then build universal from `host/`:

```sh
cargo tauri build --target x86_64-apple-darwin --bundles app
cargo tauri build --target universal-apple-darwin --bundles app,dmg
lipo -archs target/universal-apple-darwin/release/bundle/macos/Relic.app/Contents/MacOS/relic-opener
hdiutil verify target/universal-apple-darwin/release/bundle/dmg/Relic_0.1.0_universal.dmg
```

The macOS overlay enables app and DMG bundles, the `.relic` document type, macOS 14 minimum, and ad-hoc signing (`-`). For a public release, use Developer ID signing and notarization as separate release steps. Ad-hoc signing does not establish publisher identity or satisfy Gatekeeper for internet distribution.

## Install for your account

Mount the DMG and copy Relic.app into `~/Applications`. The disk image's Applications link points to the system directory; use your home Applications folder for a per-user install. Do not run the host from the mounted image after installing it.

```sh
mkdir -p "$HOME/Applications"
ditto /Volumes/Relic/Relic.app "$HOME/Applications/Relic.app"
python3 host/install-macos.py
open "$HOME/Applications/Relic.app"
```

Use the actual volume path reported by `hdiutil attach` if it differs. Setup registers the bundle with Launch Services and installs the canonical skill into `~/.claude/skills/relic` (or `$CLAUDE_CONFIG_DIR/skills/relic`) and `~/.agents/skills/relic`. Existing skill copies are backed up. Restart Claude Code or Codex after setup.

Double-click a `.relic` file in Finder. **File → Open package…** opens the native picker. **File → Install as app** creates a launcher under `~/Applications/Relic Apps/`. The equivalent command is:

```sh
python3 skills/relic/scripts/install.py ./inkplate.relic
```

## Runtime and storage

Finder's cold and running-app document events are handled by the shared host. Each artifact runs in its own native app process with the manifest title and PNG (or generated initial) converted to ICNS. Preview launchers live in `~/Library/Caches/Relic/Launchers/<host digest>/<package digest>/`; installed launchers live in `~/Applications/Relic Apps/`. They contain a copy of the host executable, so launching an installed artifact is independent of the original download. Reinstall an artifact after upgrading the shared host to refresh its launcher executable.

The host validates the unchanged v1 archive format. WKWebView loads `<storage-scheme>://localhost/index.html`; Windows retains `http://<storage-scheme>.localhost/index.html`. Custom-protocol responses enforce the existing CSP and MIME rules. Navigation compares scheme, host and port explicitly because custom schemes have opaque URL origins. New windows are denied.

Installed packages, install records, locks, and build-specific summary grants live under `~/Library/Application Support/Relic/Apps/app-<id>/`. A native update confirmation gates access to the installed app's existing storage. The record's origin survives approved updates; other preview builds use separate origins. A deterministic WKWebsiteDataStore identifier, derived from that origin, provides persistent storage on macOS 14+. A replaced initial build previews in a separate data store. Previous package files remain available for recovery.

Installations hold an exclusive `flock`, stage and locally sign a complete launcher, then publish it and atomically switch the install record. A failure before switching keeps the previous package selected. Do not edit install records by hand.

For a package declaring `summaryFeed`, **File → Connect summary file…** grants read-only access to one selected regular JSON file for that exact package digest. The host reopens that path for every GET, so replacing a producer's file refreshes the dashboard. **Disconnect summary file** removes the grant. No filesystem path, credential, schedule, or connector permission is exposed to artifact JavaScript. Claude Code owns its scheduled job and connector permissions.

## Native verification

Run `python3 tests/macos-prepare-smoke.py` once to generate two builds with the same ID. Their visible checks exercise WKWebView fetch, relative paths, response headers, external connection blocking, and persistent localStorage. Save a marker in build one, install it, preview build two to confirm isolation, approve its update, then reopen the installed launcher and confirm the marker remains. The packager intentionally refuses to overwrite existing outputs.

Open Inkplate from Finder with Relic closed; then open Team Brief while Relic is running. Keep both artifact windows open. Verify titles and separate Dock entries visually before claiming icon behavior. Edit Inkplate, install it, move its original `.relic` download, quit it, and reopen the launcher. Confirm the edit remains. Test an approved update and a declined update using two packages with the same ID.

Connect Team Brief to `examples/team-brief/sample-summary.json`, replace that path atomically with changed valid JSON, wait for its three-second poll, and confirm the visible report changes. Disconnect and confirm the unconnected state. A different Team Brief build must require a new grant.

Run the same checks on Apple Silicon before claiming native ARM runtime verification. A universal `lipo` result proves both machine-code slices exist; it does not prove the ARM runtime works.
