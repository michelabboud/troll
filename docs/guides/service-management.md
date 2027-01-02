# Service management

The console's Service management page observes the host's real service manager.
It distinguishes the console process from a named service registration: a running
foreground console does not prove that its OS service is running. Unknown or
unreadable manager state is shown as unknown with its diagnostic. Logs are the
most recent captured manager/file records, newest first; an empty journal is
not invented application activity.

Lifecycle controls produce reviewed, copyable terminal instructions. They do
not execute an OS command, signal a process, edit startup registration or install
a service from the browser. Stopping or restarting the hosting service breaks
its own dashboard/API connection. Start it again from the operating system and
reopen the same console address. Automatic startup controls future starts;
changing it does not stop the current service.

Linux uses `systemctl --user` and the Troll unit journal. Review the
[user manager reload scope](../../RUNBOOK.md#activate-a-systemd-user-service)
before applying a plan that reloads, enables or disables a unit.
A user unit normally
starts with login; enabling lingering for boot without login is a separate
administrator choice. A custom XDG config home must be present in the user
manager's search path. macOS uses the logged-in user's LaunchAgent domain and
its `serve.log`. A Stop instruction unloads the agent so its KeepAlive policy
cannot immediately restart it. Uninstall preserves the unit/plist in a dated
`.uninstalled-*` file, and retains the binary, registry, settings and history.

Windows defaults to the existing `TrollServe` per-user logon task. Review the
task's Actions and Principal before changing a registration under that name.
New definitions pin the resolved config/state homes in a fixed encoded
PowerShell action, so the scheduler cannot silently select a different registry.
Task Scheduler does not capture console output; its Operational event log
records task lifecycle events, which the console reads when the channel is
enabled and readable. Task uptime is the duration of its current scheduled run.
Ending a task can interrupt a request. Registration refuses an existing task
instead of silently replacing it.

## Optional native Windows service

Troll's console executable does not implement the Windows Service Control
Manager dispatcher itself. The optional native-service instructions use the
external **WinSW 2.15.0** host. It is neither bundled nor automatically installed.
The [vetting report](../reports/2026-12-20-winsw-vetting.md) records the checked
release, license, security/maintenance findings, alternatives and asset digests.

1. In the console running as the registry owner, select Windows native service
   and Review install. Save the generated XML and read its exact executable,
   `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and log paths.
2. Obtain the correct architecture's executable from the
   [official v2.15.0 release](https://github.com/winsw/winsw/releases/tag/v2.15.0).
   Use `Get-FileHash -Algorithm SHA256` and compare with the report. Place it at
   the displayed `TrollService.exe` path, beside `TrollService.xml`. Run the
   generated CreateNew command to create the XML; an existing file is refused.
3. Use Administrator PowerShell to run the displayed wrapper `install` command.
   Installation is Manual and initially LocalService, and does not start Troll.
   Open `services.msc`, select Troll > Properties > Log On and select the same
   account that owns the existing registry. Enter any password only in the
   Windows account dialog. Do not leave LocalService or select LocalSystem.
   Give this account access to the displayed config/state/registry and binary.
4. Stop and disable the old `TrollServe` task or stop any foreground instance
   using the operator's existing process controls. Two hosts must not compete
   for the same state lock. Review the generated Start instructions and start
   Troll from Windows Services or `Start-Service -Name Troll`.
5. Verify the console's registry path, existing claims and state, inspect logs,
   and only then enable Automatic startup if wanted. Stop/restart/uninstall
   remain reviewed operating system actions. Uninstall keeps the wrapper XML,
   logs, registry and settings for recovery.

WinSW captures append-only stdout/stderr files; Troll reads its stderr tail.
The Windows service PID belongs to the WinSW host, so the console does not
claim that PID is its own. Service-account credentials are never accepted by
the HTTP API or written into generated XML. The native option requires target
Windows qualification; a Linux build is not evidence of a Windows service run.
