//! Passive service identification and safe project-file discovery.
//!
//! Never opens network connections or reads command-line arguments or secret files.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use crate::{Owner, is_git_top_level};

const MAX_PACKAGE_JSON_BYTES: u64 = 64 * 1024;
const MAX_CGROUP_BYTES: u64 = 4 * 1024;
const MAX_FILES: usize = 12;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServiceCategory {
    WebUi,
    Frontend,
    Api,
    Database,
    Cache,
    Broker,
    Proxy,
    Container,
    System,
    Unknown,
}

impl ServiceCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WebUi => "webui",
            Self::Frontend => "frontend",
            Self::Api => "api",
            Self::Database => "database",
            Self::Cache => "cache",
            Self::Broker => "broker",
            Self::Proxy => "proxy",
            Self::Container => "container",
            Self::System => "system",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServiceInfo {
    pub name: Option<String>,
    pub category: ServiceCategory,
    pub is_web: bool,
    pub detected_by: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectFile {
    pub name: String,
    pub path: PathBuf,
    pub kind: &'static str,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OwnerDetails {
    pub project_root: Option<PathBuf>,
    pub unit: Option<String>,
    pub package_name: Option<String>,
    pub frameworks: Vec<&'static str>,
    pub files: Vec<ProjectFile>,
}

const KNOWN_FILES: &[(&str, &str)] = &[
    ("package.json", "manifest"),
    ("Cargo.toml", "manifest"),
    ("pyproject.toml", "manifest"),
    ("requirements.txt", "manifest"),
    ("go.mod", "manifest"),
    ("Gemfile", "manifest"),
    ("pom.xml", "manifest"),
    ("build.gradle", "manifest"),
    ("docker-compose.yml", "compose"),
    ("docker-compose.yaml", "compose"),
    ("compose.yml", "compose"),
    ("compose.yaml", "compose"),
    ("Dockerfile", "container"),
    ("vite.config.ts", "frontend-config"),
    ("vite.config.js", "frontend-config"),
    ("vite.config.mjs", "frontend-config"),
    ("next.config.ts", "frontend-config"),
    ("next.config.mjs", "frontend-config"),
    ("next.config.js", "frontend-config"),
    ("nuxt.config.ts", "frontend-config"),
    ("astro.config.mjs", "frontend-config"),
    ("svelte.config.js", "frontend-config"),
    ("angular.json", "frontend-config"),
    ("nginx.conf", "server-config"),
    ("Caddyfile", "server-config"),
    ("justfile", "tasks"),
    ("Makefile", "tasks"),
    ("README.md", "docs"),
];

const FRONTEND_DEPS: &[(&str, &str)] = &[
    ("\"vite\"", "Vite"),
    ("\"next\"", "Next.js"),
    ("\"nuxt\"", "Nuxt"),
    ("\"astro\"", "Astro"),
    ("\"svelte\"", "Svelte"),
    ("\"@sveltejs/kit\"", "SvelteKit"),
    ("\"react\"", "React"),
    ("\"vue\"", "Vue"),
    ("\"@angular/core\"", "Angular"),
    ("\"storybook\"", "Storybook"),
    ("\"@storybook/", "Storybook"),
    ("\"webpack-dev-server\"", "Webpack"),
    ("\"solid-js\"", "Solid"),
];

/// Inspect safe, non-secret project manifests and cgroup unit info for a process owner.
pub fn inspect_owner_details(owner: &Owner) -> OwnerDetails {
    let mut details = OwnerDetails {
        unit: read_cgroup_unit(owner.pid),
        ..OwnerDetails::default()
    };
    let Some(cwd) = owner.cwd.as_deref() else {
        return details;
    };
    if !cwd.is_absolute() {
        return details;
    }
    details.project_root = cwd
        .ancestors()
        .find(|dir| is_git_top_level(dir))
        .map(Path::to_path_buf);

    let mut search_dirs = vec![cwd];
    if let Some(root) = details.project_root.as_deref()
        && root != cwd
    {
        search_dirs.push(root);
    }

    for dir in search_dirs {
        for &(filename, kind) in KNOWN_FILES {
            if details.files.len() >= MAX_FILES {
                break;
            }
            let path = dir.join(filename);
            if details.files.iter().any(|existing| existing.path == path) {
                continue;
            }
            if fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file()) {
                if filename == "package.json" && details.package_name.is_none() {
                    let (pkg_name, frameworks) = read_package_json_hints(&path);
                    details.package_name = pkg_name;
                    for fw in frameworks {
                        if !details.frameworks.contains(&fw) {
                            details.frameworks.push(fw);
                        }
                    }
                }
                details.files.push(ProjectFile {
                    name: filename.to_owned(),
                    path,
                    kind,
                });
            }
        }
    }

    details
}

fn read_package_json_hints(path: &Path) -> (Option<String>, Vec<&'static str>) {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return (None, Vec::new());
    };
    if !meta.is_file() || meta.len() > MAX_PACKAGE_JSON_BYTES {
        return (None, Vec::new());
    }
    let mut bytes = Vec::new();
    let Ok(file) = fs::File::open(path) else {
        return (None, Vec::new());
    };
    if file
        .take(MAX_PACKAGE_JSON_BYTES + 1)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() as u64 > MAX_PACKAGE_JSON_BYTES
    {
        return (None, Vec::new());
    }
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return (None, Vec::new());
    };
    let name = extract_json_string_field(text, "name");
    let mut frameworks = Vec::new();
    for &(needle, label) in FRONTEND_DEPS {
        if text.contains(needle) && !frameworks.contains(&label) {
            frameworks.push(label);
        }
    }
    (name, frameworks)
}

fn extract_json_string_field(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let pos = text.find(&needle)?;
    let rest = text[pos + needle.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    let value = &rest[..end];
    if value.is_empty() || value.len() > 80 || value.chars().any(char::is_control) {
        return None;
    }
    Some(value.to_owned())
}

#[cfg(target_os = "linux")]
fn read_cgroup_unit(pid: u32) -> Option<String> {
    let path = PathBuf::from(format!("/proc/{pid}/cgroup"));
    let mut bytes = Vec::new();
    let file = fs::File::open(path).ok()?;
    file.take(MAX_CGROUP_BYTES).read_to_end(&mut bytes).ok()?;
    let text = std::str::from_utf8(&bytes).ok()?;
    parse_cgroup_unit(text)
}

#[cfg(not(target_os = "linux"))]
fn read_cgroup_unit(_pid: u32) -> Option<String> {
    None
}

fn parse_cgroup_unit(text: &str) -> Option<String> {
    for line in text.lines() {
        let Some((_, path)) = line.rsplit_once(':') else {
            continue;
        };
        for segment in path.split('/').rev() {
            if segment.ends_with(".service") {
                return Some(segment.to_owned());
            }
            if let Some(rest) = segment
                .strip_prefix("docker-")
                .and_then(|s| s.strip_suffix(".scope"))
            {
                let short = &rest[..rest.len().min(12)];
                return Some(format!("docker:{short}"));
            }
        }
    }
    None
}

/// Passively identify a port's service type and whether it serves a Web UI / frontend.
#[allow(clippy::too_many_arguments)]
pub fn identify_service(
    port: u16,
    owners: &[Owner],
    owner_details: &[OwnerDetails],
    registry_service: Option<&str>,
    registry_component: Option<&str>,
    registry_container: Option<&str>,
    has_web_field: bool,
) -> ServiceInfo {
    let exe_name = owners
        .iter()
        .min_by_key(|owner| owner.pid)
        .and_then(|owner| {
            owner
                .exe
                .as_deref()
                .and_then(Path::file_name)
                .and_then(|name| name.to_str())
                .or(owner.name.as_deref())
        })
        .map(str::to_ascii_lowercase);

    let framework = owner_details
        .iter()
        .flat_map(|detail| detail.frameworks.iter().copied())
        .next();
    let has_frontend_config = owner_details
        .iter()
        .flat_map(|detail| detail.files.iter())
        .any(|file| file.kind == "frontend-config");

    // 1. Explicit web link configured in registry.
    if has_web_field {
        let is_frontend = framework.is_some()
            || has_frontend_config
            || looks_like_frontend(registry_component, registry_service);
        let name = framework
            .map(str::to_owned)
            .or_else(|| {
                exe_name
                    .as_deref()
                    .and_then(exe_label)
                    .map(|(label, _, _)| label.to_owned())
            })
            .or_else(|| registry_service.map(str::to_owned));
        return ServiceInfo {
            name,
            category: if is_frontend {
                ServiceCategory::Frontend
            } else {
                ServiceCategory::WebUi
            },
            is_web: true,
            detected_by: "web-config",
        };
    }

    // 2. Executable / process name identification.
    if let Some(exe) = exe_name.as_deref()
        && let Some((label, category, is_web)) = exe_label(exe)
    {
        if matches!(exe, "node" | "bun" | "deno") {
            if let Some(fw) = framework {
                return ServiceInfo {
                    name: Some(fw.to_owned()),
                    category: ServiceCategory::Frontend,
                    is_web: true,
                    detected_by: "project-manifest",
                };
            }
            if has_frontend_config || looks_like_frontend(registry_component, registry_service) {
                return ServiceInfo {
                    name: Some(format!("{label} Frontend")),
                    category: ServiceCategory::Frontend,
                    is_web: true,
                    detected_by: "project-config",
                };
            }
            if looks_like_webui(registry_component, registry_service) {
                return ServiceInfo {
                    name: Some(format!("{label} Web UI")),
                    category: ServiceCategory::WebUi,
                    is_web: true,
                    detected_by: "registry-metadata",
                };
            }
        }
        if category == ServiceCategory::Container {
            if let Some(info) =
                from_registry_text(registry_component, registry_service, registry_container)
            {
                return info;
            }
            if let Some(info) = from_well_known_port(port) {
                return info;
            }
        }
        return ServiceInfo {
            name: Some(label.to_owned()),
            category,
            is_web,
            detected_by: "process",
        };
    }

    // 3. Frontend framework detected in working directory.
    if let Some(fw) = framework {
        return ServiceInfo {
            name: Some(fw.to_owned()),
            category: ServiceCategory::Frontend,
            is_web: true,
            detected_by: "project-manifest",
        };
    }

    // 4. Registry component / service / container hints.
    if let Some(info) = from_registry_text(registry_component, registry_service, registry_container)
    {
        return info;
    }

    // 5. Well-known port fallback.
    if let Some(info) = from_well_known_port(port) {
        return info;
    }

    ServiceInfo {
        name: None,
        category: ServiceCategory::Unknown,
        is_web: false,
        detected_by: "none",
    }
}

fn exe_label(exe: &str) -> Option<(&'static str, ServiceCategory, bool)> {
    match exe {
        "troll" => Some(("Troll Console", ServiceCategory::WebUi, true)),
        "vite" => Some(("Vite", ServiceCategory::Frontend, true)),
        "next-server" => Some(("Next.js", ServiceCategory::Frontend, true)),
        "storybook" => Some(("Storybook", ServiceCategory::Frontend, true)),
        "webpack" | "webpack-dev-server" => Some(("Webpack Dev", ServiceCategory::Frontend, true)),
        "hugo" => Some(("Hugo", ServiceCategory::Frontend, true)),
        "mkdocs" => Some(("MkDocs", ServiceCategory::WebUi, true)),
        "nginx" => Some(("Nginx", ServiceCategory::Proxy, true)),
        "caddy" => Some(("Caddy", ServiceCategory::Proxy, true)),
        "traefik" => Some(("Traefik", ServiceCategory::Proxy, true)),
        "haproxy" => Some(("HAProxy", ServiceCategory::Proxy, true)),
        "envoy" => Some(("Envoy", ServiceCategory::Proxy, false)),
        "httpd" | "apache2" => Some(("Apache HTTP", ServiceCategory::Proxy, true)),
        "grafana" | "grafana-server" => Some(("Grafana", ServiceCategory::WebUi, true)),
        "prometheus" => Some(("Prometheus", ServiceCategory::WebUi, true)),
        "kibana" => Some(("Kibana", ServiceCategory::WebUi, true)),
        "jupyter" | "jupyter-lab" | "jupyter-notebook" => {
            Some(("Jupyter", ServiceCategory::WebUi, true))
        }
        "code-server" => Some(("code-server", ServiceCategory::WebUi, true)),
        "mailpit" | "mailhog" => Some(("Mailpit", ServiceCategory::WebUi, true)),
        "minio" => Some(("MinIO", ServiceCategory::WebUi, true)),
        "qdrant" => Some(("Qdrant", ServiceCategory::Database, true)),
        "meilisearch" => Some(("Meilisearch", ServiceCategory::Api, true)),
        "ollama" => Some(("Ollama", ServiceCategory::Api, false)),
        "postgres" | "postmaster" => Some(("PostgreSQL", ServiceCategory::Database, false)),
        "mysqld" | "mariadbd" => Some(("MySQL / MariaDB", ServiceCategory::Database, false)),
        "mongod" => Some(("MongoDB", ServiceCategory::Database, false)),
        "clickhouse" | "clickhouse-server" => {
            Some(("ClickHouse", ServiceCategory::Database, false))
        }
        "cockroach" => Some(("CockroachDB", ServiceCategory::Database, false)),
        "surreal" => Some(("SurrealDB", ServiceCategory::Database, false)),
        "redis-server" => Some(("Redis", ServiceCategory::Cache, false)),
        "valkey-server" => Some(("Valkey", ServiceCategory::Cache, false)),
        "memcached" => Some(("Memcached", ServiceCategory::Cache, false)),
        "dragonfly" => Some(("Dragonfly", ServiceCategory::Cache, false)),
        "nats-server" => Some(("NATS", ServiceCategory::Broker, false)),
        "beam.smp" => Some(("RabbitMQ / Erlang", ServiceCategory::Broker, false)),
        "mosquitto" => Some(("Mosquitto MQTT", ServiceCategory::Broker, false)),
        "uvicorn" | "gunicorn" => Some(("Python ASGI/WSGI", ServiceCategory::Api, false)),
        "node" => Some(("Node.js", ServiceCategory::Api, false)),
        "bun" => Some(("Bun", ServiceCategory::Api, false)),
        "deno" => Some(("Deno", ServiceCategory::Api, false)),
        "python" | "python3" => Some(("Python", ServiceCategory::Api, false)),
        "ruby" | "puma" => Some(("Ruby", ServiceCategory::Api, false)),
        "java" => Some(("Java", ServiceCategory::Api, false)),
        "docker-proxy" => Some(("Docker", ServiceCategory::Container, false)),
        "sshd" => Some(("OpenSSH", ServiceCategory::System, false)),
        "systemd-resolved" | "dnsmasq" => Some(("DNS", ServiceCategory::System, false)),
        "cupsd" => Some(("CUPS Printing", ServiceCategory::WebUi, true)),
        _ if exe.starts_with("python3.") => Some(("Python", ServiceCategory::Api, false)),
        _ if exe.starts_with("com.docker.") => Some(("Docker", ServiceCategory::Container, false)),
        _ => None,
    }
}

fn looks_like_frontend(component: Option<&str>, service: Option<&str>) -> bool {
    let combined = format!(
        "{} {}",
        component.unwrap_or_default().to_ascii_lowercase(),
        service.unwrap_or_default().to_ascii_lowercase()
    );
    [
        "frontend",
        "front-end",
        "vite",
        "next",
        "nuxt",
        "react",
        "vue",
        "svelte",
        "astro",
        "angular",
        "storybook",
        "spa",
    ]
    .iter()
    .any(|kw| combined.contains(kw))
}

fn looks_like_webui(component: Option<&str>, service: Option<&str>) -> bool {
    let combined = format!(
        "{} {}",
        component.unwrap_or_default().to_ascii_lowercase(),
        service.unwrap_or_default().to_ascii_lowercase()
    );
    [
        "webui",
        "web ui",
        "web-ui",
        "dashboard",
        "console",
        "admin",
        "portal",
        "docs",
        "swagger",
        "grafana",
        "pgadmin",
        "kibana",
        "ui",
        "web",
    ]
    .iter()
    .any(|kw| has_word(&combined, kw))
}

fn from_registry_text(
    component: Option<&str>,
    service: Option<&str>,
    container: Option<&str>,
) -> Option<ServiceInfo> {
    let combined = format!(
        "{} {} {}",
        component.unwrap_or_default().to_ascii_lowercase(),
        service.unwrap_or_default().to_ascii_lowercase(),
        container.unwrap_or_default().to_ascii_lowercase()
    );
    if looks_like_frontend(component, service) {
        return Some(ServiceInfo {
            name: Some("Frontend".into()),
            category: ServiceCategory::Frontend,
            is_web: true,
            detected_by: "registry-metadata",
        });
    }
    if looks_like_webui(component, service) {
        return Some(ServiceInfo {
            name: Some("Web UI".into()),
            category: ServiceCategory::WebUi,
            is_web: true,
            detected_by: "registry-metadata",
        });
    }
    for (kw, label, category) in [
        ("postgres", "PostgreSQL", ServiceCategory::Database),
        ("pgdb", "PostgreSQL", ServiceCategory::Database),
        ("mysql", "MySQL", ServiceCategory::Database),
        ("mariadb", "MariaDB", ServiceCategory::Database),
        ("mongo", "MongoDB", ServiceCategory::Database),
        ("clickhouse", "ClickHouse", ServiceCategory::Database),
        ("database", "Database", ServiceCategory::Database),
        ("redis", "Redis", ServiceCategory::Cache),
        ("valkey", "Valkey", ServiceCategory::Cache),
        ("memcached", "Memcached", ServiceCategory::Cache),
        ("cache", "Cache", ServiceCategory::Cache),
        ("rabbit", "RabbitMQ", ServiceCategory::Broker),
        ("kafka", "Kafka", ServiceCategory::Broker),
        ("nats", "NATS", ServiceCategory::Broker),
        ("nginx", "Nginx", ServiceCategory::Proxy),
        ("caddy", "Caddy", ServiceCategory::Proxy),
        ("traefik", "Traefik", ServiceCategory::Proxy),
        ("api", "API", ServiceCategory::Api),
        ("backend", "Backend", ServiceCategory::Api),
        ("graphql", "GraphQL API", ServiceCategory::Api),
    ] {
        if has_word(&combined, kw) || combined.contains(kw) {
            let is_web = category == ServiceCategory::Proxy;
            return Some(ServiceInfo {
                name: Some(label.into()),
                category,
                is_web,
                detected_by: "registry-metadata",
            });
        }
    }
    None
}

fn from_well_known_port(port: u16) -> Option<ServiceInfo> {
    let (name, category, is_web) = match port {
        22 => ("SSH", ServiceCategory::System, false),
        53 => ("DNS", ServiceCategory::System, false),
        80 => ("HTTP", ServiceCategory::Proxy, true),
        443 => ("HTTPS", ServiceCategory::Proxy, true),
        3000 => ("Dev Web Server", ServiceCategory::Frontend, true),
        3306 => ("MySQL", ServiceCategory::Database, false),
        4173 | 5173 => ("Vite Dev Server", ServiceCategory::Frontend, true),
        4321 => ("Astro Dev Server", ServiceCategory::Frontend, true),
        5432 => ("PostgreSQL", ServiceCategory::Database, false),
        5672 => ("AMQP / RabbitMQ", ServiceCategory::Broker, false),
        6379 => ("Redis", ServiceCategory::Cache, false),
        7201 => ("Troll Console", ServiceCategory::WebUi, true),
        8025 => ("Mail UI", ServiceCategory::WebUi, true),
        8080 | 8443 => ("Web / HTTP", ServiceCategory::WebUi, true),
        9090 => ("Prometheus", ServiceCategory::WebUi, true),
        11211 => ("Memcached", ServiceCategory::Cache, false),
        11434 => ("Ollama API", ServiceCategory::Api, false),
        15672 => ("RabbitMQ Management", ServiceCategory::WebUi, true),
        27017 => ("MongoDB", ServiceCategory::Database, false),
        _ => return None,
    };
    Some(ServiceInfo {
        name: Some(name.into()),
        category,
        is_web,
        detected_by: "well-known-port",
    })
}

fn has_word(haystack: &str, needle: &str) -> bool {
    haystack
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .any(|word| word == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_frontend_from_package_json_and_database_from_process() {
        let dir = std::env::temp_dir().join(format!("troll-svc-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("package.json"),
            r#"{"name":"studio-ui","devDependencies":{"vite":"^6.0.0","react":"^19.0.0"}}"#,
        )
        .unwrap();
        fs::write(dir.join("vite.config.ts"), "export default {}").unwrap();

        let owner = Owner {
            pid: 42,
            name: Some("node".into()),
            exe: Some(PathBuf::from("/usr/bin/node")),
            cwd: Some(dir.clone()),
            uid: Some(1000),
        };
        let details = inspect_owner_details(&owner);
        assert_eq!(details.package_name.as_deref(), Some("studio-ui"));
        assert!(details.frameworks.contains(&"Vite"));
        assert!(details.files.iter().any(|f| f.name == "package.json"));
        assert!(details.files.iter().any(|f| f.name == "vite.config.ts"));

        let info = identify_service(5173, &[owner], &[details], None, None, None, false);
        assert_eq!(info.category, ServiceCategory::Frontend);
        assert!(info.is_web);
        assert_eq!(info.name.as_deref(), Some("Vite"));

        let pg = Owner {
            pid: 100,
            name: Some("postgres".into()),
            exe: Some(PathBuf::from("/usr/lib/postgresql/16/bin/postgres")),
            cwd: None,
            uid: Some(110),
        };
        let pg_info = identify_service(5432, &[pg], &[], None, None, None, false);
        assert_eq!(pg_info.category, ServiceCategory::Database);
        assert!(!pg_info.is_web);
        assert_eq!(pg_info.name.as_deref(), Some("PostgreSQL"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_systemd_and_docker_cgroups() {
        assert_eq!(
            parse_cgroup_unit(
                "0::/user.slice/user-1000.slice/user@1000.service/app.slice/troll.service\n"
            )
            .as_deref(),
            Some("troll.service")
        );
        assert_eq!(
            parse_cgroup_unit("0::/system.slice/docker-0123456789abcdef0123456789abcdef.scope\n")
                .as_deref(),
            Some("docker:0123456789ab")
        );
    }
}
