use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::library::library_directory;

use super::archive::extract_binary;
use super::release::Version;
use super::{download_url, fetch_bytes};

pub(super) fn install(version: Version, tag: &str, asset: &str) -> Result<(), String> {
    let current = installed_path()?;
    ensure_writable(&current)?;
    let archive = fetch_bytes(
        &download_url(tag, asset),
        Duration::from_secs(180),
        "application/octet-stream",
    )?;
    let binary = extract_binary(asset, &archive)?;
    let staged = write_staged(&binary)?;
    if let Err(error) = write_attempt(version) {
        let _ = std::fs::remove_file(&staged);
        return Err(error);
    }
    if let Err(error) = spawn_replacer(&current, &staged) {
        clear_attempt();
        let _ = std::fs::remove_file(&staged);
        return Err(error);
    }
    Ok(())
}

fn installed_path() -> Result<PathBuf, String> {
    let current = std::env::current_exe()
        .map_err(|error| format!("Could not find the installed app: {error}"))?;
    #[cfg(unix)]
    {
        Ok(std::fs::canonicalize(&current).unwrap_or(current))
    }
    #[cfg(not(unix))]
    {
        Ok(current)
    }
}

fn ensure_writable(current: &Path) -> Result<(), String> {
    let parent = current
        .parent()
        .ok_or_else(|| "Could not find the installed app".to_string())?;
    let probe = parent.join(format!(".pudduscroll-{}", std::process::id()));
    std::fs::write(&probe, b"ok")
        .map_err(|error| format!("Could not write the update into the app folder: {error}"))?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

fn write_staged(bytes: &[u8]) -> Result<PathBuf, String> {
    let name = if cfg!(windows) {
        format!("pudduscroll-{}.exe", std::process::id())
    } else {
        format!("pudduscroll-{}", std::process::id())
    };
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, bytes).map_err(|error| format!("Could not save the update: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .map_err(|error| format!("Could not save the update: {error}"))?;
    };
    Ok(path)
}

fn spawn_replacer(current: &Path, staged: &Path) -> Result<(), String> {
    let script = script_path();
    std::fs::write(&script, replacer_script())
        .map_err(|error| format!("Could not start the update: {error}"))?;
    launch_replacer(current, staged, &script)
}

fn script_path() -> PathBuf {
    let ext = if cfg!(windows) { "ps1" } else { "sh" };
    std::env::temp_dir().join(format!("pudduscroll-update-{}.{ext}", std::process::id()))
}

const fn replacer_script() -> &'static str {
    if cfg!(windows) {
        WINDOWS_SCRIPT
    } else {
        UNIX_SCRIPT
    }
}

fn launch_replacer(current: &Path, staged: &Path, script: &Path) -> Result<(), String> {
    let mut command = replacer_command(script);
    command
        .env("PUDDU_NEW", staged)
        .env("PUDDU_OLD", current)
        .env("PUDDU_PID", std::process::id().to_string())
        .env("PUDDU_SCRIPT", script)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    detach(&mut command);
    #[cfg(windows)]
    hide_window(&mut command);
    command
        .spawn()
        .map_err(|error| format!("Could not start the update: {error}"))?;
    Ok(())
}

fn replacer_command(script: &Path) -> Command {
    if cfg!(windows) {
        let mut command = Command::new("cmd.exe");
        command.arg("/C");
        command.arg("start");
        command.arg("");
        command.arg("/B");
        command.arg("powershell.exe");
        command.args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ]);
        command.arg(script);
        command
    } else {
        let mut command = Command::new("sh");
        command.arg(script);
        command
    }
}

#[cfg(unix)]
fn detach(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    let _ = command.process_group(0);
}

#[cfg(windows)]
fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    let _ = command.creation_flags(CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB);
}

const WINDOWS_SCRIPT: &str = r#"$ErrorActionPreference = 'Stop'
Wait-Process -Id ([int]$env:PUDDU_PID) -Timeout 120 -ErrorAction SilentlyContinue
$old = $env:PUDDU_OLD
$new = $env:PUDDU_NEW
$bak = "$old.puddu-bak"
Remove-Item -LiteralPath $bak -Force -ErrorAction SilentlyContinue
$moved = $false
foreach ($try in 1..400) {
  try {
    if (Test-Path -LiteralPath $old) {
      Move-Item -LiteralPath $old -Destination $bak -Force
    }
    Move-Item -LiteralPath $new -Destination $old -Force
    $moved = $true
    break
  } catch {
    Start-Sleep -Milliseconds 300
  }
}
if (-not $moved) { exit 1 }
Start-Process -FilePath $old
Remove-Item -LiteralPath $bak -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $env:PUDDU_SCRIPT -Force -ErrorAction SilentlyContinue
"#;

const UNIX_SCRIPT: &str = r#"#!/bin/sh
set -u
i=0
while kill -0 "$PUDDU_PID" 2>/dev/null; do
  i=$((i + 1))
  if [ "$i" -gt 300 ]; then
    exit 1
  fi
  sleep 0.2
done
mv -f "$PUDDU_NEW" "$PUDDU_OLD" || exit 1
chmod 755 "$PUDDU_OLD" || exit 1
nohup "$PUDDU_OLD" >/dev/null 2>&1 &
rm -f "$PUDDU_SCRIPT"
"#;

fn attempt_path() -> PathBuf {
    library_directory().join("update-tag")
}

pub(super) fn read_attempt() -> Option<Version> {
    let text = std::fs::read_to_string(attempt_path()).ok()?;
    Version::parse(text.trim())
}

fn write_attempt(version: Version) -> Result<(), String> {
    let dir = library_directory();
    std::fs::create_dir_all(&dir).map_err(|error| format!("Could not save the update: {error}"))?;
    std::fs::write(attempt_path(), version.to_string())
        .map_err(|error| format!("Could not save the update: {error}"))
}

pub(super) fn clear_attempt() {
    let _ = std::fs::remove_file(attempt_path());
}
