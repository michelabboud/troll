(() => {
  "use strict";
  const API = "/dashboard/api/v1/service";
  const labels = {
    systemd: "Linux · systemd user service",
    launchd: "macOS · LaunchAgent",
    "windows-task": "Windows · logon task",
    "windows-service": "Windows · native service with WinSW",
  };
  let generation = 0;
  function node(tag, text, className) {
    const item = document.createElement(tag);
    if (text !== undefined) item.textContent = text;
    if (className) item.className = className;
    return item;
  }
  function button(text, className, handler) {
    const item = node("button", text, className);
    item.type = "button";
    item.addEventListener("click", handler);
    return item;
  }
  function duration(value) {
    if (value === null || value === undefined) return "Unknown";
    return `${Math.floor(value / 3600)}h ${Math.floor(value / 60) % 60}m ${value % 60}s`;
  }
  async function request(path, options = {}) {
    const token = document.querySelector("meta[name=troll-token]")?.content;
    const response = await fetch(path, {
      ...options,
      mode: "same-origin",
      redirect: "error",
      cache: "no-store",
      referrerPolicy: "same-origin",
      referrer: "",
      signal: AbortSignal.timeout(15000),
      headers: { "X-Troll-Token": token || "", ...(options.headers || {}) },
    });
    const reply = await response.json();
    if (!response.ok)
      throw new Error(
        reply.error?.message || `Service request failed (${response.status})`,
      );
    return reply;
  }
  function copy(text, control, fallback) {
    function select() {
      fallback.focus();
      if (fallback.select) fallback.select();
      else {
        const range = document.createRange();
        range.selectNodeContents(fallback);
        const selection = window.getSelection();
        selection?.removeAllRanges();
        selection?.addRange(range);
      }
      control.textContent = "Text selected — copy it";
    }
    if (!navigator.clipboard) {
      select();
      return;
    }
    navigator.clipboard.writeText(text).then(
      () => {
        control.textContent = "Copied";
      },
      () => {
        select();
      },
    );
  }
  function command(text) {
    const box = node("div", undefined, "service-command");
    const field = node("textarea");
    field.value = text;
    field.readOnly = true;
    field.rows = Math.min(9, Math.max(2, text.split("\n").length));
    field.setAttribute("aria-label", "Operator command");
    const control = button("Copy", "secondary", () =>
      copy(text, control, field),
    );
    box.append(field, control);
    return box;
  }
  function render(target) {
    const mine = ++generation;
    target.replaceChildren();
    target.classList.add("troll-service");
    const header = node("div", undefined, "line service-heading");
    const title = node("div");
    title.append(
      node("h2", "Service management"),
      node(
        "p",
        "Read the operating system state and review startup or recovery commands.",
      ),
    );
    const refresh = button("Refresh status", "secondary", load);
    header.append(title, refresh);
    const notice = node("p", "Loading service status…", "service-notice");
    notice.setAttribute("role", "status");
    const content = node("div");
    const review = node("section", undefined, "panel service-review");
    review.hidden = true;
    target.append(header, notice, content, review);
    let snapshot;
    let selected = 0;
    let planSequence = 0;
    async function load() {
      refresh.disabled = true;
      try {
        const reply = await request(API);
        if (mine !== generation || !target.isConnected) return;
        snapshot = reply;
        selected = Math.min(selected, snapshot.services.length - 1);
        notice.textContent = `Console running · PID ${snapshot.console.pid} · ${duration(snapshot.console.uptime_seconds)} uptime`;
        draw();
      } catch (error) {
        if (mine !== generation || !target.isConnected) return;
        notice.textContent = `${error.message}. Start or inspect Troll from your operating system if this console is offline.`;
      } finally {
        refresh.disabled = false;
      }
    }
    function draw() {
      content.replaceChildren();
      const services = snapshot.services;
      if (!services.length) {
        content.append(node("p", "No service manager is available."));
        return;
      }
      if (services.length > 1) {
        const tabs = node("div", undefined, "line service-platforms");
        tabs.setAttribute("role", "group");
        tabs.setAttribute("aria-label", "Service registration");
        services.forEach((service, index) => {
          const tab = button(
            labels[service.manager] || service.manager,
            "secondary",
            () => {
              selected = index;
              planSequence++;
              review.hidden = true;
              draw();
            },
          );
          tab.setAttribute("aria-pressed", String(index === selected));
          tabs.append(tab);
        });
        content.append(tabs);
      }
      const service = services[selected];
      const hero = node("section", undefined, "panel service-hero");
      const heading = node("div", undefined, "line");
      const identity = node("div");
      identity.append(
        node("h3", service.name),
        node("p", labels[service.manager] || service.manager),
      );
      const state =
        service.installed === false
          ? "Not installed"
          : service.running === true
            ? "Running"
            : service.running === false
              ? "Stopped"
              : "Unknown";
      const badge = node(
        "span",
        state,
        `service-state ${service.running === true ? "running" : ""}`,
      );
      badge.setAttribute("role", "status");
      heading.append(identity, badge);
      const stats = node("dl", undefined, "service-stats");
      for (const [key, value] of [
        ["Manager uptime", duration(service.uptime_seconds)],
        ["Runs as", service.runs_as || "Unknown"],
        [
          "Hosts this console",
          service.hosts_this_console ? "Yes" : "Not established",
        ],
      ]) {
        const stat = node("div");
        stat.append(node("dt", key), node("dd", value));
        stats.append(stat);
      }
      const actions = node("div", undefined, "line service-actions");
      const lifecycle =
        service.installed === false
          ? [["install", "Review install", "primary"]]
          : [
              ["start", "Review start", "primary"],
              ["restart", "Review restart", "secondary"],
              ["stop", "Review stop", "danger"],
            ];
      if (service.supported)
        lifecycle.forEach(([action, label, style]) =>
          actions.append(button(label, style, () => showPlan(action, service))),
        );
      if (service.supported && service.installed !== false)
        actions.append(
          button("Installation options", "secondary", () =>
            showPlan("install", service),
          ),
        );
      hero.append(
        heading,
        stats,
        actions,
        node(
          "p",
          "Lifecycle changes run in your terminal. Stopping the hosting service disconnects this console.",
          "service-help",
        ),
      );
      if (service.definition)
        hero.append(
          node("p", `Definition: ${service.definition}`, "service-path"),
        );
      if (service.diagnostics.length) {
        const diagnostics = node("ul", undefined, "service-diagnostics");
        service.diagnostics.forEach((message) =>
          diagnostics.append(node("li", message)),
        );
        hero.append(diagnostics);
      }
      const columns = node("div", undefined, "service-columns");
      const logs = node("section", undefined, "panel service-logs");
      logs.append(
        node("h3", "Service logs"),
        node(
          "p",
          `${service.log_source || "No log source available"} · Newest first`,
          "service-help",
        ),
      );
      const logText = node(
        "pre",
        service.logs.join("\n") || "No captured events are available.",
      );
      logText.tabIndex = 0;
      const copyLogs = button("Copy logs", "secondary", () =>
        copy(service.logs.join("\n"), copyLogs, logText),
      );
      copyLogs.disabled = !service.logs.length;
      logs.append(copyLogs, logText);
      const startup = node("section", undefined, "panel service-startup");
      startup.append(
        node("h3", "Startup"),
        node(
          "p",
          service.auto_start === true
            ? "Automatic startup enabled"
            : service.auto_start === false
              ? "Manual startup"
              : "Automatic startup state unknown",
        ),
      );
      if (service.supported)
        startup.append(
          button(
            service.auto_start === true
              ? "Review disabling automatic startup"
              : "Review enabling automatic startup",
            "secondary",
            () =>
              showPlan(
                service.auto_start === true ? "disable" : "enable",
                service,
              ),
          ),
        );
      startup.append(
        node(
          "p",
          "Startup commands control future starts. They do not stop a running service.",
          "service-help",
        ),
      );
      startup.append(
        node("hr"),
        node(
          "p",
          "Uninstalling removes the startup registration and keeps your binary, settings, registry and history.",
        ),
      );
      if (service.supported)
        startup.append(
          button("Review uninstall", "danger", () =>
            showPlan("uninstall", service),
          ),
        );
      columns.append(logs, startup);
      content.append(hero, columns);
    }
    async function showPlan(action, service) {
      const currentPlan = ++planSequence;
      review.hidden = false;
      review.replaceChildren(node("p", "Preparing commands for review…"));
      try {
        const plan = await request(`${API}/plan`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ action, manager: service.manager }),
        });
        if (
          mine !== generation ||
          currentPlan !== planSequence ||
          !target.isConnected
        )
          return;
        review.replaceChildren(
          node(
            "h3",
            `${action.charAt(0).toUpperCase() + action.slice(1)} ${service.name}`,
          ),
          node("p", plan.explanation),
        );
        if (plan.reconnect)
          review.append(node("p", plan.reconnect, "service-diagnostics"));
        const prerequisites = node("ol");
        plan.prerequisites.forEach((text) =>
          prerequisites.append(node("li", text)),
        );
        review.append(prerequisites);
        plan.artifacts.forEach((artifact) => {
          review.append(
            node("h4", artifact.path),
            node("p", artifact.purpose),
            command(artifact.contents),
          );
        });
        plan.commands.forEach((text, index) => {
          review.append(node("h4", `Command ${index + 1}`), command(text));
        });
        review.append(
          button("Close review", "secondary", () => {
            planSequence++;
            review.hidden = true;
          }),
        );
        review.scrollIntoView({ behavior: "smooth", block: "nearest" });
      } catch (error) {
        if (
          mine === generation &&
          currentPlan === planSequence &&
          target.isConnected
        )
          review.replaceChildren(
            node("p", error.message, "service-diagnostics"),
          );
      }
    }
    load();
  }
  window.TrollService = Object.freeze({ render });
})();
