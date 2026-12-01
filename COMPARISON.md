# Relic and Claude’s “Install as app”

Checked 1 December 2026. This comparison concerns installing and running self-contained static web apps. It does not compare model quality, app generation, or the full Claude and Codex products.

## Documented Claude behavior

- [Anthropic’s installation guide](https://support.claude.com/en/articles/18516354-install-an-artifact-as-an-app) documents the Claude Desktop account and online-opening requirements, eligible-artifact workflow, and sharing model.
- [Anthropic’s launch notes](https://claude.com/resources/articles/install-as-app) describe automatic artifact updates, model usage, connector integration, and optional native permissions.

Those sources establish an online, signed-in Claude Desktop dependency. They do not establish that its chat window must remain visible. The README and site avoid claiming that keeping a chat window open is required. Claude’s described feature installs artifacts in Claude; the comparison does not claim that HTML written by Codex could never be imported into an artifact.

These Claude features were checked against the vendor documentation, not independently tested in a signed-in Claude session during this task. Features can change after this date.

## Runtime architecture

The locally installed Claude for Mac, version `7.37095.0`, contains:

```text
Claude.app/Contents/Frameworks/Electron Framework.framework
```

This is a local packaging observation about that Mac build. It is not a benchmark or a claim that every installed Claude app ships its own separate Electron copy.

Relic’s [Cargo configuration](host/Cargo.toml) and [host source](host/src/main.rs) use Rust and Tauri. The app uses WKWebView on macOS and WebView2 on Windows. It does not package an Electron runtime. Each installed artifact still runs a native host and webview and consumes system resources.

No equivalent-workload RAM, CPU, launch-time, or battery benchmark has been run against Claude. The public copy describes the architecture without claiming measured performance or resource savings.

## Relic behavior and boundaries

The [package contract](ARCHITECTURE.md) and [Mac verification report](MACOS-VERIFICATION.md) cover package loading, persistent storage, build-scoped grants, update approval, and native installation. The canonical [skill](skills/relic/SKILL.md) supports static builds from Claude Code and Codex; the Python packager also accepts HTML or static output from other tools.

Opening a Relic app requires the Relic host, not the coding agent or AI account used to build it. Offline operation requires all app assets and data to be available locally. This does not make an app’s remote model, connector, or server dependency work offline. Relic’s host restricts external connections and does not implement general model calls, connector access, notifications, tray/menu-bar app features, or arbitrary native commands.

The local JSON summary capability is read-only and belongs to the exact package build. Claude Code or another producer owns any schedule, model credentials, and connector permissions used to create that report.

The Mac distribution remains a development preview: Intel runtime checks passed; Apple Silicon runtime testing, Developer ID signing, and notarization remain pending.
