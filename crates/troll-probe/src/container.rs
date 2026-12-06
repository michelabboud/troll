//! Read-only container port attribution for Docker and Podman.
//!
//! Passively queries `docker ps` (falling back to `podman ps`) to map host
//! published `(port, protocol)` bindings onto listeners hosted by container
//! proxies such as `docker-proxy`, `com.docker.*`, `wslrelay`, or `rootlessport`.
//! Never mutates containers, never signals processes, and degrades silently to
//! an empty attribution map when no runtime is installed or reachable.

use std::{
    collections::HashMap,
    process::{Command, Stdio},
};

use troll_core::Protocol;

use crate::Listener;

/// Read-only metadata for a container publishing a host port.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContainerInfo {
    pub name: String,
    pub image: String,
    pub runtime: String,
}

/// Enrich any listeners backed by a container proxy (or unowned root listener)
/// with read-only Docker/Podman published port metadata.
pub fn enrich_container_listeners(listeners: &mut [Listener]) {
    let needs_lookup = listeners.iter().any(could_be_container_proxy);
    if !needs_lookup {
        return;
    }
    let map = container_ports_map();
    if map.is_empty() {
        return;
    }
    for listener in listeners {
        if could_be_container_proxy(listener)
            && let Some(info) = map.get(&(listener.port, listener.protocol))
        {
            listener.container = Some(info.clone());
        }
    }
}

/// Whether `listener` could be a host port proxy for a container runtime.
pub fn could_be_container_proxy(listener: &Listener) -> bool {
    if listener.owners.is_empty() && listener.uid == 0 {
        return true;
    }
    listener
        .owners
        .iter()
        .any(|owner| owner.name.as_deref().is_some_and(is_container_proxy_name))
}

/// Whether a process name is a known Docker/Podman/VM port-forwarding proxy.
pub fn is_container_proxy_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    matches!(
        stem,
        "docker-proxy"
            | "wslrelay"
            | "vpnkit"
            | "rootlessport"
            | "gvproxy"
            | "podman"
            | "limactl"
            | "orbstack-helper"
    ) || stem.starts_with("com.docker.")
}

/// Query running Docker (or Podman) containers in read-only mode.
/// Returns an empty map if neither runtime is installed or running.
pub fn container_ports_map() -> HashMap<(u16, Protocol), ContainerInfo> {
    for runtime in ["docker", "podman"] {
        if let Some(output) = run_ps(runtime) {
            let parsed = parse_container_ps_output(&output, runtime);
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }
    HashMap::new()
}

fn run_ps(runtime: &str) -> Option<String> {
    let mut cmd = Command::new(runtime);
    cmd.args(["ps", "--format", "{{.Names}}\t{{.Image}}\t{{.Ports}}"])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Parse `{{.Names}}\t{{.Image}}\t{{.Ports}}` output from `docker ps` or `podman ps`.
pub fn parse_container_ps_output(
    text: &str,
    runtime: &str,
) -> HashMap<(u16, Protocol), ContainerInfo> {
    let mut map = HashMap::new();
    for raw_line in text.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let mut cols = line.splitn(3, '\t');
        let Some(name) = cols.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let image = cols.next().map(str::trim).unwrap_or_default();
        let ports_col = cols.next().unwrap_or_default();
        if ports_col.trim().is_empty() {
            continue;
        }
        let info = ContainerInfo {
            name: name.to_owned(),
            image: image.to_owned(),
            runtime: runtime.to_owned(),
        };
        for item in ports_col.split(',') {
            for binding in parse_port_binding(item.trim()) {
                map.entry(binding).or_insert_with(|| info.clone());
            }
        }
    }
    map
}

/// Parse one Docker/Podman port mapping such as `0.0.0.0:5432->5432/tcp`,
/// `[::]:53->53/udp`, or `127.0.0.1:8000-8002->8000-8002/tcp`.
/// Unmapped exposed ports (e.g. `80/tcp`) return an empty vector.
fn parse_port_binding(item: &str) -> Vec<(u16, Protocol)> {
    let Some((host_part, container_part)) = item.split_once("->") else {
        return Vec::new();
    };
    let protocol = match container_part.rsplit_once('/') {
        Some((_, proto)) if proto.eq_ignore_ascii_case("udp") => Protocol::Udp,
        Some((_, proto)) if proto.eq_ignore_ascii_case("tcp") => Protocol::Tcp,
        Some(_) => return Vec::new(),
        None => Protocol::Tcp,
    };

    // Host side looks like `0.0.0.0:5432`, `[::]:5432`, `127.0.0.1:8000-8002`, or `:::5432`.
    let Some((_, port_spec)) = host_part.rsplit_once(':') else {
        return Vec::new();
    };
    let port_spec = port_spec.trim();
    if let Some((start_s, end_s)) = port_spec.split_once('-') {
        let (Ok(start), Ok(end)) = (start_s.parse::<u16>(), end_s.parse::<u16>()) else {
            return Vec::new();
        };
        if start == 0 || start > end || end - start > 1024 {
            return Vec::new();
        }
        return (start..=end).map(|port| (port, protocol)).collect();
    }
    let Ok(port) = port_spec.parse::<u16>() else {
        return Vec::new();
    };
    if port == 0 {
        return Vec::new();
    }
    vec![(port, protocol)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_docker_and_podman_port_bindings_for_tcp_udp_and_ranges() {
        let sample = "\
shared-pg\tpostgres:16-alpine\t0.0.0.0:5432->5432/tcp, [::]:5432->5432/tcp\r\n\
coredns\tcoredns/coredns:1.11\t127.0.0.1:5353->53/udp, 127.0.0.1:5353->53/tcp, 9153/tcp\r\n\
worker-pool\tghcr.io/demo/worker:latest\t0.0.0.0:9100-9102->9100-9102/tcp\r\n\
internal-only\tredis:7\t6379/tcp\r\n";

        let map = parse_container_ps_output(sample, "docker");

        let pg = map.get(&(5432, Protocol::Tcp)).unwrap();
        assert_eq!(pg.name, "shared-pg");
        assert_eq!(pg.image, "postgres:16-alpine");
        assert_eq!(pg.runtime, "docker");

        let dns_udp = map.get(&(5353, Protocol::Udp)).unwrap();
        assert_eq!(dns_udp.name, "coredns");
        let dns_tcp = map.get(&(5353, Protocol::Tcp)).unwrap();
        assert_eq!(dns_tcp.name, "coredns");

        for port in 9100..=9102 {
            assert_eq!(map.get(&(port, Protocol::Tcp)).unwrap().name, "worker-pool");
        }
        // Unmapped exposed ports (9153/tcp, 6379/tcp) are ignored.
        assert!(!map.contains_key(&(9153, Protocol::Tcp)));
        assert!(!map.contains_key(&(6379, Protocol::Tcp)));
    }

    #[test]
    fn recognizes_container_proxy_process_names() {
        for name in [
            "docker-proxy",
            "com.docker.backend",
            "wslrelay.exe",
            "vpnkit.exe",
            "rootlessport",
            "gvproxy",
        ] {
            assert!(is_container_proxy_name(name), "{name}");
        }
        for name in ["node", "postgres", "sshd", "nginx"] {
            assert!(!is_container_proxy_name(name), "{name}");
        }
    }
}
