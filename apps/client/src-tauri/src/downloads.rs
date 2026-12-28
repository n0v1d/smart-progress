//! Saving an attachment into the Downloads folder, without ever writing over a
//! file or outside that folder.

use std::{
    fs::OpenOptions,
    io::{self, Write},
    path::{Path, PathBuf},
};

/// Only the last part of a name, without anything a file system dislikes.
fn safe_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let cleaned: String = last
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, ':' | '"' | '<' | '>' | '|' | '*' | '?'))
        .collect();
    let cleaned: String = cleaned
        .trim_start_matches(['.', ' '])
        .trim_end_matches(['.', ' '])
        .chars()
        .take(120)
        .collect();
    if cleaned.is_empty() {
        "attachment".into()
    } else {
        cleaned
    }
}

/// Writes `bytes` as `name`, or `name (2)` and so on. Returns where it went.
pub fn save(directory: &Path, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    let name = safe_name(name);
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension)) => (stem, format!(".{extension}")),
        None => (name.as_str(), String::new()),
    };
    for number in 1..1000 {
        let candidate = if number == 1 {
            directory.join(&name)
        } else {
            directory.join(format!("{stem} ({number}){extension}"))
        };
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                file.write_all(bytes)?;
                return Ok(candidate);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_in_the_folder_and_keeps_what_is_there() {
        let directory = std::env::temp_dir().join(format!("momentum-save-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let first = save(&directory, "../../notes.txt", b"one").unwrap();
        assert_eq!(first, directory.join("notes.txt"));
        let second = save(&directory, "notes.txt", b"two").unwrap();
        assert_eq!(second, directory.join("notes (2).txt"));
        assert_eq!(std::fs::read(first).unwrap(), b"one");
        assert_eq!(safe_name(".."), "attachment");
        std::fs::remove_dir_all(directory).unwrap();
    }
}
