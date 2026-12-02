use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gw2_meta_helper_core::api_sync::apply_api_completions;
use gw2_meta_helper_core::catalog::{built_in_catalog, validate_custom_event};
use gw2_meta_helper_core::model::{
    AlertAction, AlertSeverity, EventCategory, EventDefinition, EventKind, EventSchedule,
    PersistedState, RepeatMode, WatchEntry,
};
use gw2_meta_helper_core::storage::{load_state, save_state};
use gw2_meta_helper_core::tracker::{tick, RuntimeAlertState};

use crate::api_client::ApiSyncHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackerTab {
    Upcoming,
    Timeline,
    All,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KindFilter {
    All,
    WorldBosses,
    MetaEvents,
}

impl KindFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All Types",
            Self::WorldBosses => "World Bosses",
            Self::MetaEvents => "Meta Events",
        }
    }

    pub fn matches(self, kind: EventKind) -> bool {
        match self {
            Self::All => true,
            Self::WorldBosses => kind == EventKind::WorldBoss,
            Self::MetaEvents => kind == EventKind::MetaEvent,
        }
    }

    pub fn all() -> &'static [Self] {
        &[Self::All, Self::WorldBosses, Self::MetaEvents]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomScheduleKind {
    Cycle,
    FixedUtc,
}

#[derive(Debug, Clone)]
pub struct CustomEventDraft {
    pub name: String,
    pub zone: String,
    pub kind: EventKind,
    pub map_id: i32,
    pub waypoint_code: String,
    pub schedule_kind: CustomScheduleKind,
    pub cycle_offset_minutes: i32,
    pub cycle_interval_minutes: i32,
    pub fixed_utc_times: String,
    pub duration_minutes: i32,
    pub repeat_mode: RepeatMode,
    pub remind_10m: bool,
    pub remind_5m: bool,
    pub remind_1m: bool,
    pub error_message: Option<String>,
}

impl Default for CustomEventDraft {
    fn default() -> Self {
        Self {
            name: String::new(),
            zone: String::new(),
            kind: EventKind::MetaEvent,
            map_id: 0,
            waypoint_code: String::new(),
            schedule_kind: CustomScheduleKind::Cycle,
            cycle_offset_minutes: 0,
            cycle_interval_minutes: 120,
            fixed_utc_times: String::from("01:00, 03:00"),
            duration_minutes: 15,
            repeat_mode: RepeatMode::Daily,
            remind_10m: false,
            remind_5m: true,
            remind_1m: true,
            error_message: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ActiveBanner {
    pub event_id: String,
    pub event_name: String,
    pub zone: String,
    pub map_id: u32,
    pub waypoint_code: String,
    pub occurrence_utc: i64,
    pub lead_time_minutes: u16,
    pub severity: AlertSeverity,
    pub copied_waypoint: bool,
    pub on_target_map: bool,
    pub created_at: Instant,
    pub is_test: bool,
}

pub struct AddonState {
    pub storage_path: Option<PathBuf>,
    pub builtin_catalog: Vec<EventDefinition>,
    pub persisted: PersistedState,
    pub runtime: RuntimeAlertState,
    pub window_open: bool,
    pub add_modal_open: bool,
    pub active_tab: TrackerTab,
    pub kind_filter: KindFilter,
    pub timeline_offset_minutes: i32,
    pub timeline_watched_only: bool,
    pub timeline_search: String,
    pub catalog_search: String,
    pub catalog_category_filter: Option<EventCategory>,
    pub catalog_default_repeat: RepeatMode,
    pub custom_draft: CustomEventDraft,
    pub banners: Vec<ActiveBanner>,
    pub alerts_expanded: bool,
    pub pending_clipboard: Option<String>,
    pub clipboard_feedback: Option<(String, Instant)>,
    pub current_map_id: Option<u32>,
    pub previous_map_id: Option<u32>,
    pub api_sync: ApiSyncHandle,
    pub last_api_sync_attempt: Option<Instant>,
    pub last_tick_at: Option<Instant>,
    pub now_utc: i64,
    pub dirty: bool,
}

impl AddonState {
    pub fn new(storage_path: Option<PathBuf>) -> Self {
        let persisted = storage_path
            .as_deref()
            .and_then(|path| load_state(path).ok())
            .unwrap_or_default();

        Self {
            storage_path,
            builtin_catalog: built_in_catalog(),
            persisted,
            runtime: RuntimeAlertState::new(),
            window_open: false,
            add_modal_open: false,
            active_tab: TrackerTab::Upcoming,
            kind_filter: KindFilter::All,
            timeline_offset_minutes: 0,
            timeline_watched_only: false,
            timeline_search: String::new(),
            catalog_search: String::new(),
            catalog_category_filter: None,
            catalog_default_repeat: RepeatMode::Daily,
            custom_draft: CustomEventDraft::default(),
            banners: Vec::new(),
            alerts_expanded: false,
            pending_clipboard: None,
            clipboard_feedback: None,
            current_map_id: None,
            previous_map_id: None,
            api_sync: ApiSyncHandle::new(),
            last_api_sync_attempt: None,
            last_tick_at: None,
            now_utc: unix_now_utc(),
            dirty: false,
        }
    }

    pub fn update_frame(&mut self, current_map_id: Option<u32>) {
        let map_changed = self.previous_map_id.is_some() && self.previous_map_id != current_map_id;
        self.previous_map_id = current_map_id;
        self.current_map_id = current_map_id;
        if let Some(map_id) = current_map_id {
            if map_id != 0 {
                self.banners
                    .retain(|b| b.is_test || b.on_target_map || b.map_id == 0 || b.map_id != map_id);
            }
        }
        if self.banners.is_empty() {
            self.alerts_expanded = false;
        }
        let now_instant = Instant::now();

        if let Some(Ok(snapshot)) = self.api_sync.take_completed() {
            let diff = apply_api_completions(
                unix_now_utc(),
                &snapshot,
                &mut self.persisted,
                &self.builtin_catalog,
            );
            if !diff.completed.is_empty() {
                self.banners
                    .retain(|b| b.is_test || !diff.completed.contains(&b.event_id));
                if self.banners.is_empty() {
                    self.alerts_expanded = false;
                }
                self.dirty = true;
            }
            if !diff.cleared.is_empty() {
                for id in &diff.cleared {
                    self.runtime.clear_event(id);
                }
                self.dirty = true;
            }
        }

        let api_key = self.persisted.settings.gw2_api_key.trim();
        if !api_key.is_empty() {
            let interval_secs = self.persisted.settings.api_sync_interval_seconds.max(60) as u64;
            let should_sync = match self.last_api_sync_attempt {
                None => true,
                Some(prev) => {
                    let elapsed = now_instant.duration_since(prev).as_secs();
                    elapsed >= interval_secs || (map_changed && elapsed >= 60)
                }
            };
            if should_sync {
                self.last_api_sync_attempt = Some(now_instant);
                self.api_sync.trigger_sync(api_key.to_string());
            }
        }

        if let Some((_, copied_at)) = &self.clipboard_feedback {
            if now_instant.duration_since(*copied_at).as_secs_f32() >= 2.5 {
                self.clipboard_feedback = None;
            }
        }

        let should_tick = self
            .last_tick_at
            .is_none_or(|prev| now_instant.duration_since(prev).as_secs() >= 1);
        if !should_tick {
            return;
        }
        self.last_tick_at = Some(now_instant);
        self.now_utc = unix_now_utc();

        let actions = tick(
            self.now_utc,
            self.current_map_id,
            &mut self.persisted,
            &mut self.runtime,
            &self.builtin_catalog,
        );

        let alert_batch_count = actions
            .iter()
            .filter(|a| matches!(a, AlertAction::ShowAlert { .. }))
            .count();
        let allow_batch_auto_copy = alert_batch_count == 1;

        for action in actions {
            match action {
                AlertAction::CopyWaypoint { waypoint_code } => {
                    if allow_batch_auto_copy {
                        self.queue_clipboard(waypoint_code);
                        for banner in &mut self.banners {
                            banner.copied_waypoint = false;
                        }
                    }
                }
                AlertAction::ShowAlert {
                    event_id,
                    event_name,
                    zone,
                    map_id,
                    waypoint_code,
                    occurrence_utc,
                    lead_time_minutes,
                    severity,
                    copied_waypoint,
                    on_target_map,
                    ..
                } => {
                    let effective_copied = allow_batch_auto_copy && copied_waypoint;
                    self.banners.retain(|b| b.event_id != event_id);
                    self.banners.push(ActiveBanner {
                        event_id,
                        event_name,
                        zone,
                        map_id,
                        waypoint_code,
                        occurrence_utc,
                        lead_time_minutes,
                        severity,
                        copied_waypoint: effective_copied,
                        on_target_map,
                        created_at: now_instant,
                        is_test: false,
                    });
                }
                AlertAction::AutoCompleted { .. } => {
                    self.dirty = true;
                }
            }
        }

        if self.dirty {
            self.save_now();
        }
    }

    pub fn queue_clipboard(&mut self, code: String) {
        if code.trim().is_empty() {
            return;
        }
        self.pending_clipboard = Some(code.clone());
        self.clipboard_feedback = Some((code, Instant::now()));
    }

    pub fn copy_banner_waypoint(&mut self, event_id: &str, waypoint_code: String) {
        if waypoint_code.trim().is_empty() {
            return;
        }
        self.queue_clipboard(waypoint_code);
        for banner in &mut self.banners {
            banner.copied_waypoint = banner.event_id == event_id;
        }
    }

    pub fn dismiss_all_banners(&mut self) {
        self.banners.clear();
        self.alerts_expanded = false;
    }

    pub fn save_now(&mut self) {
        if let Some(path) = &self.storage_path {
            if save_state(path, &self.persisted).is_ok() {
                self.dirty = false;
            }
        } else {
            self.dirty = false;
        }
    }

    pub fn is_watched(&self, event_id: &str) -> bool {
        self.persisted
            .watchlist
            .iter()
            .any(|entry| entry.event_id == event_id)
    }

    pub fn watch_event(&mut self, event_id: &str, repeat_mode: RepeatMode) {
        if self.is_watched(event_id) {
            return;
        }
        self.persisted.watchlist.push(WatchEntry {
            event_id: event_id.to_string(),
            lead_times_minutes: self.persisted.settings.default_lead_times_minutes.clone(),
            repeat_mode,
            auto_copy_waypoint: None,
            auto_complete_on_map: None,
            muted: false,
            completed_at_utc: None,
        });
        self.dirty = true;
    }

    pub fn unwatch_event(&mut self, event_id: &str) {
        let before = self.persisted.watchlist.len();
        self.persisted
            .watchlist
            .retain(|entry| entry.event_id != event_id);
        self.banners.retain(|banner| banner.event_id != event_id);
        self.runtime.clear_event(event_id);
        if self.persisted.watchlist.len() != before {
            self.dirty = true;
        }
    }

    pub fn quick_add_starter_pack(&mut self) {
        for event_id in [
            "core_hwb_tequatl_the_sunless",
            "core_wb_the_shatterer",
            "hot_td_king_of_the_jungle_chak_gerent",
            "hot_ab_battle_in_tarir_octovine",
            "public_eotn_dragonstorm",
        ] {
            self.watch_event(event_id, RepeatMode::Daily);
        }
    }

    pub fn mark_done(&mut self, event_id: &str) {
        let now = unix_now_utc();
        if let Some(entry) = self
            .persisted
            .watchlist
            .iter_mut()
            .find(|e| e.event_id == event_id)
        {
            entry.completed_at_utc = Some(now);
            self.banners.retain(|b| b.event_id != event_id);
            self.dirty = true;
        }
    }

    pub fn undo_done(&mut self, event_id: &str) {
        if let Some(entry) = self
            .persisted
            .watchlist
            .iter_mut()
            .find(|e| e.event_id == event_id)
        {
            entry.completed_at_utc = None;
            self.runtime.clear_event(event_id);
            self.dirty = true;
        }
    }

    pub fn add_custom_event_from_draft(&mut self) -> Result<(), String> {
        let draft = &self.custom_draft;
        let schedule = match draft.schedule_kind {
            CustomScheduleKind::Cycle => {
                if draft.cycle_interval_minutes <= 0 {
                    return Err("Cycle interval must be greater than 0 minutes.".to_string());
                }
                let interval = draft.cycle_interval_minutes as u16;
                let offset = draft.cycle_offset_minutes.rem_euclid(interval as i32) as u16;
                EventSchedule::Cycle {
                    offset_minutes: offset,
                    interval_minutes: interval,
                }
            }
            CustomScheduleKind::FixedUtc => {
                let minutes_of_day =
                    gw2_meta_helper_core::catalog::parse_utc_times_list(&draft.fixed_utc_times)?;
                EventSchedule::FixedUtcMinutes { minutes_of_day }
            }
        };

        if draft.duration_minutes <= 0 {
            return Err("Duration must be greater than 0 minutes.".to_string());
        }

        let existing_ids: Vec<&str> = self
            .builtin_catalog
            .iter()
            .chain(self.persisted.custom_events.iter())
            .map(|e| e.id.as_str())
            .collect();
        let id = gw2_meta_helper_core::catalog::slugify_custom_id(&draft.name, &existing_ids);

        let event = EventDefinition {
            id: id.clone(),
            name: draft.name.trim().to_string(),
            zone: draft.zone.trim().to_string(),
            bar_name: draft.zone.trim().to_string(),
            category: EventCategory::Custom,
            kind: draft.kind,
            map_id: draft.map_id.max(0) as u32,
            waypoint_code: draft.waypoint_code.trim().to_string(),
            schedule,
            duration_minutes: draft.duration_minutes as u16,
            api_worldboss_id: None,
            api_mapchest_id: None,
            is_custom: true,
        };

        validate_custom_event(&event, &existing_ids).map_err(|err| err.to_string())?;

        let mut leads = Vec::new();
        if draft.remind_10m {
            leads.push(10);
        }
        if draft.remind_5m {
            leads.push(5);
        }
        if draft.remind_1m {
            leads.push(1);
        }
        if leads.is_empty() {
            leads.push(5);
        }

        self.persisted.custom_events.push(event);
        self.persisted.watchlist.push(WatchEntry {
            event_id: id,
            lead_times_minutes: leads,
            repeat_mode: draft.repeat_mode,
            auto_copy_waypoint: None,
            auto_complete_on_map: None,
            muted: false,
            completed_at_utc: None,
        });
        self.dirty = true;
        Ok(())
    }

    pub fn trigger_manual_sync(&mut self) {
        let key = self.persisted.settings.gw2_api_key.trim().to_string();
        if key.is_empty() {
            return;
        }
        self.last_api_sync_attempt = Some(Instant::now());
        self.api_sync.trigger_sync(key);
    }

    pub fn trigger_test_alert(&mut self, lead_minutes: u16) {
        let now = unix_now_utc();
        let severity = if lead_minutes <= 1 {
            AlertSeverity::Urgent
        } else {
            AlertSeverity::Warning
        };
        let waypoint = "[&BNABAAA=]".to_string();
        let copied = self.persisted.settings.auto_copy_waypoint;
        if copied {
            self.queue_clipboard(waypoint.clone());
        }
        self.banners.retain(|b| b.event_id != "__test_alert__");
        self.banners.push(ActiveBanner {
            event_id: "__test_alert__".to_string(),
            event_name: "Tequatl the Sunless (Preview)".to_string(),
            zone: "Sparkfly Fen".to_string(),
            map_id: 53,
            waypoint_code: waypoint,
            occurrence_utc: now + (lead_minutes as i64) * 60,
            lead_time_minutes: lead_minutes,
            severity,
            copied_waypoint: copied,
            on_target_map: false,
            created_at: Instant::now(),
            is_test: true,
        });
    }

    pub fn trigger_test_multi_alert(&mut self) {
        let now = unix_now_utc();
        let created_at = Instant::now();
        let occurrence_utc = now + 50;
        let samples = [
            (
                "__test_multi_1__",
                "Tequatl the Sunless",
                "Sparkfly Fen",
                53_u32,
                "[&BNABAAA=]",
            ),
            (
                "__test_multi_2__",
                "Battle in Tarir (Octovine)",
                "Auric Basin",
                1043_u32,
                "[&BAIIAAA=]",
            ),
            (
                "__test_multi_3__",
                "Dragonstorm",
                "Eye of the North",
                1370_u32,
                "[&BAkMAAA=]",
            ),
            (
                "__test_multi_4__",
                "Convergence: Mount Balrior",
                "Lowland Shore",
                1550_u32,
                "[&BK4OAAA=]",
            ),
            (
                "__test_multi_5__",
                "Fractal Incursions: Snowden Drifts",
                "Snowden Drifts",
                31_u32,
                "[&BLQAAAA=]",
            ),
        ];

        self.banners.retain(|b| !b.is_test);
        for (event_id, event_name, zone, map_id, waypoint_code) in samples {
            self.banners.push(ActiveBanner {
                event_id: event_id.to_string(),
                event_name: event_name.to_string(),
                zone: zone.to_string(),
                map_id,
                waypoint_code: waypoint_code.to_string(),
                occurrence_utc,
                lead_time_minutes: 1,
                severity: AlertSeverity::Urgent,
                copied_waypoint: false,
                on_target_map: false,
                created_at,
                is_test: true,
            });
        }
        self.alerts_expanded = false;
    }
}

pub fn unix_now_utc() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
