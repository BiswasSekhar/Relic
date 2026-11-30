# Relic v0.5.0 macOS preview

Install the universal Relic host and user-level Claude Code and Codex skills from Terminal:

```sh
curl -fsSL https://github.com/BiswasSekhar/Relic/releases/download/v0.5.0-macos-preview/install-macos.sh | /bin/bash
```

The command downloads and verifies the prebuilt package, installs `~/Applications/Relic.app`, registers `.relic` files with Finder, installs both agent skills, and opens Relic. No source checkout, Node, Rust, Homebrew, or Python is needed for host/skill setup. Start a fresh Claude Code session and use `/relic`, or a fresh Codex session and use `$relic`, from any project. Coding agents themselves are not installed. Python 3 is needed when packaging new web builds.

Requires macOS 14 or later on Intel or Apple Silicon. The universal executable contains both `x86_64` and `arm64`. Native Intel tests cover package loading, same-origin fetch, Finder cold/running opens, simultaneous artifacts, installed data and updates, and Team Brief summary selection/refresh/disconnect. Separate Dock icons were confirmed on the Intel test Mac. Apple Silicon runtime verification remains outstanding.

The app and launchers use ad-hoc development signatures. This is a preview for local development; Developer ID signing and notarization remain separate work before a public production release. Setup preserves Gatekeeper and quarantine behavior. It backs up existing host and skill copies under `~/Library/Application Support/Relic/Backups/` and preserves installed artifact data. Existing Windows setup remains available from the stable Windows release.

Release assets:

- `install-macos.sh`: tag-pinned Terminal bootstrap.
- `relic-macos-universal.tar.gz`: universal app, shell setup, canonical skill, and license.
- `relic-macos-universal.tar.gz.sha256`: archive integrity checksum.
- `Relic_0.1.0_universal.dmg`: verified universal disk image for manual installation.

Local verification: five installer integration tests passed through a loopback GitHub-release fixture, including stock macOS PATH, reinstall backups, artifact-data preservation, checksum failure, path traversal rejection, symlink rejection, and failed-staging preservation. The literal `curl … | bash` flow also refreshed the app and both skills on the Intel account and registered/opened Relic. Fourteen host Rust tests and five packager tests passed during the universal-host implementation.

The published GitHub `curl … | bash` command was also verified anonymously end to end on the Intel test Mac. It completed installation, backups, Finder registration, and launch; final signature, universal architecture, installed-skill, and preserved-artifact checks passed.
