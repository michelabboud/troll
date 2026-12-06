use std::{fs, path::Path};

use time::{Date, Month, OffsetDateTime, SignedDuration};
use troll_core::{
    ClaimRequest, DEFAULT_BIND, DEFAULT_LEASE_RANGE, Lease, LeaseRequest, ListenerCheck,
    OperationError, Permanent, Policy, ProbeError, ProcessCheck, Refused, Registry, Role,
    SystemClock, UpdateError, claim, claim_batch, lease,
    legacy::{Candidate, Input, Record, Report},
};

mod common;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/legacy");
const FENCE_REVIEW_REASON: &str =
    "Markdown file contains a code fence; claims are not imported automatically, review the file";

struct ScriptedProcesses;

impl ProcessCheck for ScriptedProcesses {
    fn is_alive(&self, pid: u32) -> Result<bool, ProbeError> {
        match pid {
            123 => Ok(true),
            456 => Ok(false),
            789 => Err(ProbeError::new("process visibility restricted")),
            _ => panic!("unexpected PID-only probe for {pid}"),
        }
    }
}

struct SilentListeners;

impl ListenerCheck for SilentListeners {
    fn is_listening(&self, _port: u16) -> Result<bool, ProbeError> {
        Ok(false)
    }
}

struct LeaseRangeListeners;

impl ListenerCheck for LeaseRangeListeners {
    fn is_listening(&self, port: u16) -> Result<bool, ProbeError> {
        match port {
            21001 | 21004 => Ok(true),
            21002 => Err(ProbeError::new("listener scan incomplete")),
            21003 => Ok(false),
            _ => panic!("unexpected listener probe for {port}"),
        }
    }
}

#[test]
fn reports_lease_range_listeners_and_unknowns_without_changing_allocation() {
    let policy = Policy {
        lease_range: 21001..=21003,
        ..Policy::default()
    };
    let mut input = Input::default();
    for (file, port) in [
        ("listening.toml", 21001),
        ("unknown.toml", 21002),
        ("silent.toml", 21003),
        ("outside.toml", 21004),
    ] {
        input.parse_toml(
            file,
            &format!("port = {port}\nproject = 'preview'\nservice = 'Preview'\npid = 123"),
        );
    }
    let registry = Registry::default();
    let report = input.classify(
        &registry,
        &policy.lease_range,
        &LeaseRangeListeners,
        &ScriptedProcesses,
        start_ticks,
    );

    let [live] = report.live_lease_range_claims.as_slice() else {
        panic!("expected one live claim inside the lease range, got {report:?}");
    };
    assert_eq!(live.port, 21001);
    assert_eq!(live.source.file, "listening.toml");
    let [unknown] = report.unknown_lease_range_claims.as_slice() else {
        panic!("expected one unknown claim inside the lease range, got {report:?}");
    };
    assert_eq!(unknown.claim.port, 21002);
    assert_eq!(unknown.claim.source.file, "unknown.toml");
    assert_eq!(unknown.listener_check_error, "listener scan incomplete");
    assert_eq!(
        report
            .permanent_candidates
            .iter()
            .map(|claim| claim.port)
            .collect::<Vec<_>>(),
        [21001, 21002, 21003, 21004]
    );

    let home = common::TestHome::new();
    let allocated = lease(
        &home.store(),
        &policy,
        &LeaseRangeListeners,
        &SystemClock,
        LeaseRequest {
            protocol: troll_core::Protocol::Tcp,
            project: "new-preview".into(),
            purpose: "Preview".into(),
            holder: "test-holder".into(),
            holder_pid: None,
            duration: None,
            bind: None,
        },
    )
    .unwrap();
    assert_eq!(allocated.port, 21003);
}

fn start_ticks(pid: u32) -> Result<Option<u64>, ProbeError> {
    match pid {
        123 => Ok(Some(501)),
        456 => Ok(Some(502)),
        901 => Ok(None),
        _ => panic!("unexpected process identity probe for {pid}"),
    }
}

fn classify<'a>(input: Input, registry: &'a Registry) -> Report<'a> {
    input.classify(
        registry,
        &DEFAULT_LEASE_RANGE,
        &SilentListeners,
        &ScriptedProcesses,
        start_ticks,
    )
}

fn input() -> Input {
    let mut input = Input::default();
    let mut paths: Vec<_> = fs::read_dir(FIXTURES)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            continue;
        }
        let file = path.file_name().unwrap().to_str().unwrap();
        if file == "README.md" {
            input.skip(file, "legacy convention document");
            continue;
        }
        if file == "legacy-harness.json" {
            // JSON is decoded by the CLI. Exercise the same plain-record handoff here
            // with the mapped fields from this fixture.
            let record: Record = toml::from_str(
                r#"
                port = 8140
                project = "example-harness"
                purpose = "Harness preview"
                host = "127.0.0.2"
                claimedAt = "2026-06-13T23:30:00-04:00"
                state = "active"
                pid = 123
                processStartTicks = 501
                "#,
            )
            .unwrap();
            input.json_record(file, record);
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("toml") => input.parse_toml(file, &text),
            Some("md") => input.parse_markdown(file, &text),
            ext => panic!("unexpected fixture extension {ext:?}"),
        }
    }
    input
}

fn date(month: Month, day: u8) -> Date {
    Date::from_calendar_date(2026, month, day).unwrap()
}

fn registered(port: u16, project: &str, service: &str) -> Permanent {
    Permanent {
        port,
        protocol: troll_core::Protocol::Tcp,
        bind: "::1".parse().unwrap(),
        project: project.into(),
        service: service.into(),
        claimed: date(Month::June, 1),
        claimed_by: "example-holder".into(),
        role: Role::App,
        container: None,
        used_by: None,
        web: None,
        component: None,
    }
}

#[test]
fn classifies_anonymised_legacy_shapes_and_preserves_locations() {
    let now = OffsetDateTime::UNIX_EPOCH;
    let registry = Registry {
        permanent: vec![
            registered(8134, "named", "Daemon"),
            registered(8136, "other-project", "Other UI"),
        ],
        lease: vec![Lease {
            port: 8137,
            protocol: troll_core::Protocol::Tcp,
            bind: "::1".parse().unwrap(),
            project: "named".into(),
            purpose: "Listener".into(),
            holder: "example-holder".into(),
            holder_pid: None,
            leased_at: now,
            expires_at: now + SignedDuration::hours(1),
            component: None,
            group: None,
        }],
        ..Registry::default()
    };
    let report = classify(input(), &registry);

    let rows = &report.permanent_candidates;
    assert_eq!(
        rows.iter().map(|row| row.port).collect::<Vec<_>>(),
        [
            6390, 6391, 6392, 8123, 8124, 8125, 8130, 8132, 8133, 8140, 32767
        ]
    );
    let by_port = |port| rows.iter().find(|row| row.port == port).unwrap();
    let markdown = by_port(6390);
    assert_eq!(markdown.source.file, "ports.md");
    assert_eq!(markdown.source.line, Some(3));
    assert_eq!(markdown.project, "ports");
    assert_eq!(markdown.service, "example-redis");
    assert_eq!(markdown.bind, DEFAULT_BIND);
    assert_eq!(markdown.role, Role::App);
    assert_eq!(markdown.claimed, Some(date(Month::June, 13)));
    assert!(
        markdown
            .source_text
            .contains("Docker container. Loopback-only.")
    );
    assert_eq!(by_port(6391).role, Role::Service);
    assert_eq!(by_port(6392).source.line, Some(7));

    let viewer = by_port(8123);
    assert_eq!(viewer.source.file, "documented.toml");
    assert_eq!(viewer.source.section.as_deref(), Some("port"));
    assert_eq!(viewer.source.entry, Some(1));
    assert_eq!(viewer.project, "documented");
    assert_eq!(viewer.service, "viewer (tools/example serve)");
    assert_eq!(viewer.claimed, Some(date(Month::June, 13)));
    let cache = by_port(8124);
    assert_eq!(cache.project, "example-cache");
    assert_eq!(cache.bind.to_string(), "::1");
    assert_eq!(cache.role, Role::Service);
    assert_eq!(cache.claimed, Some(date(Month::June, 14)));
    assert_eq!(by_port(8125).role, Role::App);
    assert_eq!(by_port(8125).bind.to_string(), "0.0.0.0");
    assert_eq!(by_port(32767).source.entry, Some(6));

    let worker = by_port(8130);
    assert_eq!(worker.source.section.as_deref(), Some("ports"));
    assert_eq!(worker.source.entry, Some(1));
    assert_eq!(worker.service, "Build worker");
    assert_eq!(worker.bind.to_string(), "127.0.0.2");
    assert_eq!(worker.claimed, Some(date(Month::July, 1)));
    assert_eq!(worker.process.unwrap().pid, 123);
    assert_eq!(worker.process_check_error, None);
    assert_eq!(
        by_port(8132).process_check_error.as_deref(),
        Some("process visibility restricted")
    );
    assert_eq!(by_port(8133).project, "example-ui");
    assert_eq!(by_port(8133).service, "Development UI");
    let harness = by_port(8140);
    assert_eq!(harness.source.file, "legacy-harness.json");
    assert_eq!(harness.source.entry, Some(1));
    assert_eq!(harness.project, "example-harness");
    assert_eq!(harness.service, "Harness preview");
    assert_eq!(harness.claimed, Some(date(Month::June, 13)));
    assert_eq!(harness.process.unwrap().start_ticks, Some(501));

    let dead = &report.dead_claims;
    assert_eq!(
        dead.iter().map(|row| row.port).collect::<Vec<_>>(),
        [8126, 40031, 32768, 8131]
    );
    assert_eq!(dead[0].source.entry, Some(4));
    assert_eq!(
        dead[0].reason,
        "marked released (ReLeAsEd; owned daemon and fixture terminal)"
    );
    assert_eq!(dead[1].source.file, "example-gateway-c2-queue-3797839.toml");
    assert_eq!(dead[1].reason, "marked released (released)");
    assert_eq!(dead[2].reason, "port is at or above 32768");
    assert_eq!(dead[3].source.entry, Some(2));
    assert_eq!(dead[3].reason, "PID 456 is no longer live");

    let failures = &report.unparseable;
    assert_eq!(failures.len(), 4);
    assert_eq!(failures[0].source.file, "broken.toml");
    assert_eq!(failures[0].source.line, Some(2));
    assert!(failures[0].reason.starts_with("invalid TOML:"));
    assert_eq!(failures[1].source.file, "documented.toml");
    assert_eq!(failures[1].source.entry, Some(5));
    assert!(failures[1].reason.contains("invalid type"));
    assert_eq!(failures[2].source.line, Some(6));
    assert_eq!(failures[2].reason, "invalid port number");
    assert_eq!(failures[3].source.file, "shapeless.md");
    assert!(failures[3].reason.contains("no legacy port bullets"));

    assert_eq!(report.skipped.len(), 2);
    assert_eq!(report.skipped[0].source.file, "README.md");
    assert_eq!(report.skipped[0].reason, "legacy convention document");
    assert_eq!(report.skipped[1].source.file, "plural.toml");
    assert_eq!(report.skipped[1].source.section.as_deref(), Some("server"));
    assert!(report.skipped[1].reason.contains("server"));

    let [already]: &[Candidate] = report.already_registered.as_slice() else {
        panic!("expected one already registered claim");
    };
    assert_eq!(already.port, 8134);
    assert_eq!(already.source.file, "named.toml");
    assert_eq!(already.source.section.as_deref(), Some("example-daemon"));
    assert_eq!(already.bind, DEFAULT_BIND);

    let conflicts = &report.conflicts;
    assert_eq!(
        conflicts.iter().map(|group| group.port).collect::<Vec<_>>(),
        [8135, 8136, 8137]
    );
    assert_eq!(conflicts[0].candidates.len(), 2);
    assert_eq!(conflicts[0].candidates[0].source.file, "duplicate.toml");
    assert_eq!(conflicts[0].candidates[1].source.file, "named.toml");
    assert!(conflicts[0].reason.contains("multiple legacy candidates"));
    assert!(conflicts[0].registry.is_empty());
    assert!(conflicts[1].reason.contains("already registered"));
    assert_eq!(conflicts[1].registry[0].project, "other-project");
    assert_eq!(conflicts[1].candidates[0].bind, DEFAULT_BIND);
    assert_eq!(conflicts[2].registry[0].service, None);
}

#[test]
fn imports_flat_claim_alongside_port_array() {
    assert_mixed_toml(
        r#"
        port = 8123
        service = "Admin UI"
        [[ports]]
        port = 8124
        note = "Build worker"
        "#,
        [None, Some("ports")],
    );
}

#[test]
fn imports_named_claim_alongside_port_array() {
    assert_mixed_toml(
        r#"
        [[port]]
        port = 8123
        name = "Admin UI"
        [worker]
        port = 8124
        purpose = "Build worker"
        "#,
        [Some("port"), Some("worker")],
    );
}

#[test]
fn imports_named_claim_alongside_flat_claim() {
    assert_mixed_toml(
        r#"
        port = 8123
        service = "Admin UI"
        [worker]
        port = 8124
        notes = "Build worker"
        "#,
        [None, Some("worker")],
    );
}

#[test]
fn imports_complete_inline_claim_under_a_flat_process_field() {
    assert_mixed_toml(
        r#"
        port = 8123
        service = "Admin UI"
        pid = { port = 8124, name = "Build worker" }
        "#,
        [None, Some("pid")],
    );
}

#[test]
fn table_valued_process_fields_are_invalid_in_a_flat_claim() {
    for field in ["pid", "processStartTicks"] {
        let mut input = Input::default();
        input.parse_toml(
            "flat.toml",
            &format!("port = 8123\nservice = 'Admin UI'\n{field} = {{ port = 8124 }}"),
        );
        input.parse_toml("valid.toml", "port = 8123\nservice = 'Example UI'");
        let registry = Registry::default();
        let report = classify(input, &registry);
        assert!(report.permanent_candidates.is_empty(), "{report:?}");
        assert!(report.skipped.is_empty(), "{report:?}");
        let [conflict] = report.conflicts.as_slice() else {
            panic!("expected one conflict, got {report:?}");
        };
        assert_eq!(conflict.port, 8123);
        assert_eq!(conflict.candidates.len(), 1);
        let [invalid] = conflict.invalid_claimants.as_slice() else {
            panic!("expected one invalid claimant, got {conflict:?}");
        };
        assert_eq!(invalid.source.section, None);
        assert!(invalid.reason.contains(field));
    }
}

fn assert_mixed_toml(text: &str, sections: [Option<&str>; 2]) {
    let mut input = Input::default();
    input.parse_toml("mixed.toml", text);
    let registry = Registry::default();
    let report = classify(input, &registry);
    assert!(report.unparseable.is_empty());
    assert!(report.skipped.is_empty());
    assert_eq!(
        report
            .permanent_candidates
            .iter()
            .map(|row| (
                row.port,
                row.service.as_str(),
                row.source.section.as_deref()
            ))
            .collect::<Vec<_>>(),
        [
            (8123, "Admin UI", sections[0]),
            (8124, "Build worker", sections[1])
        ]
    );
}

#[test]
fn markdown_without_fence_markers_only_imports_column_zero_claims() {
    let mut input = Input::default();
    input.parse_markdown(
        "ports.md",
        concat!(
            "Documentation mentions ``` and ~~~ inline.\n",
            "- ```markdown\n",
            "  ``\n",
            "\t~~\n",
            "- **8123** — `admin-ui` Admin UI.\n",
            "  - **8124** — `example-ui` Sample claim.\n",
            "- **8125** — `preview-ui` Preview UI.\n",
        ),
    );

    let registry = Registry::default();
    let report = classify(input, &registry);
    assert_eq!(
        report
            .permanent_candidates
            .iter()
            .map(|row| (row.port, row.source.line))
            .collect::<Vec<_>>(),
        [(8123, Some(5)), (8125, Some(7))]
    );
    assert!(report.unparseable.is_empty());
}

#[test]
fn markdown_with_fence_markers_and_no_readable_port_gets_one_file_diagnostic() {
    for marker in ["```", " \t~~~~text"] {
        let mut input = Input::default();
        input.parse_markdown("example.md", &format!("{marker}\n- **mistyped**\n"));

        let registry = Registry::default();
        let report = classify(input, &registry);
        assert!(report.permanent_candidates.is_empty());
        let [diagnostic] = report.unparseable.as_slice() else {
            panic!("expected one file diagnostic for {marker:?}, got {report:?}");
        };
        assert_eq!(diagnostic.source.file, "example.md");
        assert_eq!(diagnostic.source.line, None);
        assert_eq!(diagnostic.reason, FENCE_REVIEW_REASON);
    }
}

#[test]
fn fenced_markdown_disputes_every_readable_permanent_port() {
    let mut input = Input::default();
    input.parse_markdown(
        "example.md",
        concat!(
            "\t~~~text\n",
            "- **0** — Zero.\n",
            "- **0** — Another zero.\n",
            "\t- **1 — Missing the closing bold marker.\n",
            "  - **+32767** — Missing the service name.\n",
            "- **32768** — Ephemeral.\n",
            "- **32768** — Another ephemeral row.\n",
            "- **65536** — Outside the port range.\n",
            "- **8123** — ReLeAsEd; retired preview.\n",
            "- **8124 — RELEASED; retired admin UI.\n",
            "- **8125oops** — Unreadable port.\n",
            "- **8126** — `build-ui` Build UI.\n",
        ),
    );
    input.parse_toml(
        "valid.toml",
        concat!(
            "[[port]]\nport = 1\nservice = 'One'\n",
            "[[port]]\nport = 32767\nservice = 'High port'\n",
            "[[port]]\nport = 8123\nservice = 'Preview UI'\n",
            "[[port]]\nport = 8124\nservice = 'Admin UI'\n",
            "[[port]]\nport = 8125\nservice = 'Other UI'\n",
            "[[port]]\nport = 8126\nservice = 'Build UI'\n",
        ),
    );

    let registry = Registry::default();
    let report = classify(input, &registry);
    assert_eq!(
        report
            .permanent_candidates
            .iter()
            .map(|row| row.port)
            .collect::<Vec<_>>(),
        [8125]
    );
    assert_eq!(
        report
            .unparseable
            .iter()
            .map(|row| (
                row.source.file.as_str(),
                row.source.line,
                row.reason.as_str()
            ))
            .collect::<Vec<_>>(),
        (2..=10)
            .chain([12])
            .map(|line| ("example.md", Some(line), FENCE_REVIEW_REASON))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        report
            .conflicts
            .iter()
            .map(|group| (
                group.port,
                group
                    .invalid_claimants
                    .iter()
                    .map(|row| row.source.line)
                    .collect::<Vec<_>>()
            ))
            .collect::<Vec<_>>(),
        [
            (1, vec![Some(4)]),
            (8123, vec![Some(9)]),
            (8124, vec![Some(10)]),
            (8126, vec![Some(12)]),
            (32767, vec![Some(5)]),
        ]
    );
}

#[test]
fn toml_release_status_requires_a_word_boundary() {
    let mut input = Input::default();
    input.parse_toml(
        "builds.toml",
        concat!(
            "[[port]]\nport = 8123\nservice = 'Builds'\nstatus = 'releasedBuilds'\n",
            "[[port]]\nport = 8124\nservice = 'Old builds'\nstatus = 'released 2026-11-01'\n",
        ),
    );

    let registry = Registry::default();
    let report = classify(input, &registry);
    let [candidate] = report.permanent_candidates.as_slice() else {
        panic!("expected exactly one permanent candidate");
    };
    assert_eq!(candidate.port, 8123);
    let [dead] = report.dead_claims.as_slice() else {
        panic!("expected exactly one dead claim");
    };
    assert_eq!(dead.port, 8124);
    assert_eq!(dead.reason, "marked released (released 2026-11-01)");
}

#[test]
fn malformed_markdown_with_a_readable_port_disputes_it() {
    let mut input = Input::default();
    input.parse_markdown("example.md", "- **8123** — Missing a service name.");
    input.parse_toml("example.toml", "port = 8123\nservice = 'Example UI'");
    let registry = Registry::default();
    let report = classify(input, &registry);
    assert!(report.permanent_candidates.is_empty());
    assert_eq!(report.conflicts[0].port, 8123);
    assert_eq!(
        report.unparseable[0].reason,
        "missing service name in backticks"
    );
}

#[test]
fn malformed_process_fields_leave_claims_classifiable() {
    let mut input = Input::default();
    input.parse_toml(
        "processes.toml",
        r#"
        [[port]]
        port = 8123
        service = "Retired UI"
        status = "released"
        pid = "unknown"
        [[port]]
        port = 40031
        service = "Temporary UI"
        pid = "unknown"
        [[port]]
        port = 8124
        service = "Running UI"
        pid = 123
        processStartTicks = false
        [[port]]
        port = 8125
        service = "Unverified UI"
        pid = "unknown"
        processStartTicks = 501
        [[port]]
        port = 8126
        service = "Stopped UI"
        pid = 456
        processStartTicks = "n/a"
        "#,
    );
    let registry = Registry::default();
    let report = input.classify(
        &registry,
        &DEFAULT_LEASE_RANGE,
        &SilentListeners,
        &ScriptedProcesses,
        |_| panic!("no row has both a readable PID and readable start ticks"),
    );

    assert!(report.unparseable.is_empty(), "{report:?}");
    let [released, ephemeral, stopped] = report.dead_claims.as_slice() else {
        panic!("expected three dead claims, got {report:?}");
    };
    assert!(released.reason.contains("marked released") && released.reason.contains("pid"));
    assert!(ephemeral.reason.contains("32768") && ephemeral.reason.contains("pid"));
    assert!(
        stopped.reason.contains("no longer live") && stopped.reason.contains("processStartTicks")
    );
    let [running, unverified] = report.permanent_candidates.as_slice() else {
        panic!("expected two candidates, got {report:?}");
    };
    assert_eq!(running.process.unwrap().pid, 123);
    assert_eq!(running.process.unwrap().start_ticks, None);
    assert!(
        running
            .process_check_error
            .as_deref()
            .unwrap()
            .contains("processStartTicks")
    );
    assert!(unverified.process.is_none());
    assert!(
        unverified
            .process_check_error
            .as_deref()
            .unwrap()
            .contains("pid")
    );
}

#[test]
fn checks_start_ticks_and_release_state_before_importing_records() {
    let mut input = Input::default();
    input.parse_toml(
        "processes.toml",
        r#"
        [[port]]
        port = 1
        purpose = "Reused PID"
        pid = 456
        processStartTicks = 501
        [[port]]
        port = 2
        purpose = "Dead PID and recorded identity"
        pid = 901
        processStartTicks = 501
        [[port]]
        port = 3
        state = " RELEASED; finished"
        status = "active"
        pid = 999
        [[port]]
        port = 0
        purpose = "Ephemeral request, not an assigned port"
        [[port]]
        port = 4
        service = "Tool"
        claimed = "not a date"
        [[port]]
        port = 5
        service = "Tool"
        bind = "example.invalid"
        "#,
    );
    let registry = Registry::default();
    let report = classify(input, &registry);

    assert!(report.permanent_candidates.is_empty());
    assert_eq!(
        report
            .dead_claims
            .iter()
            .map(|row| &*row.reason)
            .collect::<Vec<_>>(),
        [
            "PID 456 was reused (recorded start ticks 501, live start ticks 502)",
            "PID 901 is no longer live",
            "marked released (RELEASED; finished)",
        ]
    );
    assert_eq!(
        report
            .unparseable
            .iter()
            .map(|row| &*row.reason)
            .collect::<Vec<_>>(),
        [
            "port must be in 1–65535",
            "invalid claimed date \"not a date\"",
            "invalid bind address \"example.invalid\"",
        ]
    );
}

fn request(port: u16, project: &str) -> ClaimRequest {
    ClaimRequest {
        port,
        protocol: troll_core::Protocol::Tcp,
        bind: None,
        project: project.into(),
        service: "Test service".into(),
        claimed_by: "test-holder".into(),
        role: Role::App,
        container: None,
        used_by: None,
        web: None,
        component: None,
    }
}

fn read_registry_files(home: &Path) -> (Vec<u8>, Vec<u8>) {
    (
        fs::read(home.join("registry.toml")).unwrap(),
        fs::read(home.join("registry.toml.bak")).unwrap(),
    )
}

#[test]
fn batch_writes_every_dated_claim_and_keeps_the_pre_batch_backup() {
    let home = common::TestHome::new();
    let store = home.store();
    let seed = claim(&store, &SystemClock, request(8120, "seed")).unwrap();
    let previous = fs::read(home.path().join("registry.toml")).unwrap();
    let dates = [date(Month::June, 13), date(Month::July, 1)];
    let written = claim_batch(
        &store,
        vec![
            (request(8121, "first"), dates[0]),
            (request(8122, "second"), dates[1]),
        ],
    )
    .unwrap();
    assert_eq!(
        written
            .iter()
            .map(|entry| entry.claimed)
            .collect::<Vec<_>>(),
        dates
    );
    assert_eq!(
        store.load().unwrap().permanent,
        [&[seed], written.as_slice()].concat()
    );
    assert_eq!(read_registry_files(home.path()).1, previous);
}

#[test]
fn batch_invalid_or_conflicting_claim_aborts_every_write() {
    let home = common::TestHome::new();
    let store = home.store();
    claim(&store, &SystemClock, request(8120, "seed")).unwrap();
    claim(&store, &SystemClock, request(8121, "other")).unwrap();
    let before = read_registry_files(home.path());
    let date = date(Month::June, 13);

    let result = claim_batch(
        &store,
        vec![
            (request(8122, "valid"), date),
            (request(0, "invalid"), date),
        ],
    );
    assert!(matches!(
        result,
        Err(UpdateError::Operation(OperationError::InvalidRequest(_)))
    ));
    assert_eq!(read_registry_files(home.path()), before);

    for (port, owner) in [(8121, "other"), (8122, "valid")] {
        let duplicate = ClaimRequest {
            bind: Some("::1".parse().unwrap()),
            ..request(port, "different-project")
        };
        let result = claim_batch(
            &store,
            vec![(request(8122, "valid"), date), (duplicate, date)],
        );
        assert!(matches!(
            result,
            Err(UpdateError::Operation(OperationError::Refused(Refused::PortTaken { port: number, by })))
                if number == port && by == owner
        ));
        assert_eq!(read_registry_files(home.path()), before);
    }
}
