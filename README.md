<img src="host/icons/icon.png" width="88" height="88" alt="Relic icon">

# Relic

**Turn a static web app into a desktop app.** Relic packages HTML, JavaScript, images, and styles into a single `.relic` file. Install the shared host once. Each app then opens in its own window with its own icon and saved data.

[Download Relic for Windows x64](https://github.com/BiswasSekhar/Relic/releases/latest) · [Package format and architecture](ARCHITECTURE.md) · [Contributor guide](CONTRIBUTING.md)

On macOS 14 or later (Intel or Apple Silicon), install the universal Mac preview and both agent skills with one Terminal command:

```sh
curl -fsSL https://github.com/BiswasSekhar/Relic/releases/download/v0.5.0-macos-preview/install-macos.sh | /bin/bash
```

See [Mac setup and preview limitations](MACOS.md#one-command-github-installation). The existing Windows release and setup below remain available.

## Try it with Inkplate

Inkplate is a small layer-based poster editor built with HTML, JavaScript, and canvas. You can move the artwork, close the app, open it again from Start, and export the result as a PNG.

![Inkplate displaying the Orbit study poster beside its layer and editing controls](inkplate-preview.png)

1. On **Windows x64**, have Microsoft Edge WebView2 Runtime and **x64 Node.js 18 or later with npm** installed. Node runs the setup command. Relic opens apps directly afterward.
2. Run this in PowerShell. npm downloads the Windows installer from GitHub and runs it for your Windows account.

   ```powershell
   npx --yes --package=https://github.com/BiswasSekhar/Relic/releases/download/v0.4.1/relic-desktop-setup-0.4.1.tgz relic-setup setup
   ```

3. Download [Inkplate](https://github.com/BiswasSekhar/Relic/releases/latest/download/inkplate.relic), double-click it, and choose **Install as app**. Select **Orbital lines**, drag the artwork, and close the window. Open **Start → Relic Apps → Inkplate** to continue editing.

Setup registers the file opener for the current Windows user and installs the Relic skills for Claude Code and Codex. The editor’s assets ship inside the sample, so editing and export work offline.

## Package your own app

From a clone of this repository, use Python 3 and the included packager. This example builds Inkplate under a second ID so you can try your own changes alongside the release sample.

```powershell
python skills/relic/scripts/pack.py examples/inkplate inkplate-demo.relic --id inkplate-demo --name "Inkplate Demo"
```

Open the resulting file to preview it. To install from the command line and verify the Start shortcut, run `python skills/relic/scripts/install.py inkplate-demo.relic`.

| Starting point | What to package |
| --- | --- |
| Self-contained HTML file | Pass the file directly to the packager. |
| HTML with scripts, styles, or images | Pass a directory with `index.html` at its root and the public assets alongside it. |
| React, Vite, or another frontend project | Run the project’s static build first, then pass its output directory. Use root-relative asset URLs for client-side routing. |
| An app created in a chat | Export the HTML or static build. The packager needs the files behind the preview. |

Choose a stable lowercase app ID and write each build to a fresh output path outside the input folder. Include a square 16–256 px `icon.png` or `favicon.png`, or supply `--icon`. Relic generates an initial-based icon when the build has no artwork.

### Use Relic in Claude and ChatGPT

The Windows setup command installs the host and both local skills for the current Windows user. Start a fresh session in any local project. For the agent workflows, have Python 3 available.

| Where you work | How to use Relic |
| --- | --- |
| Local Claude Code | Use `/relic install ./dist` or `/relic install ./my-app.relic`. The skill installs into Windows Start. [Claude Code skills](https://code.claude.com/docs/en/skills) |
| Local Codex | Use `$relic install ./dist` or point the skill at a `.relic` file. The skill installs into Windows Start. [Codex skills](https://learn.chatgpt.com/docs/build-skills) |
| Hosted Claude chat | Upload the Relic skill ZIP under **Customize → Skills**. Give Claude an accessible export and ask for a downloadable `.relic` file. [Claude custom skills](https://support.claude.com/en/articles/12512198-how-to-create-custom-skills) |
| Hosted ChatGPT | In a workspace that supports skill uploads, open **Plugins → Skills → Add → Upload from your computer**. Upload the Relic skill ZIP, supply the export, and ask for a downloadable `.relic` file. [ChatGPT skills](https://help.openai.com/en/articles/20001066-skills-in-chatgpt) |

Hosted chats use a separate [portable skill ZIP](https://github.com/BiswasSekhar/Relic/releases/latest/download/relic-skill.zip) and need code execution to package the export. Open the resulting file in Relic on Windows and click **Install as app**.

For a finished build, the skill goes straight to packaging or installation. A source build, first-time setup, or an update approval can add time. Use the [copy-paste setup and install prompt](INSTALL-PROMPT.md) to have a local agent set up Relic, package the current app, and verify its Start entry.

## Show scheduled Claude Code results

Download [Team Brief](https://github.com/BiswasSekhar/Relic/releases/latest/download/team-brief.relic), open it, and choose **Connect summary file…** in the Relic menu. To try it with sample data, download [sample-summary.json](examples/team-brief/sample-summary.json) and select it. Team Brief checks the file every three seconds while open and shows the last successful update time.

For live data, set up a local hourly task in Claude Code using your authorized Slack and GitHub tools. Use the [task prompt and file format](examples/team-brief/README.md), run the task once, then connect its output file in Relic. Claude Code runs the job and keeps its connector permissions. Relic displays the saved results.

## Runtime and updates

- **Local assets.** The Rust host serves the package directly to WebView2. Bundle fonts and libraries with the app. The host restricts connections to the app’s own origin, so a frontend that calls an external API needs adaptation. Packages can contain up to 8,191 web files within the 128 MiB limits.
- **Saved work.** Previewing a new build uses separate storage. When you approve an update to an installed app, the new build receives access to its existing data. Packages are unsigned. Only approve replacements from a source you trust.
- **Recovery.** Relic keeps previous installed builds. You can open an older package and install it again. It will see the current saved data, so the app must still understand that data format. The architecture guide lists storage locations and explains how upgrades work.

## Develop and test

On Windows, install the Rust MSVC toolchain, Visual Studio C++ Build Tools with a Windows SDK, and WebView2. From the repository root, build the host and run its unit tests and the Python packager tests.

```powershell
cargo build --release --locked --manifest-path host/Cargo.toml
cargo test --locked --manifest-path host/Cargo.toml
python -B tests/test_pack.py
```

To launch your development build, pass a package to `.\host\target\release\relic-opener.exe`. The [contributor guide](CONTRIBUTING.md) covers release packaging, the offline editor test, and Windows integration tests. The [architecture guide](ARCHITECTURE.md) documents the archive format, storage isolation, and Start menu integration.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Windows asks how to open a package | Run setup for the current user. If another handler owns the extension, choose **Open with** and select `%LOCALAPPDATA%\Programs\Relic\Relic.exe`. |
| A page opens with missing styles or images | Bundle external resources locally. Check asset paths, especially when reloading a nested route. |
| An update preview appears empty | Open the installed app from Start to find its saved data. The preview uses its own storage until you approve installation. |
| The packager rejects a directory | Pass the public build output. Keep hidden files, dependencies, source manifests, and credentials outside that directory. |

## License

Relic is available under the [MIT License](LICENSE).
