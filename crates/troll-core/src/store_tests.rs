use std::{
    convert::Infallible,
    error::Error,
    sync::{Barrier, Mutex, mpsc},
};

use time::{Date, Month};

use super::*;
use crate::{
    ClaimRequest, OperationError, PermanentChanges, Refused, Role, SystemClock, claim,
    edit_permanent,
};

const INITIAL_REGISTRY: &str = r#"# The backup must preserve this comment and spacing.
schema  =  1

[[permanent]]
port = 8123
project = "notes"
service = "web"
claimed = "2026-06-13"
claimed_by = "notes"
"#;
const EXISTING_BACKUP: &[u8] = b"# An earlier registry.\nschema = 1\n";
const SHORT_TIMEOUT: Duration = Duration::from_millis(25);
const LOCK_TEST_LIMIT: Duration = Duration::from_secs(2);
static TEST_DIRECTORY_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

struct TestHome(PathBuf);

impl TestHome {
    fn new() -> Self {
        loop {
            let sequence = TEST_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("troll-core-test-{}-{sequence}", process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(fs::canonicalize(&path).unwrap()),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create test home '{}': {error}", path.display()),
            }
        }
    }

    fn store(&self) -> Store {
        let store = Store::new(&self.0);
        #[cfg(windows)]
        let store = store.without_dir_sync();
        store
    }

    fn registry(&self) -> PathBuf {
        self.0.join(REGISTRY_FILE)
    }

    fn backup(&self) -> PathBuf {
        self.0.join(BACKUP_FILE)
    }

    fn seed(&self, registry_bytes: &[u8]) {
        fs::write(self.registry(), registry_bytes).unwrap();
        fs::write(self.backup(), EXISTING_BACKUP).unwrap();
    }

    fn assert_seed_intact(&self, registry_bytes: &[u8]) {
        assert_eq!(fs::read(self.registry()).unwrap(), registry_bytes);
        assert_eq!(fs::read(self.backup()).unwrap(), EXISTING_BACKUP);
    }

    fn assert_no_staging_files(&self) {
        for entry in fs::read_dir(&self.0).unwrap() {
            let name = entry.unwrap().file_name();
            let name = name.to_string_lossy();
            assert!(
                !(name.starts_with(".troll-registry-") && name.ends_with(".tmp")),
                "unexpected staging file {name}",
            );
        }
    }
}

impl Drop for TestHome {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            let path = self.0.display();
            if thread::panicking() {
                eprintln!("remove test home '{path}': {error}");
            } else {
                panic!("remove test home '{path}': {error}");
            }
        }
    }
}

fn no_change(_: &mut Registry) -> Result<(), Infallible> {
    Ok(())
}

fn pause_at(store: &mut Store, point: TestPoint) -> (mpsc::Receiver<()>, mpsc::Sender<()>) {
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let release_rx = Mutex::new(release_rx);
    store.test_hook = Some(TestHook(Box::new(move |current| {
        if current == point {
            entered_tx.send(()).unwrap();
            release_rx
                .lock()
                .unwrap()
                .recv_timeout(LOCK_TEST_LIMIT)
                .unwrap();
        }
    })));
    (entered_rx, release_tx)
}

fn seed_and_assert_load_and_update_refuse(
    contents: &[u8],
    assert_error: impl Fn(StoreError, &Path),
) {
    let home = TestHome::new();
    home.seed(contents);
    let store = home.store();
    assert_error(store.load().unwrap_err(), &home.registry());
    let result = store.update::<(), Infallible>(|_| panic!("invalid registry reached closure"));
    let Err(UpdateError::Store(error)) = result else {
        panic!("expected an error from the store, got {result:?}");
    };
    assert_error(error, &home.registry());
    home.assert_seed_intact(contents);
}

#[test]
fn truncated_and_wrong_type_registries_remain_untouched() {
    for contents in [b"schema = 1\n[[permanent".as_slice(), b"schema = \"1\"\n"] {
        seed_and_assert_load_and_update_refuse(contents, |error, expected_path| {
            assert!(matches!(error, StoreError::Parse { path, .. } if path == expected_path));
        });
    }
}

#[test]
fn schema_one_loads_without_writes_and_next_update_keeps_its_exact_bytes_in_backup() {
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let store = home.store();
    let mut original = store.load().unwrap();
    assert_eq!(original.schema, 1);
    home.assert_seed_intact(INITIAL_REGISTRY.as_bytes());

    store.update(no_change).unwrap();

    original.schema = SCHEMA_VERSION;
    assert_eq!(store.load().unwrap(), original);
    let updated = fs::read_to_string(home.registry()).unwrap();
    assert!(updated.starts_with(&format!("{HEADER}schema = {SCHEMA_VERSION}\n")));
    assert_eq!(
        fs::read(home.backup()).unwrap(),
        INITIAL_REGISTRY.as_bytes()
    );
}

#[test]
fn schema_two_upgrades_to_current_schema_and_refuses_schema_three_fields() {
    let schema_two = INITIAL_REGISTRY.replace("schema  =  1", "schema = 2");
    let home = TestHome::new();
    home.seed(schema_two.as_bytes());
    let store = home.store();
    let mut original = store.load().unwrap();
    assert_eq!(original.schema, 2);

    store.update(no_change).unwrap();

    original.schema = SCHEMA_VERSION;
    assert_eq!(store.load().unwrap(), original);
    let updated = fs::read_to_string(home.registry()).unwrap();
    assert!(updated.starts_with(&format!("{HEADER}schema = {SCHEMA_VERSION}\n")));
    assert_eq!(fs::read(home.backup()).unwrap(), schema_two.as_bytes());

    let lease = r#"schema = 2
[[lease]]
port = 20017
project = "notes"
purpose = "preview"
holder = "reviewer"
leased_at = "2026-11-29T10:00:00Z"
expires_at = "2026-11-30T10:00:00Z"
"#;
    for (text, field) in [
        (format!("{schema_two}protocol = 'udp'\n"), "permanent.protocol"),
        (format!("{schema_two}protocol = 'tcp'\n"), "permanent.protocol"),
        (format!("{lease}protocol = 'udp'\n"), "lease.protocol"),
        (
            "schema = 2\n[[zone]]\nlabel = 'dns'\nports = ['53']\nprotocol = 'udp'\nenabled = true\n".into(),
            "zone.protocol",
        ),
    ] {
        seed_and_assert_load_and_update_refuse(text.as_bytes(), |error, expected_path| {
            let StoreError::Invalid { path, source } = error else {
                panic!("expected invalid registry for {field}: {error:?}");
            };
            assert_eq!(path, expected_path);
            assert_eq!(source, ValidationError::SchemaTwoField { field });
            assert_eq!(source.to_string(), format!("schema 2 cannot contain '{field}'"));
        });
    }
}

#[test]
fn schema_one_refuses_schema_two_fields_even_when_empty_or_malformed() {
    let lease = r#"schema = 1
[[lease]]
port = 20017
project = "notes"
purpose = "preview"
holder = "reviewer"
leased_at = "2026-11-29T10:00:00Z"
expires_at = "2026-11-30T10:00:00Z"
"#;
    for (text, field) in [
        (
            "schema = 1\n[[zone]]\nlabel = 'system'\nports = ['0-1023']\nenabled = true\n".into(),
            "zone",
        ),
        ("schema = 1\nzone = []\n".into(), "zone"),
        (format!("{INITIAL_REGISTRY}web = {{}}\n"), "permanent.web"),
        (format!("{INITIAL_REGISTRY}web = 0\n"), "permanent.web"),
        (
            format!("{INITIAL_REGISTRY}component = 'ui'\n"),
            "permanent.component",
        ),
        (format!("{lease}component = 'api'\n"), "lease.component"),
        (format!("{lease}group = 'preview'\n"), "lease.group"),
    ] {
        seed_and_assert_load_and_update_refuse(text.as_bytes(), |error, expected_path| {
            let StoreError::Invalid { path, source } = error else {
                panic!("expected invalid registry for {field}: {error:?}");
            };
            assert_eq!(path, expected_path);
            assert_eq!(source, ValidationError::SchemaOneField { field });
            assert_eq!(
                source.to_string(),
                format!("schema 1 cannot contain '{field}'")
            );
        });
    }
}

#[test]
fn newer_schema_is_reported_even_with_unrecognized_fields() {
    for (contents, expected_version) in [
        ("schema = 5\n", 5),
        ("schema = 5\nfuture = true\n", 5),
        ("schema = 4294967296\nfuture = true\n", 4294967296),
    ] {
        seed_and_assert_load_and_update_refuse(contents.as_bytes(), |error, expected_path| {
            assert!(error.to_string().contains("written by a newer troll"));
            assert!(matches!(
                error,
                StoreError::NewerSchema { path, found }
                    if path == expected_path && found == expected_version
            ));
        });
    }
}

#[test]
fn out_of_range_integers_report_typed_errors_and_preserve_files() {
    for port in [-1, i64::from(u16::MAX) + 1] {
        let text = INITIAL_REGISTRY.replace("port = 8123", &format!("port = {port}"));
        seed_and_assert_load_and_update_refuse(text.as_bytes(), |error, expected_path| {
            assert!(matches!(
                error,
                StoreError::Invalid {
                    path,
                    source: ValidationError::Port {
                        entry: crate::Entry { tier: crate::Tier::Permanent, index: 0, port: found },
                    },
                } if path == expected_path && found == port
            ));
        });
    }

    let lease_registry = r#"schema = 1

[[lease]]
port = 20017
project = "notes"
purpose = "preview"
holder = "reviewer"
holder_pid = 1
leased_at = "2026-11-29T10:00:00Z"
expires_at = "2026-11-30T10:00:00Z"
"#;
    for pid in [-1, i64::from(u32::MAX) + 1] {
        let text = lease_registry.replace("holder_pid = 1", &format!("holder_pid = {pid}"));
        seed_and_assert_load_and_update_refuse(text.as_bytes(), |error, expected_path| {
            assert!(matches!(
                error,
                StoreError::Invalid {
                    path,
                    source: ValidationError::HolderPid {
                        entry: crate::Entry { tier: crate::Tier::Lease, index: 0, port: 20017 },
                    },
                } if path == expected_path
            ));
        });
    }
}

#[test]
fn semantically_invalid_and_unknown_fields_remain_untouched() {
    let invalid = INITIAL_REGISTRY.replace("port = 8123", "port = 0");
    seed_and_assert_load_and_update_refuse(invalid.as_bytes(), |error, expected_path| {
        assert!(matches!(
            error,
            StoreError::Invalid {
                path,
                source: ValidationError::Port { entry },
            } if path == expected_path && entry.port == 0
        ));
    });

    let unknown = format!("{INITIAL_REGISTRY}unknown = \"keep me\"\n");
    seed_and_assert_load_and_update_refuse(unknown.as_bytes(), |error, expected_path| {
        assert!(matches!(
            error,
            StoreError::Parse { path, source }
                if path == expected_path && source.to_string().contains("unknown field")
        ));
    });
}

#[test]
fn unreadable_registry_remains_untouched() {
    seed_and_assert_load_and_update_refuse(&[0xff], |error, expected_path| {
        assert!(matches!(
            error,
            StoreError::Io { path, source, .. }
                if path == expected_path && source.kind() == io::ErrorKind::InvalidData
        ));
    });
}

#[test]
fn interruption_after_staging_leaves_old_registry_readable_and_retryable() {
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let mut store = home.store();
    store.write_fault = Some(WriteFault::BeforeBackup);
    let result = store.update(|registry| {
        registry.permanent[0].service = "staged update".into();
        Ok::<_, Infallible>(())
    });
    let Err(UpdateError::Store(StoreError::Io {
        path: staged,
        source,
        ..
    })) = result
    else {
        panic!("expected simulated interruption, got {result:?}");
    };
    assert!(source.to_string().contains("simulated interruption"));
    assert!(!staged.exists());
    home.assert_no_staging_files();
    home.assert_seed_intact(INITIAL_REGISTRY.as_bytes());
    assert_eq!(store.load().unwrap().permanent[0].service, "web");

    let store = home.store();
    let result = store.update(|registry| {
        registry.permanent[0].service = "retried update".into();
        Ok::<_, Infallible>(registry.permanent[0].port)
    });
    assert_eq!(result.unwrap(), 8123);
    assert_eq!(store.load().unwrap().permanent[0].service, "retried update");
    assert_eq!(
        fs::read(home.backup()).unwrap(),
        INITIAL_REGISTRY.as_bytes()
    );
}

#[test]
fn interruption_after_backup_leaves_both_files_at_the_previous_registry() {
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let mut store = home.store();
    store.write_fault = Some(WriteFault::BeforeRegistryRename);
    let result = store.update(|registry| {
        registry.permanent[0].service = "staged update".into();
        Ok::<_, Infallible>(())
    });

    assert!(matches!(
        result,
        Err(UpdateError::Store(StoreError::Io { source, .. }))
            if source.to_string().contains("simulated interruption")
    ));
    assert_eq!(store.load().unwrap().permanent[0].service, "web");
    assert_eq!(
        fs::read(home.registry()).unwrap(),
        INITIAL_REGISTRY.as_bytes()
    );
    assert_eq!(
        fs::read(home.backup()).unwrap(),
        INITIAL_REGISTRY.as_bytes()
    );
    home.assert_no_staging_files();
}

#[test]
fn final_sync_failure_reports_a_committed_registry_with_uncertain_durability() {
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let mut store = home.store();
    store.write_fault = Some(WriteFault::FinalDirectorySync);
    let result = store.update(|registry| {
        registry.permanent[0].service = "committed update".into();
        Ok::<_, Infallible>(())
    });
    assert!(matches!(
        result,
        Err(UpdateError::Store(StoreError::CommittedNotDurable { path, source }))
            if path == home.registry() && source.kind() == io::ErrorKind::Other
    ));
    assert_eq!(
        store.load().unwrap().permanent[0].service,
        "committed update"
    );
    assert_eq!(
        fs::read(home.backup()).unwrap(),
        INITIAL_REGISTRY.as_bytes()
    );
    home.assert_no_staging_files();
}

#[test]
fn supervisor_observes_exact_single_and_group_allocations_on_sync_failure() {
    use crate::{
        LeaseGroupRequest, LeaseRequest, ListenerCheck, Policy, ProbeError, Protocol,
        lease_group_supervised, lease_supervised,
    };

    struct Silent;
    impl ListenerCheck for Silent {
        fn is_listening(&self, _: u16) -> Result<bool, ProbeError> {
            Ok(false)
        }
    }

    let request = LeaseRequest {
        protocol: Protocol::Tcp,
        project: "demo".into(),
        purpose: "test".into(),
        holder: "agent".into(),
        holder_pid: Some(999),
        duration: None,
        bind: None,
    };
    let policy = Policy::default();
    let single = TestHome::new();
    let mut store = single.store();
    store.write_fault = Some(WriteFault::FinalDirectorySync);
    let mut observed = None;
    let result = lease_supervised(
        &store,
        &policy,
        &Silent,
        &SystemClock,
        request.clone(),
        |lease| observed = Some(lease.clone()),
    );
    assert!(matches!(
        result,
        Err(UpdateError::Store(StoreError::CommittedNotDurable { .. }))
    ));
    assert_eq!(single.store().load().unwrap().lease, [observed.unwrap()]);

    let group = TestHome::new();
    let mut store = group.store();
    store.write_fault = Some(WriteFault::FinalDirectorySync);
    let mut observed = None;
    let result = lease_group_supervised(
        &store,
        &policy,
        &|| Ok(std::collections::HashSet::new()),
        &SystemClock,
        LeaseGroupRequest {
            lease: request,
            components: vec!["web".into(), "api".into()],
        },
        |group| observed = Some(group.leases.clone()),
    );
    assert!(matches!(
        result,
        Err(UpdateError::Store(StoreError::CommittedNotDurable { .. }))
    ));
    let leases = group.store().load().unwrap().lease;
    assert_eq!(leases.len(), 2);
    assert_eq!(leases, observed.unwrap());
}

#[test]
fn writes_keep_the_previous_bytes_and_identical_updates_skip_rotation() {
    let home = TestHome::new();
    let store = home.store();
    let registry = Registry {
        schema: SCHEMA_VERSION,
        ..toml::from_str(INITIAL_REGISTRY).unwrap()
    };
    store
        .update(|target| {
            *target = registry.clone();
            Ok::<_, Infallible>(())
        })
        .unwrap();

    let first = fs::read_to_string(home.registry()).unwrap();
    let (header, _) = first.split_once("\n\n").unwrap();
    assert!(
        header.starts_with("# registry.toml — managed by troll. Use `troll` to make changes.\n")
    );
    assert!(header.contains("The maintainer decides and repairs this file"));
    assert!(header.contains("Agents report the duplicate and stop."));
    assert!(!home.backup().exists());
    assert_eq!(store.load().unwrap(), registry);

    let value = store.update(|_| Ok::<_, Infallible>("unchanged")).unwrap();
    assert_eq!(value, "unchanged");
    assert_eq!(fs::read_to_string(home.registry()).unwrap(), first);
    assert!(!home.backup().exists());

    store
        .update(|registry| {
            registry.permanent[0].service = "updated service".into();
            Ok::<_, Infallible>(())
        })
        .unwrap();
    let second = fs::read_to_string(home.registry()).unwrap();
    assert_ne!(second, first);
    assert_eq!(fs::read_to_string(home.backup()).unwrap(), first);

    store.update(no_change).unwrap();
    assert_eq!(fs::read_to_string(home.registry()).unwrap(), second);
    assert_eq!(fs::read_to_string(home.backup()).unwrap(), first);
    home.assert_no_staging_files();
}

#[test]
fn legacy_header_skips_no_op_rotation_and_is_replaced_on_change() {
    let home = TestHome::new();
    let store = home.store();
    let registry = Registry {
        schema: SCHEMA_VERSION,
        ..toml::from_str(INITIAL_REGISTRY).unwrap()
    };
    let body = toml::to_string(&registry).unwrap();
    let legacy =
        format!("# registry.toml — managed by troll. Do not edit by hand; use `troll`.\n\n{body}");
    home.seed(legacy.as_bytes());

    store.update(no_change).unwrap();
    home.assert_seed_intact(legacy.as_bytes());
    home.assert_no_staging_files();

    store
        .update(|registry| {
            registry.permanent[0].service = "updated service".into();
            Ok::<_, Infallible>(())
        })
        .unwrap();
    assert_eq!(fs::read(home.backup()).unwrap(), legacy.as_bytes());
    let updated = fs::read_to_string(home.registry()).unwrap();
    assert!(updated.starts_with(HEADER));
    assert_eq!(
        store.load().unwrap().permanent[0].service,
        "updated service"
    );
    home.assert_no_staging_files();
}

#[test]
fn no_op_preserves_registry_and_backup_with_mixed_header_trivia() {
    for registry in ["# a\n\n# b\n\nschema = 3\n", "\n# a\nschema = 3\n"] {
        let home = TestHome::new();
        home.seed(registry.as_bytes());

        home.store().update(no_change).unwrap();

        home.assert_seed_intact(registry.as_bytes());
    }
}

#[test]
fn no_op_preserves_registry_and_backup_with_leading_bom() {
    let registry = "\u{FEFF}# a\n\n# b\n\nschema = 3\n";
    let home = TestHome::new();
    home.seed(registry.as_bytes());

    home.store().update(no_change).unwrap();

    home.assert_seed_intact(registry.as_bytes());
}

#[test]
fn first_write_preserves_a_registry_that_appears_during_update() {
    for timing in [TestPoint::AfterChange, TestPoint::BeforeFirstInstall] {
        let home = TestHome::new();
        let mut store = home.store();
        let path = home.registry();
        store.test_hook = Some(TestHook(Box::new(move |point| {
            if point == timing {
                fs::write(&path, INITIAL_REGISTRY).unwrap();
            }
        })));

        let result = store.update(|registry| {
            assert_eq!(*registry, Registry::default());
            Ok::<_, Infallible>(())
        });
        assert!(
            matches!(
                &result,
                Err(UpdateError::Store(StoreError::ChangedDuringUpdate { path }))
                    if path == &home.registry()
            ),
            "at {timing:?}: {result:?}"
        );
        assert_eq!(
            fs::read(home.registry()).unwrap(),
            INITIAL_REGISTRY.as_bytes()
        );
        assert!(!home.backup().exists());
        home.assert_no_staging_files();
    }
}

#[test]
fn first_write_aborts_if_a_backup_appears_during_update() {
    for timing in [TestPoint::AfterChange, TestPoint::AfterRegistryStaged] {
        let home = TestHome::new();
        let mut store = home.store();
        let backup = home.backup();
        store.test_hook = Some(TestHook(Box::new(move |point| {
            if point == timing {
                fs::write(&backup, EXISTING_BACKUP).unwrap();
            }
        })));

        let result = store.update(no_change);
        assert!(
            matches!(
                &result,
                Err(UpdateError::Store(StoreError::ChangedDuringUpdate { path }))
                    if path == &home.registry()
            ),
            "at {timing:?}: {result:?}"
        );
        assert!(!home.registry().exists());
        assert_eq!(fs::read(home.backup()).unwrap(), EXISTING_BACKUP);
        home.assert_no_staging_files();
    }
}

#[test]
fn update_does_not_rotate_backup_if_existing_registry_disappears_after_staging() {
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let mut store = home.store();
    let primary = home.registry();
    let saved = home.0.join("saved-registry");
    let moved_to = saved.clone();
    store.test_hook = Some(TestHook(Box::new(move |point| {
        if point == TestPoint::AfterRegistryStaged {
            fs::rename(&primary, &moved_to).unwrap();
        }
    })));

    let result = store.update(|registry| {
        registry.permanent[0].service = "unpublished update".into();
        Ok::<_, Infallible>(())
    });
    assert!(matches!(
        result,
        Err(UpdateError::Store(StoreError::ChangedDuringUpdate { path }))
            if path == home.registry()
    ));
    assert!(!home.registry().exists());
    assert_eq!(fs::read(saved).unwrap(), INITIAL_REGISTRY.as_bytes());
    assert_eq!(fs::read(home.backup()).unwrap(), EXISTING_BACKUP);
    home.assert_no_staging_files();
}

#[test]
fn a_non_file_backup_is_preserved_and_prevents_replacement() {
    let home = TestHome::new();
    fs::write(home.registry(), INITIAL_REGISTRY).unwrap();
    fs::create_dir(home.backup()).unwrap();
    let marker = home.backup().join("keep");
    fs::write(&marker, "existing content").unwrap();

    let result = home.store().update(no_change);
    assert!(matches!(
        result,
        Err(UpdateError::Store(StoreError::Io { path, .. })) if path == home.backup()
    ));
    assert_eq!(
        fs::read_to_string(home.registry()).unwrap(),
        INITIAL_REGISTRY
    );
    assert_eq!(fs::read_to_string(marker).unwrap(), "existing content");
    home.assert_no_staging_files();
}

fn assert_backup_added_after_read_is_refused_before_staging(
    home: &TestHome,
    create_backup: impl Fn() + Send + Sync + 'static,
) {
    let mut store = home.store();
    store.test_hook = Some(TestHook(Box::new(move |point| match point {
        TestPoint::AfterChange => create_backup(),
        TestPoint::AfterRegistryStaged => panic!("staged a write with an incompatible backup"),
        _ => {}
    })));

    let result = store.update(|registry| {
        registry.permanent[0].service = "unpublished update".into();
        Ok::<_, Infallible>(())
    });
    assert!(matches!(
        result,
        Err(UpdateError::Store(StoreError::Io { path, source, .. }))
            if path == home.backup() && source.kind() == io::ErrorKind::InvalidData
    ));
    assert_eq!(
        fs::read(home.registry()).unwrap(),
        INITIAL_REGISTRY.as_bytes()
    );
    home.assert_no_staging_files();
}

#[test]
fn backup_directory_added_after_read_is_refused_before_staging() {
    let home = TestHome::new();
    fs::write(home.registry(), INITIAL_REGISTRY).unwrap();
    let backup = home.backup();
    let marker = backup.join("keep");
    let marker_to_write = marker.clone();
    assert_backup_added_after_read_is_refused_before_staging(&home, move || {
        fs::create_dir(&backup).unwrap();
        fs::write(&marker_to_write, "existing content").unwrap();
    });
    assert_eq!(fs::read_to_string(marker).unwrap(), "existing content");
}

#[test]
fn closure_failure_preserves_registry_and_backup() {
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let result = home.store().update(|registry| {
        registry.permanent.clear();
        Err::<(), _>("change cancelled")
    });
    assert!(matches!(
        result,
        Err(UpdateError::Operation("change cancelled"))
    ));
    home.assert_seed_intact(INITIAL_REGISTRY.as_bytes());
}

#[test]
fn invalid_closure_result_preserves_registry_and_backup() {
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let result = home.store().update(|registry| {
        registry.permanent[0].project = "not a valid name".into();
        Ok::<_, Infallible>(())
    });
    assert!(matches!(
        result,
        Err(UpdateError::Store(StoreError::InvalidChange {
            source: ValidationError::Project { entry },
        })) if entry.port == 8123
    ));
    home.assert_seed_intact(INITIAL_REGISTRY.as_bytes());
}

#[test]
fn serialization_failure_preserves_registry_and_backup() {
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let result = home.store().update(|registry| {
        registry.permanent[0].claimed = Date::from_calendar_date(-1, Month::January, 1).unwrap();
        Ok::<_, Infallible>(())
    });
    assert!(matches!(
        result,
        Err(UpdateError::Store(StoreError::Serialize { path, .. })) if path == home.registry()
    ));
    home.assert_seed_intact(INITIAL_REGISTRY.as_bytes());
}

#[test]
fn independent_handle_times_out_then_succeeds_after_release() {
    let home = TestHome::new();
    let first = home.store();
    let second = home.store().with_lock_timeout(SHORT_TIMEOUT);
    let lock = first.acquire_lock(&home.0).unwrap();
    let start = Instant::now();
    let result = second.update::<(), Infallible>(|_| panic!("lock contention reached closure"));
    let elapsed = start.elapsed();

    assert!(matches!(
        result,
        Err(UpdateError::Store(StoreError::Locked { path, timeout }))
            if path == home.0.join(LOCK_FILE) && timeout == SHORT_TIMEOUT
    ));
    assert!(
        elapsed >= SHORT_TIMEOUT && elapsed < LOCK_TEST_LIMIT,
        "{elapsed:?}"
    );
    assert!(!home.registry().exists());

    drop(lock);
    second.update(no_change).unwrap();
    assert_eq!(first.load().unwrap(), Registry::default());
}

#[test]
fn update_holds_the_lock_while_its_closure_is_running() {
    let home = TestHome::new();
    let first = home.store();
    let second = home.store().with_lock_timeout(Duration::ZERO);
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();

    thread::scope(|scope| {
        let writer = scope.spawn(move || {
            first.update(|_| {
                entered_tx.send(()).unwrap();
                release_rx.recv_timeout(LOCK_TEST_LIMIT).unwrap();
                Ok::<_, Infallible>(())
            })
        });
        let entered = entered_rx.recv_timeout(LOCK_TEST_LIMIT);
        if let Err(error) = entered {
            drop(release_tx);
            panic!("first update did not enter its closure: {error}");
        }
        let result = second.update(no_change);
        release_tx.send(()).unwrap();
        writer.join().unwrap().unwrap();
        assert!(matches!(
            result,
            Err(UpdateError::Store(StoreError::Locked { path, timeout }))
                if path == home.0.join(LOCK_FILE) && timeout.is_zero()
        ));
    });
    second.update(no_change).unwrap();
}

#[test]
fn update_holds_the_lock_through_publication_until_the_final_directory_sync() {
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let mut first = home.store();
    let second = home.store().with_lock_timeout(SHORT_TIMEOUT);
    let (entered, release) = pause_at(&mut first, TestPoint::BeforeDirectorySync);

    let primary = thread::scope(|scope| {
        let writer = scope.spawn(|| {
            first.update(|registry| {
                registry.permanent[0].service = "published update".into();
                Ok::<_, Infallible>(8123)
            })
        });
        entered.recv_timeout(LOCK_TEST_LIMIT).unwrap();
        let primary = fs::read_to_string(home.registry());
        let start = Instant::now();
        let result = second.update(|_| Err::<(), _>("second closure ran"));
        let elapsed = start.elapsed();
        release.send(()).unwrap();
        assert_eq!(writer.join().unwrap().unwrap(), 8123);
        assert!(
            matches!(
                &result,
                Err(UpdateError::Store(StoreError::Locked { path, timeout }))
                    if path == &home.0.join(LOCK_FILE) && *timeout == SHORT_TIMEOUT
            ),
            "{result:?}"
        );
        assert!(elapsed >= SHORT_TIMEOUT, "{elapsed:?}");
        primary.unwrap()
    });
    assert_eq!(fs::read_to_string(home.registry()).unwrap(), primary);
    assert_eq!(
        second.load().unwrap().permanent[0].service,
        "published update"
    );
    assert_eq!(
        fs::read(home.backup()).unwrap(),
        INITIAL_REGISTRY.as_bytes()
    );
    home.assert_no_staging_files();
}

#[test]
fn competing_edit_before_lock_acquisition_invalidates_the_callers_tag() {
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let first = home.store().load().unwrap().permanent.remove(0);
    let tag = first.entry_tag();
    let mut stale = home.store();
    let (entered, resume) = pause_at(&mut stale, TestPoint::BeforeUpdateLock);
    let changes = |service: &str| PermanentChanges {
        service: Some(service.to_owned()),
        ..PermanentChanges::default()
    };
    thread::scope(|scope| {
        let waiting = scope.spawn(|| edit_permanent(&stale, first.port, &tag, changes("stale")));
        entered.recv_timeout(LOCK_TEST_LIMIT).unwrap();
        let winner = edit_permanent(&home.store(), first.port, &tag, changes("winner")).unwrap();
        let published = fs::read(home.registry()).unwrap();
        resume.send(()).unwrap();
        assert!(matches!(
            waiting.join().unwrap(),
            Err(UpdateError::Operation(OperationError::Refused(Refused::Stale {port}))) if port == first.port
        ));
        assert_eq!(fs::read(home.registry()).unwrap(), published);
        assert_eq!(
            fs::read(home.backup()).unwrap(),
            INITIAL_REGISTRY.as_bytes()
        );
        assert_eq!(home.store().load().unwrap().permanent, [winner]);
    });
}

#[test]
fn update_then_runs_only_after_success_and_before_unlock() {
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let mut store = home.store();
    let contender = home.store().with_lock_timeout(Duration::ZERO);
    let after = store
        .update_then(
            |registry| {
                registry.permanent[0].service = "committed".into();
                Ok::<_, Infallible>(registry.permanent[0].clone())
            },
            |entry| {
                assert!(matches!(contender.load(), Err(StoreError::Locked { .. })));
                let current = parse(
                    &home.registry(),
                    &fs::read_to_string(home.registry()).unwrap(),
                )
                .unwrap();
                assert_eq!(current.permanent, [entry]);
                Err::<(), _>("config publication failed")
            },
        )
        .unwrap();
    assert_eq!(after, Err("config publication failed"));
    assert_eq!(contender.load().unwrap().permanent[0].service, "committed");
    store.write_fault = Some(WriteFault::FinalDirectorySync);
    let result = store.update_then(
        |registry| {
            registry.permanent[0].service = "uncertain".into();
            Ok::<_, Infallible>(())
        },
        |()| panic!("callback after failed sync"),
    );
    assert!(matches!(
        result,
        Err(UpdateError::Store(StoreError::CommittedNotDurable { .. }))
    ));
}

#[test]
fn cancelled_lock_wait_and_cancelled_change_never_publish() {
    use std::sync::{Arc, atomic::AtomicBool};
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let held = home.store().acquire_lock(&home.0).unwrap();
    let attempts = AtomicUsize::new(0);
    let waiting = home
        .store()
        .with_cancellation(move || attempts.fetch_add(1, Ordering::Relaxed) > 0);
    let result = waiting.update::<(), Infallible>(|_| panic!("cancelled closure ran"));
    assert!(
        matches!(result, Err(UpdateError::Store(StoreError::Io { source, .. })) if source.kind() == io::ErrorKind::Interrupted)
    );
    drop(held);

    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancelled);
    let store = home
        .store()
        .with_cancellation(move || flag.load(Ordering::Acquire));
    let result = store.update(|registry| {
        registry.permanent.clear();
        cancelled.store(true, Ordering::Release);
        Ok::<_, Infallible>(())
    });
    assert!(
        matches!(result, Err(UpdateError::Store(StoreError::Io { source, .. })) if source.kind() == io::ErrorKind::Interrupted)
    );
    home.assert_seed_intact(INITIAL_REGISTRY.as_bytes());
    home.assert_no_staging_files();
}

#[test]
fn uncoordinated_changes_during_staging_preserve_both_files() {
    for name in [REGISTRY_FILE, BACKUP_FILE] {
        let home = TestHome::new();
        home.seed(INITIAL_REGISTRY.as_bytes());
        let path = home.0.join(name);
        let target = path.clone();
        let mut store = home.store();
        store.test_hook = Some(TestHook(Box::new(move |point| {
            if point == TestPoint::AfterRegistryStaged {
                fs::write(&target, "external change").unwrap();
            }
        })));
        let result = store.update(no_change);
        assert!(
            matches!(result, Err(UpdateError::Store(StoreError::ChangedDuringUpdate { path: found })) if path == found)
        );
        assert_eq!(fs::read(&path).unwrap(), b"external change");
        if name == REGISTRY_FILE {
            assert_eq!(fs::read(home.backup()).unwrap(), EXISTING_BACKUP);
        } else {
            assert_eq!(
                fs::read(home.registry()).unwrap(),
                INITIAL_REGISTRY.as_bytes()
            );
        }
        home.assert_no_staging_files();
    }
}

#[test]
fn editing_in_place_keeps_the_port_claimed_against_sixteen_concurrent_claimers() {
    const CLAIMERS: usize = 16;
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let original = home.store().load().unwrap().permanent.remove(0);
    let tag = original.entry_tag();
    let port = original.port;
    let mut editor = home.store();
    let (entered, release) = pause_at(&mut editor, TestPoint::BeforeRegistryRename);
    let start = Barrier::new(CLAIMERS + 1);

    let updated = thread::scope(|scope| {
        let edit = scope.spawn(|| {
            edit_permanent(
                &editor,
                port,
                &tag,
                PermanentChanges {
                    service: Some("edited".into()),
                    bind: Some("::1".parse().unwrap()),
                    ..PermanentChanges::default()
                },
            )
        });
        entered.recv_timeout(LOCK_TEST_LIMIT).unwrap();

        let claimers: Vec<_> = (0..CLAIMERS)
            .map(|_| {
                scope.spawn(|| {
                    let store = home.store();
                    start.wait();
                    claim(
                        &store,
                        &SystemClock,
                        ClaimRequest {
                            port,
                            protocol: crate::Protocol::Tcp,
                            bind: Some("127.0.0.2".parse().unwrap()),
                            project: "rival".into(),
                            service: "web".into(),
                            claimed_by: "test-claimer".into(),
                            role: Role::App,
                            container: None,
                            used_by: None,
                            web: None,
                            component: None,
                        },
                    )
                })
            })
            .collect();
        start.wait();
        let before_publish = fs::read(home.registry());
        let concurrent_read = home.store().with_lock_timeout(Duration::ZERO).load();
        release.send(()).unwrap();
        let updated = edit.join().unwrap().unwrap();

        assert_eq!(before_publish.unwrap(), INITIAL_REGISTRY.as_bytes());
        assert!(matches!(concurrent_read, Err(StoreError::Locked { .. })));
        for claimer in claimers {
            let result = claimer.join().unwrap();
            assert!(matches!(
                result,
                Err(UpdateError::Operation(OperationError::Refused(
                    Refused::PortTaken { port: held, by }
                ))) if held == port && by == original.project
            ));
        }
        updated
    });

    assert_eq!(updated.port, port);
    assert_eq!(updated.service, "edited");
    assert_eq!(updated.bind, "::1".parse::<std::net::IpAddr>().unwrap());
    assert_eq!(home.store().load().unwrap().permanent, [updated]);
    assert_eq!(
        fs::read(home.backup()).unwrap(),
        INITIAL_REGISTRY.as_bytes()
    );
}

#[test]
fn missing_registry_and_backup_are_checked_under_one_lock() {
    let home = TestHome::new();
    let mut first = home.store();
    let second = home.store().with_lock_timeout(SHORT_TIMEOUT);
    let (entered, release) = pause_at(&mut first, TestPoint::MissingRegistryRead);
    let initialize_then_update = || {
        second.update(no_change)?;
        second.update(|registry| {
            *registry = toml::from_str(INITIAL_REGISTRY).unwrap();
            Ok(())
        })
    };

    thread::scope(|scope| {
        let reader = scope.spawn(|| first.load());
        entered.recv_timeout(LOCK_TEST_LIMIT).unwrap();
        // A pre-lock read here would let both writes finish, stranding the
        // reader between an absent primary and a newly published backup.
        let writes = initialize_then_update();
        release.send(()).unwrap();
        assert_eq!(reader.join().unwrap().unwrap(), Registry::default());
        assert!(
            matches!(
                &writes,
                Err(UpdateError::Store(StoreError::Locked { path, timeout }))
                    if path == &home.0.join(LOCK_FILE) && *timeout == SHORT_TIMEOUT
            ),
            "{writes:?}"
        );
    });

    initialize_then_update().unwrap();
    assert_eq!(first.load().unwrap().permanent[0].service, "web");
    assert_eq!(
        fs::read_to_string(home.backup()).unwrap(),
        format!("{HEADER}schema = {SCHEMA_VERSION}\n")
    );
    home.assert_no_staging_files();
}

#[test]
fn missing_home_loads_empty_and_update_refuses_without_creating_it() {
    let parent = TestHome::new();
    let missing = parent.0.join("missing");
    let store = Store::new(&missing);
    assert_eq!(store.load().unwrap(), Registry::default());
    assert!(!missing.exists());
    assert!(matches!(
        store.update(no_change),
        Err(UpdateError::Store(StoreError::Io { path, source, .. }))
            if path == missing && source.kind() == io::ErrorKind::NotFound
    ));
    assert!(!missing.exists());
}

#[test]
fn existing_home_without_registry_loads_empty() {
    let home = TestHome::new();
    assert_eq!(home.store().load().unwrap(), Registry::default());
    assert!(home.0.join(LOCK_FILE).is_file());
    assert!(!home.registry().exists());
    assert!(!home.backup().exists());
}

#[test]
fn registry_home_that_is_a_file_is_a_read_error() {
    let parent = TestHome::new();
    let home = parent.0.join("registry-home");
    fs::write(&home, "not a directory").unwrap();
    assert!(matches!(
        Store::new(&home).load(),
        Err(StoreError::Io { path, source, .. })
            if path == home && source.kind() == io::ErrorKind::NotADirectory
    ));
}

#[cfg(unix)]
#[test]
fn dangling_registry_home_with_trailing_separators_is_a_read_error() {
    let parent = TestHome::new();
    let missing = parent.0.join("missing");
    let link = parent.0.join("link");
    std::os::unix::fs::symlink(&missing, &link).unwrap();
    let mut spelling = link.into_os_string();
    spelling.push("///");
    let home = PathBuf::from(spelling);

    assert!(matches!(
        Store::new(&home).load(),
        Err(StoreError::Io { path, operation: "inspect registry home", source })
            if path.as_os_str() == home.as_os_str() && source.kind() == io::ErrorKind::NotFound
    ));
    assert!(!missing.exists());
}

#[test]
fn missing_registry_with_a_backup_refuses_access_and_preserves_backup() {
    let home = TestHome::new();
    let backup = home.backup();
    let lock = home.0.join(LOCK_FILE);
    fs::write(&backup, INITIAL_REGISTRY).unwrap();
    assert!(!lock.exists());
    assert_missing_registry_with_backup(&home);
    assert!(lock.is_file());
    assert_eq!(fs::read_dir(&home.0).unwrap().count(), 2);

    fs::write(&lock, "existing lock file").unwrap();
    assert_missing_registry_with_backup(&home);
    assert_eq!(fs::read_dir(&home.0).unwrap().count(), 2);
    assert_eq!(fs::read_to_string(lock).unwrap(), "existing lock file");
    assert_eq!(fs::read(backup).unwrap(), INITIAL_REGISTRY.as_bytes());
}

#[test]
fn missing_registry_with_a_directory_at_the_backup_path_refuses_access() {
    let home = TestHome::new();
    let backup = home.backup();
    fs::create_dir(&backup).unwrap();
    assert_missing_registry_with_backup(&home);
    assert!(backup.is_dir());
}

fn assert_missing_registry_with_backup(home: &TestHome) {
    let store = home.store();
    let registry = home.registry();
    let backup = home.backup();
    let assert_error = |error: StoreError| {
        let message = error.to_string();
        assert!(message.contains(&format!("'{}'", registry.display())));
        assert!(message.contains(&format!("'{}'", backup.display())));
        assert!(message.contains("Restore the backup") && message.contains("deliberately remove"));
        assert!(message.contains("holding registry.lock"));
        assert!(message.contains("all troll writers stopped throughout recovery"));
        assert!(matches!(
            error,
            StoreError::RegistryMissingBackupPresent { registry: r, backup: b }
                if r == registry && b == backup
        ));
    };

    assert_error(store.load().unwrap_err());
    for _ in 0..2 {
        match store.update::<(), Infallible>(|_| panic!("missing registry reached closure")) {
            Err(UpdateError::Store(error)) => assert_error(error),
            result => panic!("expected a store error, got {result:?}"),
        }
    }
    assert!(!registry.exists());
    home.assert_no_staging_files();
}

#[test]
fn update_error_displays_each_layer_once_for_store_and_operation_errors() {
    fn messages(error: &dyn Error) -> Vec<String> {
        let mut messages = vec![error.to_string()];
        let mut current = error.source();
        while let Some(cause) = current {
            messages.push(cause.to_string());
            current = cause.source();
        }
        messages
    }

    let home = TestHome::new();
    let store = home.store();
    fs::write(home.registry(), "schema = [").unwrap();
    let from_store = store.update(no_change).unwrap_err();
    let Err(StoreError::Parse { source, .. }) = store.load() else {
        panic!("expected a parse error");
    };
    assert_eq!(
        messages(&from_store),
        [
            format!("could not parse registry '{}'", home.registry().display()),
            source.to_string(),
        ]
    );

    fs::write(home.registry(), INITIAL_REGISTRY).unwrap();
    let from_operation = store
        .update(|_| {
            Err::<(), _>(io_error(
                Path::new("input.toml"),
                "read",
                io::Error::other("operation failed"),
            ))
        })
        .unwrap_err();
    assert_eq!(
        messages(&from_operation),
        ["could not read 'input.toml'", "operation failed"]
    );
}

#[cfg(unix)]
mod unix {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    use super::*;

    #[test]
    fn repointed_home_does_not_redirect_update_after_change() {
        assert_repointed_home_does_not_redirect_update(TestPoint::AfterChange);
    }

    #[test]
    fn repointed_home_does_not_redirect_update_after_registry_staged() {
        assert_repointed_home_does_not_redirect_update(TestPoint::AfterRegistryStaged);
    }

    fn assert_repointed_home_does_not_redirect_update(point: TestPoint) {
        let original = TestHome::new();
        original.seed(INITIAL_REGISTRY.as_bytes());
        let other = TestHome::new();
        other.seed(b"schema = 3\n");
        let other_registry = fs::read(other.registry()).unwrap();
        let other_backup = fs::read(other.backup()).unwrap();

        let parent = TestHome::new();
        let link = parent.0.join("registry-home");
        symlink(&original.0, &link).unwrap();
        let replacement = parent.0.join("replacement");
        symlink(&other.0, &replacement).unwrap();

        let mut store = Store::new(&link);
        let (entered, release) = pause_at(&mut store, point);
        let result = thread::scope(|scope| {
            let writer = scope.spawn(|| {
                store.update(|registry| {
                    registry.permanent[0].service = "updated service".into();
                    Ok::<_, Infallible>(())
                })
            });
            entered.recv_timeout(LOCK_TEST_LIMIT).unwrap();
            let repoint = fs::rename(&replacement, &link);
            release.send(()).unwrap();
            let result = writer.join().unwrap();
            repoint.unwrap();
            result
        });

        let registry_unchanged = fs::read(other.registry()).unwrap() == other_registry;
        let backup_unchanged = fs::read(other.backup()).unwrap() == other_backup;
        assert!(
            registry_unchanged && backup_unchanged,
            "{point:?} changed the second home's bytes (registry unchanged: {registry_unchanged}, \
             backup unchanged: {backup_unchanged}). Update result: {result:?}"
        );
        result.unwrap();
        assert_eq!(
            original.store().load().unwrap().permanent[0].service,
            "updated service"
        );
        assert_eq!(
            fs::read(original.backup()).unwrap(),
            INITIAL_REGISTRY.as_bytes()
        );
    }

    #[test]
    fn missing_registry_with_a_dangling_backup_symlink_refuses_access() {
        let home = TestHome::new();
        let target = home.0.join("missing");
        symlink(&target, home.backup()).unwrap();
        assert_missing_registry_with_backup(&home);
        assert_eq!(fs::read_link(home.backup()).unwrap(), target);
    }

    #[test]
    fn load_and_update_refuse_live_and_dangling_symlinks_at_every_store_path() {
        for name in [REGISTRY_FILE, BACKUP_FILE, LOCK_FILE] {
            for live in [true, false] {
                let home = TestHome::new();
                let path = home.0.join(name);
                let target = home.0.join("target");
                if name != REGISTRY_FILE {
                    fs::write(home.registry(), INITIAL_REGISTRY).unwrap();
                }
                if name != LOCK_FILE {
                    File::create_new(home.0.join(LOCK_FILE)).unwrap();
                }
                if live {
                    fs::write(&target, INITIAL_REGISTRY).unwrap();
                }
                symlink(&target, &path).unwrap();
                let store = home.store();

                assert!(
                    matches!(
                        store.load(),
                        Err(StoreError::Io { path: found, source, .. })
                            if found == path && source.kind() == io::ErrorKind::InvalidData
                    ),
                    "load through symlink at {path:?}"
                );
                let result = store.update::<(), Infallible>(|_| panic!("symlink reached closure"));
                assert!(
                    matches!(
                        result,
                        Err(UpdateError::Store(StoreError::Io { path: found, source, .. }))
                            if found == path && source.kind() == io::ErrorKind::InvalidData
                    ),
                    "update through symlink at {path:?}"
                );
                assert_eq!(fs::read_link(path).unwrap(), target);
                if live {
                    assert_eq!(fs::read(target).unwrap(), INITIAL_REGISTRY.as_bytes());
                } else {
                    assert!(!target.exists());
                }
                home.assert_no_staging_files();
            }
        }
    }

    #[test]
    fn backup_symlink_added_after_read_is_refused_before_staging() {
        let home = TestHome::new();
        fs::write(home.registry(), INITIAL_REGISTRY).unwrap();
        let target = home.0.join("target");
        fs::write(&target, EXISTING_BACKUP).unwrap();
        let link_target = target.clone();
        let backup = home.backup();
        assert_backup_added_after_read_is_refused_before_staging(&home, move || {
            symlink(&link_target, &backup).unwrap();
        });
        assert_eq!(fs::read_link(home.backup()).unwrap(), target);
        assert_eq!(fs::read(target).unwrap(), EXISTING_BACKUP);
    }

    #[test]
    fn successful_update_replaces_the_registry_inode() {
        let home = TestHome::new();
        home.seed(INITIAL_REGISTRY.as_bytes());
        let previous = File::open(home.registry()).unwrap();

        let store = home.store();
        store
            .update(|registry| {
                registry.permanent[0].service = "new inode".into();
                Ok::<_, Infallible>(())
            })
            .unwrap();

        let old_inode = previous.metadata().unwrap().ino();
        let new_inode = fs::metadata(home.registry()).unwrap().ino();
        assert_ne!(new_inode, old_inode);

        store.update(no_change).unwrap();
        assert_eq!(fs::metadata(home.registry()).unwrap().ino(), new_inode);
    }

    #[test]
    fn private_registry_permissions_are_preserved_on_registry_and_backup() {
        let home = TestHome::new();
        home.seed(INITIAL_REGISTRY.as_bytes());
        fs::set_permissions(home.registry(), fs::Permissions::from_mode(0o600)).unwrap();
        fs::set_permissions(home.backup(), fs::Permissions::from_mode(0o644)).unwrap();

        home.store()
            .update(|registry| {
                registry.permanent[0].service = "private update".into();
                Ok::<_, Infallible>(())
            })
            .unwrap();

        for path in [home.registry(), home.backup()] {
            assert_eq!(
                fs::metadata(path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }
}

#[test]
fn shutdown_rejects_an_update_still_preparing_and_waits_for_publication() {
    let home = TestHome::new();
    home.seed(INITIAL_REGISTRY.as_bytes());
    let gate = PublicationGate::default();
    let store = home.store().with_publication_gate(gate.clone());
    let result = store.update(|registry| {
        registry.permanent.clear();
        gate.close();
        Ok::<_, Infallible>(())
    });
    assert!(
        matches!(result,Err(UpdateError::Store(StoreError::Io{source,..})) if source.kind()==io::ErrorKind::Interrupted)
    );
    home.assert_seed_intact(INITIAL_REGISTRY.as_bytes());

    let gate = PublicationGate::default();
    let mut writer = home.store().with_publication_gate(gate.clone());
    let (entered, ready) = mpsc::channel();
    let (resume, paused) = mpsc::channel();
    let paused = Mutex::new(paused);
    writer.test_hook = Some(TestHook(Box::new(move |point| {
        if matches!(point, TestPoint::AfterRegistryStaged) {
            entered.send(()).unwrap();
            paused
                .lock()
                .unwrap()
                .recv_timeout(LOCK_TEST_LIMIT)
                .unwrap();
        }
    })));
    thread::scope(|scope| {
        let updating = scope.spawn(|| {
            writer.update(|registry| {
                registry.permanent.clear();
                Ok::<_, Infallible>(())
            })
        });
        ready.recv_timeout(LOCK_TEST_LIMIT).unwrap();
        assert!(gate.0.try_write().is_err());
        let closing = scope.spawn(|| gate.close());
        resume.send(()).unwrap();
        updating.join().unwrap().unwrap();
        closing.join().unwrap();
    });
    assert!(home.store().load().unwrap().permanent.is_empty());
    home.assert_no_staging_files();
}
