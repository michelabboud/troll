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
    const menu = next.closest("details");
    if (menu && next !== menu.querySelector("summary")) menu.open = true;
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
  const openMenus = new Set([...registryRows.querySelectorAll("details[open]")].map(node => node.dataset.menu));
  const scrolls = new Map([...registryRows.querySelectorAll(".table-scroll")]
    .map(node => [node.dataset.focusKey, node.scrollLeft]));
  const match = matchingRows(now);
  const { appGroups, singles, stacks, ports, zones } = snapshot;
  const apps = appGroups.filter(rows => rows.some(row => match.matches("permanent", row)))
    .map(rows => appPanel(rows, match));
  const singleRows = singles.filter(row => match.matches("permanent", row))
    .map(row => permanentRow(row, false, match));
  const leasePanels = [...stacks.values()]
    .filter(rows => rows.some(row => match.matches("lease", row)))
    .map(rows => stackPanel(rows, match));
  const soloLeases = ports.leases.filter(row => !row.group && match.matches("lease", row))
    .map(row => leaseRow(row, false, match));
  if (soloLeases.length) leasePanels.push(table(
    "standalone-leases-table", "Standalone leases", LEASE_COLUMNS, soloLeases, true));
  const unregistered = ports.unregistered.filter(row => match.matches("unregistered", row)).map(listenerRow);
  const zoneRows = zones.filter(zone => !match.filtered || (snapshot.conflictsByZone.get(zone.label) ?? [])
    .some(({ tier, row }) => match.matches(tier, row))).map(zoneRow);

  panels("app-groups", apps, match, "No apps. Reserve an app to allocate its component ports.");
  panels("single-claim-rows", singleRows.length ? [
    table("services-table", "Services and single claims", CLAIM_COLUMNS, singleRows, true),
  ] : [], match, "No single claims. Claim a port to register it.");
  panels("lease-rows", leasePanels, match, "No leases. Take a lease or stack to reserve temporary ports.");
  panels("unregistered-rows", unregistered.length ? [
    table("unregistered-table", "Unregistered listeners", LISTENER_COLUMNS, unregistered, true),
  ] : [], match, "No unregistered listeners.");
  panels("zone-rows", zoneRows.length ? [
    table("zone-table", "Red zones", ZONE_COLUMNS, zoneRows, true),
  ] : [], match, "No red zones. Add a zone to block allocation in its ranges.");

  for (const node of registryRows.querySelectorAll("details")) {
    if (openMenus.has(node.dataset.menu)) node.open = true;
  }
  for (const node of registryRows.querySelectorAll(".table-scroll")) {
    node.scrollLeft = scrolls.get(node.dataset.focusKey) ?? 0;
  }
  renderAccess();
  if (!active) restoreFocus(focused);
}

const CLAIM_COLUMNS = ["Project", "Port / bind", "Listener", "Web page / dependencies", "Actions"];
const LEASE_COLUMNS = ["Project", "Port / bind", "Listener", "Expires", "Actions"];
const LISTENER_COLUMNS = ["Port / bind", "Process", "Kind", "Actions"];
const ZONE_COLUMNS = ["Zone", "Ports and ranges", "State / conflicts", "Actions"];

function panels(id, children, match, empty) {
  const message = match.filtered ? "No matching entries." : empty;
  byId(id).replaceChildren(...(children.length ? children : [element("p", message, "panel empty")]));
}

function table(id, label, headings, rows, standalone = false) {
  const container = element("div", undefined, standalone ? "panel table-scroll" : "table-scroll");
  container.tabIndex = 0;
  container.setAttribute("role", "region");
  container.ariaLabel = label;
  container.dataset.focusKey = id;
  const grid = element("table");
  grid.id = id;
  const headingsRow = grid.createTHead().insertRow();
  for (const heading of headings) {
    const cell = element("th", heading);
    cell.scope = "col";
    if (heading === "Actions") cell.className = "row-actions";
    headingsRow.append(cell);
  }
  grid.createTBody().append(...rows);
  container.append(grid);
  return container;
}

function groupPanel(title, details, actions, contents, id) {
  const panel = element("article", undefined, "panel");
  const header = element("header", undefined, "group-head");
  const heading = element("h3", [isolatedText(title)]);
  heading.id = id;
  panel.ariaLabel = title;
  const identity = element("div", undefined, "group-title");
  identity.append(heading, element("span", details, "small"));
  const controls = element("div", undefined, "actions");
  controls.append(...actions);
  header.append(identity, controls);
  panel.append(header, contents);
  return panel;
}

function appPanel(rows, match) {
  const { project } = rows[0];
  const id = `app-group-${project}`;
  const listening = rows.filter(row => row.status === "listening").length;
  const count = rows.length === 1 ? "1 port" : `${rows.length} ports`;
  return groupPanel(project, `${count} · ${listening} listening`, [
    writeButton("Add components", `Add components to ${project}`, `add-${id}`, openAppAllocation, project),
    writeButton("Release app", `Release app ${project}`, `release-${id}`, openAppRelease, project, true),
  ], table(`app-table-${project}`, `${project} component ports`,
    ["Component", ...CLAIM_COLUMNS.slice(1)], rows.map(row => permanentRow(row, true, match))), id);
}

function stackPanel(rows, match) {
  const { project, group } = rows[0];
  const id = `stack-group-${group}`;
  return groupPanel(project, [isolatedText(group)], [
    writeButton("Renew stack", `Renew stack ${group}`, `renew-${id}`, openStackRenew, group),
    writeButton("Release stack", `Release stack ${group}`, `release-${id}`, openStackRelease, group, true),
  ], table(`stack-table-${group}`, `${project} stack ${group} leases`,
    ["Component", ...LEASE_COLUMNS.slice(1)], rows.map(row => leaseRow(row, true, match))), id);
}

function writeButton(label, name, key, open, target, danger = false) {
  const node = button(label, () => startAction(node, open, target), {
    name, key, className: danger ? "button danger" : "button",
  });
  node.dataset.write = "";
  return node;
}

function portCell(row, header = false) {
  const cell = element(header ? "th" : "td");
  if (header) cell.scope = "row";
  cell.append(element("span", row.port, "port"), element("code", row.bind, "bind"));
  return cell;
}

function pill(label, style) {
  return element("span", label, `state ${style}`);
}

function listenerCell(tier, row) {
  const cell = element("td");
  const status = element("div", undefined, "state-line");
  if (row.status === "listening") status.append(pill("Listening", "live"));
  else if (row.status === "silent") status.append(pill("Silent", "quiet"));
  else status.append(pill("Listener unknown", "quiet"));

  const zones = snapshot.zonesByRow.get(rowKey(tier, row)) ?? [];
  if (zones.length) status.append(pill("Zone conflict", "conflict"));
  cell.append(status);
  appendOwners(cell, row.listeners);
  for (const zone of zones) {
    cell.append(jumpLink([isolatedText(zone.label)], zoneId(zone), rowId(tier, row), "row-note"));
  }
  return cell;
}

function appendOwners(cell, listeners) {
  const owners = new Map();
  for (const listener of listeners) {
    for (const owner of listener.owners) {
      if (owner.name || !owners.has(owner.pid)) owners.set(owner.pid, owner.name);
    }
  }
  for (const [pid, name] of owners) {
    const owner = element("span", undefined, "row-note");
    owner.append(isolatedText(name || "Unknown process"), ` · PID ${pid}`);
    cell.append(owner);
  }
  return owners.size;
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

function permanentDetails(row) {
  const cell = element("td");
  const href = claimLink(row);
  if (href) {
    const name = row.component || row.project;
    const link = element("a", ["Open ", isolatedText(name), " ↗"], "web-link");
    link.href = href;
    link.target = "_blank";
    link.rel = "noopener noreferrer";
    link.dataset.focusKey = `web-${rowId("permanent", row)}`;
    link.ariaLabel = `Open ${name} on port ${row.port} (opens in a new tab)`;
    cell.append(link, element("code", href, "link-target"));
  }
  if (row.used_by?.length) cell.append(element("span", ["Used by ", ...isolatedNames(row.used_by)], "row-note"));
  if (row.container) cell.append(element("span", ["Container ", isolatedText(row.container)], "row-note"));
  if (!cell.hasChildNodes()) cell.append(element("span", "—", "muted"));
  return cell;
}

function actionsCell(actions, id, name, menu) {
  const cell = element("td", undefined, "row-actions");
  if (!menu) {
    const controls = element("div", undefined, "actions");
    controls.append(...actions);
    cell.append(controls);
    return cell;
  }
  const details = element("details", undefined, "menu");
  details.dataset.menu = id;
  const summary = element("summary", "Actions ▾");
  summary.dataset.focusKey = `actions-${id}`;
  summary.ariaLabel = `Actions for ${name}`;
  const controls = element("div", undefined, "menu-items");
  controls.append(...actions);
  details.append(summary, controls);
  cell.append(details);
  return cell;
}

function markMatch(row, heading, matched) {
  if (!matched) return;
  row.classList.add("match");
  heading.append(element("span", "Matches filter", "row-note"));
}

function permanentRow(row, grouped, match) {
  const id = rowId("permanent", row);
  const tableRow = element("tr");
  tableRow.id = id;
  tableRow.tabIndex = -1;
  const heading = element("th");
  heading.scope = "row";
  const role = row.role === "service" ? "Service" : "App";
  heading.append(isolatedText(grouped ? (row.component || row.service) : row.project));
  const description = !grouped || row.component ? [isolatedText(row.service), ` · ${role}`] : role;
  heading.append(element("span", description, "row-note"),
    element("span", ["Claimed by ", isolatedText(row.claimed_by)], "row-note"));
  markMatch(tableRow, heading, grouped && match.filtered && match.matches("permanent", row));

  const target = row.component ? `${row.project} component ${row.component} on port ${row.port}` :
    `${row.project} on port ${row.port}`;
  const release = row.component ? "Remove component" : "Release port";
  const actions = [
    writeButton("Edit", `Edit ${target}`, `edit-${id}`, openClaimEdit, row),
    writeButton(release, row.component ? `Remove component ${target}` : `Release ${target}`,
      `release-${id}`, openClaimRelease, row, true),
  ];
  if (!grouped) {
    const label = element("span", ["Add components to ", isolatedText(row.project)]);
    actions.push(writeButton([label], `Add components to ${row.project}`, `add-${id}`, openAppAllocation, row.project));
  }
  tableRow.append(heading, portCell(row), listenerCell("permanent", row), permanentDetails(row),
    actionsCell(actions, id, target, grouped));
  return tableRow;
}

function leaseRow(row, grouped, match) {
  const id = rowId("lease", row);
  const tableRow = element("tr");
  tableRow.id = id;
  tableRow.tabIndex = -1;
  const heading = element("th");
  heading.scope = "row";
  const holder = [isolatedText(row.holder)];
  if (row.holder_pid) holder.push(` · PID ${row.holder_pid}`);
  heading.append(isolatedText(grouped ? row.component : row.project),
    element("span", [isolatedText(row.purpose)], "row-note"), element("span", holder, "row-note"));
  markMatch(tableRow, heading, grouped && match.filtered && match.matches("lease", row));

  const name = `lease on port ${row.port}`;
  tableRow.append(heading, portCell(row), listenerCell("lease", row), expiryCell(row, match.now),
    actionsCell([
      writeButton("Edit lease", `Edit ${name}`, `edit-${id}`, openLeaseEdit, row),
      writeButton("Renew lease", `Renew ${name}`, `renew-${id}`, openLeaseRenew, row),
      writeButton("Release lease", `Release ${name}`, `release-${id}`, openLeaseRelease, row, true),
    ], id, name, true));
  return tableRow;
}

function expiryCell(row, now) {
  const cell = element("td", undefined, "expiry");
  const expires = Date.parse(row.expires_at.replace(/(\.\d{3})\d+/, "$1"));
  const seconds = (expires - now) / 1_000;
  const [unit, size] = RELATIVE_EXPIRY_UNITS.find(([, size]) => Math.abs(seconds) >= size) ??
    RELATIVE_EXPIRY_UNITS.at(-1);
  const relative = Number.isFinite(seconds) ? relativeTime.format(
    seconds < 0 ? Math.floor(seconds / size) : Math.ceil(seconds / size), unit) : "";
  if (row.state === "overdue") cell.append(pill("Overdue", "warning"));
  else if (row.state === "reclaimable") cell.append(pill("Reclaimable", "conflict"));
  else if (row.state === "unknown") cell.append(pill("Lease state unknown", "quiet"));
  else if (seconds > 0 && seconds <= EXPIRING_WINDOW_SECONDS) cell.append(pill("Expiring soon", "warning"));
  if (relative) cell.append(element("div", relative));
  const time = element("time", row.expires_at, "row-note");
  time.dateTime = row.expires_at;
  cell.append(time);
  return cell;
}

const EXPIRING_WINDOW_SECONDS = 2 * DURATION_UNITS.get("h");
const RELATIVE_EXPIRY_UNITS = [
  ["day", DURATION_UNITS.get("d")], ["hour", DURATION_UNITS.get("h")],
  ["minute", DURATION_UNITS.get("m")], ["second", DURATION_UNITS.get("s")],
];

function listenerRow(row) {
  const id = rowId("unregistered", row);
  const tableRow = element("tr");
  tableRow.id = id;
  tableRow.tabIndex = -1;
  const owners = element("td");
  if (!appendOwners(owners, [row])) owners.textContent = "Unknown process";
  const kinds = new Map([["ours", "Ours"], ["system", "System"], ["third-party", "Third-party"]]);
  tableRow.append(portCell(row, true), owners, element("td", kinds.get(row.kind) ?? "Unknown"),
    actionsCell([writeButton("Claim port", `Claim unregistered port ${row.port} on ${row.bind}`,
      `claim-${id}`, openClaimCreate, row)], id, "", false));
  return tableRow;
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

function zoneRow(zone) {
  const id = zoneId(zone);
  const row = element("tr");
  row.id = id;
  row.tabIndex = -1;
  const title = element("th");
  title.scope = "row";
  title.append(isolatedText(zone.label));
  if (zone.reason) title.append(element("span", [isolatedText(zone.reason)], "row-note"));
  const ranges = element("td");
  ranges.append(element("code", zone.ports.join(", ")));
  const status = element("td");
  status.append(zone.enabled ? pill("Enabled", "warning") : pill("Disabled", "quiet"));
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
    status.append(list);
  } else if (zone.enabled) {
    status.append(element("span", "No conflicts", "row-note"));
  }
  const verb = zone.enabled ? "Disable" : "Enable";
  const actions = [
    writeButton("Edit", `Edit zone ${zone.label}`, `edit-${id}`, openZoneEdit, zone),
    writeButton(verb, `${verb} zone ${zone.label}`, `toggle-${id}`, openZoneToggle, zone, zone.enabled),
    writeButton("Remove", `Remove zone ${zone.label}`, `remove-${id}`, openZoneRemove, zone, true),
  ];
  const controls = actionsCell(actions, id, `zone ${zone.label}`, false);
  if (zone.label === "." || zone.label === "..") {
    for (const action of actions) {
      delete action.dataset.write;
      action.disabled = true;
    }
    controls.append(element("span", "Manage this zone with the command line.", "row-note"));
  }
  row.append(title, ranges, status, controls);
  return row;
}
