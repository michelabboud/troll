"use strict";
(() => {
  if (new URLSearchParams(location.search).has("screen")) return;
  const paths = [
    "M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z",
    "M3 4h18v16H3z M3 9h18 M7 6.5h.1 M10 6.5h.1",
    "M3 4h18v6H3z M3 14h18v6H3z M7 7h.1 M7 17h.1",
    "M3 12a9 9 0 1 0 3-6L3 9M3 3v6h6 M12 7v5l4 2",
    "M4 12a8 8 0 1 0 16 0 8 8 0 1 0-16 0M6 6l12 12",
    "M7 3v5m10-5v5M5 8h14v4a7 7 0 0 1-14 0zM12 19v3",
    "M18 10a8 8 0 1 1-16 0 8 8 0 1 1 16 0 M16 16l6 6",
    "M3 8V4h5M16 4h5v4M21 16v4h-5M8 20H3v-4M2 12h5l3-5 4 10 3-5h5",
    "M5 19L19 5M6 5h13v13",
    "M4 6h16M4 12h16M4 18h16",
    "M12 2Q13 11 22 12Q13 13 12 22Q11 13 2 12Q11 11 12 2M19 2v5M16.5 4.5h5",
    "M12 2L22 8 12 14 2 8ZM2 13l10 6 10-6M2 17l10 6 10-6",
    "M2 16l4-8 4 12 4-16 4 12 4-8",
    "M3 4q5-2 9 2 4-4 9-2v15q-5-2-9 2-4-4-9-2zM12 6v15",
    "M12 2l9 5v10l-9 5-9-5V7zM3 7l9 5 9-5M12 12v10",
    "M4 4h16v16H4ZM4 16l6-6 4 4 2-2 4 4M16 8h.1",
    "M3 4h18v13H3zM8 21h8M12 17v4",
  ];

  const toolPaths = [
    "M3 4v5a5 5 0 0 0 10 0V4M3 4h2m6 0h2M8 14v1a6 6 0 0 0 12 0v-2M20 13a2.5 2.5 0 1 1 0-5 2.5 2.5 0 0 1 0 5Z",
    "M3 10a9 9 0 0 1 15-5l3 3m0-5v5h-5M21 14a9 9 0 0 1-15 5l-3-3m0 5v-5h5",
    "M12 2v13m-5-5 5 5 5-5M4 14v5q0 2 2 2h12q2 0 2-2v-5",
    "M12 3v8M6 6a9 9 0 1 0 12 0",
    "M8 3v5m8-5v5M5 8h14v3a7 7 0 0 1-14 0ZM12 18v4",
    "M3 4h18v6H3z M3 14h18v6H3z M7 7h.2 M7 17h.2 M11 7h6 M11 17h6",
    "M9 3h6v6H9zM2 16h6v5H2zM16 16h6v5h-6zM12 9v4M5 16v-3h14v3",
    "M4 3v18l13-9zM20 5v14",
    "M5 2h9l5 5v15H5zM14 2v6h5M8 12h8M8 16h5",
    "M3 4h18v16H3zM6 9l3 3-3 3M12 15h5",
  ];
  const toolsCatalog = [
    [
      "Doctor",
      "Check your local registry for duplicate allocations and silent claims.",
      "Run checks",
      "troll doctor",
    ],
    [
      "Sync manifest",
      "Compare troll.toml with the current apps.",
      "Preview sync",
      "troll sync --dry-run",
    ],
    [
      "Import legacy claims",
      "Review an import and skip occupied ports.",
      "Preview import",
      "troll import-legacy ./claims --dry-run",
    ],
    [
      "Initialize Troll",
      "Configure the lease range and reserve the console port.",
      "Terminal guide",
      "troll init",
      "troll init --yes",
      "troll init --yes --service",
    ],
    [
      "Integrations",
      "Prepare a Codex or Claude Code plugin, or write a Linux user service unit.",
      "Terminal guide",
      "troll setup codex",
      "troll setup claude",
      "troll setup service",
    ],
    [
      "Local server",
      "Start the web console on a system-assigned local port.",
      "Terminal guide",
      "troll serve --bind 127.0.0.1 --port 0",
    ],
    [
      "Model Context Protocol",
      "Start the MCP server over standard input and output.",
      "Terminal guide",
      "troll mcp",
    ],
    [
      "Run with a lease",
      "Give a command a temporary port and release it when the command exits.",
      "Terminal guide",
      "troll with --project demo --for 1h --heartbeat -- printenv PORT",
      "troll with --group web,api -- printenv PORT_WEB PORT_API",
    ],
    [
      "Environment files",
      "Print component assignments or update a project’s .env file.",
      "Terminal guide",
      "troll env demo",
      "troll env demo --write .env",
      "troll sync --file troll.toml --write-env .env",
    ],
    [
      "Command reference",
      "Browse options, output formats, version and agent guidance.",
      "View commands",
      "troll --help",
      "troll --version",
      "troll --llm-guide --full",
      "troll list --json",
      "troll list --color auto",
      "troll list --no-ansi-colors",
    ],
  ];
  const root = byId("workspace"),
    page = byId("page"),
    sheet = byId("sheet");
  const box = (content, cls) => element("div", content, cls);
  const btn = (label, run, cls = "secondary") =>
    button(label, run, { className: cls });
  const action = (label, open, data, cls) =>
    btn(label, (e) => startAction(e.currentTarget, open, data), cls);
  const line = (...children) => box(children, "line");
  const muted = (text) => element("span", text, "sub");
  const link = (text, url) => {
    const a = element("a", text);
    a.href = url;
    if (!url.startsWith("#")) {
      a.target = "_blank";
      a.rel = "noopener noreferrer";
    }
    return a;
  };
  function glyph(d) {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    const path = document.createElementNS(svg.namespaceURI, "path");
    path.setAttribute("d", d);
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    svg.classList.add("glyph");
    svg.append(path);
    return svg;
  }
  const ico = (index) => glyph(paths[index]);
  const screens = {
    apps: ["Applications", 0],
    web: ["Web interfaces", 1],
    claims: ["Claims & services", 2],
    leases: ["Leases & stacks", 3],
    unclaimed: ["Unclaimed", 7],
    zones: ["Red zones", 4],
    history: ["History", 3],
    tools: ["Tools & setup", 14],
    service: ["Service manager", 5],
    system: ["System ports", 16],
    about: ["About", 13],
  };
  let section,
    filter = "All apps",
    cards = readDensity() === "cards",
    access,
    query = "",
    revision = 0;
  const expanded = new Set();
  const repo = "https://github.com/michelabboud/troll";
  const api = (path, body, method = "POST") =>
    requestJson("/api/v1/" + path, body ? { method, body } : {});
  const message = (error) => showActionResult(error.message, "error");
  function show(title, ...body) {
    sheet.replaceChildren(
      line(
        element("h2", title, "grow"),
        btn("Close", () => sheet.close()),
      ),
      ...body,
    );
    sheet.querySelector("h2").id = "sheetTitle";
    if (!sheet.open) sheet.showModal();
  }
  function choose(label, options, value, change) {
    const select = element("select");
    select.ariaLabel = label;
    for (const [id, text] of Object.entries(options))
      select.add(new Option(text, id, false, id === value));
    select.onchange = () => change(select.value);
    return select;
  }
  function navigation() {
    const nav = root.querySelector("nav");
    for (const [id, [title, n]] of Object.entries(screens)) {
      if (id === "apps" || id === "claims" || id === "tools")
        nav.append(
          element(
            "small",
            id === "apps"
              ? "Workspace"
              : id === "claims"
                ? "Port management"
                : "Administration",
          ),
        );
      nav.append(link([ico(n), title], "#/" + id));
    }
    byId("host").append(
      ico(16),
      box(["Local machine", element("small", location.host)]),
    );
    for (let x = 0; x < 232; x += 10) {
      const tree = document.createElementNS(
        "http://www.w3.org/2000/svg",
        "path",
      );
      const y =
        107 + Math.round(8 * Math.sin(x / 49) - Math.max(0, x - 160) / 4);
      tree.setAttribute("d", `M${x} ${y}l-7 22v35h14v-35z`);
      tree.setAttribute("fill", "#111518");
      byId("trees").append(tree);
    }
  }
  const modes = {
    off: "Off",
    "read-only": "Read only",
    "read-write": "Allowed",
  };
  const mcp = btn("MCP …", accessPanel),
    http = btn("API …", accessPanel);
  function setAccess(data) {
    access = data;
    mcp.textContent = "MCP  " + (modes[data?.mcp] || "Unknown");
    http.textContent = "API  " + (modes[data?.http_api] || "Unknown");
  }
  async function readAccess() {
    try {
      setAccess(await api("access"));
    } catch {
      setAccess(null);
    }
  }
  async function accessPanel() {
    await readAccess();
    if (!access)
      return show(
        "Access unavailable",
        muted("Reload the dashboard or check the local policy file."),
      );
    const a = choose("External HTTP API", modes, access.http_api, () => {});
    const b = choose("MCP tools", modes, access.mcp, () => {});
    const warning = box([], "danger");
    const save = btn(
      "Save access",
      async () => {
        save.disabled = true;
        try {
          setAccess(
            await api("access", { http_api: a.value, mcp: b.value }, "PATCH"),
          );
          sheet.close();
          showActionResult("Integration access updated.");
        } catch (e) {
          warning.textContent = e.message;
          save.disabled = false;
        }
      },
      "primary",
    );
    show(
      "Integration access",
      muted(
        "Changes apply to new requests. The dashboard stays available. MCP runs through your client over standard I/O. These settings show permissions, not client connections.",
      ),
      line(
        element("label", ["External HTTP API ", a]),
        element("label", ["MCP tools ", b]),
      ),
      warning,
      line(
        link("Swagger UI ↗", "/docs"),
        link("OpenAPI JSON", "/openapi.json"),
        save,
      ),
    );
  }
  function toolbar() {
    const search = element("input");
    search.type = "search";
    search.placeholder = "Search apps, ports or services";
    search.ariaLabel = search.placeholder;
    search.oninput = () => {
      query = search.value.toLowerCase().trim();
      render();
    };
    document.addEventListener("keydown", (e) => {
      if (
        e.key === "/" &&
        !document.querySelector("dialog[open]") &&
        e.target !== search
      ) {
        e.preventDefault();
        search.focus();
      }
    });
    const theme = choose(
      "Appearance",
      {
        system: "Auto",
        graphite: "Dark · Mint",
        slate: "Dark · Slate",
        harbor: "Dark · Harbor",
        daylight: "Light · Mint",
        meridian: "Light · Meridian",
        parchment: "Light · Parchment",
      },
      readTheme(),
      (v) => {
        themePicker.value = saveTheme(v);
      },
    );
    const pause = btn("Pause", () => {
      refreshToggle.click();
      pause.textContent = paused ? "Resume" : "Pause";
    });
    pause.title = "Pause or resume automatic refresh";
    byId("toolbar").append(
      box([ico(6), search], "find"),
      mcp,
      http,
      pause,
      theme,
    );
  }
  function checkPort() {
    const port = element("input");
    port.type = "number";
    port.min = 1;
    port.max = 65535;
    port.required = true;
    port.placeholder = "Port number";
    port.ariaLabel = "Port number";
    const proto = choose(
      "Protocol",
      { tcp: "TCP", udp: "UDP" },
      "tcp",
      () => {},
    );
    const result = element("pre");
    const check = btn(
      "Check",
      async () => {
        if (!port.reportValidity()) return;
        check.disabled = true;
        try {
          result.textContent = JSON.stringify(
            await api("ports/" + port.valueAsNumber + "?proto=" + proto.value),
            null,
            2,
          );
        } catch (e) {
          result.textContent = e.message;
        } finally {
          check.disabled = false;
        }
      },
      "primary",
    );
    show("Check a local port", line(port, proto, check), result);
  }
  async function parking(app, verb, row) {
    const target = { app, scope: section === "claims" ? "claims" : "all" };
    if (row?.reservation) target.id = row.id;
    else if (row)
      Object.assign(target, { port: row.port, protocol: rowProtocol(row) });
    const label = {
      park: "Park",
      reactivate: "Reactivate",
      release: "Release",
    }[verb];
    try {
      const plan = await api("parking/preview", { ...target, action: verb });
      const confirm = element("input");
      confirm.placeholder = app;
      confirm.ariaLabel = "Type the application name to release";
      const error = box([], "danger");
      const submit = btn(
        verb === "reactivate" && plan.changed
          ? "Accept replacements and reactivate"
          : label,
        async () => {
          const body = { ...target, expected_tag: plan.expected_tag };
          if (verb === "release") body.confirm = confirm.value;
          if (verb === "reactivate")
            Object.assign(body, {
              entries: plan.entries,
              confirm_replacements: plan.changed,
            });
          submit.disabled = true;
          try {
            await api("parking/" + verb, body);
            sheet.close();
            showActionResult(app + " updated.");
            await refresh({ fresh: true });
          } catch (e) {
            error.textContent = e.message + " Close and preview again.";
          }
        },
        verb === "release" ? "secondary danger" : "primary",
      );
      submit.disabled =
        !plan.complete || !plan.entries.length || verb === "release";
      confirm.oninput = () => {
        submit.disabled =
          confirm.value !== app || !plan.complete || !plan.entries.length;
      };
      const description = {
        park: "Free these reservations and keep the components. Running processes continue. First use upgrades the registry to schema 4. Update older Troll clients before parking.",
        reactivate:
          "Reuse available ports and review replacements below. Update any affected application settings after reactivation.",
        release:
          "Remove these reservations and saved components. Running processes continue. Type " +
          app +
          " to confirm.",
      };
      show(
        label + " · " + app,
        muted(description[verb]),
        ...plan.entries.map((p) =>
          line(
            element("strong", p.component || p.kind),
            element(
              "code",
              p.protocol +
                " :" +
                p.old_port +
                (verb === "reactivate"
                  ? " → " + (p.port ?? "unavailable")
                  : ""),
            ),
            muted(p.reason),
          ),
        ),
        ...(verb === "release" ? [confirm] : []),
        !plan.complete
          ? muted("This plan could not be completed safely.")
          : error,
        submit,
      );
    } catch (e) {
      message(e);
    }
  }

  function matches(...values) {
    const text = values.join(" ").toLowerCase();
    return query.split(/\s+/).every((term) => text.includes(term));
  }
  const verified = new Map();
  async function verifyUI(row) {
    const path = row.web?.path || "/";
    const check = btn(
      "Check HTTP",
      async () => {
        check.disabled = true;
        try {
          const result = await api("web-check", {
            port: row.port,
            tag: row.tag,
          });
          const url =
            claimLink(row) ||
            "http://" + loopbackHost(row.bind) + ":" + row.port + "/";
          if (result.html)
            verified.set(row.tag, { url, until: Date.now() + 60000 });
          else verified.delete(row.tag);
          show(
            "Web check · " + row.project,
            muted(
              result.status
                ? "HTTP " + result.status
                : "No HTTP response within the check limit.",
            ),
            result.html
              ? link("HTML confirmed · Open UI ↗", url)
              : muted(
                  "No HTML confirmed. Some UIs require HTTPS, another path or a GET request.",
                ),
          );
          render();
        } catch (e) {
          show("Web check unavailable", muted(e.message));
        }
      },
      "primary",
    );
    show(
      "Check web interface",
      muted(
        "Send one HTTP HEAD request to " +
          loopbackHost(row.bind) +
          ":" +
          row.port +
          path +
          " without credentials. Only check an application you own. No redirects are followed.",
      ),
      check,
    );
  }
  function record(tier, row) {
    const saved = tier === "saved",
      live = row.status === "listening";
    const name =
      row.component ||
      row.service ||
      row.purpose ||
      row.reservation?.entry.service ||
      row.reservation?.entry.purpose ||
      row.kind;
    const evidence = verified.get(row.tag);
    const verifiedLink =
      live && evidence?.until > Date.now() ? evidence.url : null;
    if (!verifiedLink) verified.delete(row.tag);
    const url = saved
      ? null
      : verifiedLink || claimLink(row) || detectedWebLink(tier, row);
    return { tier, row, name, saved, live, url, verifiedLink };
  }
  function portChip({ row, tier, saved, name }) {
    const b = btn(
      [...(tier === "lease" ? [ico(3)] : []), ":" + portDisplay(row)],
      (e) =>
        saved
          ? parking(row.project, "reactivate", row)
          : openInfoDialog(tier, row, e.currentTarget),
      saved ? "chip parked" : "chip",
    );
    b.title = name + " · " + (saved ? "Parked" : row.status);
    return b;
  }
  function details(item) {
    const { tier, row, saved, name, url, live } = item;
    const lease = tier === "lease";
    const text = box(
      [
        element("strong", name),
        element(
          "small",
          saved
            ? "Parked"
            : (lease ? "Lease" : "Claim") +
                " · " +
                row.status +
                (row.listeners.length
                  ? " · " +
                    row.listeners
                      .flatMap((l) => l.owners.map((o) => o.name))
                      .filter(Boolean)
                      .join(", ")
                  : ""),
        ),
      ],
      "grow",
    );
    const rowBox = line(portChip(item), text);
    rowBox.classList.add("component");
    if (url)
      rowBox.append(
        link(
          (item.verifiedLink ? "Verified" : row.web ? "Configured" : "Likely") +
            (live ? " UI ↗" : " link ↗"),
          url,
        ),
      );
    if (
      live &&
      rowProtocol(row) === "tcp" &&
      loopbackHost(row.bind) &&
      row.web?.scheme !== "https"
    )
      rowBox.append(btn("Check UI", () => verifyUI(row)));
    if (lease)
      rowBox.append(
        expiryFacts(row, Date.now()),
        action("Renew", openLeaseRenew, row),
      );
    if (!saved)
      rowBox.append(action("Edit", lease ? openLeaseEdit : openClaimEdit, row));
    rowBox.append(
      btn(saved ? "Reactivate" : "Park", () =>
        parking(row.project, saved ? "reactivate" : "park", row),
      ),
    );
    rowBox.append(
      saved
        ? btn(
            "Release",
            () => parking(row.project, "release", row),
            "secondary danger",
          )
        : action(
            "Release",
            lease ? openLeaseRelease : openClaimRelease,
            row,
            "secondary danger",
          ),
    );
    return rowBox;
  }
  function appGroup([app, items]) {
    const saved = items.filter((i) => i.saved).length,
      active = items.length - saved;
    const live = items.filter((i) => i.live).length;
    const links = items
      .filter((i) => i.url)
      .sort((a, b) => Number(b.live) - Number(a.live));
    const status = !active
      ? "Parked"
      : live === active
        ? "Running"
        : live
          ? "Partial"
          : items.some((i) => i.row.status === "unknown")
            ? "Unknown"
            : "Offline";
    const summary = element(
      "span",
      "●  " + status,
      live === active && active ? "good" : live ? "warm" : "sub",
    );
    const tone =
      [...app].reduce(
        (n, c) => (Math.imul(n, 31) + c.charCodeAt(0)) >>> 0,
        17,
      ) % 6;
    const logo = box([ico(10 + tone)], "tile tone" + tone);
    const name = element("h2", app);
    const subtitle = muted(
      items
        .map((i) => i.name)
        .filter(Boolean)
        .join(" · "),
    );
    const content = box([], "panel app");
    const manage = () => {
      expanded.has(app) ? expanded.delete(app) : expanded.add(app);
      render();
    };
    const open = expanded.has(app);
    if (cards && section === "apps" && !open) {
      const head = line(logo, summary);
      head.classList.add("spread");
      const chips = line(...items.map(portChip));
      const expires = items
        .filter((i) => i.tier === "lease")
        .map((i) => leaseTiming(i.row, Date.now()).seconds);
      const mins = Math.ceil(Math.min(...expires) / 60);
      const note =
        mins <= 120
          ? element(
              "span",
              mins <= 0 ? "Expired" : "Expires in " + mins + " min",
              "warm",
            )
          : muted(saved ? saved + " parked" : active + " reserved");
      const stats = line(muted(live + " of " + active + " listening"), note);
      stats.classList.add("spread");
      const first = links[0];
      const left = first
        ? link([first.live ? "Open UI" : "Configured link", ico(8)], first.url)
        : items.some((i) => i.tier === "permanent")
          ? action(
              "Set UI path",
              openClaimEdit,
              items.find((i) => i.tier === "permanent").row,
              "plain",
            )
          : saved
            ? btn("Reactivate", () => parking(app, "reactivate"), "plain")
            : action("Claim port", openClaimCreate, undefined, "plain");
      const footer = line(left, btn("Manage  ›", manage, "plain"));
      footer.classList.add("foot");
      content.append(head, name, subtitle, chips, stats, footer);
    } else {
      content.classList.add("wide");
      const head = line(logo, box([name, summary], "grow"));
      if (items.some((i) => i.tier === "permanent"))
        head.append(action("+ Component", openAppAllocation, app));
      const env = envTextForRows(
        items.filter((i) => i.tier === "permanent").map((i) => i.row),
      );
      if (env)
        head.append(
          btn("Copy env", (e) => copyText(env, e.currentTarget, "Environment")),
        );
      if (links.length > 1)
        head.append(
          btn("Open all UIs", () =>
            openAllLinks(
              links.map((i) => i.url),
              app,
            ),
          ),
        );
      if (active) head.append(btn("Park all", () => parking(app, "park")));
      if (saved)
        head.append(btn("Reactivate", () => parking(app, "reactivate")));
      head.append(
        btn("Release all", () => parking(app, "release"), "secondary danger"),
      );
      if (cards && section === "apps") head.append(btn("Collapse", manage));
      content.append(head, ...items.map(details));
    }
    return content;
  }
  function applications() {
    const claims = section === "claims";
    const items = [
      ...snapshot.permanent.map((r) => record("permanent", r)),
      ...(claims ? [] : snapshot.ports.leases.map((r) => record("lease", r))),
      ...snapshot.saved
        .filter((r) => !claims || r.kind === "claim")
        .map((r) => record("saved", r)),
    ];
    const groups = new Map();
    for (const item of items) {
      if (!groups.has(item.row.project)) groups.set(item.row.project, []);
      groups.get(item.row.project).push(item);
    }
    const rows = [...groups].sort(([a], [b]) => a.localeCompare(b));
    const filters = {
      "All apps": () => true,
      Running: (x) => x.some((i) => i.live),
      "Web UI": (x) => x.some((i) => i.url),
      Offline: (x) =>
        x.every((i) => i.saved || i.row.status === "silent") &&
        x.some((i) => !i.saved),
      Parked: (x) => x.some((i) => i.saved),
    };
    const count = (k) => rows.filter(([, x]) => filters[k](x)).length;
    const summary = claims
      ? "Permanent reservations by application"
      : `${rows.length} applications · ${count("Running")} running · ${count("Web UI")} with web interfaces`;
    const actions = line(
      action("+ Claim port", openClaimCreate),
      action("+ Lease port", openLeaseCreate, false),
      btn("Check port", checkPort),
      btn("More actions", () =>
        show(
          "More actions",
          ...[
            ["Lease a stack", openLeaseCreate, true],
            ["Add red zone", openZoneCreate],
            ["Sweep leases", openSweep],
          ].map(([title, fn, arg]) =>
            btn(title, (e) => {
              sheet.close();
              startAction(e.currentTarget, fn, arg);
            }),
          ),
          link("Detailed registry", "/?screen=console"),
        ),
      ),
    );
    const exp = snapshot.drift.counts.leases_expiring;
    if (exp) actions.append(link(exp + " expiring soon ›", "#/leases"));
    const tabs = line(
      ...Object.entries(filters).map(([k, fn]) =>
        btn(
          k + "  " + count(k),
          () => {
            filter = k;
            render();
          },
          filter === k ? "tab selected" : "tab",
        ),
      ),
    );
    tabs.classList.add("tabs");
    if (!claims)
      tabs.append(
        box([], "grow"),
        ...["Cards", "List"].map((t, i) =>
          btn(
            [ico(i ? 9 : 0), t],
            () => {
              cards = !i;
              saveDensity(cards ? "cards" : "list");
              expanded.clear();
              render();
            },
            cards === !i ? "selected" : "secondary",
          ),
        ),
      );
    const filtered = rows.filter(
      ([app, x]) =>
        filters[filter](x) &&
        matches(
          app,
          ...x.flatMap((i) =>
            i.saved ? [i.name, i.row.port] : searchFields(i.tier, i.row),
          ),
        ),
    );
    page.append(
      heading(
        summary,
        action("+ Add app", openAppAllocation, undefined, "primary"),
      ),
      actions,
      tabs,
    );
    if (filtered.length)
      page.append(
        box(filtered.map(appGroup), cards && !claims ? "cards" : "stacked"),
      );
    else
      page.append(
        box(
          [
            element(
              "h2",
              rows.length
                ? "No matching applications"
                : "Add your first application",
            ),
            muted(
              rows.length
                ? "Try another filter or search term."
                : "Reserve permanent component ports or take a temporary lease.",
            ),
          ],
          "panel",
        ),
      );
  }
  function heading(description, ...buttons) {
    const head = line(
      box([element("h1", screens[section][0]), muted(description)], "grow"),
    );
    if (
      snapshot &&
      !["tools", "service", "about", "history"].includes(section)
    ) {
      const scan = btn([ico(7), "Scan local ports"], async () => {
        scan.disabled = true;
        if (await refresh({ fresh: true }))
          showActionResult(
            "Local listener scan updated at " +
              byId("last-refresh").textContent +
              ".",
          );
        scan.disabled = false;
      });
      head.append(scan);
    }
    head.append(...buttons);
    return head;
  }
  function registry() {
    const now = Date.now(),
      match = matchingRows(now);
    const p = snapshot.ports;
    let rows = [];
    if (section === "leases") {
      page.append(
        heading(
          "Temporary allocations and renewal",
          action("Lease stack", openLeaseCreate, true),
          action("+ Lease port", openLeaseCreate, false, "primary"),
          action("Sweep", openSweep),
        ),
      );
      rows = [
        ...[...snapshot.stacks.values()]
          .filter((x) => x.some((r) => matches(...searchFields("lease", r))))
          .map((x) => stackPanel(x, match)),
        ...p.leases
          .filter((r) => !r.group && matches(...searchFields("lease", r)))
          .map((r) => leaseEntry(r, false, match)),
      ];
    } else if (section === "zones") {
      page.append(
        heading(
          "Protect reserved ranges from automatic allocation",
          action("+ Add zone", openZoneCreate, undefined, "primary"),
        ),
      );
      rows = snapshot.zones
        .filter((z) => matches(z.label, JSON.stringify(z)))
        .map(zoneEntry);
    } else if (section === "history") {
      page.append(heading("Removed entries from the last 30 days"));
      if (!historySnapshot) {
        page.append(muted("Loading history…"));
        return;
      }
      rows = historySnapshot.entries
        .filter((r) => matches(JSON.stringify(r)))
        .map((r) => historyEntry(r, now));
    } else if (section === "web") {
      page.append(
        heading(
          "Check a listening app for HTML, or edit a claim to set its scheme and path.",
        ),
      );
      rows = [
        ...snapshot.permanent.map((r) => record("permanent", r)),
        ...p.leases.map((r) => record("lease", r)),
      ]
        .filter(
          (i) =>
            (i.url ||
              (i.live &&
                rowProtocol(i.row) === "tcp" &&
                loopbackHost(i.row.bind))) &&
            matches(...searchFields(i.tier, i.row)),
        )
        .map((i) =>
          box([element("strong", i.row.project), details(i)], "panel"),
        );
      rows.push(
        ...p.unregistered
          .filter(
            (r) =>
              r.kind !== "system" &&
              detectedWebLink("unregistered", r) &&
              matches(...searchFields("unregistered", r)),
          )
          .map(listenerEntry),
      );
    } else {
      page.append(
        heading(
          "Local listeners outside the registry",
          btn("Check port", checkPort),
        ),
      );
      rows = p.unregistered
        .filter(
          (r) =>
            (r.kind === "system") === (section === "system") &&
            matches(...searchFields("unregistered", r)),
        )
        .map(listenerEntry);
    }
    page.append(
      box(rows.length ? rows : [muted("No matching entries.")], "stacked"),
    );
  }

  function command(text) {
    return line(
      element("code", text, "grow"),
      btn("Copy", (e) => copyText(text, e.currentTarget, "Command")),
    );
  }
  function tools() {
    page.append(
      heading(
        "Copy terminal commands for tasks that need a local shell or project files.",
      ),
      line(
        link("Swagger UI ↗", "/docs"),
        link("OpenAPI JSON", "/openapi.json"),
        link("Detailed registry ↗", "/?screen=console"),
        link("Service manager", "#/service"),
      ),
    );
    const grid = box([], "cards");
    toolsCatalog.forEach(([title, description, , ...commands], i) => {
      if (!matches(title, description, ...commands)) return;
      const open = () => {
        const body = [
          muted(
            description + " Review paths and example names before running.",
          ),
          ...commands.map(command),
        ];
        if (i === 9) {
          const output = box([muted("Loading command reference…")]);
          body.push(output);
          fetch("/cli.json", { mode: "same-origin", redirect: "error" })
            .then((res) => res.json())
            .then((help) => {
              const panel = box([]);
              const update = (t) =>
                panel.replaceChildren(
                  command(t + " --help"),
                  element("pre", help[t]),
                );
              output.replaceChildren(
                choose(
                  "CLI command",
                  Object.fromEntries(Object.keys(help).map((t) => [t, t])),
                  "troll",
                  update,
                ),
                panel,
              );
              update("troll");
            })
            .catch(() => {
              output.textContent =
                "Command reference unavailable. Run troll --help.";
            });
        }
        show(title, ...body);
      };
      grid.append(
        btn(
          [
            box([glyph(toolPaths[i])], "tile tone" + (i % 6)),
            element("strong", title),
            muted(description),
          ],
          open,
          "panel tool",
        ),
      );
    });
    page.append(grid);
  }
  function about() {
    const art = element("img");
    art.src = "/hero.webp";
    art.alt = "Troll · local port management";
    page.append(
      heading(
        "Local port registry · " +
          root.querySelector(".version").textContent +
          " · MIT · Michel Abboud",
      ),
      art,
      line(
        link("GitHub ↗", repo),
        link("crates.io ↗", "https://crates.io/crates/troll"),
        link("Releases ↗", repo + "/releases"),
        link("Swagger UI ↗", "/docs"),
      ),
      box(
        [
          element("h2", "Install Troll"),
          muted(
            "Download the release for Linux, macOS or Windows, or install with a package manager.",
          ),
          line(
            link("Download binaries ↗", repo + "/releases/latest"),
            link("Installation guide ↗", repo + "#quick-start"),
          ),
          command("brew install michelabboud/troll/troll"),
          command("cargo install troll --locked"),
          command("troll init"),
          element("h2", "Upgrade Troll"),
          muted("Check the latest stable release. Run the upgrade in a terminal to review the installation and restart the managed service."),
          command("troll upgrade --check"),
          command("troll upgrade"),
          link("Install as a service ›", "#/service"),
        ],
        "panel stacked",
      ),
      box(
        [
          element("h2", "Questions or requests?"),
          muted(
            "Open a GitHub issue for questions, bug reports and feature requests. Remove private registry data first.",
          ),
          line(
            link("Open an issue ↗", repo + "/issues/new"),
            link("Report a security concern ↗", repo + "/security/policy"),
          ),
        ],
        "panel stacked",
      ),
    );
  }
  function render() {
    const focus = page.contains(document.activeElement)
      ? document.activeElement
      : null;
    const key = focus?.dataset.focusKey;
    const previous = focus
      ? [...page.querySelectorAll("button,a")].indexOf(focus)
      : -1;
    page.replaceChildren();
    if (section === "tools") tools();
    else if (section === "about") about();
    else if (section === "service") {
      const target = box([]);
      page.append(
        heading("Review installation, startup and service status"),
        target,
      );
      window.TrollService.render(target);
    } else if (!snapshot) page.append(heading("Reading the local registry…"));
    else if (["apps", "claims"].includes(section)) applications();
    else registry();
    // Native registry rows are also used by the detailed view. Keep anchors unique.
    for (const node of page.querySelectorAll("[id]"))
      node.id = "workspace-" + node.id;
    if (focus) {
      const next = key
        ? [...page.querySelectorAll("[data-focus-key]")].find(
            (n) => n.dataset.focusKey === key,
          )
        : page.querySelectorAll("button,a")[previous];
      if (next?.textContent === focus.textContent)
        next.focus({ preventScroll: true });
    }
  }
  function route() {
    if (location.hash === "#content") {
      byId("content").focus();
      return;
    }
    const id = location.hash.slice(2);
    section = Object.hasOwn(screens, id) ? id : "apps";
    filter = "All apps";
    query = "";
    root.querySelector(".find input").value = "";
    root.querySelector(".find").hidden = ["about", "service"].includes(section);
    root
      .querySelectorAll("nav a")
      .forEach((a) =>
        a.setAttribute(
          "aria-current",
          a.hash === "#/" + section ? "page" : "false",
        ),
      );
    document.title = screens[section][0] + " · Troll";
    sheet.close();
    render();
    if (section === "history") void readHistory();
    window.scrollTo(0, 0);
  }
  async function readHistory() {
    const result = await loadHistory();
    if (section === "history") {
      if (result) render();
      else
        page.replaceChildren(
          heading("History unavailable", btn("Retry", readHistory)),
        );
    }
  }
  byId("advanced").hidden = true;
  root.hidden = false;
  for (const id of [
    "fetch-error",
    "scan-warning",
    "access-warning",
    "action-result",
  ])
    byId("notices").append(byId(id));
  navigation();
  toolbar();
  window.addEventListener("hashchange", route);
  window.TrollWorkspace = {
    refresh() {
      if (++revision % 3 === 0) void readAccess();
      if (section === "history") void readHistory();
      else if (!["tools", "about", "service"].includes(section)) render();
    },
  };
  route();
  void readAccess();
})();
