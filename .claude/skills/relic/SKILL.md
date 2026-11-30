---
name: relic
description: Package a built web app as a downloadable .relic file or install it in Windows Start using the local Relic host. Also supports developing the Relic runtime.
---

# Relic

Follow the user's intent. "Build Relic" means develop the shared Tauri runtime in their workspace. "Make this a Relic app" means work on the supplied app. If they describe a new app, build its web UI first. Preserve an existing app's behavior and source.

When the user says "this site" or "this artifact", resolve it from the selected file, attachment, open project, or explicitly named build. If there is only one matching build, use it. If you cannot access the files behind a hosted preview or several builds match, ask for the specific export or path. "Make this an app" in a local Windows session normally means package and install it. In a hosted session it means return the package as a download. Skip the build step when static output is already available.

## Package an app

1. Locate a self-contained HTML file or the built static directory containing `index.html`. For an existing trusted source project, inspect its build configuration and use its normal build if needed. For downloaded code, inspect it before considering any build scripts. Keep the source tree, environment files, and dependencies out of the input directory. For an HTML file with sibling assets, stage all required public assets in a directory with the entry file named `index.html`.
2. Check imports, remote assets, API calls, and storage assumptions. The host releases service workers on the next load, so the app must work without one. Preserve supported behavior. Explain any server, Claude connector, or model dependency and which features need it. Keep credentials outside the bundle. If only a hosted link is available, obtain an authorized source export or identify the exact file needed.
3. Run the bundled Python 3 helper relative to this skill's installed directory, with paths resolved against the user's workspace:

   ```text
   python "<skill directory>/scripts/pack.py" "<HTML file or built directory>" "<output>.relic" --id csv-cleaner --name "CSV Cleaner"
   ```

   Choose a stable lowercase ID and reuse it for updates. Write to a fresh output path outside the input. The helper uses only the standard library. It accepts one HTML file as a standalone app, or includes the public assets in a built directory. It does not compile JSX or infer missing dependencies. It refuses builds over 8,191 web files or 128 MiB. An app with browser routing needs asset URLs that start with `/`; the host serves the root entry page for page loads of routes that have no file.

4. Use the app's existing logo or a simple mark based on the app's purpose and colors. If you design a logo as SVG, rasterize it to a square PNG before packaging. A PNG is optional: the host can immediately make a solid tile with the app's first letter. The packager picks up icon.png or favicon.png in the build root, or accepts `--icon "<square PNG>"` (16–256 px). For an existing .relic file, skip packing. Verify archive integrity and exercise the app's main interaction when possible. Test with networking disabled before claiming offline support.

## Deliver or install

When a user requests local installation and the host is missing, run `npx --yes --package=https://github.com/BiswasSekhar/Relic/releases/download/v0.4.0/relic-desktop-setup-0.4.0.tgz relic-setup setup` on Windows x64 with Node/npm, then continue the requested app install. Installing this skill alone in a hosted chat provides packaging only.

- In a local Windows session, when the user requests installation, run the bundled helper using the Python interpreter available on that machine:

  ```text
  python "<skill directory>/scripts/install.py" "<path to package>.relic"
  ```

  The helper calls the current user's installed Relic host and checks that Start selects the exact supplied package content. If the host asks the user to confirm an update, leave that decision to them. Report installation only after verification. An approved update keeps the app's saved data, so make a new build able to read what earlier builds saved.
- In a hosted chat or cloud coding session, return the actual .relic file as a downloadable attachment. Tell the user to open the download on a Windows PC with Relic and click **Install as app**. Do the same when packaging alone was requested. For a chat without access to the source, request the HTML export or built static directory.

## Build the shared runtime

For a dashboard that displays a scheduled Claude Code summary, use `--summary-feed` when packing. Fetch `/__relic/summary.json` in the app and let the user choose the producer's JSON file in the native menu. The Relic host reads the result. The user's task in Claude Code keeps control of the connector calls and schedule.

Read [the host milestones and package contract](references/host.md), inspect the workspace, and implement the next requested milestone. Reuse existing host code and test with an actual package produced by the helper. Keep the skill distributable independently of the host.
