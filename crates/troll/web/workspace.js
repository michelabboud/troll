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
    const side = root.querySelector("aside");
    const drawer = element("dialog", [], "nav-drawer");
    drawer.id = "navigation-drawer";
    drawer.ariaLabel = "Navigation";
    root.append(drawer);
    const menu = btn(
      [ico(9)],
      () => {
        drawer.append(side);
        drawer.showModal();
        menu.setAttribute("aria-expanded", "true");
      },
      "nav-opener",
    );
    menu.setAttribute("aria-controls", drawer.id);
    menu.setAttribute("aria-expanded", "false");
    menu.ariaLabel = "Navigation";
    byId("toolbar").append(menu);
    const close = btn(
      [glyph("M5 5l14 14M5 19L19 5")],
      () => drawer.close(),
      "nav-close",
    );
    close.ariaLabel = "Close navigation";
    side.querySelector(".brand").append(close);
    drawer.addEventListener("close", () => {
      root.insertBefore(side, root.querySelector(".desk"));
      menu.setAttribute("aria-expanded", "false");
    });
    drawer.addEventListener("click", (event) => {
      if (
        event.target === drawer &&
        event.clientX > drawer.getBoundingClientRect().right
      )
        drawer.close();
      if (event.target.closest('a[href^="#/"]')) {
        drawer.close();
        byId("content").focus({ preventScroll: true });
      }
    });
    window.addEventListener("hashchange", () => {
      if (drawer.open) drawer.close();
    });
    matchMedia("(max-width: 760px)").addEventListener("change", () => {
      if (drawer.open) drawer.close();
    });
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
    mcp.dataset.policy = data?.mcp || "unknown";
    http.dataset.policy = data?.http_api || "unknown";
    mcp.textContent = "MCP  " + (modes[data?.mcp] || "Unknown");
    http.textContent = "API  " + (modes[data?.http_api] || "Unknown");
    refreshDocPolicy();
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
    const original = access;
    const a = choose("External HTTP API", modes, access.http_api, () => {});
    const b = choose("MCP tools", modes, access.mcp, () => {});
    const warning = box([], "danger");
    const save = btn(
      "Save access",
      async () => {
        save.disabled = true;
        try {
          const latest = await api("access");
          if (latest.http_api !== original.http_api || latest.mcp !== original.mcp) {
            setAccess(latest);
            warning.textContent = "Access changed elsewhere. Reopen this panel to review it.";
            return;
          }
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
        !search.closest("[hidden]") &&
        !e.target.closest("input,select,textarea,[contenteditable]")
      ) {
        e.preventDefault();
        search.focus();
      }
    });
    const palettes = ACCENTS;
    const theme = readTheme();
    let mode =
      theme === "system"
        ? "Auto"
        : ["daylight", "meridian", "parchment"].includes(theme)
          ? "Light"
          : "Dark";
    let palette =
      {
        harbor: "Harbor",
        slate: "Graphite",
        meridian: "Iris",
        parchment: "Amber",
      }[theme] || "Mint";
    if (activeAccent) palette = activeAccent;
    const appearance = btn([], appearancePanel, "appearance");
    function paintAppearance() {
      root.dataset.palette = palette;
      appearance.replaceChildren(
        element("span", [], "swatch"),
        mode + " · " + palette,
        glyph("M6 9l6 6 6-6"),
      );
      appearance.ariaLabel = "Appearance · " + mode + " · " + palette;
    }
    function appearancePanel() {
      const modes = line();
      const accents = box([], "accent-options");
      function update() {
        themePicker.value = saveTheme(
          { Dark: "graphite", Light: "daylight", Auto: "system" }[mode],
          palette,
        );
        paintAppearance();
        select();
      }
      function select() {
        for (const option of modes.children)
          option.setAttribute(
            "aria-pressed",
            String(option.textContent === mode),
          );
        for (const option of accents.children)
          option.setAttribute(
            "aria-pressed",
            String(option.dataset.palette === palette),
          );
      }
      for (const value of ["Dark", "Light", "Auto"])
        modes.append(
          btn(value, () => {
            mode = value;
            update();
          }),
        );
      for (const value of palettes) {
        const option = btn([element("span", [], "swatch"), value], () => {
          palette = value;
          update();
        });
        option.dataset.palette = value;
        accents.append(option);
      }
      modes.classList.add("mode-options");
      select();
      show(
        "Appearance",
        element("strong", "Mode"),
        modes,
        muted("Auto follows your device."),
        element("strong", "Accent palette"),
        accents,
      );
    }
    paintAppearance();
    const timer = btn([glyph(toolPaths[1])], refreshPanel, "timer-button");
    timer.ariaLabel = "Refresh settings";
    function updateTimer() {
      timer.title = paused
        ? "Automatic refresh paused"
        : "Refresh every " + refreshSeconds + " seconds";
      timer.replaceChildren(glyph(toolPaths[1]), ...(paused ? ["Paused"] : []));
    }
    function refreshPanel() {
      const schedule = choose(
        "Refresh interval",
        {
          5: "Every 5 seconds",
          15: "Every 15 seconds",
          30: "Every 30 seconds",
          60: "Every minute",
          0: "Paused",
        },
        String(paused ? 0 : refreshSeconds),
        (value) => {
          const seconds = Number(value);
          if (seconds) scheduleRefresh(seconds);
          if (paused !== !seconds) refreshToggle.click();
          updateTimer();
        },
      );
      const manual = btn(
        "Refresh now",
        async () => {
          manual.disabled = true;
          if (await refresh({ fresh: true })) {
            if (sheet.contains(manual)) sheet.close();
            showActionResult("Registry refreshed.");
          }
          manual.disabled = false;
        },
        "primary",
      );
      show(
        "Refresh settings",
        muted(
          "Update the registry and listener status while this tab is visible.",
        ),
        line(element("label", ["Automatic refresh ", schedule])),
        manual,
      );
    }
    updateTimer();
    const docs = link(
      [glyph("M3 4q5-2 9 2 4-4 9-2v15q-5-2-9 2-4-4-9-2zM12 6v15"), "API Docs"],
      "#/docs",
    );
    docs.className = "docs-link";
    byId("toolbar").append(
      box([ico(6), search, element("kbd", "/")], "find"),
      mcp,
      http,
      docs,
      timer,
      appearance,
    );
  }
  function checkPort(listener) {
    const source = listener?.port ? listener : null;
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
      source ? rowProtocol(source) : "tcp",
      clear,
    );
    const result = box([], "stacked");
    result.setAttribute("aria-live", "polite");
    function clear() {
      result.replaceChildren();
    }
    port.oninput = clear;
    async function inspect() {
      if (!port.reportValidity()) return;
      const n = port.valueAsNumber,
        protocol = proto.value;
      const label = protocol.toUpperCase() + " :" + n;
      result.replaceChildren(muted("Checking " + label + "…"));
      check.disabled = port.disabled = proto.disabled = true;
      try {
        const data = await api("ports/" + n + "?proto=" + protocol);
        const registered = [...data.permanent, ...data.lease];
        const system =
          source?.kind === "system" ||
          data.listeners.some((l) => l.kind === "system");
        const zones = (snapshot?.zones || []).filter(
          (z) =>
            z.enabled &&
            (!z.protocol || z.protocol === protocol) &&
            z.ports.some((range) => {
              const [first, last] = rangeBounds(String(range));
              return n >= first && n <= last;
            }),
        );
        const title = registered.length
          ? "Reserved"
          : system
            ? "System listener"
            : data.verdict === "in use"
              ? "In use"
              : zones.length
                ? "Excluded"
                : "Available";
        result.replaceChildren(
          element("h3", label + " · " + title),
          muted(
            [
              data.listeners.length
                ? "Listening"
                : data.verdict === "in use"
                  ? "In use · owner unavailable"
                  : "No listener detected",
              zones.length
                ? "Red zone · " + zones.map((z) => z.label).join(", ")
                : "No zone conflict",
            ].join(" · "),
          ),
        );
        for (const [tier, entries] of [
          ["permanent", data.permanent],
          ["lease", data.lease],
        ]) {
          for (const row of entries) {
            const details = line(
              element("strong", row.project),
              muted(
                (tier === "lease" ? "Leased" : "Claimed") + " · " + row.bind,
              ),
            );
            const current = (
              tier === "lease" ? snapshot?.ports.leases : snapshot?.permanent
            )?.find(
              (r) =>
                r.tag === row.tag &&
                r.bind === row.bind &&
                r.port === n &&
                rowProtocol(r) === protocol,
            );
            if (current)
              details.append(
                btn("Inspect port", (e) => {
                  sheet.close();
                  openInfoDialog(tier, current, e.currentTarget);
                }),
              );
            result.append(details);
          }
        }
        for (const l of data.listeners)
          result.append(
            muted(
              [
                l.bind,
                ...l.owners.map((o) => o.name || "Unknown process"),
              ].join(" · "),
            ),
          );
        if (!registered.length && !system && !zones.length && snapshot) {
          const candidates = snapshot.ports.unregistered.filter(
            (r) =>
              r.port === n &&
              rowProtocol(r) === protocol &&
              r.kind !== "system" &&
              (!source || (source.id === r.id && source.bind === r.bind)) &&
              data.listeners.some((l) => l.bind === r.bind && l.id === r.id),
          );
          if (candidates.length > 1)
            result.append(
              muted(
                "Select the listener with the intended bind address in Unclaimed.",
              ),
            );
          const candidate = candidates.length === 1 ? candidates[0] : null;
          if (candidate || (!source && data.verdict === "free"))
            result.append(
              btn(
                "Claim port",
                (e) => {
                  sheet.close();
                  startAction(e.currentTarget, (opener) =>
                    openClaimCreate(opener, candidate, { port: n, protocol }),
                  );
                },
                "primary",
              ),
            );
        }
      } catch (e) {
        result.replaceChildren(muted(e.message));
      } finally {
        check.disabled = port.disabled = proto.disabled = false;
      }
    }
    const check = btn("Check", inspect, "primary");
    port.onkeydown = (e) => {
      if (e.key === "Enter") void inspect();
    };
    show(
      source ? "Explain port" : "Check a local port",
      ...(source ? [] : [line(port, proto, check)]),
      result,
    );
    if (source) {
      port.value = source.port;
      void inspect();
    } else port.focus();
  }
  function replacementNotice(app, entries) {
    const changes = entries.filter((e) => e.port !== e.old_port);
    return [
      isolatedText(app),
      " · Reservations changed. Troll did not move any running processes. Update your app settings, then check the ports again.",
      ...changes.map((entry) => {
        const protocol = rowProtocol(entry);
        return line(
          element("strong", entry.component || entry.kind),
          element("code", protocol.toUpperCase() + " " + entry.old_port + " → " + entry.port),
          muted("At preview: " + entry.reason),
          btn("Recheck original port", () => checkPort({ port: entry.old_port, protocol })),
          btn("Check new port", () => checkPort({ port: entry.port, protocol })),
        );
      }),
    ];
  }

  async function parking(app, verb, item) {
    const row = item?.row;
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
      if (row) {
        // Active preview IDs include the entry tag. A port can be reused
        // between rendering the list and requesting the preview.
        const expectedId = item.saved
          ? row.id
          : (item.tier === "lease" ? "lease-" : "claim-") + row.tag;
        if (!expectedId || plan.entries[0]?.id !== expectedId) {
          show(
            "Reservation changed",
            muted("Refresh the list and review this reservation again."),
          );
          return;
        }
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
            showActionResult(
              verb === "reactivate" && plan.changed
                ? replacementNotice(app, plan.entries)
                : app + " updated.",
            );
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
  function portChip(item) {
    const { row, tier, saved, name } = item;
    const b = btn(
      [...(tier === "lease" ? [ico(3)] : []), ":" + portDisplay(row)],
      (e) =>
        saved
          ? parking(row.project, "reactivate", item)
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
          interfaceEvidence(item) +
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
        parking(row.project, saved ? "reactivate" : "park", item),
      ),
    );
    rowBox.append(
      saved
        ? btn(
            "Release",
            () => parking(row.project, "release", item),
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
  function zoneConflict({ tier, row, saved }) {
    return !saved && snapshot.zonesByRow.has(rowKey(tier, row));
  }
  function interfaceEvidence(item) {
    return item.verifiedLink ? "Verified" : item.row.web ? "Configured" : "Likely";
  }
  function interfaceAction(item) {
    return interfaceEvidence(item) === "Likely"
      ? "Open Likely UI"
      : item.live ? "Open UI" : "Configured link";
  }
  function interfaceGroupLabel(label, items) {
    return label + (items.some((item) => interfaceEvidence(item) === "Likely")
      ? " (includes Likely)" : "");
  }
  function chooseInterfaces(app, items) {
    const urls = [...new Set(items.map((i) => i.url))];
    show(
      "Web interfaces · " + app,
      ...items.map((i) =>
        box(
          [element("strong", i.name || app), link([interfaceEvidence(i) + " · " + i.url, ico(8)], i.url)],
          "stacked",
        ),
      ),
      btn(interfaceGroupLabel("Open all UIs", items), () => openAllLinks(urls, app)),
    );
  }
  function manageApplication(app, items, counts, card = false) {
    const controls = line();
    const permanent = items
      .filter((i) => i.tier === "permanent")
      .map((i) => i.row);
    if (permanent.length)
      controls.append(action("+ Component", openAppAllocation, app));
    const env = envTextForRows(permanent);
    if (env)
      controls.append(
        btn("Copy env", (e) => copyText(env, e.currentTarget, "Environment")),
      );
    const links = items.filter((i) => i.url);
    if (links.length > 1)
      controls.append(btn(interfaceGroupLabel("Open UIs", links), () => chooseInterfaces(app, links)));
    if (card) {
      if (items.some((i) => !i.saved))
        controls.append(btn("Park app", () => parking(app, "park")));
      if (items.some((i) => i.saved))
        controls.append(btn("Reactivate", () => parking(app, "reactivate")));
      controls.append(
        btn("Release all", () => parking(app, "release"), "secondary danger"),
      );
    }
    show("Manage " + app, muted(counts), controls, ...items.map(details));
  }
  function appGroup([app, items]) {
    if (!cards) return webGroup([app, items], "apps");
    const saved = items.filter((i) => i.saved).length,
      active = items.length - saved;
    const live = items.filter((i) => i.live).length;
    const links = items
      .filter((i) => i.url)
      .sort((a, b) => Number(b.live) - Number(a.live));
    const status = items.some(zoneConflict)
      ? "Zone conflict"
      : !active
        ? "Parked"
        : live === items.length
          ? "Running"
          : live
            ? "Partial"
            : items.some((i) => i.row.status === "unknown")
              ? "Unknown"
              : "Offline";
    const summary = element(
      "span",
      "●  " + status,
      status === "Running"
        ? "good"
        : ["Zone conflict", "Partial"].includes(status)
          ? "warm"
          : "sub",
    );
    const head = line(appLogo(app), summary);
    head.classList.add("spread");
    const leases = items.filter((i) => i.tier === "lease");
    const mins = Math.ceil(
      Math.min(...leases.map((i) => leaseTiming(i.row, Date.now()).seconds)) /
        60,
    );
    const note =
      mins <= 120
        ? element(
            "span",
            mins <= 0 ? "Expired" : "Expires in " + mins + " min",
            "warm",
          )
        : muted(
            saved
              ? saved + " parked"
              : leases.length
                ? leases.length + " leased"
                : active + " permanent",
          );
    const counts = live + " of " + active + " listening";
    const stats = line(muted(counts), note);
    stats.classList.add("spread");
    const manage = () => manageApplication(app, items, counts, true);
    const rank = (i) => Number(matches(i.name, i.row.port));
    const shown = items
      .slice()
      .sort((a, b) => rank(b) - rank(a))
      .slice(0, 4);
    const chips = line(...shown.map(portChip));
    if (items.length > 4)
      chips.append(btn("+" + (items.length - 4) + " more", manage, "plain"));
    const permanent = items.find((i) => i.tier === "permanent");
    const first = links[0];
    const left =
      links.length > 1
        ? btn([interfaceGroupLabel("Open UIs", links), ico(8)], () => chooseInterfaces(app, links), "plain")
        : first
          ? link(
              [interfaceAction(first), ico(8)],
              first.url,
            )
          : saved
            ? btn("Reactivate", () => parking(app, "reactivate"), "plain")
            : permanent
              ? action("Set UI path", openClaimEdit, permanent.row, "plain")
              : action("Claim port", openClaimCreate, undefined, "plain");
    const footer = line(left, btn("Manage  ›", manage, "plain"));
    footer.classList.add("foot");
    const subtitle = muted(
      shown
        .map((i) => i.name)
        .filter(Boolean)
        .join(" · "),
    );
    return element(
      "article",
      [head, element("h2", app), subtitle, chips, stats, footer],
      "panel app",
    );
  }

  const claimFilters = { protocol: "", state: "", role: "", kind: "" };
  function matchesClaim(item) {
    const { row, saved, live } = item;
    const claim = saved ? row.reservation.entry : row;
    const { protocol, state, role, kind } = claimFilters;
    const status = saved ? "parked" : live ? "listening" : row.status;
    const kinds = listenerKinds(saved ? [] : row.listeners);
    return (
      (!protocol || rowProtocol(row) === protocol) &&
      (!state ||
        (state === "conflicts" ? zoneConflict(item) : status === state)) &&
      (!role || (claim.role || "app") === role) &&
      (!kind || kinds.includes(kind)) &&
      matches(
        row.project,
        row.port,
        item.name,
        claim.bind,
        claim.service,
        ...(saved ? [] : searchFields("permanent", row)),
      )
    );
  }
  function claimsPage(rows) {
    const picker = (key, label, values) =>
      choose(label, { "": label, ...values }, claimFilters[key], (value) => {
        claimFilters[key] = value;
        foldedLists.claims.clear();
        render();
        page
          .querySelector('.claim-filters select[aria-label="' + label + '"]')
          .focus({ preventScroll: true });
      });
    const controls = line(
      picker("protocol", "All protocols", { tcp: "TCP", udp: "UDP" }),
      picker("state", "All states", {
        listening: "Listening",
        silent: "Silent",
        conflicts: "Conflicts",
        parked: "Parked",
        unknown: "Unknown",
      }),
      picker("role", "All roles", { app: "App", service: "Service" }),
      picker(
        "kind",
        "All kinds",
        Object.fromEntries([...PROCESS_KINDS, ["unknown", "Unknown"]]),
      ),
      btn("Check port", checkPort),
    );
    controls.classList.add("claim-filters");
    for (const select of controls.querySelectorAll("select"))
      select.dataset.focusKey = "claims-" + select.ariaLabel;
    page.append(
      heading(
        "Grouped by app. Bulk actions affect all permanent claims in the app, including context rows.",
        action("+ Claim port", openClaimCreate, undefined, "primary"),
      ),
      controls,
    );
    const groups = rows.filter(([, items]) => items.some(matchesClaim));
    if (!groups.length) page.append(muted("No matching claims."));
    for (const group of groups) page.append(webGroup(group, "claims"));
  }
  function attention(rows) {
    const items = rows.flatMap(([, items]) => items).filter((i) => !i.saved);
    const leases = items.filter((i) => i.tier === "lease");
    const now = Date.now();
    const groups = [
      [
        "Expiring within two hours",
        leases.filter((i) => {
          const { seconds } = leaseTiming(i.row, now);
          return seconds > 0 && seconds <= 7200;
        }),
      ],
      [
        "Expired leases",
        leases.filter((i) => leaseTiming(i.row, now).seconds <= 0),
      ],
      ["Zone conflicts", items.filter(zoneConflict)],
      [
        "Silent claims",
        items.filter(
          (i) => i.tier === "permanent" && i.row.status === "silent",
        ),
      ],
      [
        "Unclaimed listeners",
        snapshot.ports.unregistered
          .filter((r) => r.kind !== "system")
          .map((row) => ({ tier: "unregistered", row })),
      ],
    ];
    const parts = [];
    for (const [name, entries] of groups) {
      if (!entries.length) continue;
      parts.push(element("h3", name + " · " + entries.length));
      for (const { row, tier } of entries) {
        const entry = line(
          element(
            "strong",
            row.project || row.service_info?.name || row.bind,
            "grow",
          ),
          element("code", ":" + portDisplay(row)),
          btn("Inspect", (e) => openInfoDialog(tier, row, e.currentTarget)),
        );
        if (tier === "lease")
          entry.append(action("Renew", openLeaseRenew, row));
        if (tier === "unregistered")
          entry.append(action("Claim", openClaimCreate, row));
        parts.push(entry);
      }
    }
    show(
      "Needs attention",
      ...(parts.length ? parts : [muted("No current issues.")]),
    );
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
  function listenerSummary() {
    const { ports, drift } = snapshot;
    const system = ports.unregistered.filter((r) => r.kind === "system").length;
    const count = ports.unregistered.length - system;
    const partial = !ports.complete || !drift.complete;
    const label = (n, kind) => n + " " + kind + (n === 1 ? " listener" : " listeners");
    return { partial, count, system, unclaimed: label(count, "unclaimed"), readOnly: label(system, "system") };
  }

  function discovery() {
    const { partial, count, system, unclaimed, readOnly } = listenerSummary();
    const panel = line(
      ...(partial ? [muted("Partial scan · visible results only")] : []),
      element("strong", unclaimed),
    );
    panel.classList.add("panel", "discovery");
    if (count) panel.append(link("Review unclaimed", "#/unclaimed"));
    if (system) panel.append(link(readOnly, "#/system"), muted("Read only"));
    return panel;
  }

  function applications() {
    if (section === "claims") return claimsPage(applicationRows(true));
    const rows = applicationRows(false);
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
    const summary = `${rows.length} applications · ${count("Running")} running · ${count("Web UI")} with web interfaces`;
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
    actions.append(
      btn(
        exp ? "Needs attention · " + exp + " expiring soon" : "Needs attention",
        () => attention(rows),
        exp ? "plain warm" : "plain",
      ),
    );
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
    tabs.append(
      box([], "grow"),
      ...["Cards", "List"].map((t, i) =>
        btn(
          [ico(i ? 9 : 0), t],
          () => {
            cards = !i;
            saveDensity(cards ? "cards" : "list");
            foldedLists.apps.clear();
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
      discovery(),
      actions,
      tabs,
    );
    if (filtered.length)
      page.append(box(filtered.map(appGroup), cards ? "cards" : "stacked"));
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
      box([element("h1", screenTitle()), muted(description)], "grow"),
    );
    if (snapshot && ["apps", "web"].includes(section)) {
      const scan = btn([ico(7), "Scan local ports"], async () => {
        scan.disabled = true;
        if (await refresh({ fresh: true })) {
          const { partial, unclaimed, readOnly } = listenerSummary();
          showActionResult(
            (partial ? "Partial scan" : "Scan") + " at " +
              byId("last-refresh").textContent + " · " + unclaimed + " · " + readOnly,
          );
        }
        scan.disabled = false;
      });
      if (section === "web") scan.className = "primary";
      head.append(scan);
    }
    head.append(...buttons);
    return head;
  }
  const foldedLists = { apps: new Set(), claims: new Set(), web: new Set() };
  const knownWebApps = new Set();
  const canCheckUI = ({ live, row }) =>
    live &&
    rowProtocol(row) === "tcp" &&
    loopbackHost(row.bind) &&
    row.web?.scheme !== "https";

  function webRow(item, mode) {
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
    const context = mode === "claims" && !matchesClaim(item);
    if (mode === "claims") {
      const claim = saved ? row.reservation.entry : row;
      component.lastChild.textContent = saved
        ? "Parked"
        : claim.role === "service"
          ? "Service"
          : "Permanent";
      if (context)
        component.append(element("small", "Context", "context-label"));
      target.append(
        element("small", claim.service || name, "claim-label"),
        element("small", claim.bind),
      );
    }
    if (zoneConflict(item))
      target.append(element("small", "Zone conflict", "warm"));
    if (url) {
      const open = link([interfaceAction(item), ico(8)], url);
      open.title = url;
      open.ariaLabel =
        open.textContent + " for " + row.project + " " + name + " at " + url;
      target.append(
        open,
        element(
          "small",
          interfaceEvidence(item) +
            " · " +
            new URL(url).pathname,
        ),
      );
    } else if (saved) target.append(muted("Preferred port"));
    else if (mode !== "claims" && !canCheckUI(item) && !lease)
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
      () => parking(row.project, saved ? "reactivate" : "park", item),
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
              btn("Reactivate", () => parking(row.project, "reactivate", item)),
            ),
          "plain",
        ),
        btn("Remove", () => parking(row.project, "release", item), "danger"),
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
    return box(
      [component, chip, status, target, controls],
      context ? "web-row claim-context" : "web-row",
    );
  }

  function webGroup([app, items], mode = "web") {
    const folded = foldedLists[mode];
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
    const rows = box(
      items.map((item) => webRow(item, mode)),
      "web-rows",
    );
    const fold = btn(
      [glyph("M5 9l7 7 7-7")],
      () => {
        if (folded.has(app)) folded.delete(app);
        else folded.add(app);
        updateFold();
      },
      "web-fold",
    );
    function updateFold() {
      rows.hidden = folded.has(app);
      fold.setAttribute("aria-expanded", String(!rows.hidden));
      fold.ariaLabel = (rows.hidden ? "Expand " : "Collapse ") + app;
    }
    updateFold();
    const reactivate = btn("Reactivate", () => parking(app, "reactivate"));
    reactivate.disabled = !parked;
    const park = btn(
      mode === "claims"
        ? "Park claims"
        : mode === "apps"
          ? "Park all"
          : "Park app",
      () => parking(app, "park"),
    );
    park.disabled = parked === items.length;
    const manage = btn(
      [glyph("M4 12h.4M12 12h.4M20 12h.4")],
      () => manageApplication(app, items, counts),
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
    page.append(discovery());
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
    page.append(...groups.map((group) => webGroup(group)));
    if (unclaimed.length)
      page.append(
        element("h2", "Unclaimed interfaces"),
        ...unclaimed.map(listenerPanel),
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

  function leasePanel(rows, now) {
    const { project, group } = rows[0];
    const title = line(element("h2", project, "grow"));
    if (group)
      title.append(
        element("code", "Stack " + group),
        action("Renew stack", openStackRenew, group),
        action("Release stack", openStackRelease, group, "secondary danger"),
      );
    const items = rows.map((row) => {
      const meta = [
        row.component && displayText(row.purpose),
        row.pool,
        row.bind,
        displayText(row.holder),
        row.holder_pid && "PID " + row.holder_pid,
        row.status,
      ].filter(Boolean);
      const entry = line(
        portChip(record("lease", row)),
        box(
          [
            element("strong", row.component || row.purpose),
            element("small", meta.join(" · ")),
            expiryFacts(row, now),
          ],
          "grow",
        ),
      );
      const href = detectedWebLink("lease", row);
      if (href) entry.append(link(["Open Likely UI", ico(8)], href));
      entry.append(
        action("Renew", openLeaseRenew, row),
        action("Edit", openLeaseEdit, row),
        action("Release", openLeaseRelease, row, "secondary danger"),
      );
      entry.classList.add("lease-line");
      return entry;
    });
    return box([title, ...items], "panel stacked lease-panel");
  }

  function zonePanel(zone) {
    const title = line(
      element("h2", zone.label, "grow"),
      element(
        "span",
        zone.enabled ? "Enabled" : "Disabled",
        zone.enabled ? "warm" : "sub",
      ),
    );
    if ([".", ".."].includes(zone.label))
      title.append(muted("Manage this zone with the command line."));
    else
      title.append(
        action(zone.enabled ? "Disable" : "Enable", openZoneToggle, zone),
        action("Edit", openZoneEdit, zone),
        action("Remove", openZoneRemove, zone, "secondary danger"),
      );
    const conflicts = snapshot.conflictsByZone.get(zoneKey(zone.label)) || [];
    const info = [
      zone.ports.join(", "),
      zone.protocol?.toUpperCase() || "TCP and UDP",
      zone.reason,
    ].filter(Boolean);
    const panel = box([title, muted(info.join(" · "))], "panel stacked");
    if (conflicts.length)
      panel.append(
        line(
          element("strong", "Conflicts"),
          ...conflicts.map(({ tier, row }) =>
            btn(
              row.project + " · :" + portDisplay(row) + " · " + row.bind,
              (e) => openInfoDialog(tier, row, e.currentTarget),
              "chip",
            ),
          ),
        ),
      );
    else if (zone.enabled) panel.append(muted("No conflicts"));
    return panel;
  }

  function releasePanel(item, now) {
    const days = Math.max(
      0,
      Math.ceil((instant(item.expires_at) - now) / 86400000),
    );
    const ports = [...(item.permanent || []), ...(item.lease || [])].map(
      (row) =>
        ":" +
        row.port +
        " " +
        rowProtocol(row).toUpperCase() +
        (row.component ? " · " + row.component : ""),
    );
    const title = [
      item.project,
      HISTORY_KINDS.get(item.kind) || item.kind,
      HISTORY_REASONS.get(item.reason) || item.reason,
    ];
    return box(
      [
        box(
          [
            element("strong", title.join(" · ")),
            element("small", ports.join(", ")),
            element("small", "Removed " + item.removed_at),
          ],
          "grow",
        ),
        element("span", days + "d left to restore", days <= 3 ? "warm" : "sub"),
        action("Review & restore", openHistoryRestore, item),
      ],
      "line panel",
    );
  }

  function listenerPanel(row) {
    const owners = [
      ...new Set(row.owners.map((owner) => owner.name || "Unknown process")),
    ];
    const label =
      owners.map(displayText).join(", ") || row.service_info?.name || "Unknown process";
    const socket = socketNote(row);
    const panel = box(
      [
        box(
          [
            element("strong", label),
            element(
              "small",
              [
                row.bind,
                PROCESS_KINDS.get(row.kind) || "Unknown",
                row.service_info?.name,
              ]
                .filter(Boolean)
                .join(" · ") + socket,
            ),
          ],
          "grow",
        ),
        btn(
          ":" + row.port + " " + rowProtocol(row).toUpperCase(),
          (e) => openInfoDialog("unregistered", row, e.currentTarget),
          "chip",
        ),
        btn("Explain", () => checkPort(row)),
      ],
      "line panel listener-panel",
    );
    if (row.kind !== "system") {
      const url = detectedWebLink("unregistered", row);
      if (url) panel.append(link(["Open Likely UI", ico(8)], url));
      panel.append(action("Claim", openClaimCreate, row, "primary"));
    }
    if (socket) {
      for (const control of panel.querySelectorAll("button, a")) {
        control.ariaLabel = control.textContent + " " + onPort(row) + socket;
      }
    }
    return panel;
  }

  function registry() {
    const now = Date.now(),
      p = snapshot.ports;
    let rows = [];
    let empty;
    if (section === "leases") {
      page.append(
        heading(
          "Temporary reservations, renewal and expiry.",
          action("+ Lease port", openLeaseCreate, false, "primary"),
          action("Lease stack", openLeaseCreate, true),
          action("Preview sweep", openSweep),
        ),
      );
      const groups = [
        ...snapshot.stacks.values(),
        ...p.leases.filter((r) => !r.group).map((r) => [r]),
      ];
      rows = groups
        .filter((group) =>
          group.some((row) =>
            matches(...searchFields("lease", row), row.pool, row.group),
          ),
        )
        .map((group) => leasePanel(group, now));
      empty = "No matching leases.";
    } else if (section === "zones") {
      page.append(
        heading(
          "Exclude ports from new allocations.",
          action("+ Add zone", openZoneCreate, undefined, "primary"),
        ),
      );
      rows = snapshot.zones
        .filter((z) => matches(z.label, z.reason, z.ports, z.protocol))
        .map(zonePanel);
      empty = "No matching zones.";
    } else if (section === "history") {
      page.append(heading("Restore released reservations for 30 days."));
      if (!historySnapshot) {
        page.append(muted("Loading history…"));
        return;
      }
      rows = historySnapshot.entries
        .filter((r) => matches(JSON.stringify(r)))
        .map((r) => releasePanel(r, now));
      empty = "No matching releases.";
    } else {
      const system = section === "system";
      page.append(
        heading(
          system
            ? "Operating system listeners · Read only"
            : "Listening without a reservation.",
          ...(system ? [] : [btn("Check port", () => checkPort())]),
        ),
      );
      rows = p.unregistered
        .filter(
          (row) =>
            (row.kind === "system") === system &&
            matches(...searchFields("unregistered", row)),
        )
        .map(listenerPanel);
      empty = "No matching listeners.";
    }
    page.append(box(rows.length ? rows : [muted(empty)], "stacked"));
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
      heading("Diagnostics, migration and command guides."),
      line(
        link("OpenAPI JSON", "#/openapi.json"),
        link("Detailed registry ↗", "/?screen=console"),
      ),
    );
    const grid = box([], "tools-grid");
    const entries = [
      ...toolsCatalog,
      [
        "API Docs",
        "Explore the HTTP API in Swagger UI and review the OpenAPI schema.",
        "Browse /docs",
      ],
      [
        "Install as a service",
        "Start Troll automatically on Linux, macOS or Windows.",
        "Service options",
      ],
    ];
    const icons = [
      ...toolPaths.slice(0, 10),
      "M3 4q5-2 9 2 4-4 9-2v15q-5-2-9 2-4-4-9-2zM12 6v15",
      "M3 4h18v6H3zM3 14h9v6H3zM7 7h.1M7 17h.1M16 14v7l6-3.5Z",
    ];
    const guidance = {
      1: "Run this dry run in the directory containing troll.toml. Review proposed changes in the terminal before syncing.",
      2: "Replace ./claims with the legacy claims directory. Review skipped and occupied ports in the terminal before importing.",
      3: "The first command is interactive. The other commands accept defaults.",
      4: "Review generated files and follow the printed registration steps.",
      7: "The examples use printenv on Unix. Replace it with your own command.",
      8: "Write commands change files. Sync also updates the registry. Check your project directory first.",
    };
    entries.forEach(([title, summary, label, ...commands], i) => {
      const description =
        i === 4
          ? "Prepare a Codex or Claude Code plugin, or generate a service definition."
          : summary;
      if (!matches(title, description, label, ...commands)) return;
      const open = () => {
        if (i === 10 || i === 11) {
          location.hash = i === 10 ? "/docs" : "/service";
          return;
        }
        const body = [
          muted(guidance[i] || description),
          ...commands.map(command),
        ];
        if (i === 0) {
          const report = box([muted("Reading the registry…")], "panel stacked");
          report.setAttribute("role", "status");
          body.unshift(
            report,
            muted(
              "Run the full doctor command for configuration and service diagnostics.",
            ),
          );
          api("snapshot")
            .then(({ ports, drift }) => {
              const claims = [...ports.apps, ...ports.services];
              const all = [...claims, ...ports.leases];
              const keys = new Set(
                all.map((r) =>
                  JSON.stringify([rowProtocol(r), r.bind, r.port]),
                ),
              );
              report.replaceChildren(
                element("strong", "Registry checks"),
                muted(
                  claims.length +
                    " claims · " +
                    ports.leases.length +
                    " leases",
                ),
                muted(
                  all.length -
                    keys.size +
                    " duplicate allocations · " +
                    claims.filter((r) => r.status === "silent").length +
                    " silent claims",
                ),
                muted(
                  drift.listening_unclaimed.length + " unclaimed listeners",
                ),
              );
              if (!ports.complete || !drift.complete)
                report.append(muted("Listener scan incomplete. Some sockets may be missing."));
            })
            .catch((error) => {
              report.textContent = error.message;
            });
        }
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
            box([glyph(icons[i])], "tile tone" + (i % 6)),
            box(
              [
                element("strong", title),
                muted(description),
                element(
                  "span",
                  [label, glyph("M4 12h16m-6-6 6 6-6 6")],
                  "tool-action",
                ),
              ],
              "tool-copy",
            ),
          ],
          open,
          "panel tool",
        ),
      );
    });
    page.append(grid.childElementCount ? grid : muted("No matching tools."));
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
  let spec;
  function refreshDocPolicy() {
    const policy = access?.http_api;
    for (const node of page.querySelectorAll(".doc-policy"))
      node.textContent = "External API · " + (modes[policy] || "Unknown");
    for (const node of page.querySelectorAll("[data-method]")) {
      if (node.dataset.path === "/healthz") {
        node.textContent = "Available independently of API policy";
        continue;
      }
      const allowed =
        policy === "read-write" ||
        (policy === "read-only" && node.dataset.method === "get");
      node.textContent = !policy
        ? "Access policy unavailable"
        : allowed
          ? "Allowed by API policy"
          : "Blocked by API policy";
      node.classList.toggle("warm", !allowed);
    }
  }
  async function reference() {
    const raw = section === "openapi.json";
    const download = link("Download JSON", "/openapi.json");
    download.download = "troll-openapi.json";
    download.className = "primary";
    const content = box(
      [muted("Loading API reference…")],
      "stacked api-reference",
    );
    page.append(
      heading(
        raw
          ? "Machine-readable API contract."
          : "Browse local operations or try a request in Swagger UI.",
        link(
          raw ? "Back to API Docs" : "OpenAPI JSON",
          raw ? "#/docs" : "#/openapi.json",
        ),
        download,
      ),
      line(
        muted("Reference only · No operations run here"),
        btn("External API", accessPanel, "secondary doc-policy"),
        outside("Swagger UI", "/docs"),
      ),
      content,
    );
    refreshDocPolicy();
    try {
      if (!spec) {
        const response = await fetch("/openapi.json", {
          mode: "same-origin",
          redirect: "error",
          signal: AbortSignal.timeout(10000),
        });
        if (!response.ok)
          throw new Error("OpenAPI unavailable · HTTP " + response.status);
        spec = await response.json();
      }
      if (!content.isConnected) return;
      if (raw) {
        content.replaceChildren(
          element("pre", JSON.stringify(spec, null, 2), "panel"),
        );
        return;
      }
      content.replaceChildren();
      const groups = new Map();
      for (const [path, ops] of Object.entries(spec.paths)) {
        for (const [method, op] of Object.entries(ops)) {
          if (!op.operationId) continue;
          const name = op.tags?.[0] || "Other";
          if (!matches(name, path, method, op.summary, op.description))
            continue;
          const summary = element("summary", [
            element("strong", method.toUpperCase()),
            element("code", path),
            element("span", op.summary),
          ]);
          const status = element("span");
          status.dataset.method = method;
          status.dataset.path = path;
          const params = (op.parameters || []).map(
            (p) =>
              p.name + " (" + p.in + (p.required ? ", required" : "") + ")",
          );
          const request = op.requestBody?.content?.["application/json"]?.schema;
          const responses = Object.entries(op.responses).map(([code, r]) =>
            element("p", [
              element("code", code),
              " " + (r.description || r.$ref?.split("/").pop() || ""),
            ]),
          );
          const body = box(
            [
              muted(op.description || op.summary),
              element("h3", "Request"),
              element(
                "p",
                params.join(" · ") ||
                  (request ? "JSON body" : "No parameters required."),
              ),
            ],
            "stacked",
          );
          if (method !== "get")
            body.append(
              muted(
                "Requires the external API token and matching origin. Review the request before running it.",
              ),
            );
          if (request) {
            const schema = request.$ref
              ? spec.components.schemas[request.$ref.split("/").pop()]
              : request;
            body.append(element("pre", JSON.stringify(schema, null, 2)));
          }
          body.append(element("h3", "Responses"), ...responses, status);
          if (!groups.has(name)) groups.set(name, []);
          groups.get(name).push(element("details", [summary, body]));
        }
      }
      for (const [name, entries] of groups)
        content.append(
          element("h2", name + " · " + entries.length),
          box(entries, "api-operations"),
        );
      if (!groups.size) content.append(muted("No matching operations."));
      refreshDocPolicy();
    } catch (e) {
      content.replaceChildren(muted(e.message), btn("Retry", render));
    }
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
    if (Object.hasOwn(references, section)) void reference();
    else if (section === "tools") tools();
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
  const references = { docs: "API Docs", "openapi.json": "OpenAPI JSON" };
  function screenTitle() {
    return references[section] || screens[section][0];
  }
  function route() {
    if (location.hash === "#content") {
      byId("content").focus();
      return;
    }
    const id = location.hash.slice(2);
    section =
      Object.hasOwn(screens, id) || Object.hasOwn(references, id) ? id : "apps";
    filter = "All apps";
    query = "";
    const search = root.querySelector(".find input");
    search.value = "";
    search.ariaLabel = search.placeholder =
      section === "docs"
        ? "Search API operations"
        : "Search apps, ports or services";
    root
      .querySelector(".docs-link")
      .setAttribute(
        "aria-current",
        Object.hasOwn(references, section) ? "page" : "false",
      );
    root.querySelector(".find").hidden = [
      "about",
      "service",
      "openapi.json",
    ].includes(section);
    root
      .querySelectorAll("nav a")
      .forEach((a) =>
        a.setAttribute(
          "aria-current",
          a.hash === "#/" + section ? "page" : "false",
        ),
      );
    document.title = screenTitle() + " · Troll";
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
      else if (
        !["tools", "about", "service", "docs", "openapi.json"].includes(section)
      )
        render();
    },
  };
  route();
  void readAccess();
})();
