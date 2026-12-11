use serde::{Deserialize, Serialize};
use st_core::UpdateChannel;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tauri::{AppHandle, Emitter};

pub const REPO: &str = "diviatrix/leet-video";

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub tag: String,
    pub url: String,
    pub notes: String,
    pub published_at: String,
    pub prerelease: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateProgressDto {
    pub percent: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Release {
    tag_name: String,
    prerelease: bool,
    draft: bool,
    html_url: String,
    body: Option<String>,
    published_at: Option<String>,
    assets: Vec<Asset>,
}

fn parse_version(raw: &str) -> Vec<u64> {
    raw.trim_start_matches(['v', 'V'])
        .split('.')
        .map(|p| p.parse::<u64>().unwrap_or(0))
        .collect()
}

pub fn is_newer(tag: &str, current: &str) -> bool {
    let a = parse_version(tag);
    let b = parse_version(current);
    let len = a.len().max(b.len());
    for i in 0..len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

pub fn packaging() -> Result<&'static str, String> {
    if cfg!(windows) {
        return Ok("nsis");
    }
    if std::env::var_os("APPIMAGE").is_some() {
        return Ok("appimage");
    }
    let text = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let mut family = String::new();
    for line in text.lines() {
        for key in ["ID=", "ID_LIKE="] {
            if let Some(v) = line.strip_prefix(key) {
                family.push_str(&v.trim_matches('"').to_lowercase());
                family.push(' ');
            }
        }
    }
    const DEBIAN: [&str; 6] = ["debian", "ubuntu", "linuxmint", "pop", "elementary", "kali"];
    const ARCH: [&str; 6] = [
        "arch",
        "cachyos",
        "manjaro",
        "endeavouros",
        "garuda",
        "artix",
    ];
    if DEBIAN
        .iter()
        .any(|d| family.split_whitespace().any(|x| x == *d))
    {
        Ok("deb")
    } else if ARCH
        .iter()
        .any(|d| family.split_whitespace().any(|x| x == *d))
    {
        Ok("pacman")
    } else {
        Err("updates are packaged for AppImage, deb and pacman installs only".into())
    }
}

fn asset_suffix(packaging: &str) -> Result<&'static str, String> {
    match packaging {
        "nsis" => Ok("-windows-x86_64-nsis.tar.gz"),
        "appimage" => Ok("-linux-x86_64-appimage.tar.gz"),
        "deb" => Ok("-linux-x86_64-deb.tar.gz"),
        "pacman" => Ok("-linux-x86_64-pacman.tar.gz"),
        other => Err(format!("unsupported packaging: {other}")),
    }
}

fn payload_matches(name: &str, packaging: &str) -> bool {
    let name = name.to_lowercase();
    match packaging {
        "nsis" => name.ends_with(".exe"),
        "appimage" => name.ends_with(".appimage"),
        "deb" => name.ends_with(".deb"),
        "pacman" => name.ends_with(".pkg.tar.zst") || name.ends_with(".pkg.tar.xz"),
        _ => false,
    }
}

async fn fetch_releases() -> Result<Vec<Release>, String> {
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases?per_page=30"
        ))
        .header(
            "User-Agent",
            format!("leet-video/{}", env!("CARGO_PKG_VERSION")),
        )
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("github releases request failed: {}", resp.status()));
    }
    let text = resp.text().await.map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn to_info(release: &Release) -> UpdateInfo {
    UpdateInfo {
        version: release.tag_name.trim_start_matches(['v', 'V']).to_string(),
        tag: release.tag_name.clone(),
        url: release.html_url.clone(),
        notes: release.body.clone().unwrap_or_default(),
        published_at: release.published_at.clone().unwrap_or_default(),
        prerelease: release.prerelease,
    }
}

fn allowed(release: &Release, channel: UpdateChannel) -> bool {
    !(channel == UpdateChannel::Release && release.prerelease)
}

pub async fn check(channel: UpdateChannel, current: &str) -> Result<Option<UpdateInfo>, String> {
    let releases = fetch_releases().await?;
    Ok(releases
        .iter()
        .filter(|r| !r.draft && allowed(r, channel))
        .find(|r| is_newer(&r.tag_name, current))
        .map(to_info))
}

pub async fn install(
    app: AppHandle,
    channel: UpdateChannel,
    current: &str,
    version: &str,
    packaging: &str,
) -> Result<(), String> {
    let releases = fetch_releases().await?;
    let want = version.trim_start_matches(['v', 'V']);
    let release = releases
        .iter()
        .filter(|r| !r.draft)
        .find(|r| r.tag_name.trim_start_matches(['v', 'V']) == want)
        .ok_or_else(|| format!("release {version} not found"))?;
    if !allowed(release, channel) {
        return Err("pre-release is not allowed on the release channel".into());
    }
    if !is_newer(&release.tag_name, current) {
        return Err(format!("{version} is not newer than the installed version"));
    }
    let suffix = asset_suffix(packaging)?;
    let asset = release
        .assets
        .iter()
        .find(|a| a.name.ends_with(suffix))
        .ok_or_else(|| format!("no {packaging} artifact in {}", release.tag_name))?;
    let dir = std::env::temp_dir().join(format!("st-update-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let tarball = dir.join(&asset.name);
    let progress_app = app.clone();
    let download = crate::downloader::download(
        &asset.browser_download_url,
        &tarball,
        move |p: crate::downloader::DownloadProgress| {
            let percent = (p.received * 100).checked_div(p.total).unwrap_or(0);
            let _ = progress_app.emit("update-progress", UpdateProgressDto { percent });
        },
    )
    .await;
    if let Err(e) = download {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    let payload = match extract_payload(&tarball, &dir, packaging) {
        Ok(p) => p,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&dir);
            return Err(e);
        }
    };
    let restart = restart_target(packaging)?;
    let pkg = packaging.to_string();
    let payload_path = payload.clone();
    let result = tauri::async_runtime::spawn_blocking(move || apply_update(&pkg, &payload_path))
        .await
        .map_err(|e| e.to_string())?;
    if packaging != "nsis" {
        let _ = std::fs::remove_dir_all(&dir);
    }
    result?;
    if let Some(target) = restart {
        relaunch_after_exit(&target)?;
    }
    app.exit(0);
    Ok(())
}

fn extract_payload(tarball: &Path, dir: &Path, packaging: &str) -> Result<PathBuf, String> {
    let file = std::fs::File::open(tarball).map_err(|e| e.to_string())?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        if !payload_matches(&name, packaging) {
            continue;
        }
        let out = dir.join(&name);
        entry.unpack(&out).map_err(|e| e.to_string())?;
        return Ok(out);
    }
    Err(format!("no update payload found in {}", tarball.display()))
}

fn restart_target(packaging: &str) -> Result<Option<PathBuf>, String> {
    match packaging {
        "appimage" => Ok(Some(
            std::env::var_os("APPIMAGE")
                .map(PathBuf::from)
                .ok_or("the app is not running as an AppImage")?,
        )),
        "nsis" => Ok(None),
        _ => Ok(Some(std::env::current_exe().map_err(|e| e.to_string())?)),
    }
}

#[cfg(unix)]
fn relaunch_after_exit(target: &Path) -> Result<(), String> {
    spawn_after_exit(std::process::id(), target)
}

#[cfg(unix)]
fn spawn_after_exit(pid: u32, target: &Path) -> Result<(), String> {
    std::process::Command::new("sh")
        .arg("-c")
        .arg("while kill -0 \"$1\" 2>/dev/null; do sleep 0.2; done; exec \"$2\"")
        .arg("st-relaunch")
        .arg(pid.to_string())
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(windows)]
fn relaunch_after_exit(_target: &Path) -> Result<(), String> {
    Ok(())
}

fn apply_update(packaging: &str, payload: &Path) -> Result<(), String> {
    match packaging {
        "appimage" => {
            let current = std::env::var_os("APPIMAGE")
                .map(PathBuf::from)
                .ok_or("the app is not running as an AppImage")?;
            let staged = current.with_extension("AppImage.new");
            std::fs::copy(payload, &staged).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))
                    .map_err(|e| e.to_string())?;
            }
            std::fs::rename(&staged, &current).map_err(|e| e.to_string())?;
        }
        "nsis" => {
            std::process::Command::new(payload)
                .args(["/S", "--force-run"])
                .stdin(Stdio::null())
                .spawn()
                .map_err(|e| e.to_string())?;
        }
        "deb" => {
            run_pkg_manager("dpkg", &[OsStr::new("-i"), payload.as_os_str()])?;
        }
        "pacman" => {
            run_pkg_manager(
                "pacman",
                &[
                    OsStr::new("-U"),
                    OsStr::new("--noconfirm"),
                    OsStr::new("--needed"),
                    payload.as_os_str(),
                ],
            )?;
        }
        other => return Err(format!("unsupported packaging: {other}")),
    }
    Ok(())
}

fn find_tool(name: &str) -> Result<PathBuf, String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    find_tool_in(name, &path)
}

fn find_tool_in(name: &str, path: &OsStr) -> Result<PathBuf, String> {
    for dir in std::env::split_paths(path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(format!("{name} was not found in PATH"))
}

fn run_pkg_manager(tool: &str, args: &[&OsStr]) -> Result<(), String> {
    let bin = find_tool(tool)?;
    let out = std::process::Command::new("pkexec")
        .arg(&bin)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    Err(classify_pkg_error(
        out.status.code().unwrap_or(-1),
        &String::from_utf8_lossy(&out.stderr),
    ))
}

fn classify_pkg_error(code: i32, stderr: &str) -> String {
    let e = stderr.trim();
    if e.contains("No authentication agent found") {
        "no authentication agent is available in this session; start the desktop polkit agent and retry".to_string()
    } else if e.contains("Request dismissed") {
        "authentication was cancelled; the update was not installed".to_string()
    } else if e.contains("Not authorized") || e.contains("Error checking authorization") {
        "authentication failed; the update was not installed".to_string()
    } else if e.contains("Cannot run program") {
        format!("the package manager could not be started: {e}")
    } else if e.is_empty() {
        format!("the package manager exited with exit status: {code}")
    } else {
        format!("the package manager exited with exit status: {code}: {e}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare_handles_dotted_tags() {
        assert!(is_newer("v0.4.1", "0.4.0"));
        assert!(is_newer("0.5", "0.4.9"));
        assert!(is_newer("v1.0", "0.9.9"));
        assert!(!is_newer("v0.4.0", "0.4.0"));
        assert!(!is_newer("v0.3.9", "0.4"));
        assert!(!is_newer("v0.4", "0.4.1"));
    }

    #[test]
    fn payload_matching_per_packaging() {
        assert!(payload_matches(
            "leet-video-0.4.1-x86_64.AppImage",
            "appimage"
        ));
        assert!(payload_matches("leet-video_0.4.1_amd64.deb", "deb"));
        assert!(payload_matches(
            "leet-video-git-0.4.1-1-x86_64.pkg.tar.zst",
            "pacman"
        ));
        assert!(payload_matches("leet-video_0.4.1_x64-setup.exe", "nsis"));
        assert!(!payload_matches("install.sh", "pacman"));
        assert!(!payload_matches("install.sh", "deb"));
    }

    #[test]
    fn asset_suffix_covers_packaging() {
        assert!(asset_suffix("nsis").unwrap().ends_with("nsis.tar.gz"));
        assert!(asset_suffix("appimage").is_ok());
        assert!(asset_suffix("deb").is_ok());
        assert!(asset_suffix("pacman").is_ok());
        assert!(asset_suffix("flatpak").is_err());
    }

    #[test]
    fn pkg_error_classifies_auth_failures() {
        assert!(classify_pkg_error(
            127,
            "Error executing command as another user: No authentication agent found.\n"
        )
        .contains("agent"));
        assert!(classify_pkg_error(
            127,
            "Error executing command as another user: Request dismissed\n"
        )
        .contains("cancelled"));
        assert!(classify_pkg_error(
            127,
            "Error executing command as another user: Not authorized\n"
        )
        .contains("authentication failed"));
        assert!(classify_pkg_error(
            127,
            "Cannot run program pacman: No such file or directory\n"
        )
        .contains("could not be started"));
        assert_eq!(
            classify_pkg_error(1, ""),
            "the package manager exited with exit status: 1"
        );
        assert!(
            classify_pkg_error(2, "dpkg: error: cannot access archive\n").contains("dpkg: error")
        );
    }

    #[test]
    fn find_tool_returns_absolute_path() {
        assert!(find_tool_in("sh", OsStr::new("/usr/bin:/bin")).is_ok());
        assert!(find_tool_in("missing-tool-xyz", OsStr::new("/usr/bin:/bin")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn relaunch_helper_runs_target_after_pid_exit() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("st-relaunch-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("ran");
        let script = dir.join("target.sh");
        std::fs::write(&script, format!("#!/bin/sh\ntouch {}\n", out.display())).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        spawn_after_exit(4_294_967, &script).unwrap();
        let mut ok = false;
        for _ in 0..50 {
            if out.exists() {
                ok = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(ok);
    }
}
