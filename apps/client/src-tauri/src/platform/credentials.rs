//! Keychain on macOS, Credential Manager on Windows.

use std::sync::Arc;

use crate::session::SecretStore;

/// Development builds use their own entry, so they cannot disturb the installed app.
const SERVICE: &str = if cfg!(debug_assertions) {
    "app.momentum.desktop.dev"
} else {
    "app.momentum.desktop"
};

struct SystemStore;

impl SecretStore for SystemStore {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        match entry(account)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn set(&self, account: &str, secret: &str) -> Result<(), String> {
        entry(account)?
            .set_password(secret)
            .map_err(|error| error.to_string())
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        match entry(account)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }
}

fn entry(account: &str) -> Result<keyring_core::Entry, String> {
    keyring_core::Entry::new(SERVICE, account).map_err(|error| error.to_string())
}

/// Call once at start. If the system store cannot be opened, each use reports why.
pub fn credential_store() -> Arc<dyn SecretStore> {
    #[cfg(target_os = "macos")]
    let opened = apple_native_keyring_store::keychain::Store::new()
        .map(|store| keyring_core::set_default_store(store));
    #[cfg(target_os = "windows")]
    let opened = windows_native_keyring_store::Store::new()
        .map(|store| keyring_core::set_default_store(store));
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let opened: Result<(), &str> = Err("no credential store for this system yet");

    if let Err(error) = opened {
        eprintln!("Momentum: the password store is unavailable: {error}");
    }
    Arc::new(SystemStore)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes to the real password store, so it only runs when asked for.
    #[test]
    #[ignore = "uses the system password store"]
    fn the_system_store_keeps_and_forgets_a_secret() {
        let store = credential_store();
        let account = format!("test {}", std::process::id());
        assert_eq!(store.get(&account), Ok(None));
        store.set(&account, "secret").unwrap();
        assert_eq!(store.get(&account), Ok(Some("secret".into())));
        store.delete(&account).unwrap();
        store.delete(&account).unwrap();
        assert_eq!(store.get(&account), Ok(None));
    }
}
