//! Saved browser settings.
use crate::rules::LevelSettings;

pub fn parse_level(saved: Option<&str>) -> Option<LevelSettings> {
    serde_json::from_str(saved?).ok()
}

pub fn parse_classic(saved: Option<&str>) -> bool {
    saved == Some("true")
}
