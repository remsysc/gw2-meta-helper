use std::collections::HashSet;

use crate::catalog::find_event;
use crate::model::{EventDefinition, PersistedState, RepeatMode};
use crate::schedule::is_completed_for_current_window;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApiCompletionSnapshot {
    pub worldbosses: Vec<String>,
    pub mapchests: Vec<String>,
}

pub fn apply_api_completions(
    now_utc: i64,
    snapshot: &ApiCompletionSnapshot,
    state: &mut PersistedState,
    builtin_catalog: &[EventDefinition],
) -> Vec<String> {
    let bosses: HashSet<&str> = snapshot.worldbosses.iter().map(String::as_str).collect();
    let chests: HashSet<&str> = snapshot.mapchests.iter().map(String::as_str).collect();
    let custom_events = state.custom_events.clone();
    let mut newly_completed = Vec::new();

    for entry in &mut state.watchlist {
        if entry.repeat_mode == RepeatMode::Always {
            continue;
        }
        if is_completed_for_current_window(entry.repeat_mode, entry.completed_at_utc, now_utc) {
            continue;
        }

        let Some(event) = find_event(&entry.event_id, builtin_catalog, &custom_events) else {
            continue;
        };

        let boss_done = event
            .api_worldboss_id
            .as_deref()
            .is_some_and(|id| bosses.contains(id));
        let chest_done = event
            .api_mapchest_id
            .as_deref()
            .is_some_and(|id| chests.contains(id));

        if boss_done || chest_done {
            entry.completed_at_utc = Some(now_utc);
            newly_completed.push(entry.event_id.clone());
        }
    }

    newly_completed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::built_in_catalog;
    use crate::model::WatchEntry;

    fn entry(id: &str, repeat_mode: RepeatMode) -> WatchEntry {
        WatchEntry {
            event_id: id.to_string(),
            lead_times_minutes: vec![5, 1],
            repeat_mode,
            auto_copy_waypoint: None,
            auto_complete_on_map: None,
            muted: false,
            completed_at_utc: None,
        }
    }

    #[test]
    fn marks_worldboss_and_mapchest_entries_done_from_api_snapshot() {
        let catalog = built_in_catalog();
        let mut state = PersistedState::default();
        state.watchlist.push(entry("core_hwb_tequatl_the_sunless", RepeatMode::Daily));
        state
            .watchlist
            .push(entry("hot_ab_battle_in_tarir_octovine", RepeatMode::Daily));
        state.watchlist.push(entry("core_wb_the_shatterer", RepeatMode::Always));

        let snapshot = ApiCompletionSnapshot {
            worldbosses: vec!["tequatl_the_sunless".to_string(), "the_shatterer".to_string()],
            mapchests: vec!["auric_basin_heros_choice_chest".to_string()],
        };

        let now = 1_700_010_000;
        let completed = apply_api_completions(now, &snapshot, &mut state, &catalog);
        assert_eq!(
            completed,
            vec![
                "core_hwb_tequatl_the_sunless".to_string(),
                "hot_ab_battle_in_tarir_octovine".to_string()
            ]
        );
        assert_eq!(state.watchlist[0].completed_at_utc, Some(now));
        assert_eq!(state.watchlist[1].completed_at_utc, Some(now));
        assert_eq!(state.watchlist[2].completed_at_utc, None);

        let second_pass = apply_api_completions(now + 300, &snapshot, &mut state, &catalog);
        assert!(second_pass.is_empty());
    }
}
