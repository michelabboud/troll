//! Passive, display-only metadata from the caller's launchd domain.

use std::collections::HashMap;

use crate::{Owner, OwnerDetails, ServiceInfo};

/// A per-observation snapshot. Never cache PID associations across scans.
#[derive(Default)]
pub struct LaunchdLabels(HashMap<u32, Option<String>>);

impl LaunchdLabels {
    /// Unavailable jobs and unsupported platforms leave the usual identification intact.
    pub fn snapshot() -> Self {
        #[cfg(target_os = "macos")]
        {
            use std::process::{Command, Stdio};

            if let Ok(output) = Command::new("/bin/launchctl")
                .arg("list")
                .stdin(Stdio::null())
                .output()
                && output.status.success()
            {
                return Self::parse(&String::from_utf8_lossy(&output.stdout));
            }
        }
        Self::default()
    }

    #[cfg(any(target_os = "macos", test))]
    fn parse(list: &str) -> Self {
        let mut labels = HashMap::new();
        for line in list.lines() {
            let mut fields = line.split_ascii_whitespace();
            let (Some(pid), Some(status), Some(label), None) =
                (fields.next(), fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let Ok(pid) = pid.parse::<u32>() else {
                continue;
            };
            if pid == 0
                || status.parse::<i32>().is_err()
                || label.len() > 255
                || !label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-:@".contains(&b))
            {
                continue;
            }
            // A PID reported for multiple jobs has no unambiguous label.
            labels
                .entry(pid)
                .and_modify(|job| *job = None)
                .or_insert_with(|| Some(label.to_owned()));
        }
        Self(labels)
    }

    /// Attach visible labels by PID. Only a sole owner can name an unidentified socket.
    pub fn enrich(
        &self,
        owners: &[Owner],
        details: &mut [OwnerDetails],
        service: &mut ServiceInfo,
    ) {
        for (owner, detail) in owners.iter().zip(details) {
            if detail.unit.is_none()
                && let Some(Some(label)) = self.0.get(&owner.pid)
            {
                detail.unit = Some(label.clone());
                if owners.len() == 1 && service.name.is_none() {
                    service.name = Some(label.clone());
                    service.detected_by = "launchd";
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ServiceCategory, identify_service};

    #[test]
    fn accepts_running_jobs_and_skips_inactive_ambiguous_or_invalid_rows() {
        let labels = LaunchdLabels::parse(
            "PID\tStatus\tLabel\n42\t0\thomebrew.mxcl.postgresql@16\n\
             - 0 com.example.inactive\n0 0 invalid\n12 -9 example.job\n12 0 second.job\n\
             13 0 extra field\n14 bad status\n15 0 bad\x1blabel\n16 0\n",
        );
        assert_eq!(labels.0.len(), 2);
        assert_eq!(
            labels.0[&42].as_deref(),
            Some("homebrew.mxcl.postgresql@16")
        );
        assert_eq!(labels.0[&12], None);
    }

    #[test]
    fn labels_only_supply_missing_names_for_unambiguous_listeners() {
        let labels = LaunchdLabels::parse("42 0 example.job\n43 0 second.job");
        let owner = |pid| Owner {
            pid,
            name: None,
            cwd: None,
            exe: None,
            uid: None,
        };
        let mut details = [OwnerDetails::default(), OwnerDetails::default()];
        let mut service = identify_service(45123, &[], &[], None, None, None, false);
        labels.enrich(&[owner(42), owner(43)], &mut details, &mut service);
        assert_eq!(details[0].unit.as_deref(), Some("example.job"));
        assert_eq!(details[1].unit.as_deref(), Some("second.job"));
        assert_eq!(service.name, None);

        let mut single = [OwnerDetails::default()];
        labels.enrich(&[owner(42)], &mut single, &mut service);
        assert_eq!(service.name.as_deref(), Some("example.job"));
        assert_eq!(service.category, ServiceCategory::Unknown);
        assert!(!service.is_web);
        assert_eq!(service.detected_by, "launchd");

        let mut named = identify_service(5432, &[], &[], None, None, None, false);
        let original = named.clone();
        labels.enrich(&[owner(42)], &mut [OwnerDetails::default()], &mut named);
        assert_eq!(named, original);
    }
}
