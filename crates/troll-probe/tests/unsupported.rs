#![cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]

use troll_core::{ListenerCheck, ProcessCheck};
use troll_probe::{LinuxProbe, ListenerProbe};

#[test]
fn reports_unsupported_platform() {
    let probe = LinuxProbe::new();
    let listener_error = "listener probing is not supported on this platform yet";
    assert_eq!(probe.report().unwrap_err().to_string(), listener_error);
    assert_eq!(
        probe.listening_ports().unwrap_err().to_string(),
        listener_error
    );
    assert_eq!(
        probe.is_listening(8080).unwrap_err().to_string(),
        listener_error
    );
    assert_eq!(
        probe.is_alive(1).unwrap_err().to_string(),
        "process probing is not supported on this platform yet"
    );
}
