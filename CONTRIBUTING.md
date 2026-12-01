# Contributing to Relic

For Intel and universal macOS builds and native checks, follow [MACOS.md](MACOS.md).

For a bug report, include the Windows architecture, the action or command you used, what happened, and a small package that reproduces the issue. Use assets you can share publicly. For a package-format change, describe how existing archives will open and test both the Python writer and Rust reader.

## Build a sample

Run these commands from the repository root on Windows. The packager creates a new file and refuses to overwrite an existing one. The smoke and install tests expect the sample at the path below.

```powershell
python skills/relic/scripts/pack.py examples/inkplate inkplate.relic --id inkplate --name Inkplate
cargo build --release --locked --manifest-path host/Cargo.toml
.\host\target\release\relic-opener.exe .\inkplate.relic
```

## Checks

| Check | Command | Coverage |
| --- | --- | --- |
| Rust formatting | `cargo fmt --manifest-path host/Cargo.toml -- --check` | Host source formatting |
| Host unit tests | `cargo test --locked --manifest-path host/Cargo.toml` | Install records, updates, icons, routing, and archive validation |
| Packager tests | `python -B tests/test_pack.py` | Archive size, manifest size, and member limits |
| Offline editor | `python tests/inkplate_smoke.py` | Uses headless Edge, Playwright, and Pillow to verify editing, persistence, and PNG export with networking disabled. Install the Python dependencies with `python -m pip install playwright pillow`. |
| Windows update | `.\tests\windows-update.ps1` | Creates and removes temporary apps. Checks updates and saved data in the real host. Supply `-LegacyExecutable <earlier-host>` to exercise migration. |
| Windows install | `.\tests\windows-install.ps1` | Run in a test account with Relic registered and Inkplate available for a first install. Exercises the native menu and Start shortcut, and leaves Inkplate installed. |
| Windows summary feed | `.\tests\windows-summary.ps1` | Exercises the native picker, live reload, invalid reports, a relaunch, and disconnect in the release host. |

## Build the release downloads

Run `npm pack` after building the release executable. The prepack script copies the executable into the Windows setup archive. Its version comes from the root `package.json`. The README includes the command for installing that archive.

The canonical skill lives in [skills/relic](skills/relic/). Keep the project copies under `.agents/skills/relic` and `.claude/skills/relic` in sync when editing it. Run `python -m zipfile -c relic-skill.zip skills/relic` to produce the portable skill. Publish the setup archive, the generated Inkplate sample, and the portable skill as release assets.

See the [architecture guide](ARCHITECTURE.md) for the package contract, Windows storage paths, and the behavior existing apps depend on.

## Prepare the Mac Terminal installer

After building and locally verifying the universal app, create a release directory:

```sh
python3 host/package-macos.py --tag v0.5.0-macos-preview --output dist/macos-release-v0.5.0-macos-preview
python3 -B tests/test_macos_installer.py --release dist/macos-release-v0.5.0-macos-preview
```

The generated `install-macos.sh` pins its downloads to the supplied tag. Publish it together with `relic-macos-universal.tar.gz` and its `.sha256` file. The tarball contains the app, native shell setup, license, and canonical skill; the installer uses stock macOS tools. Attach the universal DMG separately if desired. Until these assets are published, the GitHub Terminal command is not live. Keep the Mac preview marked as a prerelease while Apple Silicon runtime verification and public signing remain outstanding; the preview command uses its exact tag rather than GitHub's latest stable release.

The installer tests serve the real release through a local HTTP fixture and install into temporary prefixes. They verify stock-PATH installation, architecture/signature checks, update backups, artifact-data preservation, staging failures, checksum failures, traversal rejection, and symlink rejection. They do not launch the temporary apps or change Launch Services. The normal installer does register and open the installed host.

## Website

The GitHub Pages site is in `docs/`. It uses plain HTML, CSS, and a small JavaScript copy-command helper; there is no build step or package install. Keep its setup commands, release links, and support limits consistent with the README. Use relative asset paths so it works under the `/Relic/` project path.

Preview with `python3 -m http.server 8000 --directory docs`. GitHub Pages is configured to deploy `main` and `/docs`; `docs/.nojekyll` disables Jekyll processing. Check the install commands, keyboard navigation, copy buttons, and narrow layouts before publishing changes.
