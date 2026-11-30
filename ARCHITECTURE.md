# Relic architecture

The macOS implementation uses the same package format and trust boundary with WKWebView, Finder document events, per-user artifact app bundles, and persistent WKWebsiteDataStore identities. See [macOS runtime, storage, and verification](MACOS.md#runtime-and-storage). The Windows architecture and installation paths are described below.

Relic installs one Windows host executable and stores each app as a package of static web assets. Opening three artifacts launches three instances of the shared executable. Each instance owns a native window and serves one package to WebView2. Closing one app leaves the others running. The editor that created the artifact has no role in this path.

## From source to Start

```mermaid
flowchart LR
    A["Standalone HTML or static build"] --> P["Python packager"]
    S["Claude Code or Codex skill"] --> P
    P --> Z[".relic archive"]
    Z --> H["Relic.exe opens and validates the archive"]
    H --> W["WebView2 app window"]
    H -->|Install as app| I["Versioned local package and icon"]
    I --> L["Start menu shortcut"]
    L -->|Launch host with app ID| H
```

There are two installation operations. **Host setup** runs once per Windows user, copies the executable, registers the file association, and installs agent skills. **App installation** happens inside that host, copying a validated package and creating its shortcut. Neither operation runs an artifact's build scripts.

## Components

| Component | Responsibility | Implementation |
| --- | --- | --- |
| Agent skill | Locates an export or static build, invokes the packager and returns a download or requests a local installation | [SKILL.md](skills/relic/SKILL.md) |
| Package writer | Collects public files, creates the manifest, selects an icon, and writes the ZIP to a new path | [pack.py](skills/relic/scripts/pack.py) |
| Setup package | Ships the precompiled x64 executable, bootstraps the current user's file association, and copies the skills to their discovery folders | [package.json](package.json), [setup.cjs](bin/setup.cjs), [install-windows.ps1](host/install-windows.ps1) |
| Host and asset server | Validates the archive, computes its digest, serves assets from memory, and creates the webview | [main.rs](host/src/main.rs), [tauri.conf.json](host/tauri.conf.json) |
| Windows shell integration | Installs versioned files, keeps the install record, prompts on replacement, sets taskbar identity, and writes the shortcut | [install.rs](host/src/install.rs) |
| Icons | Decodes a custom PNG or draws the app's initial on a solid tile, supplies native window pixels and encodes the shortcut ICO | [icon.rs](host/src/icon.rs) |
| Agent installation verifier | Calls the installed host and checks the shortcut, the selected build, and the existence of the expected content-addressed package | [install.py](skills/relic/scripts/install.py) |

## Package format v1

A `.relic` file is a ZIP. The host reads the UTF-8 JSON manifest at the archive root and serves files from `web/`. A minimal application needs just `relic.json` and `web/index.html`. Here is a package with a custom icon:

```text
counter.relic
├── relic.json
└── web/
    ├── index.html
    ├── counter.js
    └── icon.png
```

```json
{
  "formatVersion": 1,
  "id": "counter",
  "name": "Counter",
  "entry": "web/index.html",
  "icon": "web/icon.png"
}
```

| Field | Reader contract |
| --- | --- |
| `formatVersion` | Integer `1`. Other versions are rejected. |
| `id` | Matches `^[a-z][a-z0-9-]{0,63}$`. Identifies an app across builds. |
| `name` | Nonblank string used as the window title. The Windows shortcut label comes from the ID, with its first letter capitalized. |
| `entry` | Exactly `web/index.html`. That member must exist. |
| `icon` | Optional archive path to a bundled square PNG, 16–256 pixels per side and at most 1 MiB. Without artwork, the host uses the first letter of the display name if it is A–Z, or the initial of the app ID. |

The host caps the archive at 128 MiB, total decompressed content at 128 MiB, and member count at 8,192. It checks names before serving data and rejects symlinks, duplicate names under case folding, backslashes, colons, and empty or dot path components. The ZIP library keeps one entry per name, so the host also counts the central directory records and rejects an archive unless each is a distinct entry. The host bounds reads while decompressing. The Python install verifier additionally caps the manifest at 64 KiB. The packager enforces these size, member, and manifest limits and leaves no output file when a build exceeds one.

The packager writes self-contained HTML as `web/index.html`. For directories it sorts the public files and preserves their relative paths. Its filters catch common accidental inclusions, such as hidden files, private key file extensions, and `package.json`. Authors remain responsible for what they put in browser-visible assets, including credentials compiled into JavaScript.

## Runtime and trust boundary

1. Explorer passes a package path to `Relic.exe`. A Start shortcut passes `--run <id>`, and the host opens the build named in that app's install record after checking its ID and digest. Starting the host without arguments opens a file picker.
2. The host calculates SHA-256 over the original archive and validates the contents. It holds the original bytes for installation and the decompressed assets for serving during the session. A package near the size limits can therefore consume considerably more memory than its compressed size.
3. The host registers a Tauri custom protocol. On Windows, WebView2 loads `http://<scheme>.localhost/index.html`, where the [storage scheme](#app-identity-build-identity-and-saved-data) comes from the build digest or the install record. Relic handles those requests inside the process and marks every response `Cache-Control: no-store`. It neither binds a TCP port nor extracts a website to a served filesystem directory.
4. The handler percent-decodes the request path, looks it up under `web/`, and attaches a MIME type. A path ending in `/` serves that folder's `index.html`, and a folder requested without the slash redirects to it. A page load for a path that has no file and no extension serves `web/index.html`, so an app that routes in the browser can reload its routes. Such an app needs root-relative asset URLs. Other requests for missing assets return 404. Every response includes a Content Security Policy and `X-Content-Type-Options: nosniff`.
5. Web content can use browser features such as canvas, local storage, and user-selected files. The policy permits same-origin scripts and styles (including inline content), data/blob images, and same-origin connections. It blocks frames, embedded objects, and form submissions. Top-level navigation is limited to the package origin, and new windows requested by content are denied.

The native **Install as app** menu belongs to the host. The configuration declares an empty capability list, and the host defines no artifact-callable filesystem, process, model, or connector commands. A digest identifies the exact bytes of a build. Publisher authentication, signatures for artifact packages, and permission grants are outside the v1 contract.

## App identity, build identity, and saved data

| Identity | Used for | Example |
| --- | --- | --- |
| Manifest ID | Choosing the install folder, detecting replacement, and grouping windows in the taskbar | `inkplate`, `Relic.App.inkplate` |
| Full archive digest | Naming the exact installed package and icon | `<sha256>.relic`, `<sha256>-app.ico` |
| Storage scheme | Scoping web storage within the WebView2 profile | `http://relic-<digest-prefix>.localhost` |

An installed app keeps one storage scheme for its whole life. The first install takes it from that build's digest, so data saved while previewing the build carries over. Updates change `current` in the install record and leave `origin` alone:

```json
{"current": "<sha256 of the selected build>", "origin": "relic-<32 hex digits>"}
```

| Opened package | Storage |
| --- | --- |
| The installed build, from Start or from a file | The app's saved data |
| Any other build, from a file | Its own digest-derived scheme |
| The first installed build after it was replaced | A separate `relic-preview-<digest-prefix>` scheme, so old code cannot reach newer data |

A matching manifest ID never grants access on its own. Another build reaches the saved data only after the user confirms replacing the installed one, including when the shortcut was deleted but the record remains. Packages are unsigned, so that confirmation is the trust decision. Data is not versioned or migrated by the host. A byte change, even a change only to ZIP metadata, still produces a different build identity.

A service worker could keep serving an older build from the stable origin. Before page scripts run, the host stops any page that a worker controls, unregisters the origin's workers, and reloads from the package.

An earlier host wrote shortcuts that pass the stored package path. They still open. The next install converts them to `--run` and adopts that build's digest-derived scheme, which is where its data already lives. A damaged record stops installation and launch instead of silently starting with empty storage.

## Windows installation and recovery

| Current-user location | Contents |
| --- | --- |
| `%LOCALAPPDATA%\Programs\Relic\Relic.exe` | Shared host installed by setup |
| `HKCU\Software\Classes` | `Relic.Package` open command and the `.relic` extension registration. Setup preserves an existing default handler owned by another app. |
| `%LOCALAPPDATA%\Relic\Apps\app-<id>\` | Packages and ICOs named by full digest, the install record `app.json`, and the per-app `install.lock` file |
| Windows **Programs** known folder → `Relic Apps\<label>.lnk` | Shortcut to the host executable with `--run <id>`, ICO location, and app-specific AppUserModelID |
| `~/.claude/skills/relic` and `~/.agents/skills/relic` | User-level Claude Code and Codex skill copies. Setup honors `CLAUDE_CONFIG_DIR` for Claude Code. |

**First install.** The menu and `Relic.exe --install <package>` use the same installation routine. It opens an exclusive lock for the app ID and stages the package and ICO in the destination directory. It then writes the install record and publishes the shortcut. A stale lock file on disk is harmless once the exclusive handle has closed.

**Reinstall and update.** An app is already current when the record names this build, its files exist, and the shortcut launches by ID with the expected icon. A missing file or an old-style shortcut for the same build is refreshed without a prompt. Selecting a different build asks first. The shortcut is published while the record still names the previous build, and replacing the record is the switch. The former version stays on disk. To select it again, open that package and choose **Install as app**.

**Partial failure.** An error during an update can leave versioned files in the app directory, or a shortcut that already has the new icon. The record still selects the previous build. A concurrent attempt that cannot acquire the exclusive lock fails and can be retried. There is no background cleanup service.

**Automation.** The GUI executable can return normally when a user declines an update. The Python installation helper checks the resulting Start entry before reporting success. Callers that need that guarantee should use the helper.

## Local summary files

An artifact can declare `"summaryFeed": true` in its manifest. The native Relic menu shows **Connect summary file…** and **Disconnect summary file** for these builds. The user selects one local JSON file. A grant under the app's data directory is keyed by the package's SHA-256, so a different build needs a new selection. The choice survives relaunches of the same build.

The artifact fetches `GET /__relic/summary.json` on its own origin. The host accepts no path input from the artifact. It reopens the selected file on each request, validates it as JSON, caps it at 1 MiB, and marks the response `no-store`. The endpoint returns `404` before selection or after disconnect, and `422` when it cannot read a valid summary. The file path is kept in the host. [Summary reader](host/src/summary.rs) · [Team Brief example](examples/team-brief/README.md)

Claude Code can generate the file from connectors that the user authorized there and run the task on its own desktop schedule. This uses the same interface as any other local producer that writes JSON.

## Proposed model connections and host-managed jobs

A Relic app that only needs a model response would send a structured request to the host. The host would ask the user to connect a provider in a native Relic panel, store the credential with the operating system, and grant that app permission to call the provider. One first use case is a tool that summarizes text the user submits. The app would receive the result and status. Provider credentials would stay in the host.

A task that needs to inspect or edit a project would use a coding-agent integration. Codex offers the SDK and app server for this. Relic could open a session in a user-selected folder and keep Codex's authentication and approval flow. For Claude, public Relic apps can use an Anthropic API key or a supported cloud provider. Embedding the official Claude Code client with subscription sign-in is a separate integration governed by Anthropic's terms. A Claude-hosted artifact does not bring its model or connector permissions across when exported. [Codex SDK](https://learn.chatgpt.com/docs/codex-sdk) · [Codex authentication](https://learn.chatgpt.com/docs/auth) · [Anthropic authentication terms](https://code.claude.com/docs/en/legal-and-compliance#authentication-and-credential-use)

A host-managed task would be a user-approved job with a provider, a fixed action, its allowed inputs, a schedule, and an output location. A future runner could use Windows Task Scheduler to start even when the Relic window is closed, subject to the PC being available. That work is separate from reading a summary produced by Claude Code.

## Extension points and verification

| Proposed change | What to preserve or test |
| --- | --- |
| New package fields | Keep archives without the field readable. Add writer and reader coverage with a real package. |
| Native capabilities | Design a host-enforced authorization boundary before exposing an operation to artifact code. The current install menu needs no JavaScript bridge. |
| App identity or storage | Run the update test, including migration from an earlier host. Publisher identity is unverified, so replacement consent is what protects saved data. |
| Another operating system | Supply host setup, launchers, app identity, icons, and WebView behavior for that OS. The distributed installer targets Windows x64. |
| Changes to installation order | Verify that a failed or declined update leaves the previous Start entry usable. Test with two windows open and with an existing legacy shortcut. |

The [offline editor smoke test](tests/inkplate_smoke.py) exercises packaged web content in Edge. The [Windows installation test](tests/windows-install.ps1) exercises the native menu and shell shortcut. The [Windows update test](tests/windows-update.ps1) checks saved data across updates in the real host, unit tests in [install.rs](host/src/install.rs) cover record and shortcut handling, unit tests in [main.rs](host/src/main.rs) cover routing and duplicate entries, and the [packager tests](tests/test_pack.py) cover its limits. They cover different failure modes. Build and test commands are in the [README](README.md#develop-and-test).
