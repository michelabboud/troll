use std::convert::Infallible;

use time::{Date, Month};

use super::*;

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
                Ok(()) => return Self(path),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create test home '{}': {error}", path.display()),
            }
        }
    }

    fn store(&self) -> Store {
        Store::new(&self.0)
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
fn newer_schema_is_reported_even_with_unrecognized_fields() {
    for (contents, expected_version) in [
        ("schema = 2\n", 2),
        ("schema = 2\nfuture = true\n", 2),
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
    store.fail_before_replace = true;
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
    assert!(
        fs::read_to_string(&staged)
            .unwrap()
            .contains("staged update")
    );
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
    assert!(staged.exists());
}

#[test]
fn writes_have_a_stable_header_and_keep_the_immediately_previous_bytes() {
    let home = TestHome::new();
    let store = home.store();
    let registry: Registry = toml::from_str(INITIAL_REGISTRY).unwrap();
    store
        .update(|target| {
            *target = registry.clone();
            Ok::<_, Infallible>(())
        })
        .unwrap();

    let first = fs::read_to_string(home.registry()).unwrap();
    assert!(
        first.starts_with(
            "# registry.toml — managed by troll. Do not edit by hand; use `troll`.\n\n"
        )
    );
    assert!(!home.backup().exists());
    assert_eq!(store.load().unwrap(), registry);

    store.update(no_change).unwrap();
    assert_eq!(fs::read_to_string(home.registry()).unwrap(), first);
    assert_eq!(fs::read_to_string(home.backup()).unwrap(), first);

    store
        .update(|registry| {
            registry.permanent[0].service = "updated service".into();
            Ok::<_, Infallible>(())
        })
        .unwrap();
    assert_ne!(fs::read_to_string(home.registry()).unwrap(), first);
    assert_eq!(fs::read_to_string(home.backup()).unwrap(), first);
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
        Err(UpdateError::Store(StoreError::Invalid {
            path,
            source: ValidationError::Project { entry },
        })) if path == home.registry() && entry.port == 8123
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
    let lock = first.acquire_lock().unwrap();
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
fn missing_home_is_named_and_never_created() {
    let parent = TestHome::new();
    let missing = parent.0.join("missing");
    let store = Store::new(&missing);
    assert!(matches!(
        store.load(),
        Err(StoreError::Io { path, source, .. })
            if path == missing && source.kind() == io::ErrorKind::NotFound
    ));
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
    assert!(!home.registry().exists());
    assert!(!home.backup().exists());
}
