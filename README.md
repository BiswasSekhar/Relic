<img src="host/icons/icon.png" width="48" height="48" alt="Relic icon">

# Relic

**An offline alternative to Claude’s “Install as app” for self-contained web apps.** Build in Claude Code, Codex, or your own frontend project. Package the static output as a `.relic` file and run it locally with its own window, icon, and saved data.

Fully bundled apps work offline after setup. Claude and Codex can be closed, and no AI-account sign-in is needed to open the app. Relic uses Rust, Tauri, and the system webview rather than bundling an Electron runtime.

It runs on Windows x64 and macOS 14 or later. The setup commands install the shared host and user-level skills for Claude Code and Codex.

[Website](https://biswassekhar.github.io/Relic/) · [Mac preview](https://github.com/BiswasSekhar/Relic/releases/tag/v0.5.0-macos-preview) · [Windows release](https://github.com/BiswasSekhar/Relic/releases/tag/v0.4.1) · [Architecture](ARCHITECTURE.md)

## Relic vs. Claude’s “Install as app”

Choose Relic when you want an offline static tool, a Codex-to-desktop workflow, or a portable package that opens independently of Claude.

| What matters | Claude’s Install as app | Relic |
| --- | --- | --- |
| Opening an app | Requires an online, signed-in Claude Desktop session. | Requires Relic; no Claude or Codex session, account, or login. |
| Offline use | Internet access is required to open an installed app. | Fully bundled static apps work offline after setup. |
| App source | Installs eligible artifacts inside Claude. | HTML or static build output from Codex, Claude Code, or another tool. |
| Desktop runtime | Claude Desktop; the Mac build inspected uses Electron. | Rust/Tauri with WKWebView or WebView2; no bundled Electron runtime. |
| Updates | Follows changes to the underlying artifact. | Versioned packages; replacement requires approval before using installed data. |
| Sharing | Shares the Claude artifact; opening requires the recipient’s Claude sign-in. | Share a `.relic` file; the recipient needs Relic, independent of the original editor. |
| AI and connectors | Can use Claude and connectors; model requests use plan limits. | No host-managed model or connector calls; can read a selected JSON report. |
| Native access | Optional desktop permissions, including full computer access. | No general filesystem or command bridge; one selected read-only JSON feed per build. |

Claude’s feature fits apps that need its model, connectors, or desktop permissions. Relic focuses on local static apps and does not provide those integrations.

Claude behavior is based on [Anthropic’s app guide](https://support.claude.com/en/articles/18516354-install-an-artifact-as-an-app) and [launch notes](https://claude.com/resources/articles/install-as-app), checked 1 December 2026. The runtime check inspected Claude for Mac 7.37095.0. CPU and RAM use have not been benchmarked against Claude. See [comparison sources and scope](COMPARISON.md).

## Install

### macOS 14 or later

Run this in Terminal on an Intel or Apple Silicon Mac:

```sh
curl -fsSL https://github.com/BiswasSekhar/Relic/releases/download/v0.5.0-macos-preview/install-macos.sh | /bin/bash
```

The command downloads the universal app, verifies the archive and app, installs `~/Applications/Relic.app`, registers Finder opening, installs both agent skills, and opens Relic. It needs no source checkout, administrator password, Node, Rust, Homebrew, or Python. Existing host and skill copies are backed up under `~/Library/Application Support/Relic/Backups/`.

**Mac preview status:** tested on Intel. The executable contains both `x86_64` and `arm64`; Apple Silicon runtime testing is pending. The build uses ad-hoc development signing. Developer ID signing and notarization are pending, and setup keeps macOS security protections in place.

[Download the universal DMG](https://github.com/BiswasSekhar/Relic/releases/download/v0.5.0-macos-preview/Relic_0.1.0_universal.dmg) · [Mac setup and build guide](MACOS.md) · [Verification report](MACOS-VERIFICATION.md)

### Windows x64

Have Microsoft Edge WebView2 Runtime and **x64 Node.js 18 or later with npm** installed. Run this in PowerShell:

```powershell
npx --yes --package=https://github.com/BiswasSekhar/Relic/releases/download/v0.4.1/relic-desktop-setup-0.4.1.tgz relic-setup setup
```

Setup downloads and installs the host for your Windows account, registers `.relic` files, and installs both agent skills. Node runs setup; Relic opens apps directly afterward. If another app owns the extension, use **Open with** and select `%LOCALAPPDATA%\Programs\Relic\Relic.exe`.

### Open and install an app

1. Download a `.relic` file and double-click it, or open Relic and use its native file picker.
2. Choose **Install as app** in the native menu.
3. Reopen it from **Applications → Relic Apps** on Mac or **Start → Relic Apps** on Windows.

The host keeps an installed copy, so moving the downloaded package does not stop the app from opening. Several artifacts can run at once, each with its own title, icon, and data.

## Use it with Claude Code or Codex

Start a fresh agent session after setup. Skills are installed for your user and are available across projects. The setup command does not install the coding agents themselves.

| Agent | Install a finished static build | Install an existing package |
| --- | --- | --- |
| Claude Code | `/relic install ./dist` | `/relic install ./my-app.relic` |
| Codex | `$relic install ./dist` | `$relic install ./my-app.relic` |

The skill packages the public build when needed, calls the installed host, and verifies the resulting launcher. Python 3 is needed for packaging and the install helper. Opening an existing `.relic` file needs only Relic.

The skill folders are `~/.claude/skills/relic` and `~/.agents/skills/relic`. Claude setup honors `CLAUDE_CONFIG_DIR`.

For a hosted chat that supports skills and code execution, use the [portable packaging skill ZIP](https://github.com/BiswasSekhar/Relic/releases/download/v0.4.1/relic-skill.zip). It can return a `.relic` download. Open that file on a Mac or Windows PC with Relic installed. The export must contain the app's actual HTML or static build files.

[Copy-paste setup and install prompt](INSTALL-PROMPT.md) · [Skill instructions](skills/relic/SKILL.md)

## Examples

### Inkplate

A layer-based poster editor built with HTML, JavaScript, and canvas. Move artwork, edit layers, close and reopen the app, and export a PNG. Its editing assets are bundled locally.

[Download Inkplate](https://github.com/BiswasSekhar/Relic/releases/download/v0.4.1/inkplate.relic) · [Source](examples/inkplate)

![Inkplate showing the Orbit study poster, tools, layers, and opacity controls](inkplate-preview.png)

To check persistence, select **Orbital lines**, drag the artwork, close the app, and reopen its installed launcher.

### Team Brief

A dashboard for a GitHub and Slack summary written to a local JSON file.

[Download Team Brief](https://github.com/BiswasSekhar/Relic/releases/download/v0.4.1/team-brief.relic) · [Sample JSON](examples/team-brief/sample-summary.json) · [Task prompt and file format](examples/team-brief/README.md)

Choose **Connect summary file…** in the native menu and select a report. Team Brief checks it every three seconds while open. Editing or replacing the file at the same path refreshes the dashboard; **Disconnect summary file** removes the grant.

The grant is read-only, covers one user-selected JSON file, and belongs to the exact app build. A different build needs a new selection. Claude Code owns its scheduled job and connector permissions. Relic only displays the saved report.

## Package a web app yourself

Use Python 3 and the helper from a clone of this repository:

```sh
python3 skills/relic/scripts/pack.py ./dist ./my-app.relic --id my-app --name "My App"
```

Use `python` on Windows if that is your Python 3 command. To install and verify the package from the command line:

```sh
python3 skills/relic/scripts/install.py ./my-app.relic
```

| Input | What to pass to the packager |
| --- | --- |
| A self-contained HTML file | The file itself. |
| HTML with scripts, images, or styles | A directory with `index.html` and its public assets. |
| A React, Vite, or other frontend project | Its static build output, after running the project's build. |
| An app from a hosted preview | An export of the actual HTML or static build. |

Choose a stable lowercase app ID and keep it for updates. Write each package to a fresh output path outside the input folder. Include a square 16–256 px `icon.png` or `favicon.png`, or use `--icon`. Relic generates an initial when there is no artwork.

Bundle fonts, scripts, and other resources locally. Keep hidden files, dependencies, source manifests, and credentials out of the public build. Browser routing needs root-relative asset URLs. The packager uses only Python's standard library and does not run supplied build scripts.

## Runtime, data, and limits

- **Static frontend apps.** Relic validates the archive and serves its assets directly to WKWebView on Mac or WebView2 on Windows. It does not start a local web server or run an artifact's build scripts.
- **Local resources.** Connections and navigation are restricted to the app's own origin. A frontend that calls an external API needs adaptation. There is no bundled backend runtime or Linux installer.
- **Saved data.** Each app has separate browser storage. A different build previews in separate storage. Approving an update to an installed app lets the new build use its existing data. Packages are unsigned; only open and approve replacements from sources you trust.
- **Recovery.** Previous installed builds remain on disk. Reopening and installing an earlier package selects it again; the app must understand the current data format.
- **Size limits.** Up to 8,191 web files, with 128 MiB archive and unpacked-content limits. The selected summary JSON is capped at 1 MiB.
- **Native access.** Artifact JavaScript receives no general filesystem access, native command bridge, model credentials, or connector permissions. Summary-file access comes from the native picker for that exact build.
- **Jobs and connectors.** Relic does not run scheduled jobs or host model/connector calls. A local producer such as Claude Code can write the JSON report that Team Brief reads.

[Package format, trust boundary, storage locations, and update behavior](ARCHITECTURE.md)

## Develop and test

The host uses Rust and Tauri v2. On Windows, install the Rust MSVC toolchain, Visual Studio C++ Build Tools with a Windows SDK, and WebView2. For Mac prerequisites, Intel/universal builds, and signing, follow [MACOS.md](MACOS.md).

```sh
cargo test --locked --manifest-path host/Cargo.toml
python3 -B tests/test_pack.py
```

[CONTRIBUTING.md](CONTRIBUTING.md) covers host builds, Windows integration checks, offline editor testing, and release packaging. The Mac preview's native tests and remaining Apple Silicon checks are recorded in [MACOS-VERIFICATION.md](MACOS-VERIFICATION.md).

## Website

The [project website](https://biswassekhar.github.io/Relic/) is plain HTML, CSS, and a small copy-command script in [`docs/`](docs/). It needs no build step, external fonts, or analytics. GitHub Pages publishes `main` → `/docs`; `docs/.nojekyll` keeps it static. Preview it locally with `python3 -m http.server 8000 --directory docs`.

## Troubleshooting

| Problem | What to check |
| --- | --- |
| A package does not open from Finder or Explorer | Run setup again. On Windows, check **Open with** if another handler owns the extension. |
| Styles, images, or fonts are missing | Bundle external resources and check asset paths, especially on nested routes. |
| An update preview looks empty | Open the installed launcher to find its saved data. Preview storage remains separate until installation is approved. |
| The packager rejects a directory | Pass the public build output, without hidden files, dependencies, source manifests, or credentials. |
| An agent cannot find the skill | Start a fresh session after setup and check its user-level skill folder. |

## License

[MIT](LICENSE).
