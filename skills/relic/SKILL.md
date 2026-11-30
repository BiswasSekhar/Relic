---
name: relic
description: Package a built web app as a downloadable .relic file or install it in Windows Start or macOS Applications using the local Relic host. Also supports developing the Relic runtime.
---

# Relic

## Install a build that already exists

For `/relic install <path>` or a request to install a finished app, use this fast path first. An explicit path selects the input. With no path, use a single clearly identified build or attachment. If the input is ambiguous, ask for its path.

- **Existing `.relic` file:** in local Windows or macOS, run `python3 "<skill directory>/scripts/install.py" "<package>"` and report the verified Start entry or Finder launcher.
- **Standalone HTML or a built folder with `index.html`:** run `pack.py` once with a stable app ID and display name, then `install.py`. Use a fresh output path outside the build folder. The packager can pick up the build's bundled logo. Relic supplies an initial if the build has no logo.
- **Hosted session or Linux:** return the existing or newly packaged `.relic` file. Desktop installation needs a local Windows or macOS host.

The packager and host validate the input. On this path, skip source builds, dependency installs, artwork generation, browser tests, and repository-wide inspection unless the user asks for them or the supplied input fails validation. Run Relic setup only if its host executable is missing. If Windows asks to approve replacement of an installed build, tell the user which dialog needs their choice.

## Build or adapt an app

Follow the user's intent. "Build Relic" means develop the shared Tauri runtime in their workspace. "Make this a Relic app" means work on the supplied app. If they describe a new app, build its web UI first. Preserve an existing app's behavior and source.

When the user says "this site" or "this artifact", resolve it from the selected file, attachment, open project, or explicitly named build. If there is only one matching build, use it. If you cannot access the files behind a hosted preview or several builds match, ask for the specific export or path. "Make this an app" in a local Windows or macOS session normally means package and install it. In a hosted session it means return the package as a download. Skip the build step when static output is already available.

If the artifact uses a hosted runtime, first look for its existing export. If an export still needs adaptation, reuse its page and data and change only the runtime-dependent parts. Bundle the assets it actually needs. After an adaptation, use one quick check of startup and the main interaction if a preview is available. Start a localhost server, capture screenshots, or compare against a reference design only when needed to diagnose a problem or when the user requests that review. Once the files are ready, package and install them. Report conversion effort separately from installation, and describe any data copied as a snapshot.

## Package an app

1. Locate a self-contained HTML file or the built static directory containing `index.html`. For an existing trusted source project, inspect its build configuration and use its normal build if needed. For downloaded code, inspect it before considering any build scripts. Keep the source tree, environment files, and dependencies out of the input directory. For an HTML file with sibling assets, stage all required public assets in a directory with the entry file named `index.html`.
2. Check imports, remote assets, API calls, and storage assumptions. The host releases service workers on the next load, so the app must work without one. Preserve supported behavior. Explain any server, Claude connector, or model dependency and which features need it. Keep credentials outside the bundle. If only a hosted link is available, obtain an authorized source export or identify the exact file needed.
3. Run the bundled Python 3 helper relative to this skill's installed directory, with paths resolved against the user's workspace:

   ```text
   python "<skill directory>/scripts/pack.py" "<HTML file or built directory>" "<output>.relic" --id csv-cleaner --name "CSV Cleaner"
   ```

   Choose a stable lowercase ID and reuse it for updates. Write to a fresh output path outside the input. The helper uses only the standard library. It accepts one HTML file as a standalone app, or includes the public assets in a built directory. It does not compile JSX or infer missing dependencies. It refuses builds over 8,191 web files or 128 MiB. An app with browser routing needs asset URLs that start with `/`; the host serves the root entry page for page loads of routes that have no file.

4. Reuse the app's logo when available. The packager picks up icon.png or favicon.png in the build root, or accepts `--icon "<square PNG>"` (16–256 px). Relic supplies an initial if the build has no logo. For an existing .relic file, skip packing. Test with networking disabled before claiming offline support.

## Deliver or install

When a user requests local installation and the host is missing, run `npx --yes --package=https://github.com/BiswasSekhar/Relic/releases/download/v0.4.1/relic-desktop-setup-0.4.1.tgz relic-setup setup` on Windows x64 with Node/npm, then continue the requested app install. Installing this skill alone in a hosted chat provides packaging only.

- In a local Windows or macOS session, when the user requests installation, run the bundled helper using the Python interpreter available on that machine:

  ```text
  python "<skill directory>/scripts/install.py" "<path to package>.relic"
  ```

  The helper calls the current user's installed Relic host and checks that Start selects the exact supplied package content. If the host asks the user to confirm an update, leave that decision to them. Report installation only after verification. An approved update keeps the app's saved data, so make a new build able to read what earlier builds saved.
- In a hosted chat or cloud coding session, return the actual .relic file as a downloadable attachment. Tell the user to open the download on a Windows PC or Mac with Relic and click **Install as app**. Do the same when packaging alone was requested. For a chat without access to the source, request the HTML export or built static directory.

## macOS host setup

On macOS 14 or later, look for Relic.app in `~/Applications` or `/Applications`. If it is missing, the one-command Mac preview setup is:

```sh
curl -fsSL https://github.com/BiswasSekhar/Relic/releases/download/v0.5.0-macos-preview/install-macos.sh | /bin/bash
```

This downloads the precompiled universal host, installs both local skills, and registers Finder opening without a source checkout or build tools. If the download fails, report the actual error and use a supplied release asset or the repository's `MACOS.md` source-build instructions. Do not use the Windows npm installer on macOS. The command installs Relic integration for existing Claude Code and Codex installations; it does not install coding agents. Start a fresh agent session after setup.

Finder opens `.relic` files with Relic; **File → Open package…** remains available. Source builds need Xcode Command Line Tools, rustup, both Apple Rust targets, and Tauri CLI v2. Build from `host/` with `cargo tauri build --target universal-apple-darwin --bundles app,dmg`.

Use `python3` on Mac. The same `install.py` verifies the exact stored build and signed launcher under `~/Applications/Relic Apps/`. Installed artifacts keep their packages under `~/Library/Application Support/Relic/Apps/`, so moving the download is safe. Each artifact has a native app bundle with its title and icon. Confirm Dock behavior on the target Mac before promising separate Dock icons.

For local skill discovery run `python3 host/install-macos.py` from the repository after installing Relic.app. It copies this skill to `~/.claude/skills/relic` (honoring `CLAUDE_CONFIG_DIR`) and `~/.agents/skills/relic`; restart Claude Code or Codex to discover it. Previous app and skill copies are backed up under `~/Library/Application Support/Relic/Backups/` before replacement.

## Build the shared runtime

For a dashboard that displays a scheduled Claude Code summary, use `--summary-feed` when packing. Fetch `/__relic/summary.json` in the app and let the user choose the producer's JSON file in the native menu. The Relic host reads the result. The user's task in Claude Code keeps control of the connector calls and schedule.

Read [the host milestones and package contract](references/host.md), inspect the workspace, and implement the next requested milestone. Reuse existing host code and test with an actual package produced by the helper. Keep the skill distributable independently of the host.
