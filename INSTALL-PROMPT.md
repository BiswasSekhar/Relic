# Install an app with Relic

Open the project in **Claude Code** or **Codex** on your Windows PC, or give the agent the exported HTML, static build folder, or `.relic` file. Paste the block below into that local agent.

```text
Use Relic to install this app on my Windows PC. Use the existing .relic file, standalone HTML, or built site from this conversation or project. If there is no clear input, ask for its path or export. Reuse a static build when available. If a source build is needed, use the trusted project's documented build command.

Set up Relic for my Windows account if the host or the Relic skill for this agent is missing. I authorize installing the required prerequisites. Check for Windows x64 and WebView2. Use x64 Node.js 18+ with npm for setup and Python 3 for packaging and install verification. If a required prerequisite is missing, use Windows Package Manager with the exact package and winget source: OpenJS.NodeJS.LTS, Microsoft.EdgeWebView2Runtime, or Python.Python.3.13. Refresh command discovery after installation. If a Windows installer needs interactive approval or winget is unavailable, tell me the exact step that needs me.

When setup is needed, run this command. It downloads the pinned Relic release from GitHub and installs the host and both skills:
npx --yes --package=https://github.com/BiswasSekhar/Relic/releases/download/v0.3.0/relic-desktop-setup-0.3.0.tgz relic-setup setup

Read the installed Relic SKILL.md and continue in this session. Keep the app's name and logo. Let Relic use the first letter if there is no logo. Package the built files if needed, use the skill's install helper, and verify the Windows Start entry. If the Relic dialog asks me to replace an existing build, leave that choice to me. Report the app's Start name and the path to its .relic file.

If this is a hosted chat without access to my Windows PC, package the export and return a downloadable .relic file if you can. Ask me to open the download in Relic on Windows and choose Install as app. In either flow, if the app needs a model, connector, or backend, explain which feature depends on it before reporting what works.
```

After setup you can use `/relic Make this an app` in Claude Code or `$relic Make this an app` in Codex. If you open a package directly, the **Install as app** action is in Relic's native window.
