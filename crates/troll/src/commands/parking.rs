//! CLI parking uses the same reviewed target, tag and allocation as HTTP.
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};
use troll_core::{
    ParkingAction, ParkingEntry, ParkingPreview, ParkingTarget, SavedComponent, SystemClock,
};

use super::Context;
use crate::{
    cli::{ParkingCommand, ParkingTargetArgs},
    error::CliError,
    output::{self, SCHEMA, format_port},
    style::{Style, display},
};

const MAX_PREVIEW_BYTES: u64 = 64 * 1024;

impl From<ParkingTargetArgs> for ParkingTarget {
    fn from(args: ParkingTargetArgs) -> Self {
        Self {
            app: args.app,
            scope: args.scope.into(),
            port: args.port,
            protocol: args.proto.into(),
            id: args.id,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewFile {
    schema: u32,
    app: String,
    expected_tag: String,
    changed: bool,
    complete: bool,
    entries: Vec<ParkingEntry>,
}
fn read_preview(path: &Path) -> Result<ParkingPreview, CliError> {
    let file = File::open(path).map_err(|error| {
        CliError::invalid_request(format!(
            "cannot open parking preview '{}': {error}",
            path.display()
        ))
    })?;
    // Bound pipe and file reads alike; filesystem metadata alone does not bound
    // a growing file. The receipt is never executed or used to write files.
    let mut bytes = Vec::new();
    file.take(MAX_PREVIEW_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| {
            CliError::invalid_request(format!(
                "cannot read parking preview '{}': {error}",
                path.display()
            ))
        })?;
    if bytes.len() as u64 > MAX_PREVIEW_BYTES {
        return Err(CliError::invalid_request("parking preview exceeds 64 KiB"));
    }
    let preview: PreviewFile = serde_json::from_slice(&bytes).map_err(|error| {
        CliError::invalid_request(format!(
            "invalid parking preview '{}': {error}",
            path.display()
        ))
    })?;
    if preview.schema != SCHEMA || preview.expected_tag.is_empty() {
        return Err(CliError::invalid_request(
            "parking preview must have the current output schema and a nonempty expected_tag",
        ));
    }
    Ok(ParkingPreview {
        app: preview.app,
        expected_tag: preview.expected_tag,
        changed: preview.changed,
        complete: preview.complete,
        entries: preview.entries,
    })
}
#[derive(Serialize)]
struct PreviewOutput {
    schema: u32,
    #[serde(flatten)]
    preview: ParkingPreview,
}
#[derive(Serialize)]
struct SavedRow<'a> {
    #[serde(flatten)]
    saved: &'a SavedComponent,
    project: &'a str,
    port: u16,
    protocol: troll_core::Protocol,
    component: Option<&'a str>,
    kind: &'static str,
}
impl<'a> From<&'a SavedComponent> for SavedRow<'a> {
    fn from(saved: &'a SavedComponent) -> Self {
        Self {
            saved,
            project: saved.project(),
            port: saved.port(),
            protocol: saved.protocol(),
            component: saved.component(),
            kind: saved.kind(),
        }
    }
}
#[derive(Serialize)]
struct SavedOutput<'a> {
    schema: u32,
    saved: Vec<SavedRow<'a>>,
}
#[derive(Serialize)]
struct ReleasedOutput<'a> {
    schema: u32,
    released: Vec<SavedRow<'a>>,
}

pub(super) fn run(
    context: &Context,
    action: ParkingCommand,
    json: bool,
    style: Style,
) -> Result<(), CliError> {
    match action {
        ParkingCommand::List { app } => {
            let entries: Vec<_> = context
                .store
                .load()?
                .saved
                .into_iter()
                .filter(|e| app.as_deref().is_none_or(|app| e.project() == app))
                .collect();
            let result = SavedOutput {
                schema: SCHEMA,
                saved: entries.iter().map(SavedRow::from).collect(),
            };
            output::write(json, &result, |out| {
                write_saved(out, &entries, "Saved", style)
            })
        }
        ParkingCommand::Preview { target, action } => {
            let target = target.into();
            let action = action.into();
            if action == ParkingAction::Reactivate {
                context.require_ephemeral_range()?;
            }
            let preview = troll_core::parking_preview(
                &context.store,
                &context.config.policy,
                &context.config.pools,
                &|protocol| context.probe()?.listening_ports_proto(protocol),
                &target,
                action,
            )?;
            print_preview(preview, json, style, false)
        }
        ParkingCommand::Park {
            target,
            expected_tag,
        } => {
            let target = target.into();
            context.ensure_registry_home()?;
            let entries = troll_core::park_components(
                &context.store,
                &context.config.pools,
                &target,
                &expected_tag,
            )?;
            let result = SavedOutput {
                schema: SCHEMA,
                saved: entries.iter().map(SavedRow::from).collect(),
            };
            output::write(json, &result, |out| {
                write_saved(out, &entries, "Parked", style)
            })
        }
        ParkingCommand::Reactivate {
            target,
            preview,
            confirm_replacements,
        } => {
            let target: ParkingTarget = target.into();
            let receipt = read_preview(&preview)?;
            if receipt.app != target.app {
                return Err(CliError::invalid_request(
                    "parking preview belongs to another application",
                ));
            }
            context.require_ephemeral_range()?;
            context.ensure_registry_home()?;
            let result = troll_core::reactivate_components(
                &context.store,
                &context.config.policy,
                &context.config.pools,
                &|protocol| context.probe()?.listening_ports_proto(protocol),
                &SystemClock,
                &target,
                &receipt.expected_tag,
                &receipt.entries,
                confirm_replacements,
            )?;
            print_preview(result, json, style, true)
        }
        ParkingCommand::Release {
            target,
            expected_tag,
            confirm,
        } => {
            let target = target.into();
            context.ensure_registry_home()?;
            let entries = troll_core::release_components(
                &context.store,
                &SystemClock,
                &target,
                &expected_tag,
                &confirm,
            )?;
            let result = ReleasedOutput {
                schema: SCHEMA,
                released: entries.iter().map(SavedRow::from).collect(),
            };
            output::write(json, &result, |out| {
                write_saved(out, &entries, "Released", style)
            })
        }
    }
}
fn print_preview(
    preview: ParkingPreview,
    json: bool,
    style: Style,
    applied: bool,
) -> Result<(), CliError> {
    let result = PreviewOutput {
        schema: SCHEMA,
        preview,
    };
    output::write(json, &result, |out| {
        writeln!(
            out,
            "{}",
            style.heading(&format!(
                "{} for {}",
                if applied {
                    "Reactivated reservations"
                } else {
                    "Reviewed selection"
                },
                display(&result.preview.app)
            ))
        )?;
        writeln!(out, "Selection tag: {}", result.preview.expected_tag)?;
        for entry in &result.preview.entries {
            let name = entry.component.as_deref().unwrap_or(&entry.kind);
            let original = format_port(entry.old_port, entry.protocol);
            let proposed = entry
                .port
                .map(|port| format_port(port, entry.protocol))
                .unwrap_or_else(|| "unavailable".into());
            writeln!(
                out,
                "  {}  {} -> {}  {}  [{}]",
                display(name),
                style.accent(&original),
                style.accent(&proposed),
                entry.reason,
                entry.id
            )?;
        }
        writeln!(out, "Complete allocation: {}", result.preview.complete)?;
        if result.preview.changed && !applied {
            writeln!(
                out,
                "Changed port numbers require --confirm-replacements when reactivating."
            )?;
        }
        Ok(())
    })
}
fn write_saved(
    out: &mut dyn Write,
    entries: &[SavedComponent],
    verb: &str,
    style: Style,
) -> Result<(), CliError> {
    if entries.is_empty() {
        writeln!(out, "No saved components.")?;
        return Ok(());
    }
    writeln!(out, "{} {} component(s).", verb, entries.len())?;
    for entry in entries {
        writeln!(
            out,
            "  {} / {}  {}  {}  [{}]",
            display(entry.project()),
            display(entry.component().unwrap_or(entry.kind())),
            style.accent(&format_port(entry.port(), entry.protocol())),
            entry.kind(),
            entry.id
        )?;
    }
    Ok(())
}
