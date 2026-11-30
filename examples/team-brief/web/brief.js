"use strict";

const statusLabel = document.querySelector("#status");
const updated = document.querySelector("#updated");
const overview = document.querySelector("#overview");
const activity = document.querySelector("#activity");
const emptyOverview = overview.cloneNode(true);
const dateFormat = new Intl.DateTimeFormat(undefined, {dateStyle: "medium", timeStyle: "short"});
let last = null;

function renderItems(target, items) {
  const list = document.querySelector(target);
  const entries = items.map(item => {
    const row = document.createElement("li");
    const title = document.createElement("strong");
    const description = document.createElement("p");
    title.textContent = item.title;
    description.textContent = item.detail;
    row.append(title, description);
    return row;
  });
  if (!entries.length) {
    const row = document.createElement("li");
    row.textContent = "No new activity in this summary.";
    entries.push(row);
  }
  list.replaceChildren(...entries);
}

function isActivity(items) {
  return Array.isArray(items) && items.every(item =>
    typeof item?.title === "string" && typeof item?.detail === "string");
}

function show(data) {
  const date = new Date(typeof data?.updatedAt === "string" ? data.updatedAt : NaN);
  if (!Number.isFinite(date.getTime()) || typeof data?.summary !== "string" ||
      !isActivity(data.github) || !isActivity(data.slack)) {
    throw new Error("Unexpected summary format");
  }
  overview.textContent = data.summary;
  updated.dateTime = date.toISOString();
  updated.textContent = "Updated " + dateFormat.format(date);
  updated.hidden = false;
  activity.hidden = false;
  renderItems("#github", data.github);
  renderItems("#slack", data.slack);
}

function setStatus(message) {
  if (statusLabel.textContent !== message) statusLabel.textContent = message;
}

async function refresh() {
  try {
    const response = await fetch("/__relic/summary.json", {cache: "no-store"});
    if (response.status === 404) {
      if (last !== null) {
        last = null;
        updated.hidden = true;
        activity.hidden = true;
        document.querySelector("#github").replaceChildren();
        document.querySelector("#slack").replaceChildren();
        overview.replaceChildren(...emptyOverview.cloneNode(true).childNodes);
      }
      setStatus("Waiting for a summary file");
      return;
    }
    if (!response.ok) throw new Error("Summary unavailable");
    const raw = await response.text();
    if (raw !== last) {
      show(JSON.parse(raw));
      last = raw;
    }
    setStatus("Connected to summary file");
  } catch {
    setStatus(last ? "Summary file unavailable · showing last update" : "Could not read the summary");
  } finally {
    setTimeout(refresh, 3000);
  }
}

refresh();
