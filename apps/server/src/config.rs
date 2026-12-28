use std::{net::SocketAddr, path::PathBuf};

use anyhow::{Context, Result};
use ipnet::IpNet;

/// Settings read from environment variables. See `.env.example`.
#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub bind_address: SocketAddr,
    pub log_format: LogFormat,
    pub auth: AuthConfig,
    /// Where uploaded files are kept.
    pub upload_dir: PathBuf,
}

#[derive(Clone, Default)]
pub struct AuthConfig {
    /// Needed to create the first account. `None` disables creating it.
    pub bootstrap_token: Option<String>,
    pub registration_enabled: bool,
    /// Proxies whose `X-Forwarded-For` and `CF-Connecting-IP` headers are believed.
    pub trusted_proxies: Vec<IpNet>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogFormat {
    Text,
    Json,
}

const MIN_BOOTSTRAP_TOKEN_LENGTH: usize = 16;

impl Config {
    pub fn from_env() -> Result<Self> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let value = |name: &str| get(name).filter(|v| !v.trim().is_empty());

        let database_url = value("DATABASE_URL").context("DATABASE_URL must be set")?;
        let bind_address = value("BIND_ADDRESS")
            .unwrap_or_else(|| "0.0.0.0:8080".into())
            .parse()
            .context("BIND_ADDRESS must look like 0.0.0.0:8080")?;
        let log_format = match value("LOG_FORMAT").as_deref() {
            None | Some("text") => LogFormat::Text,
            Some("json") => LogFormat::Json,
            Some(_) => anyhow::bail!("LOG_FORMAT must be `text` or `json`"),
        };

        let bootstrap_token = value("BOOTSTRAP_TOKEN").map(|t| t.trim().to_owned());
        if bootstrap_token
            .as_ref()
            .is_some_and(|t| t.len() < MIN_BOOTSTRAP_TOKEN_LENGTH)
        {
            anyhow::bail!(
                "BOOTSTRAP_TOKEN must be at least {MIN_BOOTSTRAP_TOKEN_LENGTH} characters"
            );
        }
        let registration_enabled = match value("REGISTRATION_ENABLED").as_deref() {
            None | Some("false") => false,
            Some("true") => true,
            Some(_) => anyhow::bail!("REGISTRATION_ENABLED must be `true` or `false`"),
        };
        let trusted_proxies = value("TRUSTED_PROXIES")
            .iter()
            .flat_map(|list| list.split(','))
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(parse_network)
            .collect::<Result<_>>()?;

        Ok(Self {
            database_url,
            bind_address,
            log_format,
            auth: AuthConfig {
                bootstrap_token,
                registration_enabled,
                trusted_proxies,
            },
            upload_dir: value("UPLOAD_DIR")
                .unwrap_or_else(|| "data/uploads".into())
                .into(),
        })
    }
}

/// Accepts `10.0.0.0/8` as well as a single address.
fn parse_network(entry: &str) -> Result<IpNet> {
    entry
        .parse::<IpNet>()
        .or_else(|_| entry.parse::<std::net::IpAddr>().map(IpNet::from))
        .with_context(|| format!("TRUSTED_PROXIES: `{entry}` is not an address or network"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(extra: &[(&str, &str)]) -> Result<Config> {
        Config::from_lookup(|name| {
            if name == "DATABASE_URL" {
                return Some("postgres://x".into());
            }
            extra
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn defaults_are_closed() {
        let config = with(&[]).unwrap();
        assert_eq!(config.bind_address.port(), 8080);
        assert_eq!(config.log_format, LogFormat::Text);
        assert!(config.auth.bootstrap_token.is_none());
        assert!(!config.auth.registration_enabled);
        assert!(config.auth.trusted_proxies.is_empty());
    }

    #[test]
    fn requires_a_database_url() {
        assert!(Config::from_lookup(|_| None).is_err());
    }

    #[test]
    fn refuses_a_guessable_setup_code_and_bad_proxies() {
        assert!(with(&[("BOOTSTRAP_TOKEN", "short")]).is_err());
        assert!(with(&[("TRUSTED_PROXIES", "nginx")]).is_err());
        let config = with(&[("TRUSTED_PROXIES", "127.0.0.1, 172.16.0.0/12")]).unwrap();
        assert_eq!(config.auth.trusted_proxies.len(), 2);
    }
}
