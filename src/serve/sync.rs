use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("cannot run git: {0}")]
    Io(#[from] io::Error),
    #[error("git clone failed: {0}")]
    CloneFailed(String),
}

// SECURITY: catalog repos are untrusted. These overrides win over the
// operator's global git config: no hooks or fsmonitor commands run, no
// template hooks are copied, submodules are never fetched, and only the
// listed transports are allowed (`ext::` and friends stay blocked).
const HARDENING: &[&str] = &[
    "core.hooksPath=/dev/null",
    "core.fsmonitor=false",
    "submodule.recurse=false",
    "protocol.allow=never",
    "protocol.https.allow=always",
    "protocol.ssh.allow=always",
    "protocol.file.allow=always",
];

pub fn ensure_clone(remote: &str, dest: &Path) -> Result<(), SyncError> {
    if dest.is_dir() {
        return Ok(());
    }
    let partial = dest.with_extension("partial");
    if partial.exists() {
        fs::remove_dir_all(&partial)?;
    }
    let mut command = git();
    command
        .args(["clone", "--quiet", "--no-recurse-submodules", "--template="])
        .arg("--")
        .arg(remote)
        .arg(&partial);
    let output = command.output()?;
    if !output.status.success() {
        let _ = fs::remove_dir_all(&partial);
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(SyncError::CloneFailed(stderr));
    }
    fs::rename(&partial, dest)?;
    Ok(())
}

fn git() -> Command {
    let mut command = Command::new("git");
    for setting in HARDENING {
        command.args(["-c", setting]);
    }
    command.env("GIT_TERMINAL_PROMPT", "0");
    command
}
