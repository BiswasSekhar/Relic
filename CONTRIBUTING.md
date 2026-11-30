# Contributing to Relic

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
