# Team Brief

Team Brief displays a GitHub and Slack summary written by a local job. Try it with [sample data](sample-summary.json) or point it at a file produced by Claude Code.

## Try a report

1. Open `team-brief.relic` in Relic 0.4.0 or later.
2. Choose **Connect summary file…** in the native menu and select a local copy of the sample JSON.
3. Edit the summary in the file or replace it with a fresh report at the same path. The dashboard updates within a few seconds while it is open.

The same app build remembers the selection when reopened. Choose **Disconnect summary file** to revoke it. Only select a report you intend that app to read.

## Produce an hourly brief in Claude Code

In Claude Code, open `/mcp` and confirm the Slack and GitHub tools you want are connected and allowed to read the intended sources. In Claude Desktop's **Code** tab, create a **local scheduled task** and choose **Hourly**. Use a folder the task can access on the same Windows PC or Mac as Relic. Fill in the channels, repositories, and absolute path below, then run the task once to create the file before selecting it in Relic.

```text
Create a brief covering the last 60 minutes. Read only these GitHub repositories:
[repositories]

Read only these Slack channels:
[channels]

Use read actions. Summarize decisions, noteworthy changes, and blockers. Keep each entry short. If one source is unavailable, say which source is missing in the summary. If both are unavailable, report the failure in Claude Code and leave the previous file in place.

Write the result as UTF-8 JSON to [absolute local path to team-brief.json].
Use an ISO 8601 timestamp for updatedAt and two arrays of title/detail objects
for github and slack. Use an empty array for a source with no reportable items.
Write to a temporary file in the same directory first, then replace the result
file so Relic can read a complete report. Keep the file under 1 MiB.
```

Keep Claude Desktop running and the computer awake for the local schedule. Relic displays the latest file while its window is open. If a report becomes unreadable, Team Brief keeps displaying the last valid report from that window and shows the error in its status. [Claude Code connectors](https://code.claude.com/docs/en/mcp#use-mcp-servers-from-claudeai) · [Claude Code scheduled tasks](https://code.claude.com/docs/en/desktop-scheduled-tasks)

## Build or adapt the dashboard

```powershell
python skills/relic/scripts/pack.py examples/team-brief/web team-brief.relic --id team-brief --name "Team Brief" --summary-feed
```

A dashboard fetches `/__relic/summary.json` from its own origin. The host selects the response according to the user’s native file grant. See [the host contract](../../ARCHITECTURE.md#local-summary-files).
