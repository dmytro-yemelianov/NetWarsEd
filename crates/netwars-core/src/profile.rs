use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub selectable: bool,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub confidence: Option<String>,
    #[serde(default)]
    pub units: Option<String>,
    #[serde(default)]
    pub reconstructs: Option<String>,
    #[serde(flatten)]
    pub extra: HashMap<String, serde_yaml::Value>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ProfileError {
    NotFound(String),
    NotSelectable,
    ParseError(String),
    IoError(String),
}

impl std::fmt::Display for ProfileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProfileError::NotFound(name) => write!(f, "Profile '{}' not found", name),
            ProfileError::NotSelectable => write!(f, "Profile is not selectable"),
            ProfileError::ParseError(msg) => write!(f, "YAML parse error: {}", msg),
            ProfileError::IoError(msg) => write!(f, "IO error: {}", msg),
        }
    }
}

impl std::error::Error for ProfileError {}

/// Loads a profile from the profiles directory without enforcing selectability.
pub fn load_raw(name: &str) -> Result<Profile, ProfileError> {
    let candidates = [
        PathBuf::from(format!("profiles/{}.yaml", name)),
        PathBuf::from(format!("../../profiles/{}.yaml", name)),
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../profiles")
            .join(format!("{}.yaml", name)),
    ];

    let path = candidates
        .iter()
        .find(|p| p.exists())
        .ok_or_else(|| ProfileError::NotFound(name.to_string()))?;

    let content = fs::read_to_string(path)
        .map_err(|e| ProfileError::IoError(e.to_string()))?;

    let profile: Profile = serde_yaml::from_str(&content)
        .map_err(|e| ProfileError::ParseError(e.to_string()))?;

    Ok(profile)
}

/// Loads a profile and verifies that it is selectable for execution.
/// Profiles with `selectable: false` (e.g. unmeasured classic-dos or reference models)
/// are rejected with `ProfileError::NotSelectable`.
pub fn load(name: &str) -> Result<Profile, ProfileError> {
    let profile = load_raw(name)?;
    if !profile.selectable {
        return Err(ProfileError::NotSelectable);
    }
    Ok(profile)
}
