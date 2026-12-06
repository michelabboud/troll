#![cfg(any(target_os = "macos", target_os = "windows"))]

use std::net::{IpAddr, Ipv4Addr, TcpListener};

use troll_core::{ListenerCheck, ProcessCheck};
use troll_probe::{ListenerProbe, SystemProbe};

#[test]
fn live_self_bind_finds_own_socket_and_pid() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind ephemeral loopback");
    let port = listener.local_addr().unwrap().port();
    let probe = SystemProbe::new();

    assert!(probe.is_listening(port).unwrap());
    assert!(probe.is_alive(std::process::id()).unwrap());

    let report = probe.report().unwrap();
    let found = report
        .listeners
        .iter()
        .find(|row| row.port == port && row.addr == IpAddr::V4(Ipv4Addr::LOCALHOST))
        .expect("probe report should include our bound loopback listener");
    assert!(
        found.owners.iter().any(|o| o.pid == std::process::id()),
        "expected current PID {} in owners {:?}",
        std::process::id(),
        found.owners
    );
    drop(listener);
}

#[test]
fn reads_ephemeral_range_and_boot_identity() {
    let probe = SystemProbe::new();
    let ephemeral = probe.ephemeral_range().unwrap();
    assert!(ephemeral.is_some(), "expected OS ephemeral port range");
    let boot = probe.boot_id().unwrap();
    assert!(!boot.is_empty());
    let start = probe.current_process_start_time().unwrap();
    assert_ne!(start, 0);
}
