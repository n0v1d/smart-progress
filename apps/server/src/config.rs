use std::net::SocketAddr;

use anyhow::{Context, Result};

/// Settings read from environment variables. See `.env.example`.
#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    pub bind_address: SocketAddr,
    pub log_format: LogFormat,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogFormat {
    Text,
    Json,
}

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

        Ok(Self {
            database_url,
            bind_address,
            log_format,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_to_port_8080() {
        let config =
            Config::from_lookup(|name| (name == "DATABASE_URL").then(|| "postgres://x".into()))
                .unwrap();
        assert_eq!(config.bind_address.port(), 8080);
        assert_eq!(config.log_format, LogFormat::Text);
    }

    #[test]
    fn requires_a_database_url() {
        assert!(Config::from_lookup(|_| None).is_err());
    }
}
