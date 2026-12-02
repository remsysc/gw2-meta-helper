use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventCategory {
    #[serde(alias = "world_boss")]
    CoreTyria,
    #[serde(alias = "living_world_season_2")]
    LivingWorldSeason2,
    HeartOfThorns,
    #[serde(alias = "living_world_season_3")]
    LivingWorldSeason3,
    PathOfFire,
    #[serde(alias = "living_world_season_4")]
    LivingWorldSeason4,
    IcebroodSaga,
    EndOfDragons,
    SecretsOfTheObscure,
    JanthirWilds,
    VisionsOfEternity,
    PublicInstances,
    SpecialEvents,
    Custom,
}

impl EventCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::CoreTyria => "Core Tyria",
            Self::LivingWorldSeason2 => "Living World Season 2",
            Self::HeartOfThorns => "Heart of Thorns",
            Self::LivingWorldSeason3 => "Living World Season 3",
            Self::PathOfFire => "Path of Fire",
            Self::LivingWorldSeason4 => "Living World Season 4",
            Self::IcebroodSaga => "The Icebrood Saga",
            Self::EndOfDragons => "End of Dragons",
            Self::SecretsOfTheObscure => "Secrets of the Obscure",
            Self::JanthirWilds => "Janthir Wilds",
            Self::VisionsOfEternity => "Visions of Eternity",
            Self::PublicInstances => "Public Instances",
            Self::SpecialEvents => "Special Events",
            Self::Custom => "Custom",
        }
    }

    pub fn all() -> &'static [Self] {
        &[
            Self::CoreTyria,
            Self::LivingWorldSeason2,
            Self::HeartOfThorns,
            Self::LivingWorldSeason3,
            Self::PathOfFire,
            Self::LivingWorldSeason4,
            Self::IcebroodSaga,
            Self::EndOfDragons,
            Self::SecretsOfTheObscure,
            Self::JanthirWilds,
            Self::VisionsOfEternity,
            Self::PublicInstances,
            Self::SpecialEvents,
            Self::Custom,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventSchedule {
    Cycle {
        offset_minutes: u16,
        interval_minutes: u16,
    },
    FixedUtcMinutes {
        minutes_of_day: Vec<u16>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    WorldBoss,
    #[default]
    MetaEvent,
}

impl EventKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::WorldBoss => "World Boss",
            Self::MetaEvent => "Meta Event",
        }
    }

    pub fn all() -> &'static [Self] {
        &[Self::MetaEvent, Self::WorldBoss]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventDefinition {
    pub id: String,
    pub name: String,
    pub zone: String,
    #[serde(default)]
    pub bar_name: String,
    pub category: EventCategory,
    #[serde(default)]
    pub kind: EventKind,
    pub map_id: u32,
    pub waypoint_code: String,
    pub schedule: EventSchedule,
    pub duration_minutes: u16,
    #[serde(default)]
    pub api_worldboss_id: Option<String>,
    #[serde(default)]
    pub api_mapchest_id: Option<String>,
    #[serde(default)]
    pub is_custom: bool,
}

impl EventDefinition {
    pub fn display_bar_name(&self) -> &str {
        if self.bar_name.trim().is_empty() {
            &self.zone
        } else {
            &self.bar_name
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepeatMode {
    Always,
    Daily,
    Weekly,
}

impl RepeatMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Always => "Always",
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
        }
    }

    pub fn all() -> &'static [Self] {
        &[Self::Always, Self::Daily, Self::Weekly]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchEntry {
    pub event_id: String,
    #[serde(default = "default_lead_times")]
    pub lead_times_minutes: Vec<u16>,
    #[serde(default = "default_repeat_mode")]
    pub repeat_mode: RepeatMode,
    #[serde(default)]
    pub auto_copy_waypoint: Option<bool>,
    #[serde(default)]
    pub auto_complete_on_map: Option<bool>,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub completed_at_utc: Option<i64>,
}

fn default_lead_times() -> Vec<u16> {
    vec![5, 1]
}

fn default_repeat_mode() -> RepeatMode {
    RepeatMode::Daily
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GlobalSettings {
    #[serde(default = "default_true")]
    pub auto_copy_waypoint: bool,
    #[serde(default = "default_true")]
    pub auto_complete_on_map: bool,
    #[serde(default)]
    pub remind_1m_on_map: bool,
    #[serde(default = "default_lead_times")]
    pub default_lead_times_minutes: Vec<u16>,
    #[serde(default = "default_banner_dismiss")]
    pub banner_auto_dismiss_seconds: u16,
    #[serde(default = "default_true")]
    pub show_completed_in_main: bool,
    #[serde(default)]
    pub gw2_api_key: String,
    #[serde(default = "default_api_sync_interval")]
    pub api_sync_interval_seconds: u16,
}

fn default_true() -> bool {
    true
}

fn default_banner_dismiss() -> u16 {
    45
}

fn default_api_sync_interval() -> u16 {
    300
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self {
            auto_copy_waypoint: true,
            auto_complete_on_map: true,
            remind_1m_on_map: false,
            default_lead_times_minutes: default_lead_times(),
            banner_auto_dismiss_seconds: default_banner_dismiss(),
            show_completed_in_main: true,
            gw2_api_key: String::new(),
            api_sync_interval_seconds: default_api_sync_interval(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedState {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub settings: GlobalSettings,
    #[serde(default)]
    pub watchlist: Vec<WatchEntry>,
    #[serde(default)]
    pub custom_events: Vec<EventDefinition>,
}

fn default_version() -> u32 {
    1
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            version: default_version(),
            settings: GlobalSettings::default(),
            watchlist: Vec::new(),
            custom_events: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertSeverity {
    Warning,
    Urgent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum AlertAction {
    ShowAlert {
        event_id: String,
        event_name: String,
        zone: String,
        map_id: u32,
        waypoint_code: String,
        occurrence_utc: i64,
        lead_time_minutes: u16,
        starts_in_seconds: i64,
        severity: AlertSeverity,
        copied_waypoint: bool,
        on_target_map: bool,
    },
    CopyWaypoint {
        waypoint_code: String,
    },
    AutoCompleted {
        event_id: String,
        completed_at_utc: i64,
    },
}
