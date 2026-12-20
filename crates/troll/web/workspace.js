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
    "M12 3a9 9 0 1 0 0 18 9 9 0 1 0 0-18M12 11v5M12 8h.01",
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
    about: ["About Troll", 13],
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
      if (row && plan.entries.length > 1) {
        show(
          "Ambiguous port",
          muted(
            "More than one reservation matches this port and protocol. Review the application before making changes.",
          ),
        );
        return;
      }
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
    if (canCheckUI(item)) rowBox.append(btn("Check UI", () => verifyUI(row)));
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
    const logo = appLogo(app);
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
  function appLogo(app) {
    const tone =
      [...app].reduce(
        (n, c) => (Math.imul(n, 31) + c.charCodeAt(0)) >>> 0,
        17,
      ) % 6;
    return box([ico(10 + tone)], "tile tone" + tone);
  }
  function applicationRows(claims) {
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
    return [...groups].sort(([a], [b]) => a.localeCompare(b));
  }
  function applications() {
    const claims = section === "claims";
    const rows = applicationRows(claims);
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
      if (section === "web") scan.className = "primary";
      head.append(scan);
    }
    head.append(...buttons);
    return head;
  }
  const foldedWeb = new Set();
  const knownWebApps = new Set();
  const canCheckUI = ({ live, row }) =>
    live &&
    rowProtocol(row) === "tcp" &&
    loopbackHost(row.bind) &&
    row.web?.scheme !== "https";

  function webRow(item) {
    const { row, name, tier, saved, live, url, verifiedLink } = item;
    const lease = tier === "lease";
    const component = box([
      element("strong", name || row.project),
      element(
        "small",
        lease
          ? "Lease"
          : saved
            ? "Parked"
            : row.role === "service"
              ? "Service"
              : "Permanent",
      ),
    ]);
    const chip = portChip(item);
    chip.textContent = ":" + row.port + " " + rowProtocol(row).toUpperCase();
    const state = saved
      ? "Parked"
      : live
        ? "Listening"
        : row.status === "silent"
          ? "Silent"
          : "Unknown";
    const status = element(
      "span",
      state,
      live ? "web-state good" : "web-state sub",
    );
    const target = box([], "web-target");
    if (url) {
      const open = link([live ? "Open UI" : "Configured link", ico(8)], url);
      open.title = url;
      open.ariaLabel =
        open.textContent + " for " + row.project + " " + name + " at " + url;
      target.append(
        open,
        element(
          "small",
          (verifiedLink ? "Verified" : row.web ? "Configured" : "Likely") +
            " · " +
            new URL(url).pathname,
        ),
      );
    } else if (saved) target.append(muted("Preferred port"));
    else if (!canCheckUI(item) && !lease)
      target.append(muted(row.service || "Reserved"));
    if (canCheckUI(item) && !verifiedLink)
      target.append(btn("Check UI", () => verifyUI(row), "plain"));
    if (lease) {
      const minutes = Math.ceil(leaseTiming(row, Date.now()).seconds / 60);
      target.append(
        element(
          "small",
          minutes > 0 ? "Expires in " + minutes + " min" : "Expired",
          "warm",
        ),
      );
    }
    const toggle = btn(
      [],
      () => parking(row.project, saved ? "reactivate" : "park", row),
      "web-switch",
    );
    toggle.setAttribute("role", "switch");
    toggle.setAttribute("aria-checked", String(!saved));
    toggle.ariaLabel =
      (saved ? "Reactivate " : "Park ") +
      name +
      " port " +
      row.port +
      " in Troll";
    toggle.title = toggle.ariaLabel;
    const controls = line(toggle);
    if (lease) controls.append(action("Renew", openLeaseRenew, row, "plain"));
    if (saved)
      controls.append(
        btn(
          "Info",
          () =>
            show(
              name || row.project,
              muted("Parked · Preferred port " + row.port),
              btn("Reactivate", () => parking(row.project, "reactivate", row)),
            ),
          "plain",
        ),
        btn("Remove", () => parking(row.project, "release", row), "danger"),
      );
    else
      controls.append(
        action("Edit", lease ? openLeaseEdit : openClaimEdit, row, "plain"),
        action(
          "Release",
          lease ? openLeaseRelease : openClaimRelease,
          row,
          "danger",
        ),
      );
    return box([component, chip, status, target, controls], "web-row");
  }

  function webGroup([app, items]) {
    const parked = items.filter((item) => item.saved).length;
    const leases = items.filter((item) => item.tier === "lease").length;
    const counts = [
      items.length + (items.length === 1 ? " port" : " ports"),
      items.filter((item) => item.live).length + " listening",
      leases && leases + " leased",
      parked && parked + " parked",
    ]
      .filter(Boolean)
      .join(" · ");
    const rows = box(items.map(webRow), "web-rows");
    const fold = btn(
      [glyph("M5 9l7 7 7-7")],
      () => {
        if (foldedWeb.has(app)) foldedWeb.delete(app);
        else foldedWeb.add(app);
        updateFold();
      },
      "web-fold",
    );
    function updateFold() {
      rows.hidden = foldedWeb.has(app);
      fold.setAttribute("aria-expanded", String(!rows.hidden));
      fold.ariaLabel = (rows.hidden ? "Expand " : "Collapse ") + app;
    }
    updateFold();
    const reactivate = btn("Reactivate", () => parking(app, "reactivate"));
    reactivate.disabled = !parked;
    const park = btn("Park app", () => parking(app, "park"));
    park.disabled = parked === items.length;
    const manage = btn(
      [glyph("M4 12h.4M12 12h.4M20 12h.4")],
      () => show("Manage " + app, muted(counts), ...items.map(details)),
      "web-manage",
    );
    manage.ariaLabel = "Manage " + app;
    const header = line(
      fold,
      appLogo(app),
      box([element("h2", app), element("small", counts)], "grow"),
      reactivate,
      park,
      btn("Release all", () => parking(app, "release"), "secondary danger"),
      manage,
    );
    header.classList.add("web-head");
    return element("article", [header, rows], "app web-group");
  }

  function webInterfaces() {
    page.append(
      heading(
        "Review web paths and open local interfaces. Group actions include all ports of the app.",
      ),
    );
    const apps = applicationRows(false);
    // A parked, previously detected interface can lose its listener and URL.
    // Retain the group for reactivation without assigning a URL to saved ports.
    const present = new Set(apps.map(([app]) => app));
    for (const app of knownWebApps)
      if (!present.has(app)) knownWebApps.delete(app);
    const groups = apps.filter(([app, items]) => {
      if (
        items.some(
          (i) => i.url || canCheckUI(i) || i.row.reservation?.entry.web,
        )
      )
        knownWebApps.add(app);
      else if (!items.some((i) => i.saved)) knownWebApps.delete(app);
      return (
        knownWebApps.has(app) &&
        matches(
          app,
          ...items.flatMap((i) => [
            i.name,
            i.row.port,
            i.url,
            ...(i.saved ? [] : searchFields(i.tier, i.row)),
          ]),
        )
      );
    });
    const unclaimed = snapshot.ports.unregistered.filter(
      (row) =>
        row.kind !== "system" &&
        detectedWebLink("unregistered", row) &&
        matches(...searchFields("unregistered", row)),
    );
    page.append(...groups.map(webGroup));
    if (unclaimed.length)
      page.append(
        element("h2", "Unclaimed interfaces"),
        ...unclaimed.map(listenerEntry),
      );
    if (!groups.length && !unclaimed.length)
      page.append(
        line(
          muted(
            "No matching interfaces. Edit a claim to set its web scheme and path.",
          ),
          link("Find parked apps", "#/apps"),
        ),
      );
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
      button(
        [element("span", "Copy", "action-label")],
        (e) => copyText(text, e.currentTarget, "Command"),
        { className: "secondary", name: "Copy " + text },
      ),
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
  const installers = [
    [
      "Downloads",
      "Choose the archive for your operating system and processor. Verify it against SHA256SUMS.txt before extracting it.",
    ],
    [
      "macOS / Linux",
      "Review the installer before running it in your terminal.",
      "curl -fsSL https://raw.githubusercontent.com/michelabboud/troll/main/scripts/install.sh | sh",
      "install.sh",
    ],
    [
      "Windows",
      "Review the installer before running it in PowerShell.",
      "irm https://raw.githubusercontent.com/michelabboud/troll/main/scripts/install.ps1 | iex",
      "install.ps1",
    ],
    [
      "Homebrew",
      "Use Homebrew on macOS or Linux.",
      "brew tap michelabboud/troll https://github.com/michelabboud/troll\nbrew install michelabboud/troll/troll",
    ],
    [
      "Cargo",
      "Install the published Rust package using Cargo.",
      "cargo install troll --locked",
    ],
  ];
  let installChoice = 0;

  function outside(label, url, primary = false) {
    const anchor = link([label, ico(8)], url);
    anchor.className = primary ? "outside primary" : "outside";
    return anchor;
  }

  function installPanel() {
    const methods = box([], "install-methods");
    methods.setAttribute("role", "group");
    methods.setAttribute("aria-label", "Installation method");
    const body = box([], "install-body");
    function select(index) {
      installChoice = index;
      Array.from(methods.children).forEach((control, i) =>
        control.setAttribute("aria-pressed", String(i === index)),
      );
      const [, note, cmd, file] = installers[index];
      body.replaceChildren(element("p", note));
      if (cmd) body.append(command(cmd));
      else
        body.append(
          outside("Download from GitHub", repo + "/releases/latest", true),
          element("small", [
            "Linux and macOS · x64 / ARM64",
            element("br"),
            "Windows · x64",
          ]),
        );
      if (file)
        body.append(
          outside("Review " + file, repo + "/blob/main/scripts/" + file),
        );
    }
    installers.forEach(([name], i) =>
      methods.append(btn(name, () => select(i), "method")),
    );
    select(installChoice);
    const serviceLink = link(
      [
        glyph(toolPaths[5]),
        box([
          element("strong", "Install as a service"),
          element("small", "Linux · macOS · Windows"),
        ]),
        glyph("M9 5l7 7-7 7"),
      ],
      "#/service",
    );
    serviceLink.className = "service-link";
    return box(
      [
        element("h2", [glyph(toolPaths[2]), "Install Troll"]),
        methods,
        body,
        serviceLink,
        element("details", [
          element("summary", "Verify your installation"),
          command("troll --version"),
          element("p", [
            "For first-time setup, follow the ",
            outside("quick start guide", repo + "#quick-start"),
            ".",
          ]),
          command("troll init"),
        ]),
        element("details", [
          element("summary", "Upgrade Troll"),
          element(
            "p",
            "Check for a stable release, then confirm the upgrade in your terminal. A running managed service will restart.",
          ),
          command("troll upgrade --check"),
          command("troll upgrade"),
        ]),
      ],
      "panel",
    );
  }

  function about() {
    const version = root.querySelector(".brand .version").textContent;
    const art = element("img");
    art.src = "/hero.webp";
    art.width = 1200;
    art.height = 600;
    art.alt =
      "A green troll checks tickets at the PORTS booth as travelers queue with numbered flags.";
    const intro = box(
      [
        line(element("h1", "About Troll"), element("span", version, "version")),
        element(
          "p",
          "Manage local ports by application. Reserve permanent ports, lease temporary ones and see what’s listening.",
        ),
        box(
          [
            outside("GitHub", repo),
            outside("crates.io", "https://crates.io/crates/troll"),
            outside("Release notes", repo + "/releases"),
          ],
          "about-links",
        ),
        element("small", [
          "Created by Michel Abboud · ",
          outside("MIT license", repo + "/blob/main/LICENSE"),
        ]),
      ],
      "about-intro",
    );
    const issues = repo + "/issues";
    const versionInfo = "Troll " + version + " · Web UI";
    const copyVersion = btn("Copy version details", async () => {
      try {
        await navigator.clipboard.writeText(versionInfo);
        copyVersion.textContent = "Version copied";
        setTimeout(() => {
          copyVersion.textContent = "Copy version details";
        }, 1500);
      } catch {
        show(
          "Version details",
          element("p", "Select and copy this text."),
          element("code", versionInfo),
        );
      }
    });
    copyVersion.setAttribute("aria-live", "polite");
    const feedback = box(
      [
        element("h2", [
          glyph(
            "M4 3h16a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2H9l-6 4V5a2 2 0 0 1 1-2z",
          ),
          "Questions & feedback",
        ]),
        element("p", [
          "Have a question, a bug to report or a feature request? Please ",
          outside("search existing issues", issues),
          " first, then open a GitHub issue.",
        ]),
        box(
          [outside("Open an issue", issues + "/new", true), copyVersion],
          "about-links",
        ),
        element(
          "small",
          "Review details before posting. Leave out tokens and private project names.",
        ),
        box(
          [
            outside(
              "Report a security issue privately",
              repo + "/security/policy",
            ),
          ],
          "security-line",
        ),
      ],
      "panel",
    );
    page.append(
      box(
        [
          box([art, intro], "about-banner"),
          box([installPanel(), feedback], "about-columns"),
          element(
            "footer",
            [
              element("span", "© 2026 Michel Abboud"),
              link("API Docs", "/docs"),
              outside("Contribute", repo + "/blob/main/CONTRIBUTING.md"),
            ],
            "about-footer",
          ),
        ],
        "about-content",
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
    else if (section === "web") webInterfaces();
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
