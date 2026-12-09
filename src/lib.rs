#![forbid(unsafe_code)]
//! GTK native toolkit integration for SigmaOS

/// GResource `.gresource.xml` manifest parser and path lookup.
pub mod gresource;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ComponentError {
    #[error("entry not found: {0}")]
    NotFound(String),
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),
    #[error("duplicate entry: {0}")]
    AlreadyExists(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum EntryStatus {
    Ready,
    Running,
    Stopped,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentEntry {
    pub id: String,
    pub label: String,
    pub status: EntryStatus,
    pub tags: Vec<String>,
}

impl ComponentEntry {
    pub fn new(id: &str, label: &str) -> Result<Self, ComponentError> {
        if id.trim().is_empty() {
            return Err(ComponentError::InvalidConfig("id cannot be empty".into()));
        }
        Ok(Self {
            id: id.into(),
            label: label.into(),
            status: EntryStatus::Ready,
            tags: Vec::new(),
        })
    }

    pub fn start(&mut self) {
        self.status = EntryStatus::Running;
    }

    pub fn stop(&mut self) {
        self.status = EntryStatus::Stopped;
    }

    pub fn add_tag(&mut self, tag: &str) {
        if !tag.is_empty() {
            self.tags.push(tag.into());
        }
    }
}

pub struct ComponentRegistry {
    entries: Vec<ComponentEntry>,
}

impl ComponentRegistry {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn register(&mut self, entry: ComponentEntry) -> Result<(), ComponentError> {
        if self.entries.iter().any(|e| e.id == entry.id) {
            return Err(ComponentError::AlreadyExists(entry.id));
        }
        self.entries.push(entry);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<&ComponentEntry, ComponentError> {
        self.entries
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| ComponentError::NotFound(id.into()))
    }

    pub fn running_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.status == EntryStatus::Running)
            .count()
    }
}

impl Default for ComponentRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// ---------- GTK integration probe ----------

use std::path::PathBuf;

/// Candidate binaries that provide the wrapped application/tool.
pub const PROBE_BINARIES: &[&str] = &["gtk4-demo"];

/// pkg-config modules to probe (GUI frameworks/libs).
pub const PROBE_PKGCONFIG: &[&str] = &["gtk4", "gtk+-3.0"];

/// .desktop file stems to look for under XDG data dirs.
pub const PROBE_DESKTOP: &[&str] = &[];

fn which(prog: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")
        .and_then(|paths| {
            std::env::split_paths(&paths)
                .map(|d| d.join(prog))
                .find(|p| p.is_file())
        })
        .or_else(|| {
            ["/usr/bin", "/usr/local/bin", "/bin", "/snap/bin"]
                .iter()
                .map(|d| PathBuf::from(d).join(prog))
                .find(|p| p.is_file())
        })
}

/// First probe binary found on the system.
pub fn detected_binary() -> Option<(&'static str, PathBuf)> {
    PROBE_BINARIES
        .iter()
        .find_map(|b| which(b).map(|p| (*b, p)))
}

/// Whether any pkg-config module resolves.
pub fn detected_pkgconfig() -> Vec<&'static str> {
    PROBE_PKGCONFIG
        .iter()
        .filter(|m| {
            std::process::Command::new("pkg-config")
                .args(["--exists", m])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        })
        .copied()
        .collect()
}

/// .desktop files matching probe stems.
pub fn detected_desktop() -> Vec<PathBuf> {
    let mut roots = vec![
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".local/share/applications"));
    }
    let mut out = Vec::new();
    for root in roots {
        let Ok(rd) = std::fs::read_dir(&root) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            let stem = p
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if PROBE_DESKTOP
                .iter()
                .any(|d| stem == *d || stem.starts_with(&format!("{d}-")))
            {
                out.push(p);
            }
        }
    }
    out
}

/// Run `<bin> --version` with a hard timeout; return first line.
pub fn detect_version() -> Option<String> {
    let (_, path) = detected_binary()?;
    let out = std::process::Command::new("timeout")
        .args(["2", path.to_str()?, "--version"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .next()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
}

/// Human-readable integration status.
pub fn status_report() -> String {
    let bin = detected_binary().map(|(n, _)| n.to_string());
    let pkgs = detected_pkgconfig();
    let desks = detected_desktop();
    let mut parts = Vec::new();
    parts.push(match &bin {
        Some(b) => format!("binary: {b}"),
        None => "binary: not found".to_string(),
    });
    if !pkgs.is_empty() {
        parts.push(format!("pkg-config: {}", pkgs.join(", ")));
    }
    if !desks.is_empty() {
        parts.push(format!("desktop entries: {}", desks.len()));
    }
    if let Some(v) = detect_version() {
        parts.push(format!("version: {v}"));
    }
    parts.join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_register_and_get_aaa() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        let entry = ComponentEntry::new("item-1", "Primary Item").unwrap();

        // Act
        reg.register(entry).unwrap();

        // Assert
        assert_eq!(reg.get("item-1").unwrap().label, "Primary Item");
    }

    #[test]
    fn test_status_lifecycle_aaa() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        let mut entry = ComponentEntry::new("svc-1", "Service").unwrap();
        entry.start();
        reg.register(entry).unwrap();

        // Act
        let running = reg.running_count();

        // Assert
        assert_eq!(running, 1);
    }

    #[test]
    fn test_duplicate_entry_aaa() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        reg.register(ComponentEntry::new("dup", "First").unwrap())
            .unwrap();

        // Act
        let res = reg.register(ComponentEntry::new("dup", "Second").unwrap());

        // Assert
        assert!(matches!(res, Err(ComponentError::AlreadyExists(_))));
    }

    #[test]
    fn test_invalid_empty_id_aaa() {
        // Arrange / Act
        let res = ComponentEntry::new("", "Invalid");

        // Assert
        assert!(matches!(res, Err(ComponentError::InvalidConfig(_))));
    }

    #[test]
    fn test_stop_entry() {
        // Arrange
        let mut entry = ComponentEntry::new("entry", "Test").unwrap();
        entry.start();
        // Act
        entry.stop();
        // Assert
        assert_eq!(entry.status, EntryStatus::Stopped);
    }

    #[test]
    fn test_add_tag() {
        // Arrange
        let mut entry = ComponentEntry::new("entry", "Test").unwrap();
        // Act
        entry.add_tag("tag1");
        // Assert
        assert_eq!(entry.tags.len(), 1);
    }

    #[test]
    fn test_add_empty_tag_ignored() {
        // Arrange
        let mut entry = ComponentEntry::new("entry", "Test").unwrap();
        // Act
        entry.add_tag("");
        // Assert
        assert!(entry.tags.is_empty());
    }

    #[test]
    fn test_entry_status_lifecycle() {
        // Arrange
        let mut entry = ComponentEntry::new("entry", "Test").unwrap();
        // Assert initial
        assert_eq!(entry.status, EntryStatus::Ready);
        // Act start
        entry.start();
        // Assert
        assert_eq!(entry.status, EntryStatus::Running);
        // Act stop
        entry.stop();
        // Assert
        assert_eq!(entry.status, EntryStatus::Stopped);
    }

    #[test]
    fn test_running_count_empty() {
        // Arrange
        let reg = ComponentRegistry::new();
        // Act / Assert
        assert_eq!(reg.running_count(), 0);
    }

    #[test]
    fn test_multiple_entries() {
        // Arrange
        let mut reg = ComponentRegistry::new();
        let e1 = ComponentEntry::new("entry-1", "Entry One").unwrap();
        let e2 = ComponentEntry::new("entry-2", "Entry Two").unwrap();
        let e3 = ComponentEntry::new("entry-3", "Entry Three").unwrap();
        // Act
        reg.register(e1).unwrap();
        reg.register(e2).unwrap();
        reg.register(e3).unwrap();
        // Assert
        assert!(reg.get("entry-1").is_ok());
        assert!(reg.get("entry-2").is_ok());
        assert!(reg.get("entry-3").is_ok());
    }

    #[test]
    fn test_entry_status_values() {
        // Arrange / Assert
        assert_eq!(EntryStatus::Ready, EntryStatus::Ready);
        assert_eq!(EntryStatus::Running, EntryStatus::Running);
        assert_eq!(EntryStatus::Stopped, EntryStatus::Stopped);
    }
}
