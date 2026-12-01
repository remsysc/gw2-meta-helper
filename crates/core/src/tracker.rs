use std::collections::HashSet;

use crate::catalog::find_event;
use crate::model::{
    AlertAction, AlertSeverity, EventDefinition, PersistedState, RepeatMode, WatchEntry,
};
use crate::schedule::{event_timing, is_completed_for_current_window};

#[derive(Debug, Default)]
pub struct RuntimeAlertState {
    fired: HashSet<(String, i64, u16)>,
}

impl RuntimeAlertState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn prune_before(&mut self, cutoff_utc: i64) {
        self.fired
            .retain(|(_, occurrence_utc, _)| *occurrence_utc >= cutoff_utc);
    }

    pub fn clear_event(&mut self, event_id: &str) {
        self.fired.retain(|(id, _, _)| id != event_id);
    }

    pub fn fired_keys(&self) -> Vec<(String, i64, u16)> {
        let mut keys: Vec<_> = self.fired.iter().cloned().collect();
        keys.sort();
        keys
    }

    pub fn from_fired_keys(keys: Vec<(String, i64, u16)>) -> Self {
        Self {
            fired: keys.into_iter().collect(),
        }
    }
}

pub fn effective_auto_copy(entry: &WatchEntry, state: &PersistedState) -> bool {
    entry
        .auto_copy_waypoint
        .unwrap_or(state.settings.auto_copy_waypoint)
}

pub fn effective_auto_complete(entry: &WatchEntry, state: &PersistedState) -> bool {
    entry
        .auto_complete_on_map
        .unwrap_or(state.settings.auto_complete_on_map)
}

pub fn tick(
    now_utc: i64,
    current_map_id: Option<u32>,
    state: &mut PersistedState,
    runtime: &mut RuntimeAlertState,
    builtin_catalog: &[EventDefinition],
) -> Vec<AlertAction> {
    runtime.prune_before(now_utc - 3_600);

    let mut actions = Vec::new();
    let global_auto_copy = state.settings.auto_copy_waypoint;
    let global_auto_complete = state.settings.auto_complete_on_map;
    let remind_1m_on_map = state.settings.remind_1m_on_map;
    let has_api_key = !state.settings.gw2_api_key.trim().is_empty();
    let custom_events = state.custom_events.clone();

    for entry in &mut state.watchlist {
        if entry.muted {
            continue;
        }

        let Some(event) = find_event(&entry.event_id, builtin_catalog, &custom_events) else {
            continue;
        };

        let timing = event_timing(&event.schedule, event.duration_minutes, now_utc);
        let on_target_map = current_map_id.is_some_and(|map_id| map_id != 0 && map_id == event.map_id);

        if on_target_map {
            let done_now =
                is_completed_for_current_window(entry.repeat_mode, entry.completed_at_utc, now_utc);
            let tracked_by_api =
                has_api_key && (event.api_worldboss_id.is_some() || event.api_mapchest_id.is_some());
            let allow_auto_complete =
                !tracked_by_api && entry.auto_complete_on_map.unwrap_or(global_auto_complete);
            if !done_now
                && allow_auto_complete
                && entry.repeat_mode != RepeatMode::Always
                && timing.active_start_utc.is_some()
            {
                entry.completed_at_utc = Some(now_utc);
                actions.push(AlertAction::AutoCompleted {
                    event_id: entry.event_id.clone(),
                    completed_at_utc: now_utc,
                });
            }
            if !remind_1m_on_map {
                continue;
            }
        }

        if is_completed_for_current_window(
            entry.repeat_mode,
            entry.completed_at_utc,
            timing.next_start_utc,
        ) {
            continue;
        }

        let mut leads = entry.lead_times_minutes.clone();
        leads.sort_unstable();
        leads.dedup();

        for lead_minutes in leads {
            if lead_minutes == 0 || (on_target_map && lead_minutes > 1) {
                continue;
            }
            let lead_seconds = (lead_minutes as i64) * 60;
            if timing.seconds_until_next <= lead_seconds && timing.seconds_until_next > 0 {
                let key = (entry.event_id.clone(), timing.next_start_utc, lead_minutes);
                if runtime.fired.contains(&key) {
                    continue;
                }
                runtime.fired.insert(key);

                let allow_auto_copy = entry.auto_copy_waypoint.unwrap_or(global_auto_copy);
                let has_waypoint = !event.waypoint_code.trim().is_empty();
                let should_copy = !on_target_map && allow_auto_copy && has_waypoint;
                let severity = if lead_minutes <= 1 {
                    AlertSeverity::Urgent
                } else {
                    AlertSeverity::Warning
                };

                if should_copy {
                    actions.push(AlertAction::CopyWaypoint {
                        waypoint_code: event.waypoint_code.clone(),
                    });
                }

                actions.push(AlertAction::ShowAlert {
                    event_id: event.id.clone(),
                    event_name: event.name.clone(),
                    zone: event.zone.clone(),
                    map_id: event.map_id,
                    waypoint_code: event.waypoint_code.clone(),
                    occurrence_utc: timing.next_start_utc,
                    lead_time_minutes: lead_minutes,
                    starts_in_seconds: timing.seconds_until_next,
                    severity,
                    copied_waypoint: should_copy,
                    on_target_map,
                });
                break;
            }
        }
    }

    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::built_in_catalog;

    fn state_with_tequatl(repeat_mode: RepeatMode) -> PersistedState {
        let mut state = PersistedState::default();
        state.watchlist.push(WatchEntry {
            event_id: "core_hwb_tequatl_the_sunless".to_string(),
            lead_times_minutes: vec![5, 1],
            repeat_mode,
            auto_copy_waypoint: None,
            auto_complete_on_map: None,
            muted: false,
            completed_at_utc: None,
        });
        state
    }

    #[test]
    fn fires_warning_at_5m_and_deduplicates_then_fires_urgent_at_1m() {
        let catalog = built_in_catalog();
        let mut state = state_with_tequatl(RepeatMode::Daily);
        let mut runtime = RuntimeAlertState::new();
        let midnight = 1_700_006_400;

        let actions_5m = tick(midnight - 295, Some(15), &mut state, &mut runtime, &catalog);
        assert_eq!(actions_5m.len(), 2);
        assert!(matches!(
            &actions_5m[0],
            AlertAction::CopyWaypoint { waypoint_code } if waypoint_code == "[&BNABAAA=]"
        ));
        assert!(matches!(
            &actions_5m[1],
            AlertAction::ShowAlert {
                map_id: 53,
                lead_time_minutes: 5,
                severity: AlertSeverity::Warning,
                copied_waypoint: true,
                ..
            }
        ));

        let actions_repeat = tick(midnight - 250, Some(15), &mut state, &mut runtime, &catalog);
        assert!(actions_repeat.is_empty());

        let actions_1m = tick(midnight - 55, Some(15), &mut state, &mut runtime, &catalog);
        assert_eq!(actions_1m.len(), 2);
        assert!(matches!(
            &actions_1m[1],
            AlertAction::ShowAlert {
                map_id: 53,
                lead_time_minutes: 1,
                severity: AlertSeverity::Urgent,
                copied_waypoint: true,
                ..
            }
        ));
    }

    #[test]
    fn suppresses_alerts_and_autocopy_when_already_on_target_map() {
        let catalog = built_in_catalog();
        let mut state = state_with_tequatl(RepeatMode::Daily);
        let mut runtime = RuntimeAlertState::new();
        let midnight = 1_700_006_400;

        let actions = tick(midnight - 55, Some(53), &mut state, &mut runtime, &catalog);
        assert!(actions.is_empty());
        assert_eq!(state.watchlist[0].completed_at_utc, None);
    }

    #[test]
    fn auto_completes_only_when_on_map_during_active_window_for_daily_or_weekly() {
        let catalog = built_in_catalog();
        let midnight = 1_700_006_400;

        let mut daily_state = state_with_tequatl(RepeatMode::Daily);
        let mut runtime = RuntimeAlertState::new();
        let actions_active = tick(midnight + 30, Some(53), &mut daily_state, &mut runtime, &catalog);
        assert_eq!(
            actions_active,
            vec![AlertAction::AutoCompleted {
                event_id: "core_hwb_tequatl_the_sunless".to_string(),
                completed_at_utc: midnight + 30,
            }]
        );
        assert_eq!(daily_state.watchlist[0].completed_at_utc, Some(midnight + 30));

        let mut always_state = state_with_tequatl(RepeatMode::Always);
        let actions_always =
            tick(midnight + 30, Some(53), &mut always_state, &mut runtime, &catalog);
        assert!(actions_always.is_empty());
        assert_eq!(always_state.watchlist[0].completed_at_utc, None);
    }

    #[test]
    fn done_entry_stays_silent_until_next_daily_reset() {
        let catalog = built_in_catalog();
        let midnight = 1_700_006_400;
        let mut state = state_with_tequatl(RepeatMode::Daily);
        state.watchlist[0].completed_at_utc = Some(midnight + 60);
        let mut runtime = RuntimeAlertState::new();

        let same_day_3h = midnight + 3 * 3_600 - 50;
        let actions_same_day = tick(same_day_3h, Some(15), &mut state, &mut runtime, &catalog);
        assert!(actions_same_day.is_empty());

        let next_day_midnight = midnight + 86_400;
        let actions_next_day = tick(
            next_day_midnight - 50,
            Some(15),
            &mut state,
            &mut runtime,
            &catalog,
        );
        assert!(!actions_next_day.is_empty());
    }

    #[test]
    fn auto_copy_disabled_does_not_emit_copy_waypoint() {
        let catalog = built_in_catalog();
        let mut state = state_with_tequatl(RepeatMode::Daily);
        state.settings.auto_copy_waypoint = false;
        let mut runtime = RuntimeAlertState::new();
        let midnight = 1_700_006_400;

        let actions = tick(midnight - 55, Some(15), &mut state, &mut runtime, &catalog);
        assert_eq!(actions.len(), 1);
        assert!(matches!(
            &actions[0],
            AlertAction::ShowAlert {
                copied_waypoint: false,
                ..
            }
        ));
    }

    #[test]
    fn skips_map_autocomplete_for_api_tracked_events_when_api_key_is_configured() {
        let catalog = built_in_catalog();
        let midnight = 1_700_006_400;
        let mut state = state_with_tequatl(RepeatMode::Daily);
        state.settings.gw2_api_key = "TEST-KEY".to_string();
        let mut runtime = RuntimeAlertState::new();

        let actions = tick(midnight + 30, Some(53), &mut state, &mut runtime, &catalog);
        assert!(actions.is_empty());
        assert_eq!(state.watchlist[0].completed_at_utc, None);
    }

    #[test]
    fn fires_1m_reminder_on_target_map_without_autocopy_when_enabled() {
        let catalog = built_in_catalog();
        let midnight = 1_700_006_400;
        let mut state = state_with_tequatl(RepeatMode::Daily);
        state.settings.remind_1m_on_map = true;
        let mut runtime = RuntimeAlertState::new();

        let actions_5m = tick(midnight - 295, Some(53), &mut state, &mut runtime, &catalog);
        assert!(actions_5m.is_empty());

        let actions_1m = tick(midnight - 55, Some(53), &mut state, &mut runtime, &catalog);
        assert_eq!(actions_1m.len(), 1);
        assert!(matches!(
            &actions_1m[0],
            AlertAction::ShowAlert {
                map_id: 53,
                lead_time_minutes: 1,
                severity: AlertSeverity::Urgent,
                copied_waypoint: false,
                on_target_map: true,
                ..
            }
        ));

        let actions_repeat = tick(midnight - 40, Some(53), &mut state, &mut runtime, &catalog);
        assert!(actions_repeat.is_empty());

        state.watchlist[0].completed_at_utc = Some(midnight + 60);
        let mut runtime_done = RuntimeAlertState::new();
        let same_day_3h = midnight + 3 * 3_600 - 55;
        let actions_done = tick(same_day_3h, Some(53), &mut state, &mut runtime_done, &catalog);
        assert!(actions_done.is_empty());
    }
}
