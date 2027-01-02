//! Linux reports per-thread masks in procfs. A launcher can leave a stop
//! signal blocked across exec. Installing a handler does not unblock it.
use std::{fs, io};

use super::StopSignal;

pub(super) fn check() -> io::Result<()> {
    // Use the supervisor's real thread independently of the listener probe
    // root. Containers without readable procfs retain the existing behavior.
    match fs::read("/proc/thread-self/status") {
        Ok(status) => check_mask(&status),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::PermissionDenied | io::ErrorKind::NotFound
            ) =>
        {
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn check_mask(status: &[u8]) -> io::Result<()> {
    // Only the mask field is ASCII. An executable name can contain arbitrary bytes.
    let mask = status
        .split(|byte| *byte == b'\n')
        .find_map(|line| line.strip_prefix(b"SigBlk:"))
        .and_then(|field| std::str::from_utf8(field.trim_ascii()).ok())
        .and_then(|hex| u64::from_str_radix(hex, 16).ok())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid SigBlk in /proc/thread-self/status",
            )
        })?;
    for signal in [
        StopSignal::Interrupt,
        StopSignal::Terminate,
        StopSignal::Hangup,
    ] {
        if mask & (1_u64 << (signal.number() - 1)) != 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "the launcher blocked {}. Unblock SIGINT, SIGTERM and SIGHUP before running troll with",
                    signal.name()
                ),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_blocked_stop_signals_but_allow_unrelated_masks() {
        for (hex, name) in [("0001", "SIGHUP"), ("0002", "SIGINT"), ("4000", "SIGTERM")] {
            let status = format!("SigBlk:\t000000000000{hex}\n");
            let err = check_mask(status.as_bytes()).unwrap_err();
            assert!(err.to_string().contains(name));
        }
        check_mask(b"Name:\t\xff\nSigBlk:\t8000000000000004\nSigIgn:\t0000000000004003\n").unwrap();
        assert!(check_mask(b"SigBlk:\tgarbage\n").is_err());
    }
}
