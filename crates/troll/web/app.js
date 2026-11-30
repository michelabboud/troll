"use strict";

const REFRESH_INTERVAL_MS = 5_000;
const REQUEST_TIMEOUT_MS = 10_000;
const SECTIONS = [
  { name: "services", tier: "permanent" },
  { name: "apps", tier: "permanent" },
  { name: "leases", tier: "lease" },
  { name: "unregistered", tier: "unregistered" },
];
const RELATIVE_UNITS = [
  ["day", 86_400],
  ["hour", 3_600],
  ["minute", 60],
  ["second", 1],
];
const relativeTime = new Intl.RelativeTimeFormat(undefined, { numeric: "always" });
const localTime = new Intl.DateTimeFormat(undefined, { timeStyle: "medium" });

const token = document.querySelector('meta[name="troll-token"]').content;
const refreshToggle = document.getElementById("refresh-toggle");
const lastRefresh = document.getElementById("last-refresh");
const fetchError = document.getElementById("fetch-error");
const scanWarning = document.getElementById("scan-warning");
const actionResult = document.getElementById("action-result");
const sweepButton = document.getElementById("sweep-button");
const kindButtons = document.querySelectorAll("#kind-filters [data-kind]");
const driftButtons = document.querySelectorAll("#drift-filters [data-drift]");
const leasesHeading = document.getElementById("leases-heading");
const dialog = document.getElementById("confirmation-dialog");
const dialogTitle = document.getElementById("confirmation-title");
const dialogMessage = document.getElementById("confirmation-message");
const dialogLeases = document.getElementById("confirmation-leases");
const dialogCancel = document.getElementById("confirmation-cancel");
const dialogSubmit = document.getElementById("confirmation-submit");

let snapshot = null;
let kindFilter = "all";
let driftFilter = null;
let autoPaused = false;
let refreshController = null;
let confirmation = null;

function element(tag, text, className) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = text;
  if (className) node.className = className;
  return node;
}

function setBanner(banner, message) {
  if (banner.textContent !== message) banner.textContent = message;
  banner.hidden = message === "";
}

async function requestJson(path, options = {}, controller = new AbortController()) {
  const timeout = setTimeout(() => {
    controller.abort(new DOMException("Request timed out.", "TimeoutError"));
  }, REQUEST_TIMEOUT_MS);
  try {
    const response = await fetch(path, {
      mode: "same-origin",
      cache: "no-store",
      ...options,
      signal: controller.signal,
    });
    if (!response.ok) {
      if (response.status === 401 && ["POST", "DELETE"].includes(options.method)) {
        const error = new Error("This page's access token is no longer valid (the service restarted). Reload the page and try again.");
        error.status = response.status;
        throw error;
      }
      let problem;
      if (response.headers.get("content-type")?.startsWith("application/json")) {
        problem = (await response.json()).error;
      }
      const error = new Error(problem?.message || `HTTP ${response.status}`);
      error.status = response.status;
      error.kind = problem?.kind;
      throw error;
    }
    return await response.json();
  } finally {
    clearTimeout(timeout);
  }
}

function canAutoRefresh() {
  return !autoPaused && !document.hidden && !confirmation;
}

function cancelRefresh() {
  refreshController?.abort();
  refreshController = null;
}

async function refresh(manual = false) {
  if (refreshController || (!manual && !canAutoRefresh())) return;
  const controller = new AbortController();
  refreshController = controller;
  try {
    const [ports, drift] = await Promise.all([
      requestJson("/api/v1/ports", {}, controller),
      requestJson("/api/v1/drift", {}, controller),
    ]);
    if (controller !== refreshController) return;
    snapshot = { ports, drift };
    render();
    const skipped = Math.max(ports.skipped_rows, drift.skipped_rows);
    const rows = skipped === 1 ? "row" : "rows";
    setBanner(scanWarning, ports.complete && drift.complete
      ? ""
      : `Listener scan incomplete: up to ${skipped} ${rows} per scan could not be read, so this view may be missing ports or owners.`);
    setBanner(fetchError, "");
    const now = new Date();
    lastRefresh.dateTime = now.toISOString();
    lastRefresh.textContent = localTime.format(now);
  } catch (error) {
    if (controller === refreshController) {
      setBanner(fetchError, `Could not refresh the registry. ${error.message}`);
    }
  } finally {
    // If either request failed, cancel its peer before the next refresh.
    controller.abort();
    if (controller === refreshController) refreshController = null;
  }
}

function rowKey(tier, row) {
  return JSON.stringify([tier, row.port, row.bind, row.leased_at ?? null]);
}

function activeDriftKeys(drift) {
  switch (driftFilter) {
    case "listening_unclaimed":
      return new Set(drift.listening_unclaimed.map(row => rowKey("unregistered", row)));
    case "claimed_silent":
      return new Set(drift.claimed_silent.map(row => rowKey(row.tier, row)));
    case "leases_expiring":
      return new Set(drift.leases_expiring.map(row => rowKey("lease", row)));
    default:
      return null;
  }
}

function rowKinds(listeners) {
  const kinds = [...new Set(listeners.map(listener => listener.kind))];
  return kinds.length ? kinds : ["unknown"];
}

function render() {
  for (const button of kindButtons) {
    button.setAttribute("aria-pressed", String(button.dataset.kind === kindFilter));
  }
  for (const button of driftButtons) {
    const key = button.dataset.drift;
    button.setAttribute("aria-pressed", String(key === driftFilter));
    button.querySelector("[data-count]").textContent = snapshot ? snapshot.drift.counts[key] : "—";
    button.disabled = !snapshot;
  }
  if (!snapshot) return;

  const focusedRelease = document.activeElement?.closest("[data-release]");
  const driftKeys = activeDriftKeys(snapshot.drift);
  const now = Date.now();
  for (const { name, tier } of SECTIONS) {
    const rows = [];
    for (const entry of snapshot.ports[name]) {
      const listeners = tier === "unregistered" ? [entry] : entry.listeners;
      const kinds = rowKinds(listeners);
      if (kindFilter !== "all" && !kinds.includes(kindFilter)) continue;
      if (driftKeys && !driftKeys.has(rowKey(tier, entry))) continue;
      rows.push(portRow(tier, entry, listeners, kinds, now));
    }
    if (!rows.length) {
      const filtered = kindFilter !== "all" || driftFilter;
      const incomplete = !snapshot.ports.complete || !snapshot.drift.complete;
      const empty = filtered ? "No matching ports" : "No ports found";
      const message = incomplete ? `${empty} — scan incomplete.` : (filtered ? "No matching ports." : "No ports.");
      const cell = element("td", message, "empty");
      cell.colSpan = tier === "lease" ? 8 : 7;
      const row = element("tr");
      row.append(cell);
      rows.push(row);
    }
    document.querySelector(`#${name}-table tbody`).replaceChildren(...rows);
  }
  if (focusedRelease && !confirmation) restoreFocus(focusedRelease);
}

function portRow(tier, entry, listeners, kinds, now) {
  const row = element("tr");
  row.dataset.port = entry.port;
  row.dataset.bind = entry.bind;

  const port = element("th", undefined, "port numeric");
  port.scope = "row";
  port.append(element("span", entry.port), element("span", entry.bind, "bind"));

  const status = element("td");
  const bindStatus = tier === "unregistered" ? "listening" : entry.status;
  status.append(element("span", bindStatus, `pill ${bindStatus}`));
  if (tier === "lease" && entry.state !== "active" && entry.state !== bindStatus) {
    status.append(element("span", entry.state, `pill ${entry.state}`));
  }

  row.append(
    port,
    status,
    claimCell(tier, entry),
    ownerCell(listeners),
    element("td", kinds.join(", ")),
    element("td", tier),
    expiryCell(entry.expires_at, now),
  );
  if (tier === "lease") {
    const action = element("td", undefined, "row-action");
    const button = element("button", "Release");
    button.type = "button";
    button.dataset.release = rowKey(tier, entry);
    button.setAttribute("aria-label", `Release lease on port ${entry.port}`);
    button.addEventListener("click", () => askToRelease(entry, button));
    action.append(button);
    row.append(action);
  }
  return row;
}

function claimCell(tier, entry) {
  const cell = element("td");
  if (tier === "unregistered") {
    cell.textContent = "—";
    return cell;
  }
  const description = tier === "lease" ? entry.purpose : entry.service;
  const secondary = tier === "lease" ? entry.holder : entry.container;
  cell.append(element("bdi", `${entry.project} · ${description}`));
  if (secondary) cell.append(element("span", secondary, "bind"));
  return cell;
}

function ownerCell(listeners) {
  const cell = element("td");
  const owners = new Map();
  for (const listener of listeners) {
    for (const owner of listener.owners) {
      if (owner.name || !owners.has(owner.pid)) owners.set(owner.pid, owner.name);
    }
  }
  for (const [pid, name] of owners) {
    const owner = element("span", undefined, "owner");
    owner.append(element("bdi", name || "Unknown process"), element("span", ` · PID ${pid}`, "pid numeric"));
    cell.append(owner);
  }
  if (!owners.size) cell.textContent = "—";
  return cell;
}

function expiryCell(expiresAt, now) {
  const cell = element("td", undefined, "expiry numeric");
  if (!expiresAt) {
    cell.textContent = "—";
    return cell;
  }
  // Display needs only milliseconds. Lease identities retain the full timestamp.
  const date = Date.parse(expiresAt.replace(/(\.\d{3})\d+/, "$1"));
  const seconds = (date - now) / 1_000;
  const [unit, size] = RELATIVE_UNITS.find(([, secondsPerUnit]) =>
    Math.abs(seconds) >= secondsPerUnit) || RELATIVE_UNITS.at(-1);
  const rounded = seconds > 0 ? Math.ceil(seconds / size) : Math.floor(seconds / size);
  const time = element("time", Number.isFinite(rounded) ? relativeTime.format(rounded, unit) : expiresAt);
  time.dateTime = expiresAt;
  time.title = expiresAt;
  cell.append(time);
  return cell;
}

function restoreFocus(opener) {
  if (opener.isConnected) {
    opener.focus({ preventScroll: true });
    return;
  }
  const replacement = [...document.querySelectorAll("[data-release]")].find(
    button => button.dataset.release === opener.dataset.release,
  );
  (replacement || leasesHeading).focus({ preventScroll: true });
}

function openDialog(opener, title, message) {
  cancelRefresh();
  actionResult.textContent = "";
  confirmation = { opener, action: null, preview: null, running: false };
  dialogTitle.textContent = title;
  dialogMessage.textContent = message;
  dialogLeases.replaceChildren();
  dialogLeases.hidden = true;
  dialogSubmit.hidden = true;
  dialogSubmit.disabled = true;
  dialogCancel.disabled = false;
  dialogCancel.textContent = "Cancel";
  dialog.showModal();
  return confirmation;
}

function closeDialog() {
  const { opener, preview } = confirmation;
  preview?.abort();
  confirmation = null;
  dialog.close();
  restoreFocus(opener);
}

function offerAction(label, workingMessage, execute, closeOnSuccess = false) {
  confirmation.action = { workingMessage, execute, closeOnSuccess };
  dialogSubmit.textContent = label;
  dialogSubmit.disabled = false;
  dialogSubmit.hidden = false;
}

function showResult(message) {
  dialogMessage.textContent = message;
  dialogCancel.textContent = "Close";
}

async function askToSweep() {
  const current = openDialog(sweepButton, "Sweep leases", "Checking for reclaimable leases…");
  current.preview = new AbortController();
  try {
    const result = await sweep(true, current.preview);
    if (confirmation !== current) return;
    dialogMessage.textContent = `${sweepCounts(result, "Would remove")}. The sweep checks again when you confirm.`;
    for (const row of result.removed) {
      dialogLeases.append(element("li", describeLease(row)));
    }
    dialogLeases.hidden = result.removed.length === 0;
    offerAction("Run sweep", "Running sweep…", async () => {
      const result = await sweep(false);
      removeLeases(result.removed);
      return `${sweepCounts(result, "Removed")}.`;
    });
  } catch (error) {
    if (confirmation === current) {
      showResult(error.status === 401 ? error.message : `Could not preview the sweep. ${error.message}`);
    }
  } finally {
    current.preview = null;
  }
}

function sweep(dryRun, controller) {
  return requestJson("/api/v1/sweep", {
    method: "POST",
    headers: { "Content-Type": "application/json", "X-Troll-Token": token },
    body: JSON.stringify({ dry_run: dryRun }),
  }, controller);
}

function sweepCounts(result, removedLabel) {
  const count = result.removed.length;
  const leases = count === 1 ? "lease" : "leases";
  return `${removedLabel} ${count} ${leases} · ${result.kept_overdue.length} overdue kept · ${result.kept_unknown.length} unknown kept`;
}

function describeLease(row) {
  return `Port ${row.port} · ${row.project} · ${row.purpose}`;
}

function askToRelease(row, button) {
  openDialog(button, "Release lease", describeLease(row));
  offerAction("Release lease", "Releasing lease…", async () => {
    const path = `/api/v1/leases/${row.port}?leased_at=${encodeURIComponent(row.leased_at)}`;
    await requestJson(path, { method: "DELETE", headers: { "X-Troll-Token": token } });
    removeLeases([row]);
    return `Released the lease on port ${row.port}.`;
  }, true);
}

function removeLeases(removed) {
  if (!snapshot || !removed.length) return;
  const keys = new Set(removed.map(row => rowKey("lease", row)));
  const keep = row => !keys.has(rowKey("lease", row));
  const { ports, drift } = snapshot;
  ports.leases = ports.leases.filter(keep);
  for (const bucket of ["claimed_silent", "leases_expiring"]) {
    const remaining = drift[bucket].filter(row => row.tier === "permanent" || keep(row));
    drift.counts[bucket] -= drift[bucket].length - remaining.length;
    drift[bucket] = remaining;
  }
  render();
}

async function runAction() {
  const current = confirmation;
  const { action } = current;
  current.running = true;
  dialogMessage.textContent = action.workingMessage;
  dialogMessage.focus();
  dialogLeases.hidden = true;
  dialogSubmit.disabled = true;
  dialogSubmit.hidden = true;
  dialogCancel.disabled = true;
  try {
    const message = await action.execute();
    if (action.closeOnSuccess) {
      closeDialog();
      actionResult.textContent = message;
    } else {
      showResult(message);
    }
  } catch (error) {
    if (action.closeOnSuccess && error.status === 409 && error.kind === "Changed") {
      showResult("The lease changed. Review the refreshed row before releasing it.");
    } else {
      showResult(error.message);
    }
  } finally {
    current.running = false;
    dialogCancel.disabled = false;
    if (confirmation === current) dialogCancel.focus();
    // Reconcile with the registry even if the server committed before an error.
    void refresh(true);
  }
}

for (const button of kindButtons) {
  button.addEventListener("click", () => {
    kindFilter = button.dataset.kind;
    render();
  });
}
for (const button of driftButtons) {
  button.addEventListener("click", () => {
    driftFilter = driftFilter === button.dataset.drift ? null : button.dataset.drift;
    render();
  });
}
refreshToggle.addEventListener("click", () => {
  autoPaused = !autoPaused;
  refreshToggle.textContent = autoPaused ? "Resume refresh" : "Pause refresh";
  if (autoPaused) cancelRefresh();
  else void refresh();
});
document.addEventListener("visibilitychange", () => {
  if (document.hidden && !confirmation) cancelRefresh();
  else void refresh();
});
sweepButton.addEventListener("click", askToSweep);
dialogSubmit.addEventListener("click", runAction);
dialogCancel.addEventListener("click", closeDialog);
dialog.addEventListener("cancel", event => {
  event.preventDefault();
  if (!confirmation.running) closeDialog();
});

refreshToggle.disabled = false;
sweepButton.disabled = false;
setInterval(() => void refresh(), REFRESH_INTERVAL_MS);
void refresh();
