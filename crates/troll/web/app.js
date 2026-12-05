"use strict";

const REFRESH_INTERVAL_MS = 5_000;
const REQUEST_TIMEOUT_MS = 10_000;
const MAX_PORT = 65_535;
const MAX_PID = 4_294_967_295;
const DURATION_UNITS = new Map([["d", 86_400], ["h", 3_600], ["m", 60], ["s", 1]]);
const MAX_DURATION_SECONDS = 9_223_372_036_854_775_807n;
const WEB_PATH = /^\/[A-Za-z0-9._~/-]{0,127}$/;
const LABEL_PATTERN = "(?!\\.{1,2}$)[a-z0-9._\\-]{1,64}";
const COMPONENT_PATTERN = "[a-z0-9\\-]{1,32}";
const CONTAINER_PATTERN = "[a-zA-Z0-9][a-zA-Z0-9_.\\-]{0,127}";
const ACCESS_MESSAGE = "Page access token unavailable. Reload the console.";
const API_ROOT = "/api/v1";
const PORTS_URL = "/api/v1/ports";
const DRIFT_URL = "/api/v1/drift";
const DRIFT_INK = { leases_expiring: "expire-ink", zone_conflicts: "conflict-ink" };
const APPS_URL = "/api/v1/apps";
const ZONES_URL = "/api/v1/zones";
const SWEEP_URL = "/api/v1/sweep";
const HEADINGS = {
  "app-groups": "apps-heading",
  "single-claim-rows": "services-heading",
  "lease-rows": "leases-heading",
  "unregistered-rows": "unregistered-heading",
  "zone-rows": "zones-heading",
};

const THEME_KEY = "troll.console.theme";
const THEMES = new Set(["slate", "graphite", "harbor", "daylight", "meridian", "parchment"]);

function applyTheme(value) {
  const theme = THEMES.has(value) ? value : "system";
  if (theme === "system") document.documentElement.removeAttribute("data-theme");
  else document.documentElement.dataset.theme = theme;
  return theme;
}

function readTheme() {
  try {
    return applyTheme(localStorage.getItem(THEME_KEY));
  } catch (_) {
    return applyTheme("system");
  }
}

function saveTheme(value) {
  const theme = applyTheme(value);
  try {
    if (theme === "system") localStorage.removeItem(THEME_KEY);
    else localStorage.setItem(THEME_KEY, theme);
  } catch (_) {
    // The selection still applies in this page when storage is unavailable.
  }
  return theme;
}

const byId = id => document.getElementById(id);
const token = document.querySelector('meta[name="troll-token"]')?.content;
const refreshToggle = byId("refresh-toggle");
const kindSelect = byId("kind-filter");
const listenerSelect = byId("listener-filter");
const driftButtons = document.querySelectorAll("#drift-filters [data-drift]");
const registryRows = byId("registry-rows");
const dialog = byId("action-dialog");
const form = byId("action-form");
const fields = byId("dialog-fields");
const dialogCancel = byId("dialog-cancel");
const dialogSubmit = byId("dialog-submit");
const dialogReview = byId("dialog-review");
const dialogRecover = byId("dialog-recover");
const dialogUseCurrent = byId("dialog-use-current");
const relativeTime = new Intl.RelativeTimeFormat(undefined, { numeric: "always" });
const localTime = new Intl.DateTimeFormat(undefined, { timeStyle: "medium" });

let snapshot = null;
let refreshRequest = null;
let stale = false;
let paused = false;
let driftFilter = null;
let tokenRejected = null;
let active = null;

function element(tag, content, className) {
  const node = document.createElement(tag);
  setContent(node, content);
  if (className) node.className = className;
  return node;
}

function setContent(node, content) {
  if (Array.isArray(content)) node.replaceChildren(...content);
  else if (content !== undefined) node.textContent = content;
}

function isolatedText(value) {
  const node = element("bdi", value, "isolated-text");
  node.dir = "auto";
  return node;
}

function isolatedNames(names) {
  return names.flatMap((name, index) => index ? [", ", isolatedText(name)] : [isolatedText(name)]);
}

function setText(node, message) {
  if (node.textContent !== message) node.textContent = message;
}

function showMessage(id, message) {
  const node = byId(id);
  setText(node, message);
  node.hidden = !message;
}

function button(label, handle, { className = "button", name, key } = {}) {
  const node = element("button", label, className);
  node.type = "button";
  if (name) node.ariaLabel = name;
  if (key) node.dataset.focusKey = key;
  node.addEventListener("click", handle);
  return node;
}

function endpoint(collection, ...segments) {
  const encoded = segments.map(segment => encodeURIComponent(segment));
  if (encoded.some(segment => segment === "." || segment === "..")) {
    throw new Error("The entry name is a reserved URL path segment.");
  }
  return [API_ROOT, collection, ...encoded].join("/");
}

function withQuery(path, values) {
  return path + "?" + new URLSearchParams(values);
}

class ApiError extends Error {
  constructor(status, problem) {
    super(typeof problem?.message === "string" ? problem.message : `HTTP ${status}`);
    this.status = status;
    this.kind = problem?.kind;
  }
}

async function requestJson(path, { method = "GET", tag, body, signal } = {}) {
  const controller = new AbortController();
  const abort = () => controller.abort(signal.reason);
  if (signal?.aborted) abort();
  else signal?.addEventListener("abort", abort, { once: true });
  const timeout = setTimeout(() => {
    controller.abort(new DOMException("Request timed out.", "TimeoutError"));
  }, REQUEST_TIMEOUT_MS);

  const headers = {};
  if (method !== "GET") {
    if (!canWrite()) {
      clearTimeout(timeout);
      signal?.removeEventListener("abort", abort);
      throw new Error(ACCESS_MESSAGE);
    }
    headers["X-Troll-Token"] = token;
  }
  if (tag !== undefined) headers["If-Match"] = tag;
  if (body !== undefined) headers["Content-Type"] = "application/json";

  try {
    const response = await fetch(path, {
      method, headers, signal: controller.signal,
      body: body === undefined ? undefined : JSON.stringify(body),
      mode: "same-origin", redirect: "error", cache: "no-store",
      // Keep the Referer empty while allowing the browser to send Origin on writes.
      referrer: "", referrerPolicy: "same-origin",
    });
    if (!response.ok) {
      const json = await response.json().catch(() => null);
      const error = new ApiError(response.status, json?.error);
      if (response.status === 401 && method !== "GET") {
        tokenRejected = error.message;
        renderAccess();
      }
      throw error;
    }
    return await response.json();
  } finally {
    signal?.removeEventListener("abort", abort);
    clearTimeout(timeout);
  }
}

function canWrite() {
  return Boolean(token) && tokenRejected === null;
}

function renderAccess() {
  byId("access-warning").hidden = canWrite();
  setText(byId("access-message"), canWrite() ? "" : ACCESS_MESSAGE);
  // The dialog announces the refusal while it is open.
  setText(byId("rejected-token-message"), active ? "" : (tokenRejected ?? ""));
  byId("dialog-access").hidden = canWrite();
  for (const node of document.querySelectorAll("[data-write]")) {
    node.disabled = !canWrite() || !snapshot;
  }
  updateDialogControls();
}

function refresh({ fresh = false, automatic = false, forAction = false } = {}) {
  // A read an action is waiting on must settle even if the user refreshes again.
  if (refreshRequest && (!fresh || refreshRequest.forAction)) {
    if (forAction) refreshRequest.forAction = true;
    return refreshRequest.promise;
  }
  refreshRequest?.controller.abort();
  const controller = new AbortController();
  const request = { controller, automatic, forAction };
  refreshRequest = request;
  request.promise = loadRegistry(request);
  return request.promise;
}

async function loadRegistry(request) {
  const { controller } = request;
  const options = { signal: controller.signal };
  byId("retry-refresh").disabled = true;
  try {
    const [ports, drift, apps, zones] = await Promise.all([
      requestJson(PORTS_URL, options), requestJson(DRIFT_URL, options),
      requestJson(APPS_URL, options), requestJson(ZONES_URL, options),
    ]);
    if (request !== refreshRequest) return null;

    snapshot = registrySnapshot(ports, drift, apps, zones);
    stale = false;
    registryRows.classList.remove("stale");
    byId("fetch-error").hidden = true;
    setText(byId("fetch-error-message"), "");
    const skipped = Math.max(ports.skipped_rows, drift.skipped_rows);
    showMessage("scan-warning", ports.complete && drift.complete ? "" :
      `Listener scan incomplete: up to ${skipped} ${skipped === 1 ? "row" : "rows"} per scan could not be read. Ports or owners may be missing.`);
    const now = new Date();
    const lastRefresh = byId("last-refresh");
    lastRefresh.dateTime = now.toISOString();
    lastRefresh.textContent = localTime.format(now);

    renderRegistry(now.getTime());
    updateOpenScope();
    return true;
  } catch (error) {
    if (request !== refreshRequest) return null;
    stale = true;
    registryRows.classList.add("stale");
    byId("fetch-error").hidden = false;
    let message = "Could not refresh the registry.";
    const detail = error.message.trim();
    if (detail) message += ` ${detail}${/[\p{Sentence_Terminal}…]$/u.test(detail) ? "" : "."}`;
    if (snapshot) message += " Showing stale data from the last successful refresh.";
    setText(byId("fetch-error-message"), message);
    return false;
  } finally {
    controller.abort();
    if (request === refreshRequest) {
      refreshRequest = null;
      byId("loading-status").hidden = true;
      byId("retry-refresh").disabled = false;
    }
  }
}

function refreshIfRunning() {
  if (!paused && !document.hidden) void refresh({ automatic: true });
}

function rowKey(tier, row) {
  if (tier === "unregistered") return JSON.stringify([tier, row.id]);
  return JSON.stringify([tier, row.port, row.bind, row.leased_at ?? null]);
}

function driftKey(tier, row) {
  // The separate scans can see different sockets listening on the same endpoint.
  if (tier === "unregistered") return JSON.stringify([tier, row.port, row.bind]);
  return rowKey(tier, row);
}

function rowId(tier, row) {
  if (tier === "unregistered") return `unregistered-socket-${row.id}`;
  const bind = String(row.bind).replaceAll(":", "_").replaceAll(".", "-");
  const suffix = tier === "lease" ? `-${row.leased_at}` : "";
  return `${tier}-port-${row.port}-${bind}${suffix}`;
}

function zoneId(zone) {
  return `zone-row-${zone.label}`;
}

function groupBy(rows, field) {
  const groups = new Map();
  for (const row of rows) {
    const key = row[field];
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(row);
  }
  return groups;
}

function sortPorts(rows) {
  return rows.sort((a, b) => a.port - b.port || a.bind.localeCompare(b.bind));
}

function projectMembership(permanent, apps) {
  const unmatched = new Map(permanent.map(row => [rowKey("permanent", row), row]));
  const projects = new Map();
  for (const { app, entries } of apps) {
    const members = [];
    for (const entry of entries) {
      const key = rowKey("permanent", entry);
      const observed = unmatched.get(key);
      if (observed?.project !== app) continue;
      members.push(observed);
      unmatched.delete(key);
    }
    if (members.length) projects.set(app, sortPorts(members));
  }
  // Registry writes between the reads can introduce a row before the
  // membership response includes it. Keep the allocation from /ports visible.
  for (const [project, rows] of groupBy(unmatched.values(), "project")) {
    projects.set(project, sortPorts([...(projects.get(project) ?? []), ...rows]));
  }
  return projects;
}

function allocationKey(tier, row) {
  return JSON.stringify([tier, row.port, row.project]);
}

function zoneConflicts(zones, permanent, leases) {
  const enabled = new Map(zones.zones.filter(zone => zone.enabled).map(zone => [zone.label, zone]));
  const labelsByAllocation = new Map();
  for (const conflict of zones.conflicts) {
    if (!enabled.has(conflict.label)) continue;
    const key = allocationKey(conflict.tier, conflict);
    if (!labelsByAllocation.has(key)) labelsByAllocation.set(key, new Set());
    labelsByAllocation.get(key).add(conflict.label);
  }
  const conflictsByZone = new Map();
  const zonesByRow = new Map();
  // Conflict replies identify the tier, port and project. Join to the
  // allocation rows for each bind and for the link targets.
  for (const [tier, rows] of [["permanent", permanent], ["lease", leases]]) {
    for (const row of rows) {
      const labels = labelsByAllocation.get(allocationKey(tier, row));
      if (!labels) continue;
      zonesByRow.set(rowKey(tier, row), [...labels].map(label => enabled.get(label)));
      for (const label of labels) {
        if (!conflictsByZone.has(label)) conflictsByZone.set(label, []);
        conflictsByZone.get(label).push({ tier, row });
      }
    }
  }
  return { conflictsByZone, zonesByRow };
}

function registrySnapshot(ports, drift, apps, zones) {
  const permanent = sortPorts([...ports.apps, ...ports.services]);
  const projects = projectMembership(permanent, apps.apps);
  const appGroups = [...projects.values()].filter(rows => rows.length > 1 || rows[0].component);
  const singles = permanent.filter(row => projects.get(row.project).length === 1 && !row.component);
  const stacks = groupBy(ports.leases.filter(row => row.group), "group");
  const conflicts = zoneConflicts(zones, permanent, ports.leases);
  const appDetails = new Map(apps.apps.map(app => [app.app, app]));
  return { ports, drift, zones: zones.zones, permanent, projects, appGroups, appDetails, singles, stacks, ...conflicts };
}

function matchingRows(now) {
  const { drift, permanent, ports } = snapshot;
  const kind = kindSelect.value;
  const listener = listenerSelect.value;
  let keys;
  if (driftFilter === "listening_unclaimed") {
    keys = drift.listening_unclaimed.map(row => driftKey("unregistered", row));
  } else if (driftFilter === "claimed_silent") {
    keys = drift.claimed_silent.map(row => driftKey(row.tier, row));
  } else if (driftFilter === "leases_expiring") {
    keys = drift.leases_expiring.map(row => driftKey("lease", row));
  } else if (driftFilter === "zone_conflicts") {
    const conflicted = new Set(drift.zone_conflicts.map(conflict =>
      allocationKey(conflict.tier, conflict)));
    keys = [
      ...permanent.filter(row => conflicted.has(allocationKey("permanent", row)))
        .map(row => driftKey("permanent", row)),
      ...ports.leases.filter(row => conflicted.has(allocationKey("lease", row)))
        .map(row => driftKey("lease", row)),
    ];
  }
  const driftKeys = keys && new Set(keys);
  return {
    now,
    filtered: Boolean(driftKeys) || kind !== "all" || listener !== "all",
    matches(tier, row) {
      const state = tier === "unregistered" ? "listening" :
        (row.status === "listening" || row.status === "silent" ? row.status : "unknown");
      return (!driftKeys || driftKeys.has(driftKey(tier, row))) &&
        (listener === "all" || listener === state) &&
        (kind === "all" || listenerKinds(tier === "unregistered" ? [row] : row.listeners).includes(kind));
    },
  };
}

function listenerKinds(listeners) {
  return listeners.length ? [...new Set(listeners.map(listener => listener.kind))] : ["unknown"];
}

function captureRowFocus(node) {
  if (!registryRows.contains(node)) return null;
  const section = node.closest("section");
  return { node, key: node.dataset.focusKey, heading: section?.getAttribute("aria-labelledby") };
}

function restoreFocus(target) {
  if (!target) return;
  const replacement = target.key && [...registryRows.querySelectorAll("[data-focus-key]")]
    .find(node => node.dataset.focusKey === target.key);
  const next = target.node.isConnected ? target.node : replacement;
  if (next && !next.disabled) {
    next.focus({ preventScroll: true });
  } else if (target.heading) {
    byId(target.heading).focus({ preventScroll: true });
  }
}

function renderRegistry(now = Date.now()) {
  for (const node of driftButtons) {
    const key = node.dataset.drift;
    node.setAttribute("aria-pressed", String(driftFilter === key));
    const count = node.querySelector("[data-count]");
    setText(count, snapshot ? String(snapshot.drift.counts[key]) : "—");
    const ink = DRIFT_INK[key];
    if (ink) count.classList.toggle(ink, Boolean(snapshot && snapshot.drift.counts[key] > 0));
    node.disabled = !snapshot;
  }
  if (!snapshot) return;

  const focused = captureRowFocus(document.activeElement);
  const match = matchingRows(now);
  const { appGroups, singles, stacks, ports, zones } = snapshot;
  const apps = appGroups.filter(rows => rows.some(row => match.matches("permanent", row)))
    .map(rows => appPanel(rows, match));
  const singleEntries = singles.filter(row => match.matches("permanent", row))
    .map(row => permanentEntry(row, false, match));
  const leasePanels = [...stacks.values()]
    .filter(rows => rows.some(row => match.matches("lease", row)))
    .map(rows => stackPanel(rows, match));
  const soloLeases = ports.leases.filter(row => !row.group && match.matches("lease", row))
    .map(row => leaseEntry(row, false, match));
  if (soloLeases.length) leasePanels.push(entryList(soloLeases));
  const unregistered = ports.unregistered.filter(row => match.matches("unregistered", row)).map(listenerEntry);
  const zoneEntries = zones.filter(zone => !match.filtered || (snapshot.conflictsByZone.get(zone.label) ?? [])
    .some(({ tier, row }) => match.matches(tier, row))).map(zoneEntry);

  panels("app-groups", apps, match, "No apps. Reserve an app to allocate its component ports.");
  panels("single-claim-rows", singleEntries.length ? [entryList(singleEntries)] : [], match,
    "No single claims. Claim a port to register it.");
  panels("lease-rows", leasePanels, match, "No leases. Take a lease or stack to reserve temporary ports.");
  panels("unregistered-rows", unregistered.length ? [entryList(unregistered)] : [], match,
    "No unregistered listeners.");
  panels("zone-rows", zoneEntries.length ? [entryList(zoneEntries)] : [], match,
    "No red zones. Add a zone to block allocation in its ranges.");

  renderAccess();
  if (!active) restoreFocus(focused);
}

function panels(id, children, match, empty) {
  const message = match.filtered ? "No matching entries." : empty;
  byId(id).replaceChildren(...(children.length ? children : [element("p", message, "panel empty")]));
}

// Cards and List are two layouts of these nodes. The density control changes
// one class on #registry-rows and never rebuilds an entry.
function entryList(entries) {
  return element("div", entries, "entries");
}

function entry(id, { label, port, name, notes, facts, actions, matched = false }) {
  const node = element("article", undefined, matched ? "entry match" : "entry");
  node.id = id;
  node.tabIndex = -1;
  node.ariaLabel = label;
  const title = element("div", undefined, "entry-title");
  title.append(element("p", name, "entry-name"), element("p", notes, "entry-notes"));
  node.append(element("div", port, "entry-port"), title, element("div", facts, "entry-facts"),
    element("div", actions, "entry-actions"));
  return node;
}

function note(content) {
  return element("span", content, "row-note");
}

function groupPanel(title, details, actions, entries, id, level) {
  const panel = element("article", undefined, "group");
  const header = element("header", undefined, "group-head");
  const heading = element(level, [isolatedText(title)]);
  heading.id = id;
  panel.ariaLabel = title;
  const identity = element("div", undefined, "group-title");
  identity.append(heading, element("span", details, "small"));
  const controls = element("div", undefined, "actions");
  controls.append(...actions);
  header.append(identity, controls);
  panel.append(header, entryList(entries));
  return panel;
}

function appPanel(rows, match) {
  const { project } = rows[0];
  const id = `app-group-${project}`;
  const listening = rows.filter(row => row.status === "listening").length;
  const count = rows.length === 1 ? "1 port" : `${rows.length} ports`;
  return groupPanel(project, `${count} · ${listening} listening`, [
    writeButton("Add components", `Add components to ${project}`, `add-${id}`, openAppAllocation, project,
      { icon: "add" }),
    writeButton("Release app", `Release app ${project}`, `release-${id}`, openAppRelease, project,
      { icon: "release", danger: true }),
  ], rows.map(row => permanentEntry(row, true, match)), id, "h4");
}

function stackPanel(rows, match) {
  const { project, group } = rows[0];
  const id = `stack-group-${group}`;
  return groupPanel(project, [isolatedText(group)], [
    writeButton("Renew stack", `Renew stack ${group}`, `renew-${id}`, openStackRenew, group, { icon: "renew" }),
    writeButton("Release stack", `Release stack ${group}`, `release-${id}`, openStackRelease, group,
      { icon: "release", danger: true }),
  ], rows.map(row => leaseEntry(row, true, match)), id, "h3");
}

const SVG_NAMESPACE = "http://www.w3.org/2000/svg";
const CIRCLE = "M13.6 8A5.6 5.6 0 1 1 2.4 8A5.6 5.6 0 1 1 13.6 8";
// Fixed icon geometry. Registry text never reaches an SVG attribute.
const ICONS = new Map([
  ["open", ["M9.3 2.7h4v4", "M13.3 2.7 7.6 8.4",
    "M11.4 9.8v2.9a1.1 1.1 0 0 1-1.1 1.1H3.4a1.1 1.1 0 0 1-1.1-1.1V5.8a1.1 1.1 0 0 1 1.1-1.1h2.9"]],
  ["edit", ["M10.6 2.9l2.5 2.5L6 12.5l-3.1.6.6-3.1z", "M9.2 4.3l2.5 2.5"]],
  ["renew", ["M8 4.6V8l2.6 1.6", "M2.6 8a5.4 5.4 0 1 0 1.7-3.9", "M2.4 2.6V5h2.4"]],
  ["release", [CIRCLE, "M5.4 8h5.2"]],
  ["add", ["M8 3.2v9.6", "M3.2 8h9.6"]],
  ["claim", ["M4 13.6V2.6", "M4 3h7.6L10 5.7l1.6 2.7H4"]],
  ["enable", [CIRCLE, "M5.4 8.2 7.2 10l3.4-3.6"]],
  ["disable", [CIRCLE, "M4 12 12 4"]],
  ["remove", ["M3 4.5h10", "M6.2 4.5V3h3.6v1.5", "M4.5 4.5l.7 8.5h5.6l.7-8.5"]],
  ["cards", ["M2.3 2.3h5v5h-5z", "M8.7 2.3h5v5h-5z", "M2.3 8.7h5v5h-5z", "M8.7 8.7h5v5h-5z"]],
  ["list", ["M2.6 4h10.8", "M2.6 8h10.8", "M2.6 12h10.8"]],
]);

function icon(name) {
  const svg = document.createElementNS(SVG_NAMESPACE, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("focusable", "false");
  svg.setAttribute("class", "icon");
  for (const geometry of ICONS.get(name)) {
    const path = document.createElementNS(SVG_NAMESPACE, "path");
    path.setAttribute("d", geometry);
    svg.append(path);
  }
  return svg;
}

function iconLabel(glyph, label) {
  return [icon(glyph), element("span", label, "action-label")];
}

function writeButton(label, name, key, open, target, { icon: glyph, danger = false, primary = false } = {}) {
  const classes = ["button", "icon-action"];
  if (danger) classes.push("danger");
  if (primary) classes.push("primary");
  const node = button(iconLabel(glyph, label), () => startAction(node, open, target), {
    name, key, className: classes.join(" "),
  });
  node.dataset.write = "";
  return node;
}

function portBlock(row) {
  return [element("span", row.port, "chip port"), element("code", row.bind, "bind")];
}

function pill(label, style) {
  return element("span", label, `state ${style}`);
}

function listenerFacts(tier, row) {
  const status = element("div", undefined, "state-line");
  if (row.status === "listening") status.append(pill("Listening", "live"));
  else if (row.status === "silent") status.append(pill("Silent", "quiet"));
  else status.append(pill("Listener unknown", "quiet"));

  const zones = snapshot.zonesByRow.get(rowKey(tier, row)) ?? [];
  if (zones.length) status.append(pill("Zone conflict", "conflict"));
  return [
    status, ...ownerNotes(row.listeners),
    ...zones.map(zone => jumpLink([isolatedText(zone.label)], zoneId(zone), rowId(tier, row), "row-note")),
  ];
}

function ownerNotes(listeners) {
  const owners = new Map();
  for (const listener of listeners) {
    for (const owner of listener.owners) {
      if (owner.name || !owners.has(owner.pid)) owners.set(owner.pid, owner.name);
    }
  }
  return [...owners].map(([pid, name]) => note([isolatedText(name || "Unknown process"), ` · PID ${pid}`]));
}

function claimLink(entry) {
  if (!entry.web || !Number.isInteger(entry.port) || entry.port < 1 || entry.port > MAX_PORT) return null;
  const { scheme = "http", path = "/" } = entry.web;
  if ((scheme !== "http" && scheme !== "https") || typeof path !== "string" ||
      path.length > 128 || !WEB_PATH.test(path) || /\s/.test(path)) return null;
  let host;
  if (entry.bind === "127.0.0.1" || entry.bind === "0.0.0.0") host = "127.0.0.1";
  else if (entry.bind === "::1" || entry.bind === "::") host = "[::1]";
  else return null;
  return scheme + "://" + host + ":" + entry.port + path;
}

function openLink(row, href) {
  const name = row.component || row.project;
  const link = element("a", iconLabel("open", "Open"), "button icon-action open-link");
  link.href = href;
  link.target = "_blank";
  link.rel = "noopener noreferrer";
  link.dataset.focusKey = `web-${rowId("permanent", row)}`;
  link.ariaLabel = `Open ${name} on port ${row.port} (opens in a new tab)`;
  return link;
}

function permanentDetails(row, href) {
  const details = [];
  if (href) details.push(element("code", href, "link-target"));
  if (row.used_by?.length) details.push(note(["Used by ", ...isolatedNames(row.used_by)]));
  if (row.container) details.push(note(["Container ", isolatedText(row.container)]));
  return details;
}

function matchNotes(notes, matched) {
  if (matched) notes.push(element("span", "Matches filter", "row-note match-note"));
  return notes;
}

function permanentEntry(row, grouped, match) {
  const id = rowId("permanent", row);
  const role = row.role === "service" ? "Service" : "App";
  const name = grouped ? (row.component || row.service) : row.project;
  const description = !grouped || row.component ? [isolatedText(row.service), ` · ${role}`] : role;
  const matched = grouped && match.filtered && match.matches("permanent", row);
  const notes = matchNotes([note(description), note(["Claimed by ", isolatedText(row.claimed_by)])], matched);

  const target = row.component ? `${row.project} component ${row.component} on port ${row.port}` :
    `${row.project} on port ${row.port}`;
  const href = claimLink(row);
  const actions = href ? [openLink(row, href)] : [];
  if (!grouped) {
    actions.push(writeButton("Add components", `Add components to ${row.project}`, `add-${id}`,
      openAppAllocation, row.project, { icon: "add" }));
  }
  actions.push(
    writeButton("Edit", `Edit ${target}`, `edit-${id}`, openClaimEdit, row, { icon: "edit" }),
    writeButton(row.component ? "Remove" : "Release", row.component ? `Remove component ${target}` : `Release ${target}`,
      `release-${id}`, openClaimRelease, row, { icon: "release", danger: true }),
  );
  return entry(id, {
    label: `${name} on port ${row.port}`, port: portBlock(row), name: [isolatedText(name)], notes,
    facts: [...listenerFacts("permanent", row), ...permanentDetails(row, href)], actions, matched,
  });
}

function leaseEntry(row, grouped, match) {
  const id = rowId("lease", row);
  const holder = [isolatedText(row.holder)];
  if (row.holder_pid) holder.push(` · PID ${row.holder_pid}`);
  const matched = grouped && match.filtered && match.matches("lease", row);
  const notes = matchNotes([note([isolatedText(row.purpose)]), note(holder)], matched);
  const name = grouped ? row.component : row.project;
  const target = `lease on port ${row.port}`;
  return entry(id, {
    label: `${name} ${target}`, port: portBlock(row), name: [isolatedText(name)], notes,
    facts: [...listenerFacts("lease", row), expiryFacts(row, match.now)],
    actions: [
      writeButton("Edit", `Edit ${target}`, `edit-${id}`, openLeaseEdit, row, { icon: "edit" }),
      writeButton("Renew", `Renew ${target}`, `renew-${id}`, openLeaseRenew, row, { icon: "renew" }),
      writeButton("Release", `Release ${target}`, `release-${id}`, openLeaseRelease, row,
        { icon: "release", danger: true }),
    ],
    matched,
  });
}

const EXPIRING_WINDOW_SECONDS = 2 * DURATION_UNITS.get("h");
const WARM_WINDOW_SECONDS = 5 * DURATION_UNITS.get("m");
const RELATIVE_EXPIRY_UNITS = [
  ["day", DURATION_UNITS.get("d")], ["hour", DURATION_UNITS.get("h")],
  ["minute", DURATION_UNITS.get("m")], ["second", DURATION_UNITS.get("s")],
];

function instant(value) {
  // Date.parse reads at most millisecond precision.
  return typeof value === "string" ? Date.parse(value.replace(/(\.\d{3})\d+/, "$1")) : NaN;
}

function expiryFacts(row, now) {
  const block = element("div", undefined, "expiry");
  const expires = instant(row.expires_at);
  const seconds = (expires - now) / 1_000;
  const [unit, size] = RELATIVE_EXPIRY_UNITS.find(([, size]) => Math.abs(seconds) >= size) ??
    RELATIVE_EXPIRY_UNITS.at(-1);
  const relative = Number.isFinite(seconds) ? relativeTime.format(
    seconds < 0 ? Math.floor(seconds / size) : Math.ceil(seconds / size), unit) : "";
  // The core's lease state decides overdue and reclaimable; the local clock
  // only selects the urgency text and the meter colour.
  const settled = row.state === "overdue" || row.state === "reclaimable";
  const warm = !settled && seconds > 0 && seconds < WARM_WINDOW_SECONDS;
  const status = element("div", undefined, "state-line");
  if (row.state === "overdue") status.append(pill("Overdue", "warning"));
  else if (row.state === "reclaimable") status.append(pill("Reclaimable", "conflict"));
  else if (row.state === "unknown") status.append(pill("Lease state unknown", "quiet"));
  if (warm) status.append(pill("Expires within 5 minutes", "warning"));
  else if (!settled && row.state !== "unknown" && seconds > 0 && seconds <= EXPIRING_WINDOW_SECONDS) {
    status.append(pill("Expiring soon", "warning"));
  }
  if (status.hasChildNodes()) block.append(status);
  if (relative) block.append(element("span", relative, "relative-expiry"));

  const total = (expires - instant(row.leased_at)) / 1_000;
  if (Number.isFinite(total) && total > 0 && Number.isFinite(seconds)) {
    const meter = element("meter", undefined, warm ? "lease-meter warm" : "lease-meter");
    meter.min = 0;
    meter.max = total;
    meter.value = Math.min(Math.max(seconds, 0), total);
    meter.ariaLabel = `Time remaining on lease on port ${row.port}`;
    meter.setAttribute("aria-valuetext", relative);
    meter.textContent = `${Math.round(meter.value / total * 100)}% of the lease remains`;
    block.append(meter);
  } else {
    block.append(note("Time remaining unavailable"));
  }
  const time = element("time", row.expires_at, "row-note");
  time.dateTime = row.expires_at;
  block.append(time);
  return block;
}

const PROCESS_KINDS = new Map([["ours", "Ours"], ["system", "System"], ["third-party", "Third-party"]]);

function listenerEntry(row) {
  const id = rowId("unregistered", row);
  const owners = ownerNotes([row]);
  const names = [...new Set(row.owners.map(owner => owner.name || "Unknown process"))];
  return entry(id, {
    label: `Unregistered listener on port ${row.port}`, port: portBlock(row),
    name: names.length ? isolatedNames(names) : "Unknown process",
    notes: [note(`Process kind · ${PROCESS_KINDS.get(row.kind) ?? "Unknown"}`)],
    facts: [element("div", [pill("Listening", "live")], "state-line"), ...owners],
    actions: [writeButton("Claim", `Claim unregistered port ${row.port} on ${row.bind}`,
      `claim-${id}`, openClaimCreate, row, { icon: "claim", primary: true })],
  });
}

function jumpLink(label, id, originId, className) {
  const link = element("a", label, className);
  link.href = "#" + encodeURIComponent(id);
  link.dataset.focusKey = JSON.stringify(["jump", originId, id]);
  link.addEventListener("click", event => {
    event.preventDefault();
    if (!byId(id)) {
      driftFilter = null;
      kindSelect.value = "all";
      listenerSelect.value = "all";
      renderRegistry();
    }
    const target = byId(id);
    target?.scrollIntoView({ block: "nearest" });
    target?.focus({ preventScroll: true });
  });
  return link;
}

function zoneEntry(zone) {
  const id = zoneId(zone);
  const status = element("div", undefined, "state-line");
  status.append(zone.enabled ? pill("Enabled", "warning") : pill("Disabled", "quiet"));
  const facts = [status];
  const conflicts = snapshot.conflictsByZone.get(zone.label) ?? [];
  if (conflicts.length) {
    const list = element("ul", undefined, "zone-conflicts");
    for (const { tier, row: allocation } of conflicts) {
      const type = tier === "permanent" ? "claim" : "lease";
      const item = element("li");
      const label = [`Port ${allocation.port} · `, isolatedText(allocation.project), ` ${type}`];
      item.append(jumpLink(label, rowId(tier, allocation), id));
      list.append(item);
    }
    facts.push(list);
  } else if (zone.enabled) {
    facts.push(note("No conflicts"));
  }
  const verb = zone.enabled ? "Disable" : "Enable";
  const actions = [
    writeButton("Edit", `Edit zone ${zone.label}`, `edit-${id}`, openZoneEdit, zone, { icon: "edit" }),
    writeButton(verb, `${verb} zone ${zone.label}`, `toggle-${id}`, openZoneToggle, zone,
      { icon: zone.enabled ? "disable" : "enable", danger: zone.enabled }),
    writeButton("Remove", `Remove zone ${zone.label}`, `remove-${id}`, openZoneRemove, zone,
      { icon: "remove", danger: true }),
  ];
  if (zone.label === "." || zone.label === "..") {
    for (const action of actions) {
      delete action.dataset.write;
      action.disabled = true;
    }
    facts.push(note("Manage this zone with the command line."));
  }
  return entry(id, {
    label: `zone ${zone.label}`, port: [element("code", zone.ports.join(", "), "zone-ranges")],
    name: [isolatedText(zone.label)], notes: zone.reason ? [note([isolatedText(zone.reason)])] : [],
    facts, actions,
  });
}

const DENSITY_KEY = "troll.console.density";
const DENSITIES = new Set(["cards", "list"]);
const densityButtons = byId("density").querySelectorAll("[data-density]");

function applyDensity(value) {
  const density = DENSITIES.has(value) ? value : "cards";
  registryRows.classList.toggle("list-view", density === "list");
  for (const node of densityButtons) node.setAttribute("aria-pressed", String(node.dataset.density === density));
  return density;
}

function readDensity() {
  try {
    return applyDensity(localStorage.getItem(DENSITY_KEY));
  } catch (_) {
    return applyDensity("cards");
  }
}

function saveDensity(value) {
  const density = applyDensity(value);
  try {
    localStorage.setItem(DENSITY_KEY, density);
  } catch (_) {
    // The layout still applies in this page when storage is unavailable.
  }
  return density;
}
