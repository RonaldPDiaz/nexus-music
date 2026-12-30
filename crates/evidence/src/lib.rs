use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Serialize)]
pub struct Metadata {
    pub date_utc: String,
    pub os: String,
    pub os_version: String,
    pub rust_version: String,
    pub cpal_version: String,
    pub midir_version: String,
    pub executable_name: String,
    pub executable_sha256: String,
    pub repository_commit: String,
}

pub fn utc_date() -> String {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86400;
    let z = days as i64 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn metadata() -> Metadata {
    let exe = std::env::current_exe().unwrap_or_default();
    let hash = Command::new("certutil")
        .args(["-hashfile", exe.to_string_lossy().as_ref(), "SHA256"])
        .output()
        .ok()
        .filter(|x| x.status.success())
        .and_then(|x| {
            String::from_utf8_lossy(&x.stdout)
                .lines()
                .map(str::trim)
                .find(|line| line.len() == 64 && line.bytes().all(|b| b.is_ascii_hexdigit()))
                .map(str::to_ascii_lowercase)
        })
        .unwrap_or_else(|| "no disponible".into());
    let rust = Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .map(|x| String::from_utf8_lossy(&x.stdout).trim().to_owned())
        .unwrap_or_else(|| "desconocido".into());
    let commit = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|x| x.status.success())
        .map(|x| String::from_utf8_lossy(&x.stdout).trim().to_owned())
        .unwrap_or_else(|| "desconocido".into());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let seconds = now % 86400;
    Metadata {
        date_utc: format!(
            "{}T{:02}:{:02}:{:02}Z",
            utc_date(),
            seconds / 3600,
            (seconds / 60) % 60,
            seconds % 60
        ),
        os: std::env::consts::OS.into(),
        os_version: os_version(),
        rust_version: rust,
        cpal_version: "0.18.2".into(),
        midir_version: "0.11.2".into(),
        executable_name: exe
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        executable_sha256: hash,
        repository_commit: commit,
    }
}

fn os_version() -> String {
    #[cfg(windows)]
    {
        return Command::new("cmd")
            .args(["/C", "ver"])
            .output()
            .ok()
            .map(|x| String::from_utf8_lossy(&x.stdout).trim().into())
            .unwrap_or_else(|| "desconocido".into());
    }
    #[cfg(not(windows))]
    {
        "no disponible".into()
    }
}

pub fn save_evidence<T: Serialize>(
    dir: &Path,
    command: &str,
    device: Option<&str>,
    result: &str,
    payload: &T,
) -> std::io::Result<PathBuf> {
    let date = utc_date();
    let folder = dir.join(&date);
    fs::create_dir_all(&folder)?;
    let safe = command.replace(' ', "-");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = folder.join(format!("{stamp}-{safe}.json"));
    let value = serde_json::json!({ "metadata": metadata(), "command": command, "device": device, "result": result, "data": payload });
    fs::write(&path, serde_json::to_vec_pretty(&value).unwrap_or_default())?;
    Ok(path)
}
