#![cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]

use std::net::{IpAddr, Ipv4Addr, TcpListener, UdpSocket};

use troll_core::{ListenerCheck, ProcessCheck, Protocol};
use troll_probe::{ListenerProbe, SystemProbe};

#[test]
fn live_self_bind_finds_own_tcp_and_udp_sockets_and_pid() {
    let tcp = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind ephemeral TCP loopback");
    let tcp_port = tcp.local_addr().unwrap().port();
    let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).expect("bind ephemeral UDP loopback");
    let udp_port = udp.local_addr().unwrap().port();
    let probe = SystemProbe::new();

    assert!(probe.is_listening(tcp_port).unwrap());
    assert!(probe.is_listening_proto(tcp_port, Protocol::Tcp).unwrap());
    assert!(probe.is_listening_proto(udp_port, Protocol::Udp).unwrap());
    assert!(probe.is_alive(std::process::id()).unwrap());

    let report = probe.report().unwrap();
    let found_tcp = report
        .listeners
        .iter()
        .find(|row| {
            row.port == tcp_port
                && row.protocol == Protocol::Tcp
                && row.addr == IpAddr::V4(Ipv4Addr::LOCALHOST)
        })
        .expect("probe report should include our bound TCP loopback listener");
    assert!(
        found_tcp.owners.iter().any(|o| o.pid == std::process::id()),
        "expected current PID {} in TCP owners {:?}",
        std::process::id(),
        found_tcp.owners
    );

    let found_udp = report
        .listeners
        .iter()
        .find(|row| {
            row.port == udp_port
                && row.protocol == Protocol::Udp
                && row.addr == IpAddr::V4(Ipv4Addr::LOCALHOST)
        })
        .expect("probe report should include our bound UDP loopback socket");
    assert!(
        found_udp.owners.iter().any(|o| o.pid == std::process::id()),
        "expected current PID {} in UDP owners {:?}",
        std::process::id(),
        found_udp.owners
    );

    drop(tcp);
    drop(udp);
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
