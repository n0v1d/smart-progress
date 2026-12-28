//! Choices about this computer: not the account's, so never sent to the server.

use std::{fs, io, path::Path};

use serde::{Deserialize, Serialize};

const FILE: &str = "desktop.json";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct DesktopSettings {
    /// Closing the window hides it, so reminders and the timer keep going.
    pub close_to_tray: bool,
    pub launch_at_startup: bool,
    /// Ctrl or Command + Shift + M brings up search from any app.
    pub quick_shortcut: bool,
}

// On Windows every value is false, which is all that derive would give.
#[allow(clippy::derivable_impls)]
impl Default for DesktopSettings {
    fn default() -> Self {
        Self {
            // What a Mac app normally does; on Windows closing normally quits.
            close_to_tray: cfg!(target_os = "macos"),
            launch_at_startup: false,
            quick_shortcut: false,
        }
    }
}

/// A missing or damaged file means the defaults.
pub fn load(directory: &Path) -> DesktopSettings {
    fs::read(directory.join(FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save(directory: &Path, settings: DesktopSettings) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    fs::write(directory.join(FILE), serde_json::to_vec_pretty(&settings)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_choices_and_falls_back_to_the_defaults() {
        let directory = std::env::temp_dir().join(format!("momentum-desk-{}", std::process::id()));
        assert_eq!(load(&directory), DesktopSettings::default());

        let chosen = DesktopSettings {
            close_to_tray: false,
            launch_at_startup: true,
            quick_shortcut: true,
        };
        save(&directory, chosen).unwrap();
        assert_eq!(load(&directory), chosen);

        fs::write(directory.join(FILE), b"not json").unwrap();
        assert_eq!(load(&directory), DesktopSettings::default());
        fs::remove_dir_all(directory).unwrap();
    }
}
