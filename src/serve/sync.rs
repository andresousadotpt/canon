use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

use super::config::{Remote, Transport};

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("cannot run git: {0}")]
    Io(#[from] io::Error),
    #[error("git clone failed: {0}")]
    CloneFailed(String),
    #[error("{0} was cloned from a different remote; remove it to clone the configured one")]
    DifferentRemote(String),
}

// SECURITY: catalog repos are untrusted. These overrides win over the
// operator's global git config: no hooks or fsmonitor commands run, no
// template hooks are copied, submodules are never fetched, and only https,
// ssh and (when configured) local transports are allowed.
const HARDENING: &[&str] = &[
    "core.hooksPath=/dev/null",
    "core.fsmonitor=false",
    "submodule.recurse=false",
    "protocol.allow=never",
    "protocol.https.allow=always",
    "protocol.ssh.allow=always",
];

pub fn ensure_clone(remote: &Remote, dest: &Path) -> Result<(), SyncError> {
    if dest.is_dir() {
        return check_origin(remote, dest);
    }
    let partial = dest.with_extension("partial");
    if partial.exists() {
        fs::remove_dir_all(&partial)?;
    }
    let mut command = git(remote);
    command
        .args(["clone", "--quiet", "--no-recurse-submodules", "--template="])
        .arg("--")
        .arg(remote.url())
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

fn check_origin(remote: &Remote, dest: &Path) -> Result<(), SyncError> {
    let output = git(remote)
        .arg("-C")
        .arg(dest)
        .args(["config", "--get", "remote.origin.url"])
        .output()?;
    if String::from_utf8_lossy(&output.stdout).trim_end() == remote.url() {
        Ok(())
    } else {
        Err(SyncError::DifferentRemote(dest.display().to_string()))
    }
}

fn git(remote: &Remote) -> Command {
    let mut command = Command::new("git");
    for setting in HARDENING {
        command.args(["-c", setting]);
    }
    let file_allow = if remote.transport() == Transport::Local {
        "protocol.file.allow=always"
    } else {
        "protocol.file.allow=never"
    };
    command.args(["-c", file_allow]);
    command.env("GIT_TERMINAL_PROMPT", "0");
    command
}
