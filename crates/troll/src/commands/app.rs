use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Write},
    num::NonZeroU16,
    path::Path,
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

use troll_core::{AppRequest, Permanent, Refused, Registry, SystemClock, parse_component_spec};

use crate::{
    cli::{AppAllocationArgs, AppCommand},
    error::CliError,
    output::{
        self, AppAllocationOutput, AppEntries, AppListOutput, AppOutput, EditOutput, EnvOutput,
        EnvWriteReport, SCHEMA, TaggedPermanent, format_port,
    },
};

use super::{
    Context,
    edit::{self, EditChanges},
    inspect::allocation_snapshot_proto,
    registry::holder,
};

pub(crate) fn build_app_reserve(
    context: &Context,
    args: AppAllocationArgs,
) -> Result<AppAllocationOutput, CliError> {
    build_allocation(context, args, true)
}

pub(crate) fn build_app_add(
    context: &Context,
    args: AppAllocationArgs,
) -> Result<AppAllocationOutput, CliError> {
    build_allocation(context, args, false)
}

fn build_allocation(
    context: &Context,
    args: AppAllocationArgs,
    reserve: bool,
) -> Result<AppAllocationOutput, CliError> {
    let mut components = args
        .components
        .iter()
        .map(|spec| parse_component_spec(spec))
        .collect::<Result<Vec<_>, _>>()?;
    for pin in &args.pins {
        let (name, port) = pin
            .split_once('=')
            .and_then(|(name, port)| {
                port.parse::<NonZeroU16>()
                    .ok()
                    .map(|port| (name, port.get()))
            })
            .ok_or_else(|| {
                CliError::invalid_request(format!(
                    "invalid port pin {pin:?}, expected COMPONENT=PORT"
                ))
            })?;
        let component = components
            .iter_mut()
            .find(|component| component.name == name)
            .ok_or_else(|| {
                CliError::invalid_request(format!("port pin {pin:?} names an unlisted component"))
            })?;
        if component.pinned_port.replace(port).is_some() {
            return Err(CliError::invalid_request(format!(
                "component {name:?} has more than one port pin"
            )));
        }
    }
    context.require_ephemeral_range()?;
    let probe = context.probe()?;
    context.ensure_registry_home()?;
    let request = AppRequest {
        app: args.app.clone(),
        claimed_by: holder(),
        bind: args.bind,
        components,
    };
    let allocate = if reserve {
        troll_core::reserve_app_proto
    } else {
        troll_core::add_components_proto
    };
    let result = allocate(
        &context.store,
        &context.config.policy,
        &|proto| allocation_snapshot_proto(probe, proto),
        &SystemClock,
        request,
    )?;
    Ok(AppAllocationOutput {
        schema: SCHEMA,
        app: app_entries(args.app, result.entries, false),
        contiguous: result.contiguous,
    })
}

pub(crate) fn build_app_list(context: &Context) -> Result<AppListOutput, CliError> {
    let registry = context.store.load()?;
    let apps = registry
        .apps()
        .into_iter()
        .map(|(app, entries)| app_entries(app, entries.into_iter().cloned(), true))
        .collect();
    Ok(AppListOutput {
        schema: SCHEMA,
        apps,
    })
}

pub(crate) fn build_app_show(context: &Context, app: &str) -> Result<AppOutput, CliError> {
    let registry = context.store.load()?;
    let entries = registry.app(app).ok_or_else(|| app_not_found(app))?;
    Ok(AppOutput {
        schema: SCHEMA,
        app: app_entries(app, entries.into_iter().cloned(), true),
    })
}

pub(crate) fn build_app_remove(
    context: &Context,
    app: &str,
    component: &str,
    force_shared: bool,
    expected_tag: Option<&str>,
) -> Result<AppOutput, CliError> {
    context.ensure_registry_home()?;
    let entry =
        troll_core::remove_component(&context.store, app, component, force_shared, expected_tag)?;
    Ok(AppOutput {
        schema: SCHEMA,
        app: app_entries(app, [entry], false),
    })
}

pub(crate) fn build_app_edit(
    context: &Context,
    app: &str,
    component: &str,
    expected_tag: Option<&str>,
    changes: EditChanges,
) -> Result<EditOutput, CliError> {
    let registry = context.store.load()?;
    let entries = registry.app(app).ok_or_else(|| app_not_found(app))?;
    let entry = entries
        .into_iter()
        .find(|entry| entry.component.as_deref() == Some(component))
        .ok_or_else(|| Refused::ComponentNotFound {
            app: app.into(),
            component: component.into(),
        })?;
    edit::edit_snapshot(context, entry, expected_tag, changes)
}

pub(crate) fn build_app_release(
    context: &Context,
    app: &str,
    confirm: &str,
    expected_tag: Option<&str>,
) -> Result<AppOutput, CliError> {
    context.ensure_registry_home()?;
    let entries = troll_core::release_app(&context.store, app, confirm, expected_tag)?;
    Ok(AppOutput {
        schema: SCHEMA,
        app: app_entries(app, entries, false),
    })
}

pub(crate) fn build_env(context: &Context, app: &str) -> Result<EnvOutput, CliError> {
    let registry = context.store.load()?;
    let env = registry.app_env(app).ok_or_else(|| app_not_found(app))?;
    Ok(EnvOutput {
        schema: SCHEMA,
        variables: env.variables,
        written: None,
        unlabeled: env.unlabeled.iter().map(|entry| entry.port).collect(),
    })
}

fn app_not_found(app: &str) -> Refused {
    Refused::AppNotFound { app: app.into() }
}

fn app_entries(
    app: impl Into<String>,
    entries: impl IntoIterator<Item = Permanent>,
    include_tag: bool,
) -> AppEntries {
    let entries: Vec<TaggedPermanent> = entries.into_iter().map(Into::into).collect();
    let tag =
        include_tag.then(|| Registry::app_tag(entries.iter().map(|claim| claim.tag.as_str())));
    AppEntries {
        app: app.into(),
        tag,
        entries,
    }
}

pub(super) fn run(context: &Context, action: AppCommand, json: bool) -> Result<(), CliError> {
    match action {
        AppCommand::Reserve(args) => {
            let automatic = args.pins.len() < args.components.len();
            print_allocation(build_app_reserve(context, args)?, json, automatic)
        }
        AppCommand::Add(args) => {
            let automatic = args.pins.len() < args.components.len();
            print_allocation(build_app_add(context, args)?, json, automatic)
        }
        AppCommand::List => {
            let result = build_app_list(context)?;
            output::write(json, &result, |out| {
                if result.apps.is_empty() {
                    writeln!(out, "No apps.")?;
                }
                for app in &result.apps {
                    print_app(out, app)?;
                }
                Ok(())
            })
        }
        AppCommand::Show { app } => print_result(build_app_show(context, &app)?, "", json),
        AppCommand::Remove {
            app,
            component,
            force_shared,
            if_tag,
        } => print_result(
            build_app_remove(context, &app, &component, force_shared, if_tag.as_deref())?,
            "Removed from ",
            json,
        ),
        AppCommand::Edit {
            app,
            component,
            mut changes,
        } => {
            let tag = changes.tag.take();
            edit::print_edit(
                build_app_edit(
                    context,
                    &app,
                    &component,
                    tag.as_deref(),
                    changes.try_into()?,
                )?,
                json,
            )
        }
        AppCommand::Release {
            app,
            confirm,
            if_tag,
        } => print_result(
            build_app_release(context, &app, &confirm, if_tag.as_deref())?,
            "Released ",
            json,
        ),
    }
}

pub(super) fn env(
    context: &Context,
    app: &str,
    write: Option<&Path>,
    json: bool,
) -> Result<(), CliError> {
    let mut result = build_env(context, app)?;
    for port in &result.unlabeled {
        writeln!(
            io::stderr().lock(),
            "App {app:?} port {port} has no component label."
        )?;
    }
    if let Some(path) = write {
        result.written = Some(write_env_file(path, &result.variables)?);
    }
    output::write(json, &result, |out| {
        if let Some(report) = &result.written {
            writeln!(
                out,
                "Updated {}: {} added, {} updated, {} unchanged.",
                report.path,
                report.added.len(),
                report.updated.len(),
                report.unchanged.len()
            )?;
        } else {
            for (name, port) in &result.variables {
                writeln!(out, "{name}={port}")?;
            }
        }
        Ok(())
    })
}

/// Atomically update only matching `PORT_*` lines in `path`, preserving all
/// comments, blank lines, and unrelated variables. Refuses symlinks and directories.
pub(crate) fn write_env_file(
    path: &Path,
    variables: &[(String, u16)],
) -> Result<EnvWriteReport, CliError> {
    static ENV_TMP_SEQ: AtomicUsize = AtomicUsize::new(0);

    let (existing_text, existing_perms) = match fs::symlink_metadata(path) {
        Ok(meta) => {
            if !meta.is_file() {
                return Err(CliError::invalid_request(format!(
                    "refusing to write env file '{}': target must be a regular file, not a symlink or directory",
                    path.display()
                )));
            }
            let text = fs::read_to_string(path).map_err(|e| {
                CliError::invalid_request(format!("could not read '{}': {e}", path.display()))
            })?;
            (Some(text), Some(meta.permissions()))
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => (None, None),
        Err(err) => {
            return Err(CliError::invalid_request(format!(
                "could not inspect '{}': {err}",
                path.display()
            )));
        }
    };

    let desired: BTreeMap<&str, u16> = variables
        .iter()
        .map(|(name, port)| (name.as_str(), *port))
        .collect();
    let mut seen: BTreeMap<&str, bool> = BTreeMap::new();
    let mut updated = Vec::new();
    let mut unchanged = Vec::new();
    let mut added = Vec::new();

    let mut newline = "\n";
    let mut content = String::new();

    if let Some(text) = &existing_text {
        if text
            .find('\n')
            .is_some_and(|index| text[..index].ends_with('\r'))
        {
            newline = "\r\n";
        }
        let assignments = parse_env_assignments(text).map_err(|reason| {
            CliError::invalid_request(format!(
                "refusing to update env file '{}': {reason}",
                path.display()
            ))
        })?;
        let mut copied_until = 0;
        for EnvAssignment { name, value } in assignments {
            if let Some(&port) = desired.get(name) {
                let port_str = port.to_string();
                seen.insert(name, true);
                if &text[value.clone()] == port_str.as_str() {
                    unchanged.push(name.to_owned());
                } else {
                    updated.push(name.to_owned());
                    content.push_str(&text[copied_until..value.start]);
                    content.push_str(&port_str);
                    copied_until = value.end;
                }
            }
        }
        content.push_str(&text[copied_until..]);
    }

    for (name, port) in variables {
        if !seen.contains_key(name.as_str()) {
            added.push(name.clone());
            if !content.is_empty() && !content.ends_with('\n') {
                content.push_str(newline);
            }
            content.push_str(&format!("{name}={port}{newline}"));
        }
    }

    // Write atomically via a unique staging file in the same directory.
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let (staged_path, mut file) = loop {
        let seq = ENV_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".troll-env-{}-{seq}.tmp", process::id()));
        match File::create_new(&candidate) {
            Ok(file) => break (candidate, file),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(CliError::invalid_request(format!(
                    "could not create staging file in '{}': {err}",
                    parent.display()
                )));
            }
        }
    };
    let write_res = (|| -> io::Result<()> {
        if let Some(perms) = existing_perms {
            file.set_permissions(perms)?;
        }
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&staged_path, path)?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&staged_path);
        return Err(CliError::invalid_request(format!(
            "could not write '{}': {err}",
            path.display()
        )));
    }

    Ok(EnvWriteReport {
        path: path.display().to_string(),
        added,
        updated,
        unchanged,
    })
}

struct EnvAssignment<'a> {
    name: &'a str,
    value: std::ops::Range<usize>,
}

/// Locate value spans without interpreting expansions or rebuilding the file.
/// A quoted value is one logical assignment, even when it spans several lines.
fn parse_env_assignments(text: &str) -> Result<Vec<EnvAssignment<'_>>, &'static str> {
    let bytes = text.as_bytes();
    if bytes
        .iter()
        .enumerate()
        .any(|(index, &byte)| byte == 0 || (byte == b'\r' && bytes.get(index + 1) != Some(&b'\n')))
    {
        return Err("unsupported NUL byte or bare carriage return");
    }
    let mut assignments = Vec::new();
    let mut offset = 0;
    while offset < text.len() {
        let (line_end, next_line) = env_line_bounds(text, offset);
        let line = &text[offset..line_end];
        let mut rest = line.trim_start_matches([' ', '\t']);
        if rest.is_empty() || rest.starts_with('#') {
            offset = next_line;
            continue;
        }
        if let Some(after) = rest.strip_prefix("export")
            && after.starts_with([' ', '\t'])
        {
            rest = after.trim_start_matches([' ', '\t']);
        }
        let (name, value) = rest
            .split_once('=')
            .ok_or("unsupported syntax; expected a variable assignment or comment")?;
        let name = name.trim_end_matches([' ', '\t']);
        if !name
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            return Err("unsupported variable name");
        }
        let value = value.trim_start_matches([' ', '\t']);
        let value_start = line_end - value.len();
        if let Some(quote @ (b'\'' | b'"')) = bytes.get(value_start).copied() {
            let body_start = value_start + 1;
            let mut closing_quote = body_start;
            loop {
                let Some(&byte) = bytes.get(closing_quote) else {
                    return Err("unterminated quoted value");
                };
                if byte == b'\\' {
                    if quote == b'"' {
                        closing_quote += 2;
                        continue;
                    }
                    if bytes.get(closing_quote + 1) == Some(&b'\'') {
                        return Err("ambiguous escaped single quote");
                    }
                }
                if byte == quote {
                    break;
                }
                closing_quote += 1;
            }
            let (tail_end, next_line) = env_line_bounds(text, closing_quote + 1);
            let tail = text[closing_quote + 1..tail_end].trim_start_matches([' ', '\t']);
            if !tail.is_empty() && !tail.starts_with('#') {
                return Err("unsupported text after a quoted value");
            }
            assignments.push(EnvAssignment {
                name,
                value: body_start..closing_quote,
            });
            offset = next_line;
        } else {
            let value = value.split_once('#').map_or(value, |(value, _)| value);
            let value = value.trim_end_matches([' ', '\t']);
            // Concatenated quoting, shell substitutions, and line continuations
            // can change which later lines are assignments. Refuse to guess.
            if value.contains(['\'', '"', '`']) || value.contains("$(") || value.ends_with('\\') {
                return Err("ambiguous unquoted value or line continuation");
            }
            assignments.push(EnvAssignment {
                name,
                value: value_start..value_start + value.len(),
            });
            offset = next_line;
        }
    }
    Ok(assignments)
}

/// Return the content end and the next line start, keeping CRLF out of values.
fn env_line_bounds(text: &str, start: usize) -> (usize, usize) {
    if let Some(relative_end) = text[start..].find('\n') {
        let end = start + relative_end;
        (end - usize::from(text[..end].ends_with('\r')), end + 1)
    } else {
        (text.len(), text.len())
    }
}

fn print_allocation(
    result: AppAllocationOutput,
    json: bool,
    automatic: bool,
) -> Result<(), CliError> {
    output::write(json, &result, |out| {
        print_app(out, &result.app)?;
        if !automatic {
            return Ok(());
        }
        let layout = if result.contiguous {
            "contiguous"
        } else {
            "non-contiguous"
        };
        writeln!(out, "Automatically allocated ports: {layout}.")?;
        Ok(())
    })
}

fn print_result(result: AppOutput, prefix: &str, json: bool) -> Result<(), CliError> {
    output::write(json, &result, |out| {
        write!(out, "{prefix}")?;
        print_app(out, &result.app)
    })
}

fn print_app(out: &mut dyn Write, app: &AppEntries) -> Result<(), CliError> {
    write!(out, "App {}", app.app)?;
    if let Some(tag) = &app.tag {
        write!(out, " (tag {tag})")?;
    }
    writeln!(out)?;
    for claim in &app.entries {
        let entry = &claim.entry;
        let component = entry.component.as_deref().unwrap_or("(unlabeled)");
        let role = match entry.role {
            troll_core::Role::App => "app",
            troll_core::Role::Service => "service",
        };
        write!(
            out,
            "  {}  {component}  {role}  {}  {}  tag {}",
            format_port(entry.port, entry.protocol),
            entry.bind,
            crate::style::display(&entry.service),
            claim.tag
        )?;
        if let Some(link) = &claim.link {
            write!(out, "  {link}")?;
        }
        writeln!(out)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    fn api_port() -> Vec<(String, u16)> {
        vec![("PORT_API".into(), 12001)]
    }

    #[test]
    fn env_update_preserves_assignments_inside_unrelated_multiline_values() {
        for quote in ['\'', '"'] {
            let home = TempDir::new();
            let path = home.path().join(".env");
            let original = format!(
                "# synthetic fixture\r\nMESSAGE={quote}first line\r\nPORT_API=9999\r\nlast line{quote} # keep\r\nPORT_API=8000 # api\r\nKEEP=unchanged\r\n"
            );
            fs::write(&path, &original).unwrap();

            let report = write_env_file(&path, &api_port()).unwrap();

            assert_eq!(
                fs::read_to_string(&path).unwrap(),
                original.replace("PORT_API=8000", "PORT_API=12001")
            );
            assert_eq!(report.updated, ["PORT_API"]);
            assert!(report.added.is_empty());
            assert!(report.unchanged.is_empty());
        }
    }

    #[test]
    fn env_update_adds_a_real_assignment_when_only_quoted_text_matches() {
        let home = TempDir::new();
        let path = home.path().join(".env");
        let original = "MESSAGE=\"first \\\"quoted\\\" line\r\nPORT_API=9999\r\nlast\"\r\n";
        fs::write(&path, original).unwrap();

        let report = write_env_file(&path, &api_port()).unwrap();

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{original}PORT_API=12001\r\n")
        );
        assert_eq!(report.added, ["PORT_API"]);
        assert!(report.updated.is_empty());
    }

    #[test]
    fn env_update_changes_only_value_bytes_and_retains_inline_comments() {
        for value in ["8000", "'8000'", "\"8000\"", "\"old\r\nvalue\""] {
            let home = TempDir::new();
            let path = home.path().join(".env");
            let original = format!(
                "# header\r\n\texport\tPORT_API \t= \t{value}\t # keep \'and\' \"quotes\"\r\nKEEP=unchanged\n"
            );
            fs::write(&path, &original).unwrap();

            let report = write_env_file(&path, &api_port()).unwrap();

            let replacement = match value.as_bytes()[0] {
                b'\'' => "'12001'",
                b'"' => "\"12001\"",
                _ => "12001",
            };
            assert_eq!(
                fs::read_to_string(&path).unwrap(),
                original.replacen(value, replacement, 1)
            );
            assert_eq!(report.updated, ["PORT_API"]);
        }
    }

    #[test]
    fn env_update_preserves_missing_final_newline_and_unchanged_quoted_value() {
        for (value, expected_updated) in [("8000", true), ("12001", false)] {
            let home = TempDir::new();
            let path = home.path().join(".env");
            let original = format!("# header\r\nKEEP=unchanged\nPORT_API=\"{value}\" # keep");
            fs::write(&path, &original).unwrap();

            let report = write_env_file(&path, &api_port()).unwrap();

            assert_eq!(
                fs::read_to_string(&path).unwrap(),
                original.replace(value, "12001")
            );
            if expected_updated {
                assert_eq!(report.updated, ["PORT_API"]);
                assert!(report.unchanged.is_empty());
            } else {
                assert_eq!(report.unchanged, ["PORT_API"]);
                assert!(report.updated.is_empty());
            }
        }
    }

    #[test]
    fn env_update_appends_with_existing_crlf_without_rebuilding_other_lines() {
        let home = TempDir::new();
        let path = home.path().join(".env");
        let original = "# header\r\nKEEP=unchanged\nLAST=without-newline";
        fs::write(&path, original).unwrap();

        let report = write_env_file(&path, &api_port()).unwrap();

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{original}\r\nPORT_API=12001\r\n")
        );
        assert_eq!(report.added, ["PORT_API"]);
    }

    #[test]
    fn env_update_refuses_ambiguous_input_without_writing_or_staging() {
        for original in [
            "PORT_API=8000\nMESSAGE=\"first\nPORT_API=9999\n",
            "PORT_API=8000\nMESSAGE='first\nPORT_API=9999\n",
            "PORT_API=8000\nMESSAGE=\"first\"suffix\n",
            "PORT_API=8000\nMESSAGE=prefix\"first\nPORT_API=9999\n",
            "PORT_API=8000\nMESSAGE=first\\\nPORT_API=9999\n",
            "PORT_API=8000\nMESSAGE=$(first\nPORT_API=9999\n)\n",
            "PORT_API=8000\nMESSAGE=`first\nPORT_API=9999\n`\n",
            "PORT_API=8000\nMESSAGE='ambiguous\\'quote'\n",
            "PORT_API=8000\rMESSAGE=unknown\n",
            "PORT_API=8000\nMESSAGE=unknown\0\n",
        ] {
            let home = TempDir::new();
            let path = home.path().join(".env");
            fs::write(&path, original).unwrap();

            let error = write_env_file(&path, &api_port()).unwrap_err();

            assert_eq!(error.kind_and_code(), ("InvalidRequest", 2));
            assert_eq!(fs::read(&path).unwrap(), original.as_bytes());
            assert_eq!(fs::read_dir(home.path()).unwrap().count(), 1);
        }
    }
}
