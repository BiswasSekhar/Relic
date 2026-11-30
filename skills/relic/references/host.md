# Building the Relic host

## Package contract v1

A `.relic` file is a ZIP containing UTF-8 `relic.json` and public web assets rooted at `web/`. Read the manifest fields `formatVersion` (integer 1), `id` (a lowercase letter followed by lowercase letters, digits or hyphens, 1–64 characters total), `name` (display text), and `entry` (fixed to `web/index.html`). A stable ID identifies the app across user-approved updates. An ID or checksum alone conveys no publisher trust. Packages contain no native permission grants.

An optional `summaryFeed: true` enables the native file picker for one user-selected local JSON file. This grants read access to the exact build and exposes the report at `/__relic/summary.json`. Use `--summary-feed` when packaging apps that use this endpoint.

## First working release

Windows packages can also declare an optional `icon` field containing a bundled `web/…` path to a square 16–256 px PNG. The Windows host converts it to a shortcut icon, applies it to the native window and groups app windows by the stable app ID. Without artwork, the host creates a solid tile using the first letter of the app name when it is A–Z, or the first letter of its package ID.

1. Build a Windows-first Tauri v2 host. Implement local install, list and run by ID. Install into app-owned storage. Validate the full archive before activating it, including paths, duplicate or ambiguous filenames, symlinks, and decompressed size limits. Stage each version separately, switch versions atomically, and keep user data separate for upgrades. Confirm replacement when another package claims an installed ID.
2. Display each installed app in its own webview with isolated persistent storage. Keep host controls separate from imported content. Enforce confinement and native capabilities in the host. Begin with static web content and no privileged bridge. A change of URL path under one origin does not isolate browser storage. Verify isolation with two apps using the same storage key.
3. Create a Windows Start menu shortcut that launches the shared host with the installed ID. Test import, quit, offline relaunch from Start, update, preservation of data, and recovery from a failed update. Use one actual Claude export and one built Codex site before claiming compatibility with both.

## Subsequent milestones

- Add narrow native capabilities as real apps require them. Tie grants to the verified calling app, scope, and installed version. Bundle executable frontend assets locally. Keep model credentials in the host and make network-dependent features visible.
- Add Linux launchers and test rendering with WebKitGTK. On macOS, test independent Dock identity, Cmd+Tab, quit behavior, and the signed distributed build on a second Mac. Report platform support as it is verified.
- Add React/TSX tooling based on imports observed in real artifacts. Offer an actionable diagnostic for each unsupported dependency. A hosted backend needs a separate service integration.
