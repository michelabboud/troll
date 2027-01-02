"use strict";

class InputError extends Error {}

const AMBIGUOUS_PORT = Symbol("ambiguous port");
const SINGLE_PORT_RELEASE_EFFECT = " Anything listening on this port keeps running. Troll never stops or signals it.";
const LISTED_PORTS_RELEASE_EFFECT = " Anything listening on any of the listed ports keeps running. Troll never stops or signals it.";

function showActionResult(message, state) {
  const result = byId("action-result");
  result.className = state ? `banner ${state}` : "banner";
  result.setAttribute("role", state === "error" ? "alert" : "status");
  setContent(result, message);
}

async function startAction(opener, open, target) {
  if (active || opener.disabled || !canWrite()) return;
  const returnFocus = captureRowFocus(opener) ?? { node: opener, headings: sectionHeadings(opener) };
  try {
    if (stale && !await refresh({ forAction: true })) {
      throw new Error("Could not open this action: the registry could not be refreshed. Retry, then try again.");
    }
    if (!active && canWrite()) open(returnFocus, target);
  } catch (error) {
    showActionResult(error.message, "error");
    restoreFocus(returnFocus);
  }
}

function openAction(opener, spec) {
  const session = {
    opener, spec, base: spec.base, tag: spec.base?.tag, pending: false,
    scope: spec.scope?.(), scopeChanged: false, candidate: undefined, recover: null,
  };
  session.reviewedScope = session.scope;
  if (spec.scope && !session.scope) {
    throw new Error("The target is gone. Refresh the registry to choose another entry.");
  }
  active = session;

  renderActionTitle(session);
  setContent(byId("dialog-description"), spec.description ?? "");
  dialog.setAttribute("aria-describedby", spec.scope && !spec.description ? "dialog-scope-summary" : "dialog-description");
  showActionResult("");
  showDialogError("");
  showDialogStatus("");
  showCurrent(null);
  renderScope(session);
  renderFields(session);
  dialogSubmit.textContent = spec.submit;
  dialogSubmit.className = spec.danger ? "button danger" : "button primary";
  updateDialogControls();

  dialog.showModal();
  const initial = spec.typed ? form.elements.namedItem("confirm_name") :
    (spec.scope ? dialogCancel : fields.querySelector("input:not([readonly]), select") ?? dialogCancel);
  initial.focus();
  return session;
}

function renderActionTitle(session, target = session.scope ?? session.base) {
  const { title } = session.spec;
  if (typeof title !== "function" || target) {
    setContent(byId("dialog-title"), typeof title === "function" ? title(target) : title);
  }
}

function renderFields(session) {
  fields.replaceChildren(...(session.spec.renderFields?.(session.base) ?? []));
  if (session.spec.typed) {
    const label = ["Type ", isolatedText(session.spec.typed), " to confirm"];
    fields.append(textField("confirm_name", label, { required: true }));
  }
}

function updateDialogControls() {
  if (!active) return;
  const { spec, scopeChanged, scope, pending, candidate, recover } = active;
  // Put the decision next to the comparison, before the long editable form.
  const choices = byId("dialog-choices");
  if (candidate && !choices.hasChildNodes()) choices.append(dialogUseCurrent, dialogReview);
  if (!candidate && choices.hasChildNodes()) dialogSubmit.before(dialogUseCurrent, dialogReview);
  choices.hidden = !candidate;
  const draft = byId("dialog-draft-name");
  if (draft) draft.textContent = displayText(form.elements.namedItem("service").value) || "—";
  const typed = spec.typed && form.elements.namedItem("confirm_name")?.value;
  const awaitingReview = scopeChanged || candidate !== undefined;
  dialogCancel.disabled = pending;
  // Leave the draft's controls alone during polls and while reporting errors.
  dialogSubmit.hidden = !spec.submit;
  dialogSubmit.disabled = pending || !canWrite() || Boolean(recover) || awaitingReview ||
    Boolean(scope && spec.blocked?.(scope)) ||
    (spec.typed ? typed !== spec.typed : false);
  dialogRecover.hidden = !recover;
  dialogRecover.disabled = pending || !canWrite();
  dialogUseCurrent.hidden = !candidate || !spec.renderFields || Boolean(spec.scope);
  dialogUseCurrent.disabled = pending || !canWrite();
  dialogReview.hidden = !(candidate || (scopeChanged && scope && candidate === undefined));
  dialogReview.disabled = pending || !canWrite() || Boolean(recover);
  if (!dialogReview.hidden) {
    setText(dialogReview, candidate ? "Review draft on current version" : "Review updated details");
  }
}

function showDialogError(message) {
  setText(byId("dialog-error"), message);
  byId("dialog-error-box").hidden = !message;
}

function showDialogStatus(message) {
  showMessage("dialog-status", message);
}

function showCurrent(details, title = "Current values") {
  const node = byId("dialog-current");
  node.replaceChildren();
  node.hidden = !details;
  if (!details) return;
  node.append(element("strong", title));
  if (typeof details === "string") {
    node.append(element("p", details));
    return;
  }
  if (details instanceof HTMLElement) {
    node.append(details);
    return;
  }
  const list = element("dl", undefined, "pairs");
  for (const [label, value] of details) {
    const content = Array.isArray(value) ? value : [isolatedText(value ?? "—")];
    list.append(element("dt", label), element("dd", content));
  }
  node.append(list);
}

function targetGoneMessage(session) {
  return !session.spec.scope && session.spec.renderFields ? "The target is gone. Your draft is still in the form." :
    "The target is gone.";
}

function renderScope(session) {
  const node = byId("dialog-scope");
  node.replaceChildren();
  node.hidden = !session.spec.scope;
  if (!session.spec.scope) return;
  const description = session.scope ? session.spec.describeScope(session.scope) :
    { text: targetGoneMessage(session) };
  appendScope(node, description).id = "dialog-scope-summary";
  if (session.scopeChanged && session.reviewedScope && !session.spec.review) {
    const previous = element("details", undefined, "previous-scope");
    previous.append(element("summary", "Previously reviewed details"));
    appendScope(previous, session.spec.describeScope(session.reviewedScope));
    node.append(previous);
  }
}

function appendScope(node, { text, items }) {
  const summary = element("p", text);
  node.append(summary);
  if (items?.length) {
    const list = element("ul");
    for (const item of items) list.append(element("li", item));
    node.append(list);
  }
  return summary;
}

function updateOpenScope() {
  const session = active;
  if (!session?.spec.scope || session.sending) return;
  const current = session.spec.scope();
  if (JSON.stringify(current) === JSON.stringify(session.scope)) return;
  session.scope = current;
  session.scopeChanged = true;
  renderActionTitle(session);
  renderScope(session);
  renderScopeChanges(session);
  showDialogStatus(current ? "The details changed. Review the updated scope before submitting." :
    targetGoneMessage(session));
  updateDialogControls();
}

function renderScopeChanges(session) {
  if (!session.spec.scopeChanges) return;
  const changes = session.scope && session.spec.scopeChanges(session.reviewedScope, session.scope);
  showCurrent(changes?.length ? changes : null, "Changes since last review");
}

function closeAction() {
  const { opener } = active;
  active = null;
  dialog.close();
  renderAccess();
  restoreFocus(opener);
  if (locationDeferred) {
    // Back or Forward moved the address while the dialog was open. Show that
    // screen now: its fragment target takes focus, otherwise the opener's
    // identity on the new screen, otherwise the main region.
    locationDeferred = false;
    applyLocation();
    if (focusLeftScreen()) byId("console").focus({ preventScroll: true });
  }
}

function formValues(formNode) {
  return Object.fromEntries(new FormData(formNode));
}

function focusComparison() {
  const comparison = byId("dialog-current");
  comparison.focus({ preventScroll: true });
  const error = byId("dialog-error-box");
  (error.hidden ? comparison : error).scrollIntoView({ block: "start" });
}

function dismissOrReviewFocus() {
  const target = [dialogRecover, dialogReview, byId("dialog-reload"), dialogSubmit]
    .find(node => !node.hidden && !node.disabled && !node.closest("[hidden]"));
  (target ?? dialogCancel).focus({ preventScroll: true });
}

async function submitAction(event) {
  event.preventDefault();
  const session = active;
  if (!session || dialogSubmit.disabled || !session.spec.request) return;
  const { spec } = session;
  const focusBeforeSubmit = document.activeElement;
  let mutationSent = false;
  setPending(session, true);
  showDialogError("");
  showDialogStatus("");
  try {
    if ((spec.scope || stale) && !await readForAction(session)) return;
    if (session.scopeChanged) return;

    if (spec.verify && !await spec.verify(session)) return;
    if (session.scopeChanged) return;
    // A poll can fail while the sweep preview is being verified.
    if (stale && (!await readForAction(session) || session.scopeChanged)) return;
    // The preflight can take time. Read and validate the still-live draft again.
    const values = formValues(form);
    if (spec.typed && values.confirm_name !== spec.typed) return;
    if (session.scope && spec.blocked?.(session.scope)) return;
    if (!form.reportValidity()) return;
    const { path, ...options } = spec.request(values, session);
    if ((options.method === "PATCH" || spec.tagRequired) && !options.tag) {
      throw new Error("The entry tag is missing. Refresh the registry and reopen this action.");
    }
    session.attemptedValues = values;
    mutationSent = true;
    session.sending = true;
    const result = await requestJson(path, options);
    mutationSent = false;
    showDialogStatus("Action completed. Refreshing the registry…");
    await refresh({ fresh: true });
    const message = spec.result(result, options.body);
    if (spec.editFocus) session.opener.key = spec.editFocus(result);
    closeAction();
    showActionResult(message, "success");
  } catch (error) {
    if (mutationSent && error.kind === "CommittedNotDurable") {
      const notice = "The change was saved but may not be durable yet.";
      showDialogStatus(`${notice} Refreshing the registry…`);
      const refreshed = await refresh({ fresh: true });
      closeAction();
      const registryStatus = refreshed ? "The registry has been refreshed." : "The registry could not be refreshed.";
      showActionResult([isolatedText(error.message), ` ${notice} ${registryStatus}`], "error");
    } else {
      session.sending = false;
      showDialogError(error.message);
      if (mutationSent && canWrite()) await recoverFromRefusal(session, error);
    }
  } finally {
    if (active === session) {
      setPending(session, false);
      if (session.candidate) focusComparison();
      else if (!dialog.contains(document.activeElement)) {
        if (fields.contains(focusBeforeSubmit)) focusBeforeSubmit.focus({ preventScroll: true });
        else dismissOrReviewFocus();
      }
    }
  }
}

function setPending(session, pending) {
  session.pending = pending;
  form.setAttribute("aria-busy", String(pending));
  updateDialogControls();
}

async function readForAction(session) {
  if (await refresh({ fresh: true, forAction: true })) return true;
  session.recover = async () => {
    if (await readForAction(session)) showDialogStatus("Registry refreshed. Review the form before submitting.");
  };
  showDialogStatus("Could not read the current registry. Retry the read before submitting.");
  return false;
}

async function recoverFromRefusal(session, error) {
  const { spec } = session;
  if (spec.reload && (error.status === 412 || error.status === 404)) {
    if (error.status === 412 && form.elements.namedItem("service")) {
      showDialogError("This claim changed while you were editing. Your draft is still here.");
    }
    await reloadPatchTarget(session, true);
    return;
  }
  if (spec.scope && (error.status === 412 || error.status === 404 || error.kind === "SharedService")) {
    await reloadConfirmation(session);
    return;
  }
  if (spec.scope && error.status === 409) {
    await readForAction(session);
    return;
  }
  if (error instanceof ApiError && error.status < 500) return;

  // A connection failure does not tell us whether the write took effect.
  await recoverUncertainWrite(session);
}

async function reloadConfirmation(session) {
  if (!await readForAction(session)) {
    session.recover = () => reloadConfirmation(session);
    return;
  }
  session.scopeChanged = true;
  renderScope(session);
  renderScopeChanges(session);
  showDialogStatus(session.scope ? "Review the current details before confirming again." :
    targetGoneMessage(session));
}

async function recoverUncertainWrite(session) {
  if (!await readForAction(session)) {
    session.recover = () => recoverUncertainWrite(session);
    showDialogStatus("The request outcome is uncertain. Retry the read before trying the action again.");
    return;
  }
  if (session.spec.reload) {
    await reloadPatchTarget(session, false);
    if (session.recover || session.candidate !== undefined) return;
  }
  if (session.spec.observed) {
    showCurrent(session.spec.observed(session.attemptedValues), "Registry after the request");
  }
  showDialogStatus("The request outcome is uncertain. Current registry data has been reloaded. Review it before trying again.");
}

async function reloadPatchTarget(session, mustReview) {
  const { spec } = session;
  session.candidate = null;
  try {
    const current = await spec.reload();
    if (current === null || current === AMBIGUOUS_PORT) {
      const detail = current === AMBIGUOUS_PORT ? "The port now identifies more than one entry." : "The entry is gone.";
      showCurrent(`${detail} Your draft is still in the form.`);
      return;
    }
    renderActionTitle(session, current);
    if (mustReview || current.tag !== session.tag) {
      session.candidate = current;
      const changes = spec.changesBetween?.(session.base, current);
      const details = changes?.length ? changes : spec.currentValues(current);
      if (form.elements.namedItem("service")) {
        const draft = isolatedText("");
        draft.id = "dialog-draft-name";
        details.unshift(["Saved service", current.service], ["Your draft", [draft]]);
      }
      showCurrent(details, changes?.length ? "Changes since last review" : "Current values");
      showDialogStatus(spec.reviewMessage ??
        "Compare these values with your draft, then review the draft on the current version to resume.");
    } else {
      session.candidate = undefined;
      showCurrent(spec.currentValues(current));
    }
  } catch (error) {
    session.recover = () => reloadPatchTarget(session, mustReview);
    showCurrent(`Could not reload the entry. ${error.message}`);
    showDialogStatus("Retry the read to compare the current entry with your draft.");
  }
}

function acceptCurrentVersion(session, discardDraft) {
  const current = session.candidate;
  session.candidate = undefined;
  session.base = current;
  session.tag = current.tag;
  if (discardDraft) {
    renderFields(session);
    session.spec.resetDraft?.(current);
  }
  if (session.spec.scope) acceptScope(session);
  showDialogError("");
  showDialogStatus("Current version reviewed. Save to submit the draft.");
  showCurrent(null);
}

async function reviewScope() {
  const session = active;
  if (!session || dialogReview.disabled) return;
  if (session.candidate) {
    acceptCurrentVersion(session, false);
  } else if (session.spec.review) {
    setPending(session, true);
    try {
      await session.spec.review(session);
    } finally {
      setPending(session, false);
    }
  } else {
    acceptScope(session);
    showDialogStatus("Updated details reviewed. Confirm to submit.");
  }
  updateDialogControls();
  if (session.spec.reload && !dialogSubmit.disabled) dialogSubmit.focus();
  else dismissOrReviewFocus();
}

function acceptScope(session) {
  session.scopeChanged = false;
  session.reviewedScope = session.scope;
  renderScope(session);
  renderScopeChanges(session);
}

async function retryRead() {
  const session = active;
  if (!session?.recover || dialogRecover.disabled) return;
  const recover = session.recover;
  session.recover = null;
  setPending(session, true);
  try {
    await recover();
  } finally {
    setPending(session, false);
    if (session.candidate) focusComparison();
    else dismissOrReviewFocus();
  }
}

function textField(name, label, options = {}) {
  const node = element("div", undefined, options.wide ? "field wide" : "field");
  const id = `field-${name}`;
  const labelNode = element("label", label);
  labelNode.htmlFor = id;
  const input = element("input");
  input.name = name;
  input.id = id;
  input.value = options.value ?? "";
  input.required = Boolean(options.required);
  input.readOnly = Boolean(options.readOnly);
  input.autocomplete = "off";
  input.spellcheck = false;
  if (options.pattern) input.pattern = options.pattern;
  if (options.numeric) input.inputMode = "numeric";
  if (options.hint) {
    const hint = element("small", options.hint);
    hint.id = `${id}-hint`;
    input.setAttribute("aria-describedby", hint.id);
    node.append(labelNode, input, hint);
  } else {
    node.append(labelNode, input);
  }
  return node;
}

function selectField(name, label, choices, value) {
  const node = element("div", undefined, "field");
  const id = `field-${name}`;
  const labelNode = element("label", label);
  labelNode.htmlFor = id;
  const select = element("select");
  select.name = name;
  select.id = id;
  for (const [key, text] of choices) {
    const option = element("option", text);
    option.value = key;
    select.append(option);
  }
  select.value = value;
  node.append(labelNode, select);
  return node;
}

function checkField(name, label, checked = false) {
  const node = element("label", undefined, "check-field wide");
  const input = element("input");
  input.type = "checkbox";
  input.name = name;
  input.id = `field-${name}`;
  input.checked = checked;
  node.append(input, element("span", label));
  return node;
}

function formGrid(...children) {
  const grid = element("div", undefined, "form-grid");
  grid.append(...children);
  return grid;
}

function decimal(value, min, max, field) {
  if (!/^[0-9]+$/.test(value) || Number(value) < min || Number(value) > max) {
    throw new InputError(`${field} must be a whole number from ${min} through ${max}.`);
  }
  return Number(value);
}

function parseDuration(value) {
  if (!value) return undefined;
  const parts = /^([0-9]+)([smhd])$/.exec(value);
  if (!parts) throw new InputError("Duration must be a positive integer followed by s, m, h or d.");
  const count = BigInt(parts[1]);
  if (count === 0n) throw new InputError("Duration must be positive.");
  if (count * BigInt(DURATION_UNITS.get(parts[2])) > MAX_DURATION_SECONDS) {
    throw new InputError("Duration is too large.");
  }
  return value;
}

function rangeBounds(value) {
  const [first, last = first] = value.split("-");
  return [Number(first), Number(last)];
}

function parseRanges(value) {
  const ports = value.split(",").map(item => item.trim());
  for (const port of ports) {
    if (!/^[0-9]+(?:-[0-9]+)?$/.test(port)) {
      throw new InputError("Enter comma-separated ports or inclusive ranges, such as 21000-21049, 21100.");
    }
    const [first, last] = rangeBounds(port);
    if (first > last || last > MAX_PORT) {
      throw new InputError("Zone ranges must be ordered and use ports from 0 through 65535.");
    }
  }
  return ports;
}

function registryText(value, label, { optional = false } = {}) {
  if (optional && !value) return undefined;
  if (!value || [...value].length > 120 || /\p{Cc}/u.test(value)) {
    throw new InputError(`${label} must contain 1 to 120 characters without control characters.`);
  }
  return value;
}

function listValues(value) {
  return value ? value.split(",").map(item => item.trim()) : [];
}

function zoneLabelField(value = "", readOnly = false) {
  return textField("label", "Label", { value, readOnly, required: true, pattern: ZONE_LABEL_PATTERN,
    hint: readOnly ? "" : "Use 1–64 letters, digits, dots, underscores or hyphens. Case is preserved; lookup is case-insensitive." });
}

function projectField(name = "project", label = "Project", value = "", readOnly = false) {
  return textField(name, label, { value, readOnly, required: true, pattern: LABEL_PATTERN,
    hint: readOnly ? "" : "Use 1–64 lowercase letters, digits, dots, underscores or hyphens." });
}

function bindField(value = "", required = false) {
  return textField("bind", "Bind address", { value, required,
    hint: required ? "An IPv4 or IPv6 address." : "Optional IPv4 or IPv6 address. Defaults to 127.0.0.1." });
}

function durationField(label = "Duration", hint = "Optional. Use a positive number followed by s, m, h or d.") {
  return textField("duration", label, { hint, pattern: "[0-9]+[smhd]" });
}

function portField(value, readOnly) {
  return textField("port", "Port", { value, readOnly, required: true, numeric: true, pattern: "[0-9]+",
    hint: readOnly ? "" : "Use a port from 1 through 65535." });
}

const DEPENDENTS_HINT = "Service only. Separate dependent project names with commas.";
const WEB_HINT = "Optional. Starts with / and uses letters, digits, . _ ~ / or -. Up to 128 characters.";

function protoQuery(row, extra = {}) {
  const params = { ...extra };
  if (rowProtocol(row) === "udp") params.proto = "udp";
  return Object.keys(params).length ? params : null;
}

function portPath(collection, row, ...rest) {
  const path = endpoint(collection, row.port, ...rest);
  const query = protoQuery(row);
  return query ? withQuery(path, query) : path;
}

function claimForm(entry, editing) {
  const grid = formGrid(
    portField(entry.port, editing),
    ...(!editing ? [selectField("protocol", "Protocol", [["tcp", "TCP"], ["udp", "UDP"]], rowProtocol(entry))] : []),
    projectField("project", "Project", entry.project, editing),
    textField("service", "Service description", { value: entry.service, required: true, wide: true }),
    selectField("role", "Role", [["app", "App"], ["service", "Service"]], entry.role ?? "app"),
    bindField(entry.bind, editing),
    textField("used_by", "Dependent projects", { value: entry.used_by?.join(", "),
      hint: editing ? DEPENDENTS_HINT + " Clear and save this field before changing a shared service to App." : DEPENDENTS_HINT }),
    textField("container", "Container", { value: entry.container, pattern: CONTAINER_PATTERN,
      hint: editing ? "Enter a new name to replace the container. Leave blank to keep it." : "Optional container name." }),
    selectField("web_scheme", "Web scheme", [["http", "HTTP"], ["https", "HTTPS"]], entry.web?.scheme ?? "http"),
    textField("web", "Web path", { value: entry.web?.path,
      hint: editing ? WEB_HINT + " An empty path on an existing link uses /." : WEB_HINT }),
  );
  if (editing) {
    grid.append(checkField("clear_container", "Clear container"), checkField("no_web", "Clear web link"));
    if (entry.component) {
      grid.append(textField("component", "Component label", {
        value: entry.component, pattern: COMPONENT_PATTERN,
        hint: "Use 1–32 lowercase letters, digits or hyphens. Clear to remove the label.",
      }));
    }
    const fixed = ["port", "project"];
    for (const name of fixed) grid.querySelector(`#field-${name}`).setAttribute("aria-readonly", "true");
  }
  const clearContainer = grid.querySelector("#field-clear_container");
  if (clearContainer) clearContainer.addEventListener("change", () => {
    grid.querySelector("#field-container").disabled = clearContainer.checked;
  });
  const clear = grid.querySelector("#field-no_web");
  if (clear) clear.addEventListener("change", () => {
    grid.querySelector("#field-web").disabled = clear.checked;
    grid.querySelector("#field-web_scheme").disabled = clear.checked;
  });
  return [grid];
}

function claimBody(values, original = null) {
  const { role, bind, container, web, web_scheme: scheme } = values;
  const service = registryText(values.service, "Service description");
  const dependents = listValues(values.used_by);
  if (web && (!WEB_PATH.test(web) || /\s/.test(web))) throw new InputError("Enter a valid absolute web path.");
  if (!original) {
    return {
      port: decimal(values.port, 1, MAX_PORT, "Port"),
      protocol: values.protocol === "udp" ? "udp" : undefined,
      project: values.project, service,
      role, bind: bind || undefined, container: container || undefined,
      used_by: dependents.length ? dependents : undefined,
      web: web || undefined, web_scheme: web || scheme === "https" ? scheme : undefined,
    };
  }

  // Send fields changed against the opening values so a resumed draft does
  // not overwrite unrelated changes made by another operator.
  const body = {};
  if (service !== original.service) body.service = service;
  if (role !== original.role) body.role = role;
  if (bind !== original.bind) body.bind = bind;
  if (values.clear_container) body.container = null;
  else if (container && container !== original.container) body.container = container;
  if (JSON.stringify(dependents) !== JSON.stringify(original.used_by ?? [])) {
    if (dependents.length) body.used_by = dependents;
    else body.clear_used_by = true;
  }
  if (values.no_web) body.no_web = true;
  else {
    const path = web || (original.web ? "/" : undefined);
    if (path && path !== original.web?.path) body.web = path;
    if (scheme && scheme !== (original.web?.scheme ?? "http")) body.web_scheme = scheme;
  }
  if (values.component !== undefined && values.component !== original.component) {
    if (values.component) body.component = values.component;
    else body.no_component = true;
  }
  return body;
}

function currentClaimValues(row) {
  return [
    ["Component label", row.component], ["Bind address", row.bind],
    ["Port", portDisplay(row)], ["Project", row.project], ["Claimed by", row.claimed_by], ["Claimed", row.claimed],
    ["Service description", row.service], ["Role", row.role], ["Dependent projects", row.used_by?.join(", ") || undefined],
    ["Container", row.container], ["Web scheme", row.web?.scheme], ["Web path", row.web?.path],
  ];
}

function claimChanges(previous, current) {
  const before = new Map(currentClaimValues(previous));
  return currentClaimValues(current).filter(([label, value]) => before.get(label) !== value)
    .map(([label, value]) => [
      label, [isolatedText(before.get(label) ?? "—"), " → ", isolatedText(value ?? "—")],
    ]);
}

function currentLeaseValues(row) {
  return [
    ["Port", portDisplay(row)], ["Project", row.project], ["Purpose", row.purpose], ["Bind address", row.bind],
    ["Holder", row.holder], ["Holder process ID", row.holder_pid], ["Leased at", row.leased_at],
    ["Expires at", row.expires_at], ["Stack", row.group], ["Component", row.component],
  ];
}

function currentZoneValues(zone) {
  return [
    ["Label", zone.label], ["Reason", zone.reason], ["Ports and inclusive ranges", zone.ports.join(", ")],
    ["Protocol", zone.protocol ? zone.protocol.toUpperCase() : "TCP & UDP"],
    ["State", zone.enabled ? "Enabled" : "Disabled"],
  ];
}

function permanentIdentity(row) {
  return JSON.stringify([row.port, rowProtocol(row), row.bind, row.project, row.claimed_by, row.claimed]);
}

function selectedClaim(row) {
  const identity = permanentIdentity(row);
  const matches = snapshot.permanent.filter(entry => permanentIdentity(entry) === identity);
  return matches.find(entry => entry.tag === row.tag) ?? (matches.length === 1 ? matches[0] : undefined);
}

function selectedLease(row) {
  return snapshot.ports.leases.find(entry =>
    rowKey("lease", entry) === rowKey("lease", row) && entry.project === row.project);
}

function selectedZone(label) {
  const key = zoneKey(label);
  return snapshot.zones.find(zone => zoneKey(zone.label) === key);
}

async function reloadPort(tier, original) {
  const result = await requestJson(portPath("ports", original));
  const matches = result[tier].filter(row =>
    rowProtocol(row) === rowProtocol(original) && row.bind === original.bind);
  if (matches.length > 1) return AMBIGUOUS_PORT;
  const row = matches[0];
  if (!row) return null;
  if (tier === "lease") return row.leased_at === original.leased_at ? row : null;
  return permanentIdentity(row) === permanentIdentity(original) ? row : null;
}

async function reloadZone(label) {
  const key = zoneKey(label);
  const result = await requestJson(ZONES_URL);
  return result.zones.find(zone => zoneKey(zone.label) === key) ?? null;
}

function claimSummary(row) {
  const parts = allocationSummary(row);
  parts.push(" · ", isolatedText(row.service));
  if (row.used_by?.length) parts.push(" · Used by ", ...isolatedNames(row.used_by));
  return parts;
}

function claimResult(row, message) {
  const web = row.web ? ` · Web ${row.web.scheme} ${row.web.path}` : "";
  return [`${message} `, ...claimSummary(row), ` · ${row.role}${web}`];
}

function allocationSummary(row) {
  const parts = [`Port ${portDisplay(row)} (${row.bind}) · `, isolatedText(row.project)];
  if (row.component) parts.push(" · ", isolatedText(row.component));
  return parts;
}

function leaseSummary(row) {
  return [...allocationSummary(row), " · ", isolatedText(row.purpose)];
}

function leaseWithExpiry(row) {
  return [...leaseSummary(row), ` · Expires ${row.expires_at}`];
}

function leaseReceipt(row) {
  return [...leaseWithExpiry(row), " · Holder ", isolatedText(row.holder), ` · Leased at ${row.leased_at}`];
}

function summaryLines(lines) {
  return lines.flatMap((line, index) => index ? ["\n", ...line] : line);
}

function creationRead(rows, describe) {
  return rows.length ? element("p", summaryLines(rows.map(describe))) : "No matching entry is currently registered.";
}

function listenerDescription(listener) {
  if (!listener) return "";
  const owners = listener.owners ?? [];
  const info = listener.service_info;
  const names = [...new Set(owners.map(owner => owner.name).filter(Boolean))];
  const summary = [
    `Detected on ${rowProtocol(listener).toUpperCase()} ${listener.port} · `,
    isolatedText(listener.bind), socketNote(listener), " · ", isolatedText(names.map(displayText).join(", ") || "Unknown process"),
  ];
  if (socketNote(listener)) summary.push(" · This claim covers all sockets at this address and port.");
  if (info?.name) {
    summary.push(info.detected_by === "well-known-port" ? " · Port hint: " : " · ", isolatedText(info.name));
  }
  return summary;
}

function listenerClaimFields(listener, defaults) {
  const controls = claimForm({
    port: listener?.port ?? defaults.port, protocol: listener?.protocol ?? defaults.protocol,
    bind: listener?.bind, container: listener?.container?.name,
  }, false);
  const info = listener?.service_info;
  // A shared socket, generic runtime or port number cannot identify the app.
  const specific = info?.detected_by === "launchd" || (info?.detected_by === "process" &&
    ["database", "cache", "broker", "proxy", "webui"].includes(info.category));
  if (listener?.owners?.length === 1 && specific && info.name?.trim() &&
      [...info.name].length <= 120 && !/[\p{Cc}\p{Cf}]/u.test(info.name)) {
    const grid = controls[0];
    const service = grid.querySelector('[name="service"]');
    const use = button("Use detected name", () => {
      service.value = info.name;
      service.dispatchEvent(new Event("input", { bubbles: true }));
      service.focus();
    });
    const update = () => {
      use.disabled = Boolean(service.value) ||
        grid.querySelector('[name="port"]').value !== String(listener.port) ||
        grid.querySelector('[name="protocol"]').value !== rowProtocol(listener) ||
        grid.querySelector('[name="bind"]').value !== listener.bind;
    };
    grid.addEventListener("input", update);
    grid.addEventListener("change", update);
    service.parentElement.append(use);
    update();
  }
  return controls;
}

function openClaimCreate(opener, listener, defaults = {}) {
  if (listener?.kind === "system") throw new Error("System listeners are read-only.");
  if (listener && !snapshot.ports.unregistered.some(row =>
    rowId("unregistered", row) === rowId("unregistered", listener))) {
    throw new Error("This listener is no longer unregistered. Check the current registry before claiming it.");
  }
  openAction(opener, {
    title: "Claim port", submit: "Claim port",
    description: listenerDescription(listener),
    renderFields: () => listenerClaimFields(listener, defaults),
    request: values => ({ path: endpoint("claims"), method: "POST", body: claimBody(values) }),
    result: row => claimResult(row, "Claim registered."),
    observed: values => creationRead(snapshot.permanent.filter(row => row.port === Number(values.port) && rowProtocol(row) === (values.protocol || "tcp")), claimSummary),
  });
}

function openClaimEdit(opener, target) {
  const entry = selectedClaim(target);
  if (!entry) throw new Error("This claim is gone. Open a current row to edit a claim.");
  let original = entry;
  openAction(opener, {
    title: row => row.component ? ["Edit ", isolatedText(row.component), ` on ${portLabel(row)}`] :
      [`Edit claim on ${portLabel(row)} · `, isolatedText(row.service)],
    description: [isolatedText(entry.project), ` · Port ${portDisplay(entry)}${bindNote(entry)}`], submit: "Save claim", base: entry,
    renderFields: row => claimForm(row, true),
    resetDraft: current => { original = current; },
    reload: () => reloadPort("permanent", entry), currentValues: currentClaimValues, changesBetween: claimChanges,
    reviewMessage: "This could be a replacement claim. Check the current details before applying your draft.",
    editFocus: row => `edit-${rowId("permanent", row)}`,
    request: (values, session) => ({
      path: portPath("claims", entry), method: "PATCH", tag: session.tag,
      body: claimBody(values, original),
    }),
    result: row => claimResult(row, "Claim updated."),
  });
}

function claimScope(row) {
  if (!row) return null;
  const { tag, port, protocol, bind, project, service, component, used_by, role, container, web, claimed, claimed_by } = row;
  return { tag, port, protocol, bind, project, service, component, used_by, role, container, web, claimed, claimed_by };
}

function openClaimRelease(opener, entry) {
  openAction(opener, {
    title: row => row.component ? ["Remove component ", isolatedText(row.component), ` on ${portLabel(row)}`] :
      [`Release ${portLabel(row)} · `, isolatedText(row.service)],
    submit: "Confirm removal", danger: true, tagRequired: true,
    scope: () => claimScope(selectedClaim(entry)),
    scopeChanges: claimChanges,
    describeScope: row => {
      const shared = Boolean(row.used_by?.length);
      const target = row.component ?
        [isolatedText(row.component), " component of ", isolatedText(row.project)] :
        [shared ? "shared service claim for " : "claim for ", isolatedText(row.service)];
      return {
        text: [
          "Remove the ", ...target, " on port ", isolatedText(portDisplay(row)), bindNote(row), " from the registry.",
          SINGLE_PORT_RELEASE_EFFECT, shared ? " Review its dependent projects below." : "",
        ],
        items: [claimSummary(row)],
      };
    },
    request: (_, session) => {
      const row = session.reviewedScope;
      if (row.component) {
        const path = endpoint("apps", row.project, "components", row.component);
        return {
          path: row.used_by?.length ? withQuery(path, { force_shared: "true" }) : path,
          method: "DELETE", tag: row.tag,
        };
      }
      const query = protoQuery(row, row.used_by?.length ? { force_shared: "true" } : {});
      const base = endpoint("claims", row.port);
      return {
        path: query ? withQuery(base, query) : base,
        method: "DELETE", tag: row.tag,
      };
    },
    result: reply => [
      reply.entries ? "Component removed. " : "Claim released. ",
      ...claimSummary(reply.entries?.[0] ?? reply),
    ],
  });
}

function componentFields() {
  const list = element("fieldset", undefined, "component-list");
  list.append(element("legend", "Components"), element("p",
    "Use a name, optional :service role, and optional /udp protocol (e.g. dns:service/udp). Leave the port blank for automatic allocation.", "small"));
  const rows = element("div");
  let nextIndex = 1;

  function appendRow(focus) {
    const index = nextIndex++;
    const row = element("div", undefined, "component-fields");
    row.append(
      textField(`component_${index}`, `Component ${index}`, {
        required: true, pattern: `${COMPONENT_PATTERN}(?::service)?(?:/(?:tcp|udp))?`,
      }),
      textField(`pin_${index}`, `Pinned port ${index}`, { numeric: true, pattern: "[0-9]+" }),
    );
    row.append(button("Remove row", () => {
      row.remove();
      updateRemoveButtons();
      add.focus();
    }, { name: `Remove component row ${index}` }));
    rows.append(row);
    updateRemoveButtons();
    if (focus) row.querySelector("input").focus();
  }

  function updateRemoveButtons() {
    for (const remove of rows.querySelectorAll("button")) remove.disabled = rows.children.length === 1;
  }

  const add = button("Add component", () => appendRow(true));
  list.append(rows, add);
  appendRow(false);
  return list;
}

function allocationBody(values, reserving) {
  const components = [];
  const pins = [];
  for (const [key, spec] of Object.entries(values)) {
    if (!key.startsWith("component_")) continue;
    components.push(spec);
    const pin = values[`pin_${key.slice("component_".length)}`];
    if (pin) pins.push(`${spec.split("/")[0].split(":")[0]}=${decimal(pin, 1, MAX_PORT, "Pinned port")}`);
  }
  return {
    ...(reserving ? { app: values.app } : {}),
    components, pins, bind: values.bind || undefined,
  };
}

function openAppAllocation(opener, name) {
  const reserving = name === undefined;
  if (!reserving && !snapshot.projects.has(name)) throw new Error("This app is gone.");
  const title = reserving ? "Reserve app" : "Add components";
  openAction(opener, {
    title, submit: title,
    description: "Troll allocates all requested components together. The configured app range defaults to 10000–19999.",
    renderFields: () => [formGrid(projectField("app", "App name", name, !reserving), bindField()), componentFields()],
    request: values => ({
      path: reserving ? APPS_URL : endpoint("apps", name, "components"),
      method: "POST", body: allocationBody(values, reserving),
    }),
    result: (reply, body) => {
      const pins = new Set(body.pins);
      const assignments = reply.entries.map(row => [
        isolatedText(row.component),
        ` · Port ${portDisplay(row)} (${row.bind})${pins.has(`${row.component}=${row.port}`) ? " · Pinned" : ""}`,
      ]);
      const block = pins.size === reply.entries.length ? "All ports were pinned." :
        (reply.contiguous ? "Automatic ports form a contiguous block." : "Automatic ports do not form a contiguous block.");
      return summaryLines([
        [reserving ? "App reserved for " : "Components added for ", isolatedText(reply.app), `. ${block}`],
        ...assignments,
      ]);
    },
    observed: values => creationRead(snapshot.projects.get(values.app) ?? [], claimSummary),
  });
}

function openAppRelease(opener, name) {
  const blocked = ({ entries }) => entries.some(row => row.used_by?.some(project => project !== name));
  openAction(opener, {
    title: ["Release app ", isolatedText(name)], submit: "Release app", danger: true, typed: name,
    tagRequired: true,
    scope: () => snapshot.appDetails.get(name) ?? null,
    blocked,
    describeScope: ({ entries: rows }) => ({
      text: blocked({ entries: rows }) ? [
        "Cannot release ", isolatedText(name),
        ". Other projects depend on the services listed below. Review their dependencies before releasing this app.",
      ] : [
        `Remove ${rows.length} ${rows.length === 1 ? "claim" : "claims"} for `, isolatedText(name),
        " from the registry.", LISTED_PORTS_RELEASE_EFFECT,
      ],
      items: rows.map(claimSummary),
    }),
    request: (values, session) => ({
      path: withQuery(endpoint("apps", name), { confirm: values.confirm_name }), method: "DELETE",
      tag: session.reviewedScope.tag,
    }),
    result: reply => summaryLines([
      ["Released app ", isolatedText(reply.app), "."], ...reply.entries.map(claimSummary),
    ]),
  });
}

function leaseBody(values, stack) {
  return {
    protocol: values.protocol === "udp" ? "udp" : undefined,
    project: values.project,
    purpose: registryText(values.purpose, "Purpose"),
    duration: parseDuration(values.duration),
    pid: values.pid ? decimal(values.pid, 1, MAX_PID, "Holder process ID") : undefined,
    bind: values.bind || undefined,
    group: stack ? listValues(values.group) : undefined,
  };
}

function openLeaseCreate(opener, stack) {
  // Keep one identity for the lifetime of this form, including a timeout
  // followed by a retry. A new dialog starts a distinct allocation.
  const requestId = Array.from(crypto.getRandomValues(new Uint8Array(16)),
    byte => byte.toString(16).padStart(2, "0")).join("");
  const title = stack ? "Take stack" : "Take lease";
  openAction(opener, {
    title, submit: title,
    renderFields: () => [formGrid(
      projectField(), textField("purpose", "Purpose", { required: true }),
      selectField("protocol", "Protocol", [["tcp", "TCP"], ["udp", "UDP"]], "tcp"),
      durationField(), textField("pid", "Holder process ID", {
        numeric: true, pattern: "[0-9]+", hint: "Optional positive process ID.",
      }),
      bindField(),
      ...(stack ? [textField("group", "Stack components", {
        required: true, wide: true, hint: "Separate names such as frontend, backend with commas. Use 1–32 lowercase letters, digits or hyphens per name.",
      })] : []),
    )],
    request: values => ({ path: endpoint("leases"), method: "POST", body: { ...leaseBody(values, stack), request_id: requestId } }),
    result: reply => stack ? summaryLines([
      ["Stack ", isolatedText(reply.group), " leased."], ...reply.leases.map(leaseReceipt),
    ]) : ["Lease taken. ", ...leaseReceipt(reply)],
    observed: values => creationRead(snapshot.ports.leases.filter(row => row.project === values.project &&
      row.purpose === values.purpose && Boolean(row.group) === stack), leaseWithExpiry),
  });
}

function openLeaseEdit(opener, target) {
  const entry = selectedLease(target);
  if (!entry) throw new Error("This lease is gone. Open a current row to edit a lease.");
  let original = entry;
  openAction(opener, {
    title: `Edit lease on ${portLabel(entry)}`, description: leaseWithExpiry(entry), submit: "Save lease", base: entry,
    renderFields: row => [formGrid(
      textField("purpose", "Purpose", { value: row.purpose, required: true, wide: true }),
      durationField("Expires in", "Optional. A duration resets expiry from now. Leave blank to keep the current expiry."),
    )],
    resetDraft: current => { original = current; },
    reload: () => reloadPort("lease", entry), currentValues: currentLeaseValues,
    request: (values, session) => ({
      path: portPath("leases", entry), method: "PATCH", tag: session.tag,
      body: {
        purpose: values.purpose !== original.purpose ? registryText(values.purpose, "Purpose") : undefined,
        duration: parseDuration(values.duration),
      },
    }),
    result: row => ["Lease updated. ", ...leaseWithExpiry(row)],
  });
}

function leaseScope(row) {
  if (!row) return null;
  const { tag, port, protocol, bind, project, purpose, group, component, holder, leased_at, expires_at } = row;
  return { tag, port, protocol, bind, project, purpose, group, component, holder, leased_at, expires_at };
}

function openLeaseRenew(opener, entry) {
  openAction(opener, {
    title: `Renew lease on ${portLabel(entry)}`, submit: "Renew lease",
    tagRequired: true,
    scope: () => leaseScope(selectedLease(entry)),
    describeScope: row => ({ text: leaseWithExpiry(row) }),
    renderFields: () => [durationField()],
    request: (values, session) => ({
      path: portPath("leases", entry, "renew"), method: "POST",
      tag: session.reviewedScope.tag,
      body: { leased_at: session.reviewedScope.leased_at, duration: parseDuration(values.duration) },
    }),
    result: row => ["Lease renewed. ", ...leaseWithExpiry(row)],
  });
}

function openLeaseRelease(opener, entry) {
  openAction(opener, {
    title: `Release lease on ${portLabel(entry)}`, submit: "Release lease", danger: true,
    tagRequired: true,
    scope: () => leaseScope(selectedLease(entry)),
    describeScope: row => ({
      text: [
        "Remove the lease for ", isolatedText(row.project), " on port ", isolatedText(portDisplay(row)), bindNote(row),
        " from the registry.", SINGLE_PORT_RELEASE_EFFECT,
      ],
      items: [leaseSummary(row)],
    }),
    request: (_, session) => ({
      path: withQuery(endpoint("leases", entry.port), protoQuery(entry, { leased_at: session.reviewedScope.leased_at })),
      method: "DELETE", tag: session.reviewedScope.tag,
    }),
    result: row => ["Lease released. ", ...leaseSummary(row)],
  });
}

function stackScope(group) {
  const rows = snapshot.stacks.get(group);
  return rows ? { tag: rows[0].group_tag, entries: rows.map(leaseScope) } : null;
}

function openStackRenew(opener, group) {
  openAction(opener, {
    title: ["Renew stack ", isolatedText(group)], submit: "Renew stack",
    tagRequired: true,
    scope: () => stackScope(group),
    describeScope: ({ entries: rows }) => ({
      text: ["Renew all leases in ", isolatedText(group), " using the configured default duration."],
      items: rows.map(leaseWithExpiry),
    }),
    request: (_, session) => ({
      path: endpoint("lease-groups", group, "renew"), method: "POST", body: {}, tag: session.reviewedScope.tag,
    }),
    result: reply => summaryLines([
      ["Stack ", isolatedText(reply.group), " renewed."], ...reply.leases.map(leaseWithExpiry),
    ]),
  });
}

function openStackRelease(opener, group) {
  openAction(opener, {
    title: ["Release stack ", isolatedText(group)], submit: "Release stack", danger: true,
    tagRequired: true,
    scope: () => stackScope(group),
    describeScope: ({ entries: rows }) => ({
      text: ["Remove all leases in stack ", isolatedText(group), " from the registry.", LISTED_PORTS_RELEASE_EFFECT],
      items: rows.map(leaseSummary),
    }),
    request: (_, session) => ({
      path: endpoint("lease-groups", group), method: "DELETE", tag: session.reviewedScope.tag,
    }),
    result: reply => summaryLines([
      ["Stack ", isolatedText(reply.group), " released."], ...reply.leases.map(leaseSummary),
    ]),
  });
}

function zoneForm(zone, editing) {
  return [formGrid(
    zoneLabelField(zone.label, editing),
    textField("ports", "Ports and inclusive ranges", {
      value: zone.ports?.join(", "), required: true, hint: "For example, 21000-21049, 21100. Use bounds from 0 through 65535.",
    }),
    selectField("protocol", "Protocol", [["", "TCP & UDP (both)"], ["tcp", "TCP only"], ["udp", "UDP only"]], zone.protocol ?? ""),
    textField("reason", "Reason", { value: zone.reason, wide: true, hint: "Optional. Up to 120 characters." }),
    ...(editing ? [] : [checkField("enabled", "Enabled", true)]),
  )];
}

function zoneBody(values, original = null) {
  const reason = registryText(values.reason, "Reason", { optional: true });
  const ports = parseRanges(values.ports);
  const protocol = values.protocol || null;
  if (!original) return { label: values.label, reason, ports, protocol: protocol || undefined, enabled: Boolean(values.enabled) };
  return {
    reason: (reason ?? "") !== (original.reason ?? "") ? (reason ?? null) : undefined,
    ports: JSON.stringify(ports) !== JSON.stringify(original.ports) ? ports : undefined,
    protocol: protocol !== (original.protocol ?? null) ? protocol : undefined,
  };
}

function zoneResult(reply, verb) {
  const { zone, conflicts } = reply;
  const state = zone.enabled ? "Enabled" : "Disabled";
  const conflictLines = conflicts.map(row => [
    `Port ${portDisplay(row)} · `, isolatedText(row.project), row.tier === "lease" ? " lease" : " claim",
  ]);
  const count = `${conflicts.length} ${conflicts.length === 1 ? "conflict" : "conflicts"}`;
  return summaryLines([
    [`${verb} zone `, isolatedText(zone.label), ` · ${state} · ${zone.ports.join(", ")} · ${count}`],
    ...conflictLines,
  ]);
}

function openZoneCreate(opener) {
  openAction(opener, {
    title: "Add red zone", submit: "Add zone", renderFields: () => zoneForm({}, false),
    request: values => ({ path: ZONES_URL, method: "POST", body: zoneBody(values) }),
    result: reply => zoneResult(reply, "Added"),
    observed: values => selectedZone(values.label) ? currentZoneValues(selectedZone(values.label)) :
      "No zone with this label is currently registered.",
  });
}

function openZoneEdit(opener, target) {
  const entry = selectedZone(target.label);
  if (!entry) throw new Error("This zone is gone. Open a current row to edit a zone.");
  let original = entry;
  openAction(opener, {
    title: ["Edit zone ", isolatedText(entry.label)], submit: "Save zone", base: entry,
    renderFields: zone => zoneForm(zone, true),
    resetDraft: current => { original = current; },
    reload: () => reloadZone(entry.label), currentValues: currentZoneValues,
    request: (values, session) => ({
      path: endpoint("zones", entry.label), method: "PATCH", tag: session.tag, body: zoneBody(values, original),
    }),
    result: reply => zoneResult(reply, "Updated"),
  });
}

function zoneScope(label) {
  const zone = selectedZone(label);
  if (!zone) return null;
  const affected = (snapshot.conflictsByZone.get(zoneKey(zone.label)) ?? []).map(({ tier, row }) => {
    const { port, protocol, bind, project, component, purpose, service, used_by } = row;
    // Keep only the facts the confirmation displays for each allocation.
    const details = tier === "lease" ? { purpose } : { service, used_by };
    return { tier, row: { port, protocol, bind, project, component, ...details } };
  });
  return { zone, affected };
}

function describeZoneScope({ zone, affected }, action) {
  const enabled = zone.enabled ? "Enabled" : "Disabled";
  return {
    text: [`${action} `, isolatedText(zone.label), ` · ${enabled} · Ports ${zone.ports.join(", ")}`],
    items: affected.map(({ tier, row }) => tier === "lease" ? leaseSummary(row) : claimSummary(row)),
  };
}

function openZoneToggle(opener, target) {
  const enabled = !target.enabled;
  const verb = enabled ? "Enable" : "Disable";
  const scope = () => zoneScope(target.label);
  const base = scope()?.zone;
  if (!base || base.enabled === enabled) throw new Error("The zone state changed. Choose an action from its current row.");
  openAction(opener, {
    title: [`${verb} zone `, isolatedText(target.label)], submit: `${verb} zone`, danger: !enabled, base, scope,
    describeScope: data => describeZoneScope(data, verb),
    request: (_, session) => ({
      path: endpoint("zones", target.label), method: "PATCH", tag: session.reviewedScope.zone.tag, body: { enabled },
    }),
    result: reply => zoneResult(reply, enabled ? "Enabled" : "Disabled"),
  });
}

function openZoneRemove(opener, target) {
  openAction(opener, {
    title: ["Remove zone ", isolatedText(target.label)], submit: "Remove zone", danger: true,
    scope: () => zoneScope(target.label), describeScope: data => describeZoneScope(data, "Remove"),
    tagRequired: true,
    request: (_, session) => ({
      path: endpoint("zones", target.label), method: "DELETE", tag: session.reviewedScope.zone.tag,
    }),
    result: reply => ["Removed zone ", isolatedText(reply.zone.label), ` · ${reply.zone.ports.join(", ")}`],
  });
}

function sweepScopeFromRows() {
  const leases = snapshot.ports.leases;
  return {
    removed: sweepEntries(leases.filter(row => row.state === "reclaimable")),
    overdue: leases.filter(row => row.state === "overdue").length,
    unknown: leases.filter(row => row.state === "unknown").length,
  };
}

// Snapshot and dry run have different tie-breakers for shared port numbers.
function sweepEntries(rows) {
  return rows.map(sweepLease).sort((a, b) => a.port - b.port ||
    rowProtocol(a).localeCompare(rowProtocol(b)) || a.bind.localeCompare(b.bind));
}

function sweepLease(row) {
  const { port, protocol, bind, project, purpose, leased_at } = row;
  return { port, protocol, bind, project, purpose, leased_at };
}

function sweepScopeFromReply(reply) {
  return {
    removed: sweepEntries(reply.removed),
    overdue: reply.kept_overdue.length,
    unknown: reply.kept_unknown.length,
  };
}

function sweepCounts(scope, label) {
  const count = scope.removed.length;
  return `${label} ${count} ${count === 1 ? "lease" : "leases"} · ${scope.overdue} overdue kept · ${scope.unknown} unknown kept`;
}

function changedSweep(session, next) {
  session.scope = next;
  session.scopeChanged = true;
  renderScope(session);
  showDialogStatus("The sweep preview changed. Review the updated leases before running the sweep.");
  return false;
}

async function previewSweep(session, reviewing) {
  const displayed = session.scope;
  try {
    const result = await requestJson(SWEEP_URL, { method: "POST", body: { dry_run: true } });
    // A dry run can observe changes after the last registry read. Only
    // accept the list the operator actually saw when reviewing a change.
    const next = sweepScopeFromReply(result);
    if (reviewing && (JSON.stringify(next) !== JSON.stringify(displayed) || displayed !== session.scope)) {
      return changedSweep(session, next);
    }
    session.scope = next;
    session.sweepTag = result.review_tag;
    session.hasPreview = true;
    acceptScope(session);
    showDialogStatus(reviewing ? "Updated preview reviewed. Confirm to run the sweep." : "");
    return true;
  } catch (error) {
    showDialogError(error.message);
    if (canWrite()) session.recover = () => previewSweep(session, reviewing);
    return false;
  }
}

async function verifySweep(session) {
  const previous = session.reviewedScope;
  const result = await requestJson(SWEEP_URL, { method: "POST", body: { dry_run: true } });
  const latest = sweepScopeFromReply(result);
  if (JSON.stringify(latest) === JSON.stringify(previous) && result.review_tag === session.sweepTag) return true;
  return changedSweep(session, latest);
}

function sweepConfirmation(session) {
  const leases = session.reviewedScope.removed.map(({ port, protocol, bind, leased_at }) => ({ port, protocol, bind, leased_at }));
  const body = { dry_run: false, leases };
  if (new TextEncoder().encode(JSON.stringify(body)).length <= 64 * 1024) return body;
  if (!session.sweepTag) throw new Error("A fresh sweep review tag is required for this many leases.");
  return { dry_run: false, review_tag: session.sweepTag };
}

function openSweep(opener) {
  const session = openAction(opener, {
    title: "Sweep leases", submit: "Run sweep", danger: true,
    scope: sweepScopeFromRows,
    describeScope: scope => {
      if (!active.hasPreview && !active.scopeChanged) return { text: "Checking for reclaimable leases…" };
      return { text: sweepCounts(scope, "Would remove"), items: scope.removed.map(leaseSummary) };
    },
    review: session => previewSweep(session, true),
    verify: verifySweep,
    request: (_, session) => ({
      path: SWEEP_URL, method: "POST",
      body: sweepConfirmation(session),
    }),
    result: reply => summaryLines([
      [sweepCounts(sweepScopeFromReply(reply), "Removed")], ...reply.removed.map(leaseSummary),
      ...reply.kept.map(row => [`Skipped port ${portDisplay(row)} on ${row.bind} · Leased at ${row.leased_at}`]),
    ]),
  });
  setPending(session, true);
  void previewSweep(session, false).finally(() => {
    setPending(session, false);
    dialogCancel.focus({ preventScroll: true });
  });
}

function openHistoryRestore(opener, item) {
  const allocations = [...(item.permanent ?? []), ...(item.lease ?? [])];
  openAction(opener, {
    title: ["Restore ", isolatedText(item.project)],
    submit: "Restore",
    description: `Restore this removal history entry (${item.id}). Troll checks registry conflicts and enabled red zones for each protocol. Claims may restore over live listeners; leases also require a complete listener scan and no live listener on their protocol and port.`,
    scope: () => (historySnapshot?.entries ?? []).find(entry => entry.id === item.id) ?? null,
    verify: async () => {
      if (!await loadHistory()) throw new Error(historyError);
      return true;
    },
    describeScope: current => ({
      text: `Restoring ${current.id} (${HISTORY_KINDS.get(current.kind) ?? current.kind}) for ${current.project}.`,
      items: [...(current.permanent ?? []), ...(current.lease ?? [])].map(entry => [
        `Port ${entry.port}/${rowProtocol(entry)} on ${entry.bind} · `,
        isolatedText(entry.component || entry.service || entry.purpose || current.project),
      ]),
    }),
    request: () => ({
      path: `${endpoint("history", item.id)}/restore`,
      method: "POST",
      body: {},
    }),
    result: reply => {
      void loadHistory();
      const count = reply.entries?.length ?? allocations.length;
      return [`Restored `, isolatedText(reply.project), ` (${count} ${count === 1 ? "port" : "ports"}).`];
    },
  });
}

async function copyText(text, trigger, label) {
  try {
    if (!navigator.clipboard?.writeText) {
      throw new Error("Clipboard API unavailable in this browser context.");
    }
    await navigator.clipboard.writeText(text);
    showActionResult(`Copied ${label} to clipboard.`, "success");
    const labelNode = trigger?.querySelector?.(".action-label");
    if (labelNode) {
      const previous = labelNode.textContent;
      if (previous !== "Copied") {
        labelNode.textContent = "Copied";
        setTimeout(() => {
          if (labelNode.textContent === "Copied") labelNode.textContent = previous;
        }, 1500);
      }
    }
  } catch (error) {
    showActionResult(`Could not copy ${label}: ${error.message}`, "error");
  }
}

function openAllLinks(links, project) {
  // noopener intentionally hides the window handle, including on success.
  // Browsers therefore cannot reliably report how many tabs were opened.
  let requested = 0;
  try {
    for (const href of links) {
      window.open(href, "_blank", "noopener,noreferrer");
      requested += 1;
    }
    showActionResult(`Requested opening ${requested} web interfaces for ${project}. If tabs are missing, allow pop-ups for this console.`, "warning");
  } catch (error) {
    showActionResult(`Requested opening ${requested} of ${links.length} web interfaces for ${project}. ${error.message}`, "error");
  }
}

function copyInlineButton(text, label, caption = "Copy") {
  const node = button(iconLabel("copy", caption), () => void copyText(text, node, label), {
    name: `Copy ${label}`,
    className: "button icon-action copy-inline",
  });
  return node;
}

function copyableCode(text, label) {
  return element("span", [element("code", [isolatedText(text)]), copyInlineButton(text, label)], "copy-row");
}

const infoDialog = byId("info-dialog");
let infoOpener = null;

function infoSection(title, content) {
  const section = element("section", undefined, "info-section");
  section.append(element("h3", title), ...(Array.isArray(content) ? content : [content]));
  return section;
}

function infoDefinitionList(rows) {
  const dl = element("dl", undefined, "info-dl");
  for (const [label, value] of rows) {
    if (value === undefined || value === null || value === "") continue;
    const dd = element("dd");
    if (Array.isArray(value)) dd.replaceChildren(...value);
    else if (value instanceof Node) dd.append(value);
    else dd.append(isolatedText(String(value)));
    dl.append(element("dt", label), dd);
  }
  return dl;
}

function openInfoDialog(tier, row, opener) {
  infoOpener = captureRowFocus(opener) ?? { node: opener, headings: sectionHeadings(opener) };
  const label = tier === "unregistered" ? [`Port ${portDisplay(row)} (unregistered)${socketNote(row)}`] :
    [isolatedText(row.project), ...(row.component ? [" · ", isolatedText(row.component)] : []),
      ` — port ${portDisplay(row)}`];
  setContent(byId("info-title"), label);

  const badges = byId("info-badges");
  badges.replaceChildren();
  const status = tier === "unregistered" ? "listening" : row.status;
  if (status === "listening") badges.append(pill("Listening", "live"));
  else if (status === "silent") badges.append(pill("Silent", "quiet"));
  else badges.append(pill("Listener unknown", "quiet"));
  if (rowProtocol(row) === "udp") badges.append(pill("UDP", "quiet"));
  const svcBadge = serviceBadge(row);
  if (svcBadge) badges.append(svcBadge);

  const headerActions = byId("info-header-actions");
  headerActions.replaceChildren();
  const href = (tier === "permanent" ? claimLink(row) : null) || detectedWebLink(tier, row);
  if (href) {
    headerActions.append(openLink(row, href, tier));
    const copyUrl = button(iconLabel("copy", "Copy URL"), () => void copyText(href, copyUrl, `URL for port ${row.port}`), {
      name: `Copy URL ${href}`,
      className: "button icon-action",
    });
    headerActions.append(copyUrl);
  } else {
    const copyPort = button(iconLabel("copy", "Copy port"), () => void copyText(String(row.port), copyPort, `port ${row.port}`), {
      name: `Copy port ${row.port}`,
      className: "button icon-action",
    });
    headerActions.append(copyPort);
  }
  if (row.component) {
    const envLine = componentEnvLine(row.component, row.port);
    const copyEnv = button(iconLabel("copy", "Copy .env"), () => void copyText(envLine, copyEnv, envLine), {
      name: `Copy ${envLine}`,
      className: "button icon-action",
    });
    headerActions.append(copyEnv);
  }

  const sections = [];
  const svc = row.service_info;
  const serviceRows = [
    ["Port", copyableCode(portDisplay(row), `port ${portDisplay(row)}`)],
    ["Protocol", rowProtocol(row).toUpperCase()],
    ["Bind", element("code", [isolatedText(row.bind)])],
    ["Identified service", svc?.name ?? "Unidentified"],
    ["Category", svc ? (SERVICE_CATEGORY_LABELS.get(svc.category) ?? svc.category) : "Unknown"],
    ["Web interface", svc?.is_web ? "Yes (opens in new tab)" : "No"],
    ["Detected by", svc?.detected_by],
    ["Local URL", href ? copyableCode(href, `URL for port ${row.port}`) : null],
  ];
  sections.push(infoSection("Service", infoDefinitionList(serviceRows)));

  const listeners = tier === "unregistered" ? [row] : (row.listeners ?? []);
  for (const listener of listeners) {
    if (listener.container) {
      sections.push(infoSection("Detected container", infoDefinitionList([
        ["Name", copyableCode(listener.container.name, "container name")],
        ["Image", listener.container.image ? element("code", [isolatedText(listener.container.image)]) : null],
        ["Runtime", listener.container.runtime],
      ])));
    }
  }
  const owners = listeners.flatMap(listener =>
    listener.owners.map(owner => ({ listener, owner })));
  if (owners.length) {
    for (const { listener, owner } of owners) {
      const procRows = [
        ["Process", owner.name || "Unknown process"],
        ["PID", copyableCode(String(owner.pid), `PID ${owner.pid}`)],
        ["UID", owner.uid !== undefined ? element("code", [isolatedText(String(owner.uid))]) : null],
        ["Socket inode", element("code", [isolatedText(String(listener.id))])],
        ["Executable", owner.exe ? copyableCode(owner.exe, "executable path") : null],
        ["Working dir", owner.cwd ? copyableCode(owner.cwd, "working directory") : null],
        ["Project root", owner.project_root ? copyableCode(owner.project_root, "project root") : null],
        ["Service unit", owner.unit ? copyableCode(owner.unit, "service unit") : null],
        ["Package name", owner.package_name],
      ];
      sections.push(infoSection(`Process · PID ${owner.pid}`, infoDefinitionList(procRows)));
      if (owner.files?.length) {
        const list = element("ul", undefined, "file-list");
        for (const file of owner.files) {
          const item = element("li", undefined, "file-item");
          item.append(
            element("span", [isolatedText(file.name)], "file-name"),
            element("span", [element("span", [isolatedText(file.kind)], "file-kind"), copyInlineButton(file.path, `path to ${file.name}`)], "file-meta"),
            element("code", [isolatedText(file.path)], "file-path"),
          );
          list.append(item);
        }
        sections.push(infoSection(`Files in service directory (${owner.files.length})`, list));
      }
    }
  } else {
    sections.push(infoSection("Process", element("p", "No listening process is currently attached to this port.", "muted small")));
  }

  if (tier === "permanent") {
    sections.push(infoSection("Registry claim", infoDefinitionList([
      ["Project", row.project],
      ["Component", row.component],
      ["Description", row.service],
      ["Role", row.role],
      ["Claimed", row.claimed],
      ["Claimed by", row.claimed_by],
      ["Container", row.container],
      ["Used by", row.used_by?.length ? isolatedNames(row.used_by) : null],
      ["Entry tag", copyableCode(row.tag, "entry tag")],
    ])));
  } else if (tier === "lease") {
    sections.push(infoSection("Registry lease", infoDefinitionList([
      ["Project", row.project],
      ["Component", row.component],
      ["Stack group", row.group],
      ["Purpose", row.purpose],
      ["Holder", row.holder],
      ["Holder PID", row.holder_pid ? element("code", [isolatedText(String(row.holder_pid))]) : null],
      ["State", row.state],
      ["Leased at", copyableCode(row.leased_at, "leased_at timestamp")],
      ["Expires at", row.expires_at],
      ["Entry tag", copyableCode(row.tag, "entry tag")],
    ])));
  }

  byId("info-body").replaceChildren(...sections);
  infoDialog.showModal();
  byId("info-close").focus();
}

function closeInfoDialog() {
  infoDialog.close();
  restoreFocus(infoOpener);
  infoOpener = null;
}

byId("info-close").addEventListener("click", closeInfoDialog);
infoDialog.addEventListener("cancel", event => {
  event.preventDefault();
  closeInfoDialog();
});

const themePicker = byId("theme-picker");
themePicker.value = readTheme();
themePicker.addEventListener("change", () => {
  themePicker.value = saveTheme(themePicker.value);
});

// Console and Apps share the page route. A plain click switches the screen
// in place and adds a history entry; a modified click keeps the browser's
// default, such as opening the screen in a new tab.
for (const link of document.querySelectorAll("#screen-nav [data-screen]")) {
  link.addEventListener("click", event => {
    if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    navigate(link.getAttribute("href"));
  });
}
// Back, Forward and fragment changes all fire popstate. While an action
// dialog is open the screen under it stays as it is, with the draft, and
// closeAction applies the address. When the focused control left with the
// previous screen, focus moves to the main region.
window.addEventListener("popstate", () => {
  if (active) {
    locationDeferred = true;
    return;
  }
  applyLocation();
  if (!active && focusLeftScreen()) byId("console").focus({ preventScroll: true });
});
applyLocation();

readDensity();
for (const node of densityButtons) {
  node.prepend(icon(node.dataset.density));
  node.addEventListener("click", () => saveDensity(node.dataset.density));
}

for (const node of driftButtons) {
  node.addEventListener("click", () => {
    driftFilter = driftFilter === node.dataset.drift ? null : node.dataset.drift;
    renderRegistry();
  });
}
// Search, process kind and listener state each re-render from the snapshot, so
// any order of the four filters reaches the same rows.
searchInput.addEventListener("input", () => renderRegistry());
kindSelect.addEventListener("change", () => renderRegistry());
listenerSelect.addEventListener("change", () => renderRegistry());
protocolSelect.addEventListener("change", () => renderRegistry());

for (const [id, open, target] of [
  ["claim-port", openClaimCreate], ["reserve-app", openAppAllocation],
  ["take-lease", openLeaseCreate, false], ["take-stack", openLeaseCreate, true],
  ["add-zone", openZoneCreate], ["sweep-button", openSweep],
]) {
  const node = byId(id);
  node.addEventListener("click", () => startAction(node, open, target));
}

byId("refresh-now").addEventListener("click", () => void refresh({ fresh: true }));
refreshToggle.addEventListener("click", () => {
  paused = !paused;
  refreshToggle.textContent = paused ? "Resume refresh" : "Pause refresh";
  if (!paused) {
    refreshIfRunning();
  } else if (refreshRequest?.automatic && !refreshRequest.forAction) {
    refreshRequest.controller.abort();
    refreshRequest = null;
    byId("retry-refresh").disabled = false;
  }
});
byId("retry-refresh").addEventListener("click", () => void refresh());
byId("retry-history").addEventListener("click", () => void loadHistory());
for (const id of ["reload-console", "dialog-reload"]) {
  byId(id).addEventListener("click", () => window.location.reload());
}

form.addEventListener("submit", submitAction);
form.addEventListener("input", updateDialogControls);
dialogCancel.addEventListener("click", closeAction);
dialogReview.addEventListener("click", reviewScope);
dialogRecover.addEventListener("click", retryRead);
dialogUseCurrent.addEventListener("click", () => {
  acceptCurrentVersion(active, true);
  updateDialogControls();
  const input = fields.querySelector("input:not([readonly]), select");
  (input ?? dialogSubmit).focus();
});
dialog.addEventListener("cancel", event => {
  event.preventDefault();
  if (!active.pending) closeAction();
});

renderAccess();
refreshToggle.disabled = false;
byId("refresh-now").disabled = false;
document.addEventListener("visibilitychange", refreshIfRunning);
scheduleRefresh(refreshSeconds);
void refresh();
