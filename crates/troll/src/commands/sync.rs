//! Declarative per-repo port manifest sync (`troll.toml`).

use std::{
    collections::{BTreeMap, HashSet},
    fs,
    net::IpAddr,
    path::Path,
};

use serde::{Deserialize, Serialize};
use troll_core::{
    ClaimRequest, OperationError, Permanent, Policy, ProbeError, Protocol, Refused, Registry, Role,
    SystemClock, Web, component_env_name,
};

use crate::{
    cli::WebScheme,
    error::CliError,
    output::{self, EnvWriteReport, SCHEMA, TaggedPermanent, format_port},
};

use super::{Context, app::write_env_file, inspect::allocation_snapshot_proto, registry::holder};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    app: String,
    bind: Option<IpAddr>,
    ports: BTreeMap<String, PortSpec>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PortSpec {
    #[serde(default)]
    role: Option<Role>,
    #[serde(default, alias = "protocol")]
    proto: Protocol,
    port: Option<u16>,
    service: Option<String>,
    bind: Option<IpAddr>,
    container: Option<String>,
    used_by: Option<Vec<String>>,
    web: Option<String>,
    web_scheme: Option<WebScheme>,
}

impl PortSpec {
    fn link(&self) -> Option<Web> {
        if self.web.is_some() || self.web_scheme.is_some() {
            Some(Web {
                scheme: match self.web_scheme {
                    Some(WebScheme::Https) => "https".into(),
                    _ => "http".into(),
                },
                path: self.web.clone().unwrap_or_else(|| "/".into()),
            })
        } else {
            None
        }
    }

    fn disagrees_with(&self, claim: &Permanent, default_bind: Option<IpAddr>) -> bool {
        self.bind
            .or(default_bind)
            .is_some_and(|bind| bind != claim.bind)
            || self.role.is_some_and(|role| role != claim.role)
            || self
                .service
                .as_ref()
                .is_some_and(|service| service != &claim.service)
            || self
                .container
                .as_ref()
                .is_some_and(|name| Some(name) != claim.container.as_ref())
            || self
                .used_by
                .as_ref()
                .is_some_and(|names| names != claim.used_by.as_deref().unwrap_or_default())
            || self
                .link()
                .is_some_and(|web| Some(&web) != claim.web.as_ref())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncAction {
    Unchanged,
    Created,
    WouldCreate,
}

#[derive(Serialize)]
pub struct SyncEntryOutput {
    pub component: String,
    pub action: SyncAction,
    #[serde(flatten)]
    pub claim: TaggedPermanent,
}

#[derive(Serialize)]
pub struct SyncOutput {
    pub schema: u32,
    pub app: String,
    pub file: String,
    pub dry_run: bool,
    pub entries: Vec<SyncEntryOutput>,
    pub variables: Vec<(String, u16)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env_written: Option<EnvWriteReport>,
}

pub(super) fn run(
    context: &Context,
    file: &Path,
    dry_run: bool,
    write_env: Option<&Path>,
    json: bool,
) -> Result<(), CliError> {
    let result = build_sync(context, file, dry_run, write_env)?;
    output::write(json, &result, |out| {
        let mode = if result.dry_run { " (dry run)" } else { "" };
        writeln!(out, "App {} from {}{mode}", result.app, result.file)?;
        for item in &result.entries {
            let entry = &item.claim.entry;
            let verb = match item.action {
                SyncAction::Unchanged => "unchanged",
                SyncAction::Created => "created",
                SyncAction::WouldCreate => "would create",
            };
            writeln!(
                out,
                "  {verb:<12}  {}  {}  {}  {}",
                format_port(entry.port, entry.protocol),
                item.component,
                entry.bind,
                entry.service
            )?;
        }
        if let Some(report) = &result.env_written {
            writeln!(
                out,
                "Updated {}: {} added, {} updated, {} unchanged.",
                report.path,
                report.added.len(),
                report.updated.len(),
                report.unchanged.len()
            )?;
        }
        Ok(())
    })
}

pub(crate) fn build_sync(
    context: &Context,
    file: &Path,
    dry_run: bool,
    write_env: Option<&Path>,
) -> Result<SyncOutput, CliError> {
    let text = fs::read_to_string(file).map_err(|error| {
        CliError::invalid_request(format!(
            "could not read manifest '{}': {error}",
            file.display()
        ))
    })?;
    let manifest: Manifest = troll_core::parse_toml(&text).map_err(|error| {
        CliError::invalid_request(format!("invalid manifest '{}': {error}", file.display()))
    })?;
    validate_manifest(&manifest)?;

    let needs_auto_alloc = manifest.ports.values().any(|spec| spec.port.is_none());
    if needs_auto_alloc {
        context.require_ephemeral_range()?;
    }
    let probe = if needs_auto_alloc {
        Some(context.probe()?)
    } else {
        None
    };
    let claimed_by = holder();

    let plan_result = if dry_run {
        let mut preview = context.store.load()?;
        let planned = apply_manifest(
            &mut preview,
            &manifest,
            context,
            &claimed_by,
            &|proto| match probe {
                Some(probe) => allocation_snapshot_proto(probe, proto),
                None => Ok(HashSet::new()),
            },
            true,
        )?;
        troll_core::validate(&preview)
            .map_err(|source| troll_core::StoreError::InvalidChange { source })?;
        planned
    } else {
        context.ensure_registry_home()?;
        context.store.update(|registry| {
            apply_manifest(
                registry,
                &manifest,
                context,
                &claimed_by,
                &|proto| match probe {
                    Some(probe) => allocation_snapshot_proto(probe, proto),
                    None => Ok(HashSet::new()),
                },
                false,
            )
        })?
    };

    let variables: Vec<(String, u16)> = plan_result
        .iter()
        .map(|(component, _, entry)| (component_env_name(component), entry.port))
        .collect();

    let env_written = match (dry_run, write_env) {
        (false, Some(env_path)) => Some(write_env_file(env_path, &variables)?),
        _ => None,
    };

    let entries = plan_result
        .into_iter()
        .map(|(component, action, entry)| SyncEntryOutput {
            component,
            action,
            claim: entry.into(),
        })
        .collect();

    Ok(SyncOutput {
        schema: SCHEMA,
        app: manifest.app,
        file: file.display().to_string(),
        dry_run,
        entries,
        variables,
        env_written,
    })
}

fn validate_manifest(manifest: &Manifest) -> Result<(), CliError> {
    if manifest.ports.is_empty() {
        return Err(CliError::invalid_request(
            "manifest [ports] must declare at least one component",
        ));
    }
    for (component, spec) in &manifest.ports {
        if !(1..=32).contains(&component.len())
            || !component
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(CliError::invalid_request(format!(
                "component {component:?} must match [a-z0-9-]{{1,32}}"
            )));
        }
        if spec.port == Some(0) {
            return Err(CliError::invalid_request(format!(
                "component {component:?} port must be 1–65535"
            )));
        }
    }
    Ok(())
}

fn apply_manifest(
    registry: &mut Registry,
    manifest: &Manifest,
    context: &Context,
    claimed_by: &str,
    scan_listeners: &dyn Fn(Protocol) -> Result<HashSet<u16>, ProbeError>,
    dry_run: bool,
) -> Result<Vec<(String, SyncAction, Permanent)>, OperationError> {
    let policy = &context.config.policy;
    let mut existing_by_component: BTreeMap<String, Permanent> = BTreeMap::new();
    for entry in &registry.permanent {
        if entry.project == manifest.app
            && let Some(component) = &entry.component
        {
            existing_by_component.insert(component.clone(), entry.clone());
        }
    }

    let mut missing: Vec<(&str, &PortSpec)> = Vec::new();
    for (component, spec) in &manifest.ports {
        if let Some(existing) = existing_by_component.get(component) {
            if existing.protocol != spec.proto {
                return Err(OperationError::InvalidRequest(format!(
                    "app {:?} component {:?} is registered as {} on port {}, but manifest declares {}",
                    manifest.app, component, existing.protocol, existing.port, spec.proto
                )));
            }
            if let Some(pinned) = spec.port
                && existing.port != pinned
            {
                return Err(OperationError::InvalidRequest(format!(
                    "app {:?} component {:?} is registered on port {}, but manifest pins port {pinned}",
                    manifest.app, component, existing.port
                )));
            }
            if spec.disagrees_with(existing, manifest.bind) {
                return Err(OperationError::InvalidRequest(format!(
                    "app {:?} component {:?} conflicts with the registered claim. Review the claim before editing it",
                    manifest.app, component
                )));
            }
        } else {
            missing.push((component.as_str(), spec));
        }
    }

    // Validate pinned ports and count unpinned requests per protocol.
    let mut pinned_tcp = HashSet::new();
    let mut pinned_udp = HashSet::new();
    let mut wanted_tcp = 0usize;
    let mut wanted_udp = 0usize;

    for (_, spec) in &missing {
        let Some(port) = spec.port else {
            match spec.proto {
                Protocol::Tcp => wanted_tcp += 1,
                Protocol::Udp => wanted_udp += 1,
            }
            continue;
        };
        context
            .require_exclusions(spec.proto)
            .map_err(|error| OperationError::Probe(error.to_string()))?;
        if let Some(label) = registry.zone_for_proto(port, spec.proto) {
            return Err(Refused::InZone {
                port,
                label: label.to_owned(),
            }
            .into());
        }
        if let Some(range) = policy.excluded_range_for_proto(port, spec.proto) {
            return Err(Refused::OsExcluded {
                port,
                range: range.clone(),
            }
            .into());
        }
        let pins = match spec.proto {
            Protocol::Tcp => &mut pinned_tcp,
            Protocol::Udp => &mut pinned_udp,
        };
        if !pins.insert(port) {
            return Err(Refused::PortTaken {
                port,
                by: manifest.app.clone(),
            }
            .into());
        }
    }

    let mut auto_tcp = allocate_free_ports(
        registry,
        policy,
        Protocol::Tcp,
        wanted_tcp,
        scan_listeners,
        &pinned_tcp,
    )?
    .into_iter();
    let mut auto_udp = allocate_free_ports(
        registry,
        policy,
        Protocol::Udp,
        wanted_udp,
        scan_listeners,
        &pinned_udp,
    )?
    .into_iter();

    let mut created_by_component: BTreeMap<String, Permanent> = BTreeMap::new();
    for (component, spec) in missing {
        let port = match spec.port {
            Some(port) => port,
            None => match spec.proto {
                Protocol::Tcp => auto_tcp.next().expect("allocated TCP port"),
                Protocol::Udp => auto_udp.next().expect("allocated UDP port"),
            },
        };
        let request = ClaimRequest {
            port,
            protocol: spec.proto,
            bind: spec.bind.or(manifest.bind),
            project: manifest.app.clone(),
            service: spec.service.clone().unwrap_or_else(|| component.to_owned()),
            claimed_by: claimed_by.to_owned(),
            role: spec.role.unwrap_or_default(),
            container: spec.container.clone(),
            used_by: spec.used_by.clone(),
            web: spec.link(),
            component: Some(component.to_owned()),
        };
        let entry = registry.insert_claim(&SystemClock, request)?;
        created_by_component.insert(component.to_owned(), entry);
    }

    let new_action = if dry_run {
        SyncAction::WouldCreate
    } else {
        SyncAction::Created
    };
    let mut output = Vec::with_capacity(manifest.ports.len());
    for component in manifest.ports.keys() {
        if let Some(entry) = existing_by_component.remove(component) {
            output.push((component.clone(), SyncAction::Unchanged, entry));
        } else if let Some(entry) = created_by_component.remove(component) {
            output.push((component.clone(), new_action, entry));
        }
    }
    Ok(output)
}

fn allocate_free_ports(
    registry: &Registry,
    policy: &Policy,
    protocol: Protocol,
    wanted: usize,
    scan_listeners: &dyn Fn(Protocol) -> Result<HashSet<u16>, ProbeError>,
    pinned: &HashSet<u16>,
) -> Result<Vec<u16>, OperationError> {
    if wanted == 0 {
        return Ok(Vec::new());
    }
    policy
        .validate(None)
        .map_err(OperationError::InvalidPolicy)?;
    let listening = scan_listeners(protocol).map_err(|e| OperationError::Probe(e.to_string()))?;
    let held: HashSet<u16> = registry
        .permanent
        .iter()
        .filter(|e| e.protocol == protocol)
        .map(|e| e.port)
        .chain(
            registry
                .lease
                .iter()
                .filter(|e| e.protocol == protocol)
                .map(|e| e.port),
        )
        .collect();
    let mut first_free = Vec::new();
    let mut run_start = None;
    for port in policy.app_range.clone() {
        let free = !held.contains(&port)
            && !pinned.contains(&port)
            && registry.zone_for_proto(port, protocol).is_none()
            && policy.excluded_range_for_proto(port, protocol).is_none()
            && !listening.contains(&port);
        if !free {
            run_start = None;
            continue;
        }
        if first_free.len() < wanted {
            first_free.push(port);
        }
        let start = *run_start.get_or_insert(port);
        if usize::from(port - start) + 1 == wanted {
            return Ok((start..=port).collect());
        }
    }
    if first_free.len() == wanted {
        return Ok(first_free);
    }
    Err(Refused::AllocationExhausted {
        range: policy.app_range.clone(),
        wanted,
    }
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{platform, test_support::TempDir};
    use troll_core::Config;

    #[test]
    fn pinned_sync_requires_only_the_new_components_protocol_exclusions() {
        for (protocol, other) in [
            (Protocol::Tcp, Protocol::Udp),
            (Protocol::Udp, Protocol::Tcp),
        ] {
            let home = TempDir::new();
            let config = Config::parse(home.path(), "", Some(32768..=60999)).unwrap();
            let mut context = Context::from_config(config, platform::proc_probe(), None);
            let file = home.path().join("troll.toml");
            fs::write(
                &file,
                format!("app = 'example'\n[ports.api]\nport = 11200\nproto = '{protocol}'"),
            )
            .unwrap();
            let error = ProbeError::new("fixture exclusion read failed");
            context.exclusion_errors.push((other, error.clone()));
            context.exclusion_errors.push((protocol, error));
            for dry in [true, false] {
                let failure = build_sync(&context, &file, dry, None).err().unwrap();
                assert_eq!(failure.kind_and_code(), ("Probe", 1));
                assert!(context.store.load().unwrap().permanent.is_empty());
            }
            let failed = context.exclusion_errors.pop().unwrap();
            build_sync(&context, &file, false, None).unwrap();
            context.exclusion_errors.push(failed);
            let existing = build_sync(&context, &file, true, None).unwrap();
            assert_eq!(existing.entries[0].action, SyncAction::Unchanged);
        }
    }

    #[test]
    fn preview_rejects_invalid_claims_and_explicit_drift_like_apply() {
        let home = TempDir::new();
        let config = Config::parse(home.path(), "", Some(32768..=60999)).unwrap();
        let context = Context::from_config(config, platform::proc_probe(), None);
        let file = home.path().join("troll.toml");
        let base = "app = 'example'\n[ports.api]\nport = 11200\n";
        fs::write(&file, format!("{base}web = 'health'")).unwrap();
        for dry in [true, false] {
            assert!(build_sync(&context, &file, dry, None).is_err());
        }
        fs::write(&file, base).unwrap();
        build_sync(&context, &file, false, None).unwrap();
        let before = context.store.load().unwrap();
        for extra in [
            "service = 'other'",
            "role = 'service'",
            "bind = '127.0.0.2'",
            "web = '/health'",
            "container = 'api'",
            "used_by = ['app']",
        ] {
            fs::write(&file, format!("{base}{extra}")).unwrap();
            for dry in [true, false] {
                assert!(build_sync(&context, &file, dry, None).is_err(), "{extra}");
            }
        }
        assert_eq!(before.permanent, context.store.load().unwrap().permanent);
    }

    #[test]
    fn sync_creates_is_idempotent_supports_udp_and_updates_env_atomically() {
        let home = TempDir::new();
        let work = TempDir::new();
        let config = Config::parse(home.path(), "", Some(32768..=60999)).unwrap();
        let context = Context::from_config(config, platform::proc_probe(), None);

        let manifest_path = work.path().join("troll.toml");
        fs::write(
            &manifest_path,
            r#"
app = "edge-demo"

[ports.web]
role = "app"
port = 11200
service = "Web UI"
web = "/"

[ports.dns]
role = "service"
proto = "udp"
port = 11200
service = "Local DNS"

[ports.api]
service = "API server"
"#,
        )
        .unwrap();

        // Dry run does not write registry.toml.
        let dry = build_sync(&context, &manifest_path, true, None).unwrap();
        assert!(dry.dry_run);
        assert_eq!(dry.entries.len(), 3);
        assert!(
            dry.entries
                .iter()
                .all(|e| e.action == SyncAction::WouldCreate)
        );
        assert!(!home.path().join("registry.toml").exists());

        // Prepare an existing .env with comments, unrelated secrets, and one stale PORT_WEB.
        let env_path = work.path().join(".env");
        fs::write(
            &env_path,
            "# Project config\nSECRET_KEY=keep-me\nPORT_WEB=9999\nexport PORT_API=1\n",
        )
        .unwrap();

        // Real sync creates all 3 entries and updates .env atomically.
        let applied = build_sync(&context, &manifest_path, false, Some(&env_path)).unwrap();
        assert!(!applied.dry_run);
        assert!(
            applied
                .entries
                .iter()
                .all(|e| e.action == SyncAction::Created)
        );
        let web = applied
            .entries
            .iter()
            .find(|e| e.component == "web")
            .unwrap();
        let dns = applied
            .entries
            .iter()
            .find(|e| e.component == "dns")
            .unwrap();
        let api = applied
            .entries
            .iter()
            .find(|e| e.component == "api")
            .unwrap();
        assert_eq!(web.claim.entry.port, 11200);
        assert_eq!(web.claim.entry.protocol, Protocol::Tcp);
        assert_eq!(dns.claim.entry.port, 11200);
        assert_eq!(dns.claim.entry.protocol, Protocol::Udp);
        assert!(api.claim.entry.port >= 10000);

        let env_text = fs::read_to_string(&env_path).unwrap();
        assert!(env_text.contains("# Project config\n"));
        assert!(env_text.contains("SECRET_KEY=keep-me\n"));
        assert!(env_text.contains("PORT_WEB=11200\n"));
        assert!(env_text.contains(&format!("export PORT_API={}\n", api.claim.entry.port)));
        assert!(env_text.contains("PORT_DNS=11200\n"));

        // Second sync is 100% idempotent.
        let second = build_sync(&context, &manifest_path, false, Some(&env_path)).unwrap();
        assert!(
            second
                .entries
                .iter()
                .all(|e| e.action == SyncAction::Unchanged)
        );
        let report = second.env_written.unwrap();
        assert!(report.added.is_empty());
        assert!(report.updated.is_empty());
        assert_eq!(report.unchanged.len(), 3);

        // Changing a pinned port in troll.toml refuses without overwriting the registry.
        fs::write(
            &manifest_path,
            "app = \"edge-demo\"\n[ports.web]\nport = 11299\n",
        )
        .unwrap();
        assert!(build_sync(&context, &manifest_path, false, None).is_err());
    }
}
