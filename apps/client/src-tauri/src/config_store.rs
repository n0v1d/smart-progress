//! The chosen server, kept in the app's configuration folder. No secrets here.

use std::{
    fs, io,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServerConfig {
    pub url: String,
    /// Identifies the installation, so a different server at the same address is noticed.
    pub instance_id: String,
    pub allow_insecure: bool,
    /// The id the server gave this device, so signing in again does not add another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    /// Who last signed in here, which says whose offline copy to open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
}

pub struct ConfigStore {
    file: PathBuf,
    current: Mutex<Option<ServerConfig>>,
}

impl ConfigStore {
    /// An unreadable or damaged file means "not set up yet", so the app still opens.
    pub fn load(directory: PathBuf) -> Self {
        let file = directory.join("server.json");
        let current = fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self {
            file,
            current: Mutex::new(current),
        }
    }

    pub fn get(&self) -> Option<ServerConfig> {
        self.lock().clone()
    }

    pub fn set(&self, config: ServerConfig) -> io::Result<()> {
        let mut current = self.lock();
        if let Some(directory) = self.file.parent() {
            fs::create_dir_all(directory)?;
        }
        // Write then rename, so a crash cannot leave a half-written file.
        let temporary = self.file.with_extension("json.tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(&config)?)?;
        fs::rename(&temporary, &self.file)?;
        *current = Some(config);
        Ok(())
    }

    pub fn clear(&self) -> io::Result<()> {
        let mut current = self.lock();
        match fs::remove_file(&self.file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        *current = None;
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, Option<ServerConfig>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_reloads_and_clears() {
        let directory = std::env::temp_dir().join(format!("momentum-test-{}", std::process::id()));
        let config = ServerConfig {
            url: "https://momentum.example.com".into(),
            instance_id: "abc".into(),
            allow_insecure: false,
            device_id: Some("device".into()),
            user_id: Some("user".into()),
        };

        ConfigStore::load(directory.clone())
            .set(config.clone())
            .unwrap();
        let reloaded = ConfigStore::load(directory.clone());
        assert_eq!(reloaded.get(), Some(config));

        reloaded.clear().unwrap();
        reloaded.clear().unwrap();
        assert_eq!(ConfigStore::load(directory.clone()).get(), None);
        fs::remove_dir_all(directory).unwrap();
    }
}
