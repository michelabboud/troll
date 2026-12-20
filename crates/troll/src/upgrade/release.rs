//! Only official, stable GitHub release assets. Extract one regular byte stream
//! into a file we create ourselves, never paths supplied by an archive.
use serde::Deserialize;
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const LATEST: &str = "https://api.github.com/repos/michelabboud/troll/releases/latest";
const DOWNLOAD: &str = "https://github.com/michelabboud/troll/releases/download";

pub(super) fn version(value: &str) -> Result<[u64; 3], String> {
    let mut parts = value.split('.');
    let mut numbers = [0; 3];
    for number in &mut numbers {
        let part = parts.next().unwrap_or("");
        if part.is_empty()
            || !part.bytes().all(|b| b.is_ascii_digit())
            || (part.len() > 1 && part.starts_with('0'))
        {
            return Err("expected a stable numeric major.minor.patch version".into());
        }
        *number = part.parse().map_err(|_| "version component out of range")?;
    }
    if parts.next().is_some() {
        return Err("expected a stable numeric major.minor.patch version".into());
    }
    Ok(numbers)
}

fn download(url: &str, limit: u64, mut output: impl Write) -> Result<(), String> {
    let mut child = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" })
        .args([
            "--disable",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "5",
            "--connect-timeout",
            "10",
            "--max-time",
            "120",
            "--user-agent",
            "Troll-upgrader",
            "--max-filesize",
            &limit.to_string(),
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not launch curl: {e}"))?;
    let bytes = io::copy(
        &mut child.stdout.take().unwrap().take(limit + 1),
        &mut output,
    );
    let result = child.wait().map_err(|e| e.to_string())?;
    if !result.success() {
        return Err(format!("download failed ({result}) for {url}"));
    }
    if bytes.map_err(|e| e.to_string())? > limit {
        return Err("download too large".into());
    }
    Ok(())
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
}
pub(super) fn latest() -> Result<String, String> {
    let mut data = Vec::new();
    download(LATEST, 2 * 1024 * 1024, &mut data)?;
    let info: Release =
        serde_json::from_slice(&data).map_err(|e| format!("invalid release metadata: {e}"))?;
    if info.prerelease || info.draft {
        return Err("latest release must be published and stable".into());
    }
    let tag = info
        .tag_name
        .strip_prefix('v')
        .ok_or("unexpected release tag")?;
    version(tag)?;
    Ok(tag.into())
}

fn expected(manifest: &str, asset: &str) -> Result<String, String> {
    let mut matches = manifest.lines().filter_map(|line| {
        let mut fields = line.split_whitespace();
        let hash = fields.next()?;
        (fields.next()?.trim_start_matches('*') == asset && fields.next().is_none()).then_some(hash)
    });
    let digest = matches.next().ok_or("release checksum missing")?;
    if matches.next().is_some()
        || digest.len() != 64
        || !digest.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("release checksum invalid or ambiguous".into());
    }
    Ok(digest.to_ascii_lowercase())
}

fn checksum(path: &Path) -> Result<String, String> {
    let mut command = if cfg!(windows) {
        let mut cmd = Command::new("certutil.exe");
        cmd.arg("-hashfile").arg(path).arg("SHA256");
        cmd
    } else {
        let mut cmd = if cfg!(target_os = "macos") {
            let mut c = Command::new("shasum");
            c.args(["-a", "256"]);
            c
        } else {
            Command::new("sha256sum")
        };
        cmd.stdin(File::open(path).map_err(|e| e.to_string())?);
        cmd
    };
    let out = command
        .output()
        .map_err(|e| format!("SHA-256 utility unavailable: {e}"))?;
    if !out.status.success() {
        return Err("SHA-256 verification failed".into());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.split_whitespace()
        .find(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| "invalid checksum utility output".into())
}

fn extract(archive: &Path, destination: &Path) -> Result<(), String> {
    let tar = if cfg!(windows) { "tar.exe" } else { "tar" };
    let listing = Command::new(tar)
        .arg("-tf")
        .arg(archive)
        .output()
        .map_err(|e| format!("tar unavailable: {e}"))?;
    let name = if cfg!(windows) { "troll.exe" } else { "troll" };
    let content = String::from_utf8(listing.stdout).map_err(|_| "invalid archive listing")?;
    let names: Vec<_> = content
        .lines()
        .filter(|s| s.strip_prefix("./").unwrap_or(s) == name)
        .collect();
    if !listing.status.success() || names.len() != 1 {
        return Err("expected exactly one Troll executable in the archive".into());
    }
    let file = File::create_new(destination).map_err(|e| e.to_string())?;
    let status = Command::new(tar)
        .arg("-xOf")
        .arg(archive)
        .arg(names[0])
        .stdout(file)
        .status()
        .map_err(|e| e.to_string())?;
    let size = fs::metadata(destination).map_err(|e| e.to_string())?.len();
    if !status.success() || size == 0 || size > 256 * 1024 * 1024 {
        return Err("failed to extract a valid Troll executable".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(destination, fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub(super) fn stage(work: &Path, tag: &str) -> Result<PathBuf, String> {
    version(tag)?;
    let (arch, os) = (env::consts::ARCH, env::consts::OS);
    let ext = match (arch, os) {
        ("x86_64", "windows") => "zip",
        ("x86_64" | "aarch64", "linux" | "macos") => "tar.gz",
        _ => return Err(format!("no official release archive for {arch}-{os}")),
    };
    let name = format!("troll-v{tag}-{arch}-{os}.{ext}");
    let base = format!("{DOWNLOAD}/v{tag}");
    let mut manifest = Vec::new();
    download(&format!("{base}/SHA256SUMS.txt"), 128 * 1024, &mut manifest)?;
    let digest = expected(
        std::str::from_utf8(&manifest).map_err(|_| "invalid checksum manifest")?,
        &name,
    )?;
    let archive = work.join(&name);
    download(
        &format!("{base}/{name}"),
        128 * 1024 * 1024,
        File::create_new(&archive).map_err(|e| e.to_string())?,
    )?;
    if checksum(&archive)? != digest {
        return Err("SHA-256 checksum mismatch".into());
    }
    let staged = work.join(format!("troll{}", env::consts::EXE_SUFFIX));
    extract(&archive, &staged)?;
    Ok(staged)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_versions_are_ordered_numerically() {
        assert!(version("1.10.0").unwrap() > version("1.9.99").unwrap());
        for v in [
            "",
            "1",
            "1.02.3",
            "1.2.3-rc.1",
            "1.0.3/other",
            "+1.0.3",
            "1.0.1.1",
            "1.0.18446744073709551616",
        ] {
            assert!(version(v).is_err(), "{v}");
        }
    }
    #[test]
    fn checksum_is_unique_and_exact() {
        let line = format!("{}  troll.zip\n", "a".repeat(64));
        assert!(expected(&line, "troll.zip").is_ok());
        assert!(expected(&line, "troll").is_err());
        assert!(expected(&line.repeat(2), "troll.zip").is_err());
        assert!(expected("abc troll.zip", "troll.zip").is_err());
    }
}
