//! Human tables and plain records. JSON is serialized from the original rows.
use super::{CliError, Client, Row};
use crate::style::{Cell, Style, Table, display};
use std::io::Write;

// Below this width a file path usually wraps into the host column.
const COMPACT_COLUMNS: usize = 72;
const EMPTY: &str =
    "No supported clients found on PATH. Run troll skills list --all to see available hosts.";

struct Line<'a> {
    detected: bool,
    host: &'a str,
    value: Cell,
    location: String,
    detail: Option<&'a str>,
}

fn sections(
    out: &mut dyn Write,
    style: Style,
    headers: &[&str],
    lines: &[Line<'_>],
) -> Result<(), CliError> {
    let mut first = true;
    for (detected, title) in [(true, "Installed"), (false, "Supported")] {
        let group: Vec<_> = lines
            .iter()
            .filter(|line| line.detected == detected)
            .collect();
        if group.is_empty() {
            continue;
        }
        if !first {
            writeln!(out)?;
        }
        first = false;
        writeln!(
            out,
            "{}  {}",
            style.heading(title),
            style.dim(&format!("({})", group.len()))
        )?;
        if style.columns().is_some_and(|n| n < COMPACT_COLUMNS) {
            for line in group {
                writeln!(
                    out,
                    "  {}  {}",
                    style.accent(line.host),
                    String::from(line.value.clone())
                )?;
                writeln!(out, "    {}", style.dim(&line.location))?;
                if let Some(detail) = line.detail {
                    writeln!(out, "    {}", display(detail))?;
                }
            }
            continue;
        }
        let mut table = Table::new(headers);
        for line in &group {
            table.row(vec![
                Cell::styled(line.host, style.accent(line.host)),
                line.value.clone(),
                Cell::plain(&line.location),
            ]);
        }
        write!(out, "{}", table.render(style, "  "))?;
        for line in group {
            if let Some(detail) = line.detail {
                writeln!(out, "  {}  {}", style.accent(line.host), display(detail))?;
            }
        }
    }
    Ok(())
}

pub(super) fn list(out: &mut dyn Write, style: Style, clients: &[Client]) -> Result<(), CliError> {
    let mut lines = Vec::new();
    for client in clients {
        let h = client.info;
        let location = h.root.map_or_else(
            || "export only, supply --skills-dir".to_owned(),
            |root| format!("~/{root}/skills"),
        );
        if style.is_human() {
            lines.push(Line {
                detected: client.detected,
                host: h.host,
                value: Cell::plain(h.name),
                location,
                detail: None,
            });
        } else {
            writeln!(out, "{:14} {:22} {location}", h.host, h.name)?;
        }
    }
    sections(out, style, &["Host", "Client", "Default directory"], &lines)?;
    if clients.is_empty() && style.is_human() {
        writeln!(out, "{EMPTY}")?;
    }
    Ok(())
}

pub(super) fn results(
    out: &mut dyn Write,
    style: Style,
    rows: &[Row],
    no_targets: bool,
) -> Result<(), CliError> {
    let mut lines = Vec::new();
    for row in rows {
        let path = row.path.as_deref().unwrap_or("unknown path");
        if style.is_human() {
            let word = if row.status == "not_detected" {
                "skipped"
            } else {
                row.status
            };
            lines.push(Line {
                detected: row.detected,
                host: row.host,
                value: style.status_cell(word),
                location: display(path),
                detail: row.detail.as_deref(),
            });
        } else {
            let detection = if row.detected {
                "on PATH"
            } else {
                "not on PATH"
            };
            write!(out, "{} ({detection})  {}  {path:?}", row.host, row.status)?;
            if let Some(detail) = &row.detail {
                write!(out, "  {}", display(detail))?;
            }
            writeln!(out)?;
        }
    }
    sections(out, style, &["Host", "Skill", "File"], &lines)?;
    if no_targets || (rows.is_empty() && style.is_human()) {
        writeln!(out, "{EMPTY}")?;
    }
    Ok(())
}
