# macOS verification — 1 December 2026

## Machine and source

- Intel `x86_64` Mac, macOS 15.7.9 (24G830).
- Source: `/Users/biswassekhar/src/Relic`; origin: `https://github.com/BiswasSekhar/Relic.git`; branch: `macos/universal`.
- The requested checkout did not exist and was cloned cleanly. Work was initially kept local and uncommitted for review; publication was subsequently approved. The unrelated Git repository inherited by the initial empty Desktop workspace was left untouched.
- Xcode and the macOS SDK were already available at `/Applications/Xcode.app/Contents/Developer`. Python 3.14.6 was already installed. Installed rustup, stable Rust 1.100.1, both Apple Rust targets, rustfmt, and Tauri CLI 2.13.0. Use `. "$HOME/.cargo/env"` before the build to select rustup instead of the existing Homebrew Rust.
- Implementation was staged in the writable workspace `/Users/biswassekhar/Desktop/relic/source` and synced into the requested source checkout. Both copies remain local. Final universal artifacts were built from `~/src/Relic/host`.

## Deliverables

| Item | Exact path |
| --- | --- |
| Installed universal app | `/Users/biswassekhar/Applications/Relic.app` |
| Built universal app | `/Users/biswassekhar/src/Relic/host/target/universal-apple-darwin/release/bundle/macos/Relic.app` |
| Universal DMG | `/Users/biswassekhar/src/Relic/host/target/universal-apple-darwin/release/bundle/dmg/Relic_0.1.0_universal.dmg` |
| Inkplate launcher | `/Users/biswassekhar/Applications/Relic Apps/Inkplate (inkplate).app` |
| Team Brief launcher | `/Users/biswassekhar/Applications/Relic Apps/Team Brief (team-brief).app` |
| Public sample packages | `/Users/biswassekhar/src/Relic/dist/inkplate.relic`, `/Users/biswassekhar/src/Relic/dist/team-brief.relic` |
| Update verification launcher | `/Users/biswassekhar/Applications/Relic Apps/Relic WKWebView checks (relic-macos-check).app` |

DMG SHA-256: `1ca1f5d1b7055474b7c092c2cb79c989ca1932ee5f8655bc2a5cd2d089ad19cf`.

The DMG was verified with `hdiutil verify`, mounted read-only at `/Volumes/Relic`, and its app copied with `ditto` into the current user's Applications folder. The installed executable's SHA-256 matched the mounted executable (`fe46638378c544bf8ade24d7e5da64f1347ace542aee3339391976ee8dd4e14a`). The image was ejected after verification.

`lipo -archs` reports **x86_64 arm64** for the built app, installed app, and both installed sample launcher executables. Strict deep `codesign` verification passed for the shared app and launchers. These are ad-hoc development signatures, not Developer ID signatures or notarization.

## Passed on Intel

| Check | Evidence |
| --- | --- |
| Intel build before universal build | `cargo tauri build --target x86_64-apple-darwin --bundles app` succeeded; tested the native Intel app before producing the universal bundles. |
| Universal build | From `~/src/Relic/host`: `cargo tauri build --target universal-apple-darwin --bundles app,dmg` succeeded. |
| Rust | Final `cargo test --offline --locked` against `~/src/Relic/host/Cargo.toml`: **14 passed**, including archive duplicates, routing, opaque-origin navigation rejection, record isolation, report replacement, symlink rejection, and grant isolation. Reused the local test cache through `CARGO_TARGET_DIR`. |
| Python packager | `python3 -B tests/test_pack.py`: **5 passed**. Public Inkplate and Team Brief packages built from their repository examples. |
| Formatting and skill validation | `cargo fmt -- --check`, `git diff --check`, and the skill-creator validator passed. |
| Native WKWebView assets and fetch | Visible smoke package passed relative JSON fetch, root same-origin fetch, `no-store`, folder index loading, missing-file 404, localStorage access, custom-scheme loading, and CSP rejection of external fetch. Clicking an external navigation link left the package URL and page unchanged. |
| Native install action | File menu showed **Install as app** and then **Installed in Applications → Relic Apps** after installation. Native menu integration was corrected during the first Intel smoke test. |
| Preview-to-installed data | Saved `Intel persistence verified` in the smoke preview, installed it, quit/reopened its installed launcher, and observed the marker. |
| Update isolation and preservation | Before update approval, build two displayed `Saved marker: none` under its own digest origin. After installation, the record selected build two but retained build one's origin. Relaunching the installed launcher showed **Build two** and **Saved marker: Intel persistence verified**. |
| Moving an original package | Hid Inkplate's Orbital lines and observed **Saved on this device**. Installed it, quit it, moved its original package from the staging `dist/inkplate.relic` to `dist/moved-downloads/inkplate.relic`, and opened its installed launcher. It showed **Restored from this device** and **Show Orbital lines**, preserving the edit without the original path. |
| Summary file selection | Team Brief's native **Connect summary file…** picker selected `/private/tmp/r.json`, a copy of its public sample. Dashboard showed **Connected to summary file** and the sample report. |
| Atomic producer replacement | Replaced that JSON path atomically; the dashboard visibly changed to **Intel Mac atomic replacement refresh verified.** No reconnect was needed. |
| Disconnect | Native disconnect restored **Waiting for a summary file**. Confirmed the exact build's grant file was removed. |
| Titles, icons, concurrent artifacts | Both public samples rendered with their own native titles and app bundle icons. The user visually confirmed **two separate Dock icons** while both were open. The computer-use API did not expose the Dock directly. |
| Installed app opened through Finder | Navigated to `~/Applications` in Finder and opened Relic. Its native package picker appeared. Cancel left the dispatcher running. |
| Finder cold package open | Stopped the idle test host, opened `~/src/Relic/dist/inkplate.relic` in Finder, and observed Inkplate from the installed universal host with its saved edit. |
| Finder running-app package open | Opened `team-brief.relic` in Finder with that same installed host still running. Team Brief opened while Inkplate remained open. Process inspection confirmed the shared process at `~/Applications/Relic.app/Contents/MacOS/relic-opener` and both artifact processes. |
| Install helper | The final installed universal host installed/refreshed both sample launchers. `scripts/install.py` verified the selected package digest, stored package, launcher ID/configuration, and signature. |
| Agent skills | Setup installed `~/.claude/skills/relic` and `~/.agents/skills/relic`. Compared entrypoint, packager, install helper, and reference bytes with the canonical source; all matched. Start fresh Claude Code and Codex sessions for discovery. |

The scheduled producer and connector permissions remain with Claude Code. No job, model credential, or connector permission was created or changed by Relic setup.

## Remaining verification and release work

- An **Apple Silicon Mac** must run the universal app and repeat Finder cold/running opens, concurrent artifact/Dock identity, saved-data updates, native file pickers, and summary-file replacement/disconnect. Cross-compilation and `lipo` prove the ARM slice exists, not ARM runtime behavior.
- The existing Windows implementation, setup, package format, and skill workflow were retained. Windows native integration tests cannot run on this Mac and were not rerun here.
- Public distribution needs **Developer ID signing and notarization**, plus testing a downloaded build on another Mac. No public release was made.
- The Mac implementation requires **macOS 14+** for persistent named WKWebsiteDataStore support.
- Artifact launchers contain the host executable. Reinstall an artifact after a shared-host upgrade to refresh its launcher binary. Package versions and grants remain under `~/Library/Application Support/Relic/Apps/`; browser data remains in WebKit's persistent data store.

See [MACOS.md](MACOS.md) for reproducible build, install, storage, and smoke-test instructions.

## One-command installer follow-up

Prepared the `v0.5.0-macos-preview` release payload locally under `dist/macos-release-v0.5.0-macos-preview/`. It contains the tag-pinned bootstrap script, universal app/skill archive, SHA-256 file, and the previously verified DMG. At the initial local verification checkpoint, no branch or release had been pushed. Publication was subsequently approved.

The native shell setup requires no Python, Node, Rust, Homebrew, or source checkout. It verifies the universal app, stages all destinations, backs up replaced copies outside skill-discovery folders, registers Finder opening, and opens Relic. The local Python setup helper now delegates to that same native setup.

`python3 -B tests/test_macos_installer.py --release dist/macos-release-v0.5.0-macos-preview` passed all five integration tests using a loopback release server and temporary install roots. The tests cover stock-PATH install, reinstall backups, preservation of installed artifact data, invalid checksums, unsafe archive paths, symlinks, and staging failures. A separate literal `curl … | bash` test on this account, with only the release URL redirected to the local fixture, passed default installation, actual skill replacement, Launch Services registration, and opening Relic. Existing copies were retained in the printed backup directory. The final canonical skill validator, five packager tests, and shell syntax checks passed.

The candidate release is a development prerelease because Apple Silicon runtime verification and Developer ID/notarization remain outstanding. See [MACOS-RELEASE-NOTES.md](MACOS-RELEASE-NOTES.md) for the concrete proposed release and command.

## Published GitHub bootstrap verification

After explicit user approval, pushed `macos/universal` and published the development prerelease [v0.5.0-macos-preview](https://github.com/BiswasSekhar/Relic/releases/tag/v0.5.0-macos-preview), targeting implementation commit `10b8a0f83a84769b92a5a0c5bcbc7fa713d21243`. All four uploaded asset digests matched the local release files. The latest stable release remained `v0.4.1` for Windows.

Downloaded the bootstrap anonymously from the public release URL and confirmed its SHA-256 was `1ac249c5ad251dee02bf1fa1fa0e24e438d7769d7736b9e6ab64bafd5c89d4ff`. Ran the actual public command successfully:

```sh
curl -fsSL https://github.com/BiswasSekhar/Relic/releases/download/v0.5.0-macos-preview/install-macos.sh | /bin/bash
```

It exited successfully after verifying the downloaded payload, installing Relic and both global user skills, saving previous copies under `~/Library/Application Support/Relic/Backups/setup-20261201-024203-46337`, registering Finder opening, and invoking the installed app. Final signature verification passed and `lipo` again reported `x86_64 arm64`. Installed skill files matched the published canonical source. Inkplate and Team Brief installation records and content-addressed package digests remained unchanged.

Published payload SHA-256: `8741f78f3972c3e35ffbc6c7a0763e533b6f06cf9e28f22f0e625ac301979c14`.
