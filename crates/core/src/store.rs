//! Profiles on disk: one TOML file per profile in a directory.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use omnipad_model::Profile;

const EXT: &str = "toml";

/// Every readable profile in `dir`, sorted by name; always contains at least the default.
/// Unreadable files are skipped and reported in the second value. Never writes.
pub fn load_all(dir: &Path) -> (Vec<Profile>, Vec<String>) {
    let mut profiles = Vec::new();
    let mut errors = Vec::new();
    match fs::read_dir(dir) {
        Ok(entries) => {
            for entry in entries {
                let path = match entry {
                    Ok(e) => e.path(),
                    Err(e) => {
                        errors.push(format!("{}: {e}", dir.display()));
                        continue;
                    }
                };
                if path.extension().and_then(|e| e.to_str()) != Some(EXT) || !path.is_file() {
                    continue;
                }
                match load_one(&path) {
                    Ok(p) => profiles.push(p),
                    Err(e) => errors.push(format!("{}: {e}", path.display())),
                }
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => errors.push(format!("{}: {e}", dir.display())),
    }
    profiles.sort_by(|a, b| a.name.cmp(&b.name));
    profiles.dedup_by(|b, a| a.name == b.name);
    if profiles.is_empty() {
        profiles.push(Profile::default());
    }
    (profiles, errors)
}

fn load_one(path: &Path) -> Result<Profile, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    toml::from_str(&text).map_err(|e| e.to_string())
}

/// Write `profile` atomically (temp file + rename), creating `dir` if needed.
pub fn save(dir: &Path, profile: &Profile) -> io::Result<()> {
    let text = toml::to_string_pretty(profile).map_err(io::Error::other)?;
    fs::create_dir_all(dir)?;
    let path = file_path(dir, &profile.name);
    let tmp = dir.join(format!(".{}.{EXT}.tmp", file_stem(&profile.name)));
    let written = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, &path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    written
}

/// Remove the profile named `name`; a missing file is not an error.
pub fn delete(dir: &Path, name: &str) -> io::Result<()> {
    match fs::remove_file(file_path(dir, name)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r,
    }
}

/// The file `name` is stored in.
pub fn file_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{}.{EXT}", file_stem(name)))
}

/// `name` made safe as a file stem on Windows: only letters, digits, space, `-`, `_` and `.`
/// survive (others become `_`), no leading/trailing dots or spaces, no reserved device names.
fn file_stem(name: &str) -> String {
    let mapped: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') { c } else { '_' })
        .collect();
    let trimmed = mapped.trim_matches(|c| c == '.' || c == ' ');
    if trimmed.is_empty() {
        return "_".into();
    }
    let base = trimmed.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit());
    if reserved { format!("_{trimmed}") } else { trimmed.to_string() }
}
