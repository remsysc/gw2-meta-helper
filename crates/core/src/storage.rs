use std::fs;
use std::io;
use std::path::Path;

use crate::model::PersistedState;

pub fn load_state(path: &Path) -> io::Result<PersistedState> {
    if !path.exists() {
        return Ok(PersistedState::default());
    }
    let contents = fs::read_to_string(path)?;
    serde_json::from_str(&contents)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
}

pub fn save_state(path: &Path, state: &PersistedState) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let serialized = serde_json::to_string_pretty(state)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let temp_path = path.with_extension("json.tmp");
    fs::write(&temp_path, serialized)?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&temp_path, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{RepeatMode, WatchEntry};

    #[test]
    fn round_trips_persisted_state_atomically() {
        let dir = std::env::temp_dir().join(format!(
            "gw2_meta_helper_test_{}",
            std::process::id()
        ));
        let path = dir.join("state.json");
        let _ = fs::remove_dir_all(&dir);

        let initial = load_state(&path).unwrap();
        assert_eq!(initial, PersistedState::default());

        let mut state = PersistedState::default();
        state.watchlist.push(WatchEntry {
            event_id: "wb_tequatl".to_string(),
            lead_times_minutes: vec![5, 1],
            repeat_mode: RepeatMode::Daily,
            auto_copy_waypoint: None,
            auto_complete_on_map: None,
            muted: false,
            completed_at_utc: Some(1_700_006_450),
        });

        save_state(&path, &state).unwrap();
        let reloaded = load_state(&path).unwrap();
        assert_eq!(reloaded, state);

        let _ = fs::remove_dir_all(&dir);
    }
}
