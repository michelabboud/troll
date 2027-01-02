#![cfg(target_os = "linux")]

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener};
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use troll_core::{ListenerCheck, ProcessCheck};
use troll_probe::{LinuxProbe, ListenerProbe, Owner};

mod support;
use support::Fixture;

const HEADER: &str = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n";
const TCP6_HEADER: &str = "  sl  local_address                         remote_address                        st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n";
const IPV4_LISTENER: &str = if cfg!(target_endian = "big") {
    "0: 7F000001:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000 1001 0 4294967298 1 0"
} else {
    "0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000 1001 0 4294967298 1 0"
};
const IPV4_OTHER_SOCKET: &str =
    "1: 00000000:1F91 00000000:0000 0A 00000000:00000000 00:00000000 00000000 1002 0 13 1 0";
const INODE_LINK: &str = "socket:[4294967298]";
const STAT_WORKER: &[u8] =
    b"7 (worker ) (\xff name) S 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 500 23\n";
const STAT_OTHER: &[u8] = b"42 (other) S 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 600 23\n";
const EAFNOSUPPORT_LINUX: i32 = 97;
const EAFNOSUPPORT_MIPS: i32 = 124;
static LIVE_SOCKETS: Mutex<()> = Mutex::new(());

fn proc_fixture() -> (Fixture, LinuxProbe) {
    let fixture = Fixture::new();
    fs::create_dir(fixture.path().join("net")).unwrap();
    let probe = LinuxProbe::with_proc_root(fixture.path());
    (fixture, probe)
}

fn write_tcp(fixture: &Fixture, table: &str, rows: &[&str]) {
    let header = if table == "tcp6" { TCP6_HEADER } else { HEADER };
    let mut contents = String::from(header);
    for row in rows {
        contents.push_str(row);
        contents.push('\n');
    }
    fs::write(fixture.path().join("net").join(table), contents).unwrap();
}

fn process_fds(fixture: &Fixture, pid: u32, stat: Option<&[u8]>) -> PathBuf {
    let process = fixture.path().join(pid.to_string());
    let fds = process.join("fd");
    fs::create_dir_all(&fds).unwrap();
    if let Some(stat) = stat {
        fs::write(process.join("stat"), stat).unwrap();
    }
    fds
}

#[test]
fn parses_ipv4_and_ipv6_and_counts_malformed_rows() {
    let (fixture, probe) = proc_fixture();
    write_tcp(
        &fixture,
        "tcp",
        &[
            IPV4_LISTENER,
            "1: 0100007F:0016 0100007F:12F4 01 00000000:00000000 00:00000000 00000000 7 0 12",
            "2: 0100007F:0017 00000000:0000 0A 0:0 00:0 0 7 0 bad-inode",
            "3: broken",
        ],
    );
    let (loopback, mapped, multiword) = if cfg!(target_endian = "big") {
        (
            "00000000000000000000000000000001",
            "00000000000000000000FFFF7F000001",
            "20010DB8123456789ABCDEF001020304",
        )
    } else {
        (
            "00000000000000000000000001000000",
            "0000000000000000FFFF00000100007F",
            "B80D012078563412F0DEBC9A04030201",
        )
    };
    write_tcp(
        &fixture,
        "tcp6",
        &[
            "0: 00000000000000000000000000000000:1F90 00000000000000000000000000000000:0000 0A 0:0 00:0 0 8 0 16",
            &format!(
                "1: {loopback}:01BB 00000000000000000000000000000000:0000 0A 0:0 00:0 0 9 0 17"
            ),
            &format!(
                "2: {mapped}:1F92 00000000000000000000000000000000:0000 0A 0:0 00:0 0 10 0 18"
            ),
            &format!(
                "3: {multiword}:1F93 00000000000000000000000000000000:0000 0A 0:0 00:0 0 11 0 19"
            ),
            "4: F0000000:1F94 00000000000000000000000000000000:0000 0A 0:0 00:0 0 12 0 20",
        ],
    );
    let tcp6 = fixture.path().join("net/tcp6");
    let mut bytes = fs::read(&tcp6).unwrap();
    bytes.extend_from_slice(b"5: \xff\n");
    fs::write(tcp6, bytes).unwrap();

    let report = probe.report().unwrap();
    assert_eq!(report.skipped_rows, 4);
    assert_eq!(report.unreadable_rows, 2);
    assert_eq!(report.unparsed_listening_ports, [23, 8084]);
    assert!(
        report
            .listeners
            .iter()
            .all(|socket| socket.owners.is_empty())
    );
    let sockets: Vec<_> = report
        .listeners
        .iter()
        .map(|socket| (socket.addr, socket.port, socket.inode, socket.uid))
        .collect();
    assert_eq!(
        sockets,
        [
            (IpAddr::V4(Ipv4Addr::LOCALHOST), 8080, 4294967298, 1001),
            (IpAddr::V6(Ipv6Addr::UNSPECIFIED), 8080, 16, 8),
            (IpAddr::V6(Ipv6Addr::LOCALHOST), 443, 17, 9),
            (
                IpAddr::V6(Ipv4Addr::LOCALHOST.to_ipv6_mapped()),
                8082,
                18,
                10,
            ),
            (
                "2001:db8:1234:5678:9abc:def0:102:304".parse().unwrap(),
                8083,
                19,
                11
            ),
        ]
    );
    assert!(probe.is_listening(443).unwrap());
    assert!(probe.is_listening(22).is_err());
    assert!(probe.is_listening(23).unwrap());
}

#[test]
fn recovers_and_deduplicates_unparsed_listening_ports() {
    let (fixture, probe) = proc_fixture();
    let tcp = fixture.path().join("net/tcp");
    let mut rows = HEADER.as_bytes().to_vec();
    rows.extend_from_slice(b"0: \xff:1F90 00000000:0000 0A\n1: 00000000:0017 00000000:0000 0A\n");
    fs::write(tcp, rows).unwrap();
    write_tcp(
        &fixture,
        "tcp6",
        &[
            "0: broken:1F90 0:0 0A",
            "1: 00000000000000000000000000000000:1F91 0:0 0A 0:0 00:0 0 8 0 16",
        ],
    );

    let report = ListenerProbe::report(&probe).unwrap();
    assert_eq!(report.skipped_rows, 3);
    assert_eq!(report.unreadable_rows, 0);
    assert_eq!(report.listeners.len(), 1);
    assert_eq!(report.unparsed_listening_ports, [23, 8080]);
    assert!(probe.is_listening(8080).unwrap());
    assert!(!probe.is_listening(8082).unwrap());
    assert_eq!(
        probe.listening_ports().unwrap(),
        HashSet::from([23, 8080, 8081])
    );
}

#[test]
fn unreadable_rows_make_absence_uncertain() {
    let (fixture, probe) = proc_fixture();
    write_tcp(
        &fixture,
        "tcp",
        &["0: 00000000:XYZ 0:0 0A", "1: 00000000:1F90 0:0 ZZ"],
    );

    let err = probe.is_listening(8080).unwrap_err().to_string();
    assert!(err.contains("scan was incomplete (2 unreadable rows)"));
}

#[test]
fn unreadable_row_does_not_override_a_parsed_listener() {
    let (fixture, probe) = proc_fixture();
    write_tcp(&fixture, "tcp", &["0: broken"]);
    write_tcp(
        &fixture,
        "tcp6",
        &["0: 00000000000000000000000000000000:1F90 0:0 0A 0:0 00:0 0 8 0 16"],
    );

    assert!(probe.is_listening(8080).unwrap());
    assert_eq!(
        probe.listening_ports().unwrap_err(),
        probe.is_listening(8081).unwrap_err()
    );
}

#[test]
fn malformed_non_listen_row_with_readable_port_and_state_keeps_absence_certain() {
    let (fixture, probe) = proc_fixture();
    write_tcp(&fixture, "tcp", &["0: 00000000:1F90 0:0 01"]);

    let report = probe.report().unwrap();
    assert_eq!(report.skipped_rows, 1);
    assert_eq!(report.unreadable_rows, 0);
    assert!(report.unparsed_listening_ports.is_empty());
    assert!(!probe.is_listening(8080).unwrap());
    assert!(probe.listening_ports().unwrap().is_empty());
}

#[test]
fn missing_tcp6_is_empty() {
    let (fixture, probe) = proc_fixture();
    write_tcp(&fixture, "tcp", &[IPV4_LISTENER]);
    assert_eq!(probe.report().unwrap().listeners.len(), 1);
    assert!(probe.is_listening(8080).unwrap());
}

#[test]
fn missing_tcp_is_an_error() {
    let (fixture, probe) = proc_fixture();
    write_tcp(&fixture, "tcp6", &[]);
    assert!(probe.report().unwrap_err().to_string().contains("net/tcp"));
    assert!(probe.is_listening(8080).is_err());
}

#[test]
fn tcp_read_errors_are_reported() {
    let (fixture, probe) = proc_fixture();
    fs::create_dir(fixture.path().join("net/tcp")).unwrap();
    assert!(probe.report().is_err());
    assert!(probe.is_listening(8080).is_err());
}

#[test]
fn tcp6_read_errors_are_reported() {
    let (fixture, probe) = proc_fixture();
    write_tcp(&fixture, "tcp", &[IPV4_LISTENER]);
    fs::create_dir(fixture.path().join("net/tcp6")).unwrap();
    assert!(probe.report().unwrap_err().to_string().contains("net/tcp6"));
    assert!(probe.is_listening(8080).is_err());
    assert!(probe.listening_ports().is_err());
}

#[test]
fn kernel_ipv4_and_ipv6_header_only_tables_are_empty() {
    let (fixture, probe) = proc_fixture();
    write_tcp(&fixture, "tcp", &[]);
    write_tcp(&fixture, "tcp6", &[]);
    let report = probe.report().unwrap();
    assert_eq!(report.skipped_rows, 0);
    assert!(report.listeners.is_empty());
    assert!(!probe.is_listening(8080).unwrap());
}

#[test]
fn malformed_tcp_headers_are_errors_for_scans_and_port_checks() {
    let (fixture, probe) = proc_fixture();
    for (table, contents) in [
        ("net/tcp", "".to_owned()),
        ("net/tcp", format!("{IPV4_LISTENER}\n")),
        ("net/tcp", "  sl  local_address".to_owned()),
        ("net/tcp", "  sl  local_address\n".to_owned()),
        (
            "net/tcp",
            "  sl  local_address rem_address st tx_queue rx_queue tr tm->when retrnsmt uid\n"
                .to_owned(),
        ),
        (
            "net/tcp",
            "  sl  rem_address local_address inode\n".to_owned(),
        ),
        ("net/tcp", "  sl  local_address inode timeout\n".to_owned()),
        ("net/tcp", HEADER.trim_end_matches('\n').to_owned()),
        ("net/tcp", "sl local_address inode\n".to_owned()),
        ("net/tcp", TCP6_HEADER.to_owned()),
        ("net/tcp6", "  sl  local_addr".to_owned()),
        ("net/tcp6", TCP6_HEADER.trim_end_matches('\n').to_owned()),
        ("net/tcp6", HEADER.to_owned()),
    ] {
        if table == "net/tcp6" {
            write_tcp(&fixture, "tcp", &[IPV4_LISTENER]);
        }
        fs::write(fixture.path().join(table), &contents).unwrap();
        for error in [
            probe.report().unwrap_err(),
            probe.is_listening(8080).unwrap_err(),
            probe.listening_ports().unwrap_err(),
        ] {
            let message = error.to_string();
            assert!(
                message.contains(table) && message.contains("header"),
                "{message}"
            );
        }
    }
}

#[cfg(unix)]
fn runs_as_root() -> bool {
    fs::metadata("/proc/self").unwrap().uid() == 0
}

#[cfg(unix)]
#[test]
fn port_check_does_not_list_proc_root() {
    if runs_as_root() {
        eprintln!("skipping permission assertion as root");
        return;
    }
    let (fixture, probe) = proc_fixture();
    write_tcp(&fixture, "tcp", &[IPV4_LISTENER]);
    let original = fs::metadata(fixture.path()).unwrap().permissions();
    fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o111)).unwrap();
    let snapshot = probe.report();
    let listening = probe.is_listening(8080);
    let ports = probe.listening_ports();
    fs::set_permissions(fixture.path(), original).unwrap();

    assert!(snapshot.is_err());
    assert!(listening.unwrap());
    assert_eq!(ports.unwrap(), HashSet::from([8080]));
}

#[test]
fn reports_shared_socket_owners_in_pid_order() {
    let (fixture, probe) = proc_fixture();
    write_tcp(&fixture, "tcp", &[IPV4_LISTENER, IPV4_OTHER_SOCKET]);
    let later = process_fds(&fixture, 42, Some(STAT_OTHER));
    symlink(INODE_LINK, later.join("5")).unwrap();
    let earlier = process_fds(&fixture, 7, Some(STAT_WORKER));
    symlink(INODE_LINK, earlier.join("10")).unwrap();
    symlink(INODE_LINK, earlier.join("11")).unwrap();
    symlink("socket:[+13]", earlier.join("12")).unwrap();
    symlink("socket:[99]", earlier.join("13")).unwrap();
    symlink("pipe:[13]", earlier.join("14")).unwrap();
    fs::write(fixture.path().join("7/comm"), "worker name\n").unwrap();
    symlink("/opt/worker/bin", fixture.path().join("7/exe")).unwrap();
    symlink("/opt/worker", fixture.path().join("7/cwd")).unwrap();
    let uid = |pid: &str| fs::metadata(fixture.path().join(pid)).unwrap().uid();

    let sockets = probe.report().unwrap().listeners;
    assert_eq!(
        sockets[0].owners,
        [
            Owner {
                pid: 7,
                name: Some("worker name".into()),
                exe: Some("/opt/worker/bin".into()),
                cwd: Some("/opt/worker".into()),
                uid: Some(uid("7")),
            },
            Owner {
                pid: 42,
                name: None,
                exe: None,
                cwd: None,
                uid: Some(uid("42")),
            },
        ]
    );
    assert!(sockets[1].owners.is_empty());
}

#[cfg(unix)]
#[test]
fn skips_unreadable_fd_directory_and_keeps_other_owners() {
    if runs_as_root() {
        eprintln!("skipping permission assertion as root");
        return;
    }
    let (fixture, probe) = proc_fixture();
    write_tcp(&fixture, "tcp", &[IPV4_LISTENER, IPV4_OTHER_SOCKET]);
    let hidden = process_fds(&fixture, 7, Some(STAT_WORKER));
    symlink(INODE_LINK, hidden.join("10")).unwrap();
    symlink("socket:[13]", hidden.join("11")).unwrap();
    symlink(
        INODE_LINK,
        process_fds(&fixture, 42, Some(STAT_OTHER)).join("10"),
    )
    .unwrap();
    let original = fs::metadata(&hidden).unwrap().permissions();
    fs::set_permissions(&hidden, fs::Permissions::from_mode(0o000)).unwrap();
    let snapshot = probe.report();
    fs::set_permissions(&hidden, original).unwrap();

    let sockets = snapshot.unwrap().listeners;
    assert_eq!(sockets[0].owners.len(), 1);
    assert_eq!(sockets[0].owners[0].pid, 42);
    assert!(sockets[1].owners.is_empty());
}

#[test]
fn skips_pid_that_vanished_before_opening_fds() {
    let (fixture, probe) = proc_fixture();
    write_tcp(&fixture, "tcp", &[IPV4_LISTENER]);
    // Leave an enumerable PID with its target gone, as in a procfs race.
    symlink("exited-process", fixture.path().join("7")).unwrap();
    let sockets = probe.report().unwrap().listeners;
    assert_eq!(sockets.len(), 1);
    assert!(sockets[0].owners.is_empty());
}

#[test]
fn skips_socket_owners_with_invalid_or_missing_start_time() {
    let (fixture, probe) = proc_fixture();
    write_tcp(&fixture, "tcp", &[IPV4_LISTENER]);
    let short_stat = b"8 (short) S 1 0\n";
    let invalid_start_time =
        b"9 (invalid) S 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 bad 23\n";
    for (pid, stat) in [
        (7, Some(STAT_WORKER)),
        (8, Some(short_stat.as_slice())),
        (9, Some(invalid_start_time.as_slice())),
        (10, None),
        (11, None),
    ] {
        symlink(INODE_LINK, process_fds(&fixture, pid, stat).join("5")).unwrap();
    }
    fs::create_dir(fixture.path().join("11/stat")).unwrap();

    let sockets = probe.report().unwrap().listeners;
    assert_eq!(sockets.len(), 1);
    let owners = &sockets[0].owners;
    assert_eq!(owners.len(), 1);
    assert_eq!(owners[0].pid, 7);
}

#[test]
fn process_liveness_handles_running_and_zombie_states() {
    let (fixture, probe) = proc_fixture();
    for (pid, stat) in [
        (7, b"7 (worker ) \xff name) S 1 0\n".as_slice()),
        (8, b"8 (zombie) Z 1 0\n"),
    ] {
        let pid_path = fixture.path().join(pid.to_string());
        fs::create_dir(&pid_path).unwrap();
        fs::write(pid_path.join("stat"), stat).unwrap();
    }
    assert!(probe.is_alive(7).unwrap());
    fs::write(fixture.path().join("8/status"), "Threads:\t1\n").unwrap();
    let error = probe.is_alive(8).unwrap_err().to_string();
    assert!(error.contains("8/task"), "{error}");
}

#[test]
fn process_start_time_excludes_dead_process_groups() {
    let (fixture, probe) = proc_fixture();
    process_fds(&fixture, 7, Some(STAT_WORKER));
    assert_eq!(probe.process_start_time(7).unwrap(), Some(500));

    let mut stat = STAT_WORKER.to_vec();
    let state = stat.iter().rposition(|&byte| byte == b')').unwrap() + 2;
    stat[state] = b'Z';
    fs::write(fixture.path().join("7/stat"), stat).unwrap();
    write_task_stat(&fixture, 7, 'Z');
    fs::write(fixture.path().join("7/status"), "Threads:\t1\n").unwrap();
    assert_eq!(probe.process_start_time(7).unwrap(), None);

    write_task_stat(&fixture, 8, 'R');
    fs::write(fixture.path().join("7/status"), "Threads:\t2\n").unwrap();
    assert_eq!(probe.process_start_time(7).unwrap(), Some(500));
}

#[test]
fn reads_and_trims_boot_id_from_proc_root() {
    let (fixture, probe) = proc_fixture();
    let path = fixture.path().join("sys/kernel/random/boot_id");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let id = "bc1e97f4-08a6-451a-b68f-2c428cdbfb80";
    fs::write(path, format!(" \t{id}\n")).unwrap();

    assert_eq!(probe.boot_id().unwrap(), id);
}

#[test]
fn boot_id_read_failure_names_proc_path() {
    let (fixture, probe) = proc_fixture();
    let path = fixture.path().join("sys/kernel/random/boot_id");
    fs::create_dir_all(&path).unwrap();

    let error = probe.boot_id().unwrap_err().to_string();
    assert!(error.contains(path.to_str().unwrap()), "{error}");
}

#[test]
fn malformed_boot_ids_are_path_qualified_errors() {
    let (fixture, probe) = proc_fixture();
    let path = fixture.path().join("sys/kernel/random/boot_id");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for id in [
        "",
        "BC1E97F4-08A6-451A-B68F-2C428CDBFB80",
        "bc1e97f-408a6-451a-b68f-2c428cdbfb80",
        "bc1e97f4-08a6-451a-b68f-2c428cdbfb8g",
    ] {
        fs::write(&path, id).unwrap();
        let error = probe.boot_id().unwrap_err().to_string();
        assert!(error.contains(path.to_str().unwrap()), "{id:?}: {error}");
    }
}

fn write_task_stat(fixture: &Fixture, tid: u32, state: char) {
    let task = fixture.path().join("7/task").join(tid.to_string());
    fs::create_dir_all(&task).unwrap();
    fs::write(task.join("stat"), format!("{tid} (worker) {state} 1 0\n")).unwrap();
}

#[test]
fn exited_leader_with_one_thread_uses_task_state() {
    let (fixture, probe) = proc_fixture();
    process_fds(&fixture, 7, Some(b"7 (leader) X 1 0\n"));
    write_task_stat(&fixture, 7, 'X');
    fs::write(fixture.path().join("7/status"), "Threads:\t1\n").unwrap();

    assert!(probe.is_alive(7).is_err());
    write_task_stat(&fixture, 7, 'R');
    assert!(probe.is_alive(7).unwrap());
}

#[test]
fn exited_leader_with_two_threads_is_alive() {
    let (fixture, probe) = proc_fixture();
    process_fds(&fixture, 7, Some(b"7 (leader) X 1 0\n"));
    fs::write(fixture.path().join("7/status"), "Threads:\t2\n").unwrap();

    assert!(probe.is_alive(7).unwrap());
}

#[test]
fn zombie_leader_with_running_thread_is_alive() {
    let (fixture, probe) = proc_fixture();
    process_fds(&fixture, 7, Some(b"7 (leader) Z 1 0\n"));
    write_task_stat(&fixture, 7, 'Z');
    write_task_stat(&fixture, 8, 'R');

    assert!(probe.is_alive(7).unwrap());
}

#[test]
fn zombie_leader_with_one_thread_and_empty_task_directory_is_unknown() {
    let (fixture, probe) = proc_fixture();
    process_fds(&fixture, 7, Some(b"7 (leader) Z 1 0\n"));
    fs::write(fixture.path().join("7/status"), "Threads:\t1\n").unwrap();
    fs::create_dir(fixture.path().join("7/task")).unwrap();

    let error = probe.is_alive(7).unwrap_err().to_string();
    assert!(error.contains("7/task"), "{error}");
}

#[test]
fn zombie_leader_with_one_thread_and_only_itself_is_dead() {
    let (fixture, probe) = proc_fixture();
    process_fds(&fixture, 7, Some(b"7 (leader) Z 1 0\n"));
    write_task_stat(&fixture, 7, 'Z');
    fs::write(
        fixture.path().join("7/status"),
        b"Name:\t\xff\nThreads:\t1\n",
    )
    .unwrap();

    assert!(!probe.is_alive(7).unwrap());
}

#[test]
fn zombie_with_an_inconsistent_dead_task_walk_is_unknown() {
    for include_leader in [false, true] {
        let (fixture, probe) = proc_fixture();
        process_fds(&fixture, 7, Some(b"7 (leader) Z 1 0\n"));
        fs::write(fixture.path().join("7/status"), "Threads:\t1\n").unwrap();
        if include_leader {
            write_task_stat(&fixture, 7, 'Z');
        }
        write_task_stat(&fixture, 8, 'Z');
        assert!(
            probe
                .is_alive(7)
                .unwrap_err()
                .to_string()
                .contains("unstable task membership")
        );
    }
}

#[test]
fn zombie_leader_with_multiple_threads_and_unreadable_tasks_is_alive() {
    let (fixture, probe) = proc_fixture();
    process_fds(&fixture, 7, Some(b"7 (leader) Z 1 0\n"));
    fs::write(fixture.path().join("7/status"), "Threads:\t3\n").unwrap();
    fs::write(fixture.path().join("7/task"), "not a directory").unwrap();

    assert!(probe.is_alive(7).unwrap());
}

#[test]
fn zombie_leader_without_valid_thread_count_or_running_tasks_is_unknown() {
    let (fixture, probe) = proc_fixture();
    process_fds(&fixture, 7, Some(b"7 (leader) Z 1 0\n"));
    write_task_stat(&fixture, 7, 'Z');

    let status = fixture.path().join("7/status");
    let error = probe.is_alive(7).unwrap_err().to_string();
    assert!(error.contains("7/status"), "{error}");
    for contents in [
        "Name:\tleader\n",
        "Threads:\t0\n",
        "Threads:\tbogus\n",
        "Threads:\t1\nThreads:\t3\n",
    ] {
        fs::write(&status, contents).unwrap();
        let error = probe.is_alive(7).unwrap_err().to_string();
        assert!(error.contains("Threads count"), "{error}");
    }
}

#[test]
fn unreadable_task_state_keeps_zombie_leader_liveness_uncertain() {
    let (fixture, probe) = proc_fixture();
    process_fds(&fixture, 7, Some(b"7 (leader) Z 1 0\n"));
    write_task_stat(&fixture, 7, 'Z');
    fs::write(fixture.path().join("7/status"), "Threads:\t1\n").unwrap();

    fs::create_dir(fixture.path().join("7/task/8")).unwrap();
    let err = probe.is_alive(7).unwrap_err().to_string();
    assert!(err.contains("missing task state"));

    fs::create_dir_all(fixture.path().join("7/task/8/stat")).unwrap();

    let err = probe.is_alive(7).unwrap_err().to_string();
    assert!(err.contains("7/task/8/stat"));
    write_task_stat(&fixture, 9, 'S');
    assert!(probe.is_alive(7).unwrap());
}

fn write_mountinfo(root: &Path, mountinfo: &str) {
    fs::create_dir_all(root.join("self")).unwrap();
    fs::write(root.join("self/mountinfo"), mountinfo).unwrap();
}

#[test]
fn missing_pid_is_unknown_under_hidepid() {
    let fixture = Fixture::new();
    let root = fixture.path().join("proc root");
    let probe = LinuxProbe::with_proc_root(&root);
    let mount_point = root.to_str().unwrap().replace(' ', "\\040");
    for hidepid in ["2", "invisible"] {
        write_mountinfo(
            &root,
            &format!(
                "25 20 0:23 / {mount_point} rw,nosuid shared:3 - proc proc rw,hidepid={hidepid}\n"
            ),
        );

        let err = probe.is_alive(7).unwrap_err().to_string();
        assert!(err.contains("process not visible under hidepid"));
        let err = probe.process_start_time(7).unwrap_err().to_string();
        assert!(err.contains("process not visible under hidepid"));
    }
}

#[test]
fn missing_pid_is_dead_without_hidepid_on_the_proc_mount() {
    let (fixture, probe) = proc_fixture();
    let root = fixture.path();
    for options in ["rw", "rw,hidepid=0", "rw,hidepid=off"] {
        write_mountinfo(
            root,
            &format!(
                "24 20 0:22 / /another/proc rw - proc proc rw,hidepid=2\n25 20 0:23 / {} rw - proc proc {options}\n",
                root.display()
            ),
        );

        assert!(!probe.is_alive(7).unwrap());
        assert_eq!(probe.process_start_time(7).unwrap(), None);
    }
}

#[test]
fn missing_pid_is_unknown_when_mountinfo_cannot_be_read() {
    let (fixture, probe) = proc_fixture();
    fs::create_dir_all(fixture.path().join("self/mountinfo")).unwrap();

    let error = probe.is_alive(7).unwrap_err().to_string();
    assert!(error.contains("mountinfo"), "{error}");
}

#[test]
fn missing_pid_is_unknown_without_a_matching_proc_mount_record() {
    let (fixture, probe) = proc_fixture();
    write_mountinfo(
        fixture.path(),
        "25 20 0:23 / /another/proc rw - proc proc rw\n",
    );

    let error = probe.is_alive(7).unwrap_err().to_string();
    assert!(error.contains("mountinfo"), "{error}");
}

#[test]
fn proc_mount_path_with_literal_carriage_return_matches() {
    let fixture = Fixture::new();
    let root = fixture.path().join("proc\rroot");
    let probe = LinuxProbe::with_proc_root(&root);
    write_mountinfo(
        &root,
        &format!("25 20 0:23 / {} rw - proc proc rw\n", root.display()),
    );

    assert!(!probe.is_alive(7).unwrap());
}

#[test]
fn reports_current_process_alive() {
    let probe = LinuxProbe::new();
    let pid = std::process::id();
    assert!(probe.is_alive(pid).unwrap());
    assert_eq!(
        probe.process_start_time(pid).unwrap(),
        Some(probe.current_process_start_time().unwrap())
    );
}

#[test]
fn process_stat_malformed_is_an_error() {
    let (fixture, probe) = proc_fixture();
    let pid_path = fixture.path().join("7");
    fs::create_dir(&pid_path).unwrap();
    fs::write(pid_path.join("stat"), "7 (bad) \n").unwrap();
    let error = probe.is_alive(7).unwrap_err();
    assert!(error.to_string().contains("malformed process state"));
}

#[test]
fn missing_or_invalid_start_time_is_a_probe_error() {
    let (fixture, probe) = proc_fixture();
    process_fds(&fixture, 7, None);
    let path = fixture.path().join("7/stat");
    for stat in [
        "7 (worker) S 1 0\n",
        "7 (worker) S 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 invalid 23\n",
    ] {
        fs::write(&path, stat).unwrap();
        let error = probe.process_start_time(7).unwrap_err().to_string();
        assert!(error.contains("malformed process start time"), "{error}");
        assert!(error.contains(path.to_str().unwrap()), "{error}");
    }
}

#[test]
fn process_stat_read_failure_is_an_error() {
    let (fixture, probe) = proc_fixture();
    fs::create_dir_all(fixture.path().join("7/stat")).unwrap();
    let error = probe.is_alive(7).unwrap_err();
    assert!(error.to_string().contains("7/stat"));
    let error = probe.process_start_time(7).unwrap_err();
    assert!(error.to_string().contains("7/stat"));
}

#[cfg(unix)]
#[test]
fn process_stat_permission_denied_is_an_error() {
    if runs_as_root() {
        eprintln!("skipping permission assertion as root");
        return;
    }
    let (fixture, probe) = proc_fixture();
    fs::create_dir(fixture.path().join("7")).unwrap();
    let stat = fixture.path().join("7/stat");
    fs::write(&stat, "7 (worker) S 1 0\n").unwrap();
    let original = fs::metadata(&stat).unwrap().permissions();
    fs::set_permissions(&stat, fs::Permissions::from_mode(0o000)).unwrap();
    let alive = probe.is_alive(7);
    fs::set_permissions(stat, original).unwrap();

    assert!(alive.is_err());
}

#[test]
fn live_ipv4_self_bind() {
    let _guard = LIVE_SOCKETS.lock().unwrap_or_else(|err| err.into_inner());
    let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    assert_own_listener(socket);
}

#[test]
fn live_ipv4_self_bind_repeated() {
    let _guard = LIVE_SOCKETS.lock().unwrap_or_else(|err| err.into_inner());
    let probe = LinuxProbe::new();
    // Keep the full stress run on fast hosts. Always sample independent
    // sockets even on hosts with a large process table.
    const MIN_SCANS: usize = 20;
    const BUDGET: std::time::Duration = std::time::Duration::from_secs(15);
    let started = std::time::Instant::now();
    for scan in 0..200 {
        if scan >= MIN_SCANS && started.elapsed() >= BUDGET {
            break;
        }
        let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        assert_self_owner(&probe, socket.local_addr().unwrap());
    }
}

#[test]
fn live_ipv6_self_bind() {
    let _guard = LIVE_SOCKETS.lock().unwrap_or_else(|err| err.into_inner());
    let socket = match TcpListener::bind((Ipv6Addr::LOCALHOST, 0)) {
        Ok(socket) => socket,
        Err(err)
            if matches!(
                err.kind(),
                ErrorKind::AddrNotAvailable | ErrorKind::Unsupported
            ) || matches!(
                err.raw_os_error(),
                Some(EAFNOSUPPORT_LINUX | EAFNOSUPPORT_MIPS)
            ) =>
        {
            // EAFNOSUPPORT is 97 on most Linux architectures and 124 on MIPS.
            eprintln!("IPv6 loopback unavailable: {err}");
            return;
        }
        Err(err) => panic!("bind IPv6 loopback: {err}"),
    };
    assert_own_listener(socket);
}

fn assert_own_listener(socket: TcpListener) {
    let probe = LinuxProbe::new();
    let address = socket.local_addr().unwrap();
    assert_self_owner(&probe, address);
    assert!(probe.is_listening(address.port()).unwrap());
    assert!(probe.is_alive(std::process::id()).unwrap());

    drop(socket);
    assert!(!probe.is_listening(address.port()).unwrap());
}

fn assert_self_owner(probe: &LinuxProbe, address: SocketAddr) {
    let pid = std::process::id();
    let listeners = probe.report().unwrap().listeners;
    let owner = listeners
        .iter()
        .filter(|listener| listener.port == address.port() && listener.addr == address.ip())
        .flat_map(|listener| &listener.owners)
        .find(|owner| owner.pid == pid)
        .unwrap_or_else(|| panic!("process {pid} should own the listener on {address}"));
    assert!(owner.name.is_some());
    assert!(owner.exe.is_some());
}

#[test]
fn foreign_namespaces_are_deduplicated_and_excluded_from_host_allocations() {
    let (fixture, probe) = proc_fixture();
    let root = fixture.path();
    write_tcp(&fixture, "tcp", &[]);
    fs::create_dir_all(root.join("self/ns")).unwrap();
    fs::write(root.join("self/ns/net"), "").unwrap();
    for pid in [7, 8, 9, 10] {
        let dir = root.join(pid.to_string());
        let fds = process_fds(&fixture, pid, Some(STAT_WORKER));
        fs::create_dir_all(dir.join("ns")).unwrap();
        match pid {
            7 => {
                fs::write(dir.join("ns/net"), "").unwrap();
                symlink(INODE_LINK, fds.join("4")).unwrap();
            }
            8 => fs::hard_link(root.join("7/ns/net"), dir.join("ns/net")).unwrap(),
            9 => fs::hard_link(root.join("self/ns/net"), dir.join("ns/net")).unwrap(),
            10 => fs::write(dir.join("ns/net"), "").unwrap(),
            _ => unreachable!(),
        }
        if pid != 10 {
            fs::create_dir(dir.join("net")).unwrap();
            fs::write(dir.join("net/tcp"), format!("{HEADER}{IPV4_LISTENER}\n")).unwrap();
        }
    }
    fs::create_dir(root.join("11")).unwrap();
    let scan = probe.network_namespaces().unwrap();
    assert_eq!(scan.unreadable_processes, 1);
    assert_eq!(scan.unreadable_namespaces, 1);
    assert_eq!(scan.namespaces.len(), 1);
    let ns = &scan.namespaces[0];
    assert_eq!(ns.id, fs::metadata(root.join("7/ns/net")).unwrap().ino());
    assert_eq!(ns.report.listeners.len(), 1);
    let socket = &ns.report.listeners[0];
    assert_eq!(socket.port, 8080);
    assert_eq!(socket.owners[0].pid, 7);
    assert!(probe.report().unwrap().listeners.is_empty());
    assert!(!probe.is_listening(8080).unwrap());
    assert!(probe.listening_ports().unwrap().is_empty());
}
