use std::collections::HashSet;

use crate::catalog::find_event;
use crate::model::{EventDefinition, PersistedState, RepeatMode};
use crate::schedule::is_completed_for_current_window;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApiCompletionSnapshot {
    pub worldbosses: Vec<String>,
    pub mapchests: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ApiSyncDiff {
    pub completed: Vec<String>,
    pub cleared: Vec<String>,
}

pub fn apply_api_completions(
    now_utc: i64,
    snapshot: &ApiCompletionSnapshot,
    state: &mut PersistedState,
    builtin_catalog: &[EventDefinition],
) -> ApiSyncDiff {
    let bosses: HashSet<&str> = snapshot.worldbosses.iter().map(String::as_str).collect();
    let chests: HashSet<&str> = snapshot.mapchests.iter().map(String::as_str).collect();
    let custom_events = state.custom_events.clone();
    let mut diff = ApiSyncDiff::default();

    for entry in &mut state.watchlist {
        if entry.repeat_mode == RepeatMode::Always {
            continue;
        }

        let Some(event) = find_event(&entry.event_id, builtin_catalog, &custom_events) else {
            continue;
        };

        if event.api_worldboss_id.is_none() && event.api_mapchest_id.is_none() {
            continue;
        }

        let boss_done = event
            .api_worldboss_id
            .as_deref()
            .is_some_and(|id| bosses.contains(id));
        let chest_done = event
            .api_mapchest_id
            .as_deref()
            .is_some_and(|id| chests.contains(id));
        let api_done = boss_done || chest_done;
        let currently_done =
            is_completed_for_current_window(entry.repeat_mode, entry.completed_at_utc, now_utc);

        if api_done && !currently_done {
            entry.completed_at_utc = Some(now_utc);
            diff.completed.push(entry.event_id.clone());
        } else if !api_done && currently_done && entry.repeat_mode == RepeatMode::Daily {
            entry.completed_at_utc = None;
            diff.cleared.push(entry.event_id.clone());
        }
    }

    diff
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
        let diff = apply_api_completions(now, &snapshot, &mut state, &catalog);
        assert_eq!(
            diff.completed,
            vec![
                "core_hwb_tequatl_the_sunless".to_string(),
                "hot_ab_battle_in_tarir_octovine".to_string()
            ]
        );
        assert!(diff.cleared.is_empty());
        assert_eq!(state.watchlist[0].completed_at_utc, Some(now));
        assert_eq!(state.watchlist[1].completed_at_utc, Some(now));
        assert_eq!(state.watchlist[2].completed_at_utc, None);

        let second_pass = apply_api_completions(now + 300, &snapshot, &mut state, &catalog);
        assert!(second_pass.completed.is_empty());
        assert!(second_pass.cleared.is_empty());
    }

    #[test]
    fn clears_daily_api_tracked_entries_when_absent_from_snapshot_but_preserves_weekly_and_non_api() {
        let catalog = built_in_catalog();
        let now = 1_700_010_000;
        let mut state = PersistedState::default();

        let mut daily_api = entry("core_hwb_tequatl_the_sunless", RepeatMode::Daily);
        daily_api.completed_at_utc = Some(now);
        let mut weekly_api = entry("hot_ab_battle_in_tarir_octovine", RepeatMode::Weekly);
        weekly_api.completed_at_utc = Some(now);
        let mut daily_non_api = entry("public_eotn_dragonstorm", RepeatMode::Daily);
        daily_non_api.completed_at_utc = Some(now);

        state.watchlist.push(daily_api);
        state.watchlist.push(weekly_api);
        state.watchlist.push(daily_non_api);

        let empty_snapshot = ApiCompletionSnapshot::default();
        let diff = apply_api_completions(now + 60, &empty_snapshot, &mut state, &catalog);

        assert!(diff.completed.is_empty());
        assert_eq!(diff.cleared, vec!["core_hwb_tequatl_the_sunless".to_string()]);
        assert_eq!(state.watchlist[0].completed_at_utc, None);
        assert_eq!(state.watchlist[1].completed_at_utc, Some(now));
        assert_eq!(state.watchlist[2].completed_at_utc, Some(now));
    }
}
