use std::fs::File;
use std::io::{self, Read};
use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use serde::Deserialize;

const MAX_CONFIG_BYTES: u64 = 64 * 1024;

pub struct Config {
    pub listen: SocketAddr,
    pub data_dir: PathBuf,
    pub remote: Remote,
    pub limits: Limits,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    listen: SocketAddr,
    data_dir: PathBuf,
    catalog: CatalogFile,
    #[serde(default)]
    limits: Limits,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Limits {
    pub requests_per_minute: NonZeroU32,
    pub burst: NonZeroU32,
}

const DEFAULT_REQUESTS_PER_MINUTE: u32 = 120;
const DEFAULT_BURST: u32 = 30;

impl Default for Limits {
    fn default() -> Self {
        Self {
            requests_per_minute: NonZeroU32::new(DEFAULT_REQUESTS_PER_MINUTE)
                .unwrap_or(NonZeroU32::MIN),
            burst: NonZeroU32::new(DEFAULT_BURST).unwrap_or(NonZeroU32::MIN),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogFile {
    remote: String,
    #[serde(default)]
    allow_local_remote: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Https,
    Ssh,
    Local,
}

#[derive(Debug, Clone)]
pub struct Remote {
    url: String,
    transport: Transport,
}

impl Remote {
    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn transport(&self) -> Transport {
        self.transport
    }
}

impl TryFrom<CatalogFile> for Remote {
    type Error = ConfigError;

    // SECURITY: the remote is handed to git, so anything that is not plainly
    // https, ssh or a local path is refused here, before git sees it. Git's
    // own `protocol.*.allow` settings enforce the same list again.
    fn try_from(file: CatalogFile) -> Result<Self, ConfigError> {
        let url = file.remote;
        let transport = transport_of(&url).ok_or(ConfigError::RemoteNotAllowed)?;
        if transport == Transport::Local && !file.allow_local_remote {
            return Err(ConfigError::LocalRemoteDisabled);
        }
        if has_credentials(&url, transport) {
            return Err(ConfigError::RemoteCredentials);
        }
        Ok(Self { url, transport })
    }
}

fn transport_of(url: &str) -> Option<Transport> {
    if url.starts_with('-') || url.contains("::") {
        return None;
    }
    if let Some((scheme, _)) = url.split_once("://") {
        return match scheme {
            "https" => Some(Transport::Https),
            "ssh" => Some(Transport::Ssh),
            "file" => Some(Transport::Local),
            _ => None,
        };
    }
    let is_scp_like = url
        .find(':')
        .is_some_and(|colon| url.find('/').is_none_or(|slash| colon < slash));
    Some(if is_scp_like {
        Transport::Ssh
    } else {
        Transport::Local
    })
}

fn has_credentials(url: &str, transport: Transport) -> bool {
    let after_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = after_scheme.split('/').next().unwrap_or_default();
    let Some((userinfo, _)) = authority.rsplit_once('@') else {
        return false;
    };
    match transport {
        Transport::Https => true,
        Transport::Ssh => userinfo.contains(':'),
        Transport::Local => false,
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot read the config file: {0}")]
    Io(#[from] io::Error),
    #[error("the config file is larger than {MAX_CONFIG_BYTES} bytes")]
    TooLarge,
    #[error("the config file is not valid UTF-8")]
    NotUtf8,
    #[error("invalid config: {0}")]
    Invalid(#[from] toml::de::Error),
    #[error("invalid config: catalog remote must use https, ssh or a local path")]
    RemoteNotAllowed,
    #[error(
        "invalid config: local catalog remotes are disabled; set `allow_local_remote = true` under [catalog] to use one"
    )]
    LocalRemoteDisabled,
    #[error(
        "invalid config: credentials do not belong in the catalog remote; use a git credential helper or an ssh agent"
    )]
    RemoteCredentials,
}

pub fn load(path: &Path) -> Result<Config, ConfigError> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err(ConfigError::TooLarge);
    }
    let text = String::from_utf8(bytes).map_err(|_| ConfigError::NotUtf8)?;
    let file: ConfigFile = toml::from_str(&text)?;
    Ok(Config {
        listen: file.listen,
        data_dir: file.data_dir,
        remote: Remote::try_from(file.catalog)?,
        limits: file.limits,
    })
}
