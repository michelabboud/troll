//! Allocate and manage the permanent entries of one project together.

use std::{
    collections::{BTreeMap, HashSet},
    net::IpAddr,
};

use crate::{
    Clock, DEFAULT_BIND, Entry, OperationError, Permanent, Policy, ProbeError, Refused, Registry,
    Role, Store, SystemClock, Tier, UpdateError,
    history::{HistoryReason, PendingHistory},
    lease::allocate_ports,
    ops::{check_claim_release, check_port_unheld, claim_date},
    validate::validate_permanent_fields,
};

const MAX_COMPONENT_CHARS: usize = 32;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComponentSpec {
    pub name: String,
    pub role: Role,
    pub pinned_port: Option<u16>,
}

#[derive(Clone, Debug)]
pub struct AppRequest {
    pub app: String,
    pub claimed_by: String,
    pub bind: Option<IpAddr>,
    pub components: Vec<ComponentSpec>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppReservation {
    pub entries: Vec<Permanent>,
    /// True if the automatically allocated ports form one block. Pins are excluded.
    pub contiguous: bool,
}

#[derive(Debug, Eq, PartialEq)]
pub struct AppEnv<'a> {
    pub variables: Vec<(String, u16)>,
    pub unlabeled: Vec<&'a Permanent>,
}

/// Parse a component name with an optional `:service` suffix.
pub fn parse_component_spec(spec: &str) -> Result<ComponentSpec, OperationError> {
    let (name, role) = match spec.split_once(':') {
        Some((name, "service")) => (name, Role::Service),
        Some(_) => {
            return Err(OperationError::InvalidRequest(format!(
                "invalid component spec {spec:?}, expected NAME or NAME:service"
            )));
        }
        None => (spec, Role::App),
    };
    validate_component_name(name)?;
    Ok(ComponentSpec {
        name: name.to_owned(),
        role,
        pinned_port: None,
    })
}

/// Form the environment variable for a validated component name.
pub fn component_env_name(name: &str) -> String {
    format!("PORT_{}", name.to_ascii_uppercase().replace('-', "_"))
}

fn validate_component_name(name: &str) -> Result<(), OperationError> {
    if !(1..=MAX_COMPONENT_CHARS).contains(&name.len())
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(OperationError::InvalidRequest(format!(
            "component {name:?} must match [a-z0-9-]{{1,{MAX_COMPONENT_CHARS}}}"
        )));
    }
    Ok(())
}

pub(crate) fn validate_component_list<'a>(
    names: impl Iterator<Item = &'a str>,
) -> Result<(), OperationError> {
    let mut seen = HashSet::new();
    for name in names {
        validate_component_name(name)?;
        if !seen.insert(name) {
            return Err(OperationError::InvalidRequest(format!(
                "component {name:?} is listed more than once"
            )));
        }
    }
    if seen.is_empty() {
        return Err(OperationError::InvalidRequest(
            "at least one component is required".into(),
        ));
    }
    Ok(())
}

impl Registry {
    /// Group permanent entries by project name, with entries in port order.
    pub fn apps(&self) -> BTreeMap<&str, Vec<&Permanent>> {
        let mut apps = BTreeMap::<_, Vec<_>>::new();
        for entry in &self.permanent {
            apps.entry(entry.project.as_str()).or_default().push(entry);
        }
        for entries in apps.values_mut() {
            entries.sort_by_key(|entry| entry.port);
        }
        apps
    }

    /// Return the permanent entries of a project in port order.
    pub fn app(&self, name: &str) -> Option<Vec<&Permanent>> {
        let mut entries: Vec<_> = self
            .permanent
            .iter()
            .filter(|entry| entry.project == name)
            .collect();
        entries.sort_by_key(|entry| entry.port);
        (!entries.is_empty()).then_some(entries)
    }

    /// Build the app's port variables and identify older entries without a component.
    pub fn app_env(&self, name: &str) -> Option<AppEnv<'_>> {
        let mut env = AppEnv {
            variables: Vec::new(),
            unlabeled: Vec::new(),
        };
        for entry in self.app(name)? {
            if let Some(component) = &entry.component {
                env.variables
                    .push((component_env_name(component), entry.port));
            } else {
                env.unlabeled.push(entry);
            }
        }
        Some(env)
    }
}

/// Reserve the components of a new app, in request order.
pub fn reserve_app(
    store: &Store,
    policy: &Policy,
    scan_listeners: &dyn Fn() -> Result<HashSet<u16>, ProbeError>,
    clock: &dyn Clock,
    request: AppRequest,
) -> Result<AppReservation, UpdateError<OperationError>> {
    store.update(|registry| {
        if registry
            .permanent
            .iter()
            .any(|entry| entry.project == request.app)
        {
            return Err(Refused::AppAlreadyExists { app: request.app }.into());
        }
        allocate_components(registry, policy, scan_listeners, clock, request)
    })
}

/// Add components to an app that already has at least one permanent entry.
pub fn add_components(
    store: &Store,
    policy: &Policy,
    scan_listeners: &dyn Fn() -> Result<HashSet<u16>, ProbeError>,
    clock: &dyn Clock,
    request: AppRequest,
) -> Result<AppReservation, UpdateError<OperationError>> {
    store.update(|registry| {
        let mut entries = registry
            .permanent
            .iter()
            .filter(|entry| entry.project == request.app)
            .peekable();
        if entries.peek().is_none() {
            return Err(Refused::AppNotFound { app: request.app }.into());
        }
        let existing: HashSet<_> = entries
            .filter_map(|entry| entry.component.as_deref())
            .collect();
        for component in &request.components {
            if existing.contains(component.name.as_str()) {
                return Err(OperationError::InvalidRequest(format!(
                    "app {:?} already has component {:?}",
                    request.app, component.name
                )));
            }
        }
        allocate_components(registry, policy, scan_listeners, clock, request)
    })
}

fn allocate_components(
    registry: &mut Registry,
    policy: &Policy,
    scan_listeners: &dyn Fn() -> Result<HashSet<u16>, ProbeError>,
    clock: &dyn Clock,
    request: AppRequest,
) -> Result<AppReservation, OperationError> {
    policy
        .validate(None)
        .map_err(OperationError::InvalidPolicy)?;
    validate_component_list(
        request
            .components
            .iter()
            .map(|component| component.name.as_str()),
    )?;

    let mut pinned = HashSet::new();
    let mut wanted = 0;
    for (index, component) in request.components.iter().enumerate() {
        let port = component.pinned_port.unwrap_or(*policy.app_range.start());
        validate_permanent_fields(
            Entry {
                tier: Tier::Permanent,
                index,
                port: port.into(),
            },
            &request.app,
            &component.name,
            &request.claimed_by,
            component.role,
            None,
            None,
        )
        .map_err(|error| OperationError::InvalidRequest(format!("{error:#}")))?;

        let Some(port) = component.pinned_port else {
            wanted += 1;
            continue;
        };
        if let Some(label) = registry.zone_for(port) {
            return Err(Refused::InZone {
                port,
                label: label.to_owned(),
            }
            .into());
        }
        if let Some(range) = policy.excluded_range_for(port) {
            return Err(Refused::OsExcluded {
                port,
                range: range.clone(),
            }
            .into());
        }
        check_port_unheld(registry, port)?;
        if !pinned.insert(port) {
            return Err(Refused::PortTaken {
                port,
                by: request.app.clone(),
            }
            .into());
        }
    }

    let (ports, contiguous) = allocate_ports(
        registry,
        &policy.app_range,
        &policy.excluded_ranges,
        wanted,
        scan_listeners,
        &pinned,
    )?;
    let mut ports = ports.into_iter();
    let claimed = claim_date(clock)?;
    let bind = request.bind.unwrap_or(DEFAULT_BIND);
    let entries: Vec<_> = request
        .components
        .into_iter()
        .map(|component| Permanent {
            port: component.pinned_port.unwrap_or_else(|| {
                ports
                    .next()
                    .expect("allocated one port per unpinned component")
            }),
            bind,
            project: request.app.clone(),
            service: component.name.clone(),
            component: Some(component.name),
            role: component.role,
            claimed,
            claimed_by: request.claimed_by.clone(),
            container: None,
            used_by: None,
            web: None,
        })
        .collect();
    registry.permanent.extend(entries.iter().cloned());
    Ok(AppReservation {
        entries,
        contiguous,
    })
}

/// Remove a single component, with the same shared-service guard as a port release.
pub fn remove_component(
    store: &Store,
    app: &str,
    component: &str,
    force_shared: bool,
    expected_tag: Option<&str>,
) -> Result<Permanent, UpdateError<OperationError>> {
    store.update_and_record_history(SystemClock.now(), |registry| {
        let mut entries = registry
            .permanent
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.project == app)
            .peekable();
        if entries.peek().is_none() {
            return Err(Refused::AppNotFound {
                app: app.to_owned(),
            }
            .into());
        }
        let (index, entry) = entries
            .find(|(_, entry)| entry.component.as_deref() == Some(component))
            .ok_or_else(|| Refused::ComponentNotFound {
                app: app.to_owned(),
                component: component.to_owned(),
            })?;
        check_claim_release(entry, force_shared, expected_tag)?;
        let removed = registry.permanent.remove(index);
        let history = vec![PendingHistory::claim(
            removed.clone(),
            HistoryReason::ComponentRemoved,
        )];
        Ok((removed, history))
    })
}

/// Release every permanent entry of the app after confirmation and a dependency check.
pub fn release_app(
    store: &Store,
    app: &str,
    confirm: &str,
    expected_tag: Option<&str>,
) -> Result<Vec<Permanent>, UpdateError<OperationError>> {
    store.update_and_record_history(SystemClock.now(), |registry| {
        if confirm != app {
            return Err(Refused::ConfirmationMismatch {
                app: app.to_owned(),
            }
            .into());
        }
        let entries = registry
            .permanent
            .iter()
            .filter(|entry| entry.project == app);
        if expected_tag.is_some_and(|expected| {
            expected != Registry::app_tag(entries.clone().map(Permanent::entry_tag))
        }) {
            return Err(Refused::StaleApp { app: app.into() }.into());
        }
        if entries.clone().next().is_none() {
            return Err(Refused::AppNotFound {
                app: app.to_owned(),
            }
            .into());
        }
        for entry in entries {
            let used_by: Vec<_> = entry
                .used_by
                .iter()
                .flatten()
                .filter(|project| *project != app)
                .cloned()
                .collect();
            if !used_by.is_empty() {
                return Err(Refused::AppHasDependents {
                    app: app.to_owned(),
                    port: entry.port,
                    used_by,
                }
                .into());
            }
        }
        let removed: Vec<_> = registry
            .permanent
            .extract_if(.., |entry| entry.project == app)
            .collect();
        let history = vec![PendingHistory::app(app.to_owned(), removed.clone())];
        Ok((removed, history))
    })
}
