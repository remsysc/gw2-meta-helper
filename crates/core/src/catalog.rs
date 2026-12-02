use std::fmt;

use crate::model::{EventDefinition, EventSchedule};

const EMBEDDED_CATALOG_JSON: &str = include_str!("../data/catalog.json");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    EmptyName,
    InvalidWaypointCode,
    ZeroDuration,
    ZeroInterval,
    EmptyFixedSchedule,
    InvalidMinuteOfDay(u16),
    DuplicateEventId(String),
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => write!(f, "Event name cannot be empty."),
            Self::InvalidWaypointCode => {
                write!(f, "Waypoint code must look like [&BNABAAA=] or be empty.")
            }
            Self::ZeroDuration => write!(f, "Duration must be at least 1 minute."),
            Self::ZeroInterval => write!(f, "Cycle interval must be at least 1 minute."),
            Self::EmptyFixedSchedule => {
                write!(f, "Add at least one UTC start time (e.g. 00:30, 12:30).")
            }
            Self::InvalidMinuteOfDay(minute) => {
                write!(f, "Invalid minute of day: {minute} (must be 0..1439).")
            }
            Self::DuplicateEventId(id) => write!(f, "Event ID already exists: {id}."),
        }
    }
}

impl std::error::Error for ValidationError {}

pub fn built_in_catalog() -> Vec<EventDefinition> {
    serde_json::from_str(EMBEDDED_CATALOG_JSON).expect("embedded catalog.json must be valid")
}

pub fn all_events<'a>(
    builtin: &'a [EventDefinition],
    custom: &'a [EventDefinition],
) -> Vec<&'a EventDefinition> {
    builtin.iter().chain(custom.iter()).collect()
}

pub fn find_event<'a>(
    event_id: &str,
    builtin: &'a [EventDefinition],
    custom: &'a [EventDefinition],
) -> Option<&'a EventDefinition> {
    custom
        .iter()
        .chain(builtin.iter())
        .find(|event| event.id == event_id)
}

pub fn is_valid_waypoint_code(code: &str) -> bool {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return true;
    }
    trimmed.starts_with("[&") && trimmed.ends_with(']') && trimmed.len() >= 6
}

pub fn validate_custom_event(
    event: &EventDefinition,
    existing_ids: &[&str],
) -> Result<(), ValidationError> {
    if event.name.trim().is_empty() {
        return Err(ValidationError::EmptyName);
    }
    if !is_valid_waypoint_code(&event.waypoint_code) {
        return Err(ValidationError::InvalidWaypointCode);
    }
    if event.duration_minutes == 0 {
        return Err(ValidationError::ZeroDuration);
    }
    match &event.schedule {
        EventSchedule::Cycle {
            interval_minutes, ..
        } => {
            if *interval_minutes == 0 {
                return Err(ValidationError::ZeroInterval);
            }
        }
        EventSchedule::FixedUtcMinutes { minutes_of_day } => {
            if minutes_of_day.is_empty() {
                return Err(ValidationError::EmptyFixedSchedule);
            }
            for &minute in minutes_of_day {
                if minute >= 1_440 {
                    return Err(ValidationError::InvalidMinuteOfDay(minute));
                }
            }
        }
    }
    if existing_ids.contains(&event.id.as_str()) {
        return Err(ValidationError::DuplicateEventId(event.id.clone()));
    }
    Ok(())
}

pub fn parse_utc_times_list(input: &str) -> Result<Vec<u16>, String> {
    let mut result = Vec::new();
    for raw in input.split([',', ' ', ';']).filter(|s| !s.trim().is_empty()) {
        let token = raw.trim();
        let (h_str, m_str) = token
            .split_once(':')
            .ok_or_else(|| format!("Invalid time '{token}', expected HH:MM"))?;
        let hours: u16 = h_str
            .parse()
            .map_err(|_| format!("Invalid hours in '{token}'"))?;
        let minutes: u16 = m_str
            .parse()
            .map_err(|_| format!("Invalid minutes in '{token}'"))?;
        if hours >= 24 || minutes >= 60 {
            return Err(format!("Time out of range: '{token}'"));
        }
        result.push(hours * 60 + minutes);
    }
    if result.is_empty() {
        return Err("Enter at least one HH:MM UTC time".to_string());
    }
    result.sort_unstable();
    result.dedup();
    Ok(result)
}

pub fn slugify_custom_id(name: &str, existing_ids: &[&str]) -> String {
    let base: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .trim_matches('_')
        .to_string();
    let stem = if base.is_empty() {
        "custom_event".to_string()
    } else {
        format!("custom_{base}")
    };
    if !existing_ids.contains(&stem.as_str()) {
        return stem;
    }
    let mut index = 2_u32;
    loop {
        let candidate = format!("{stem}_{index}");
        if !existing_ids.contains(&candidate.as_str()) {
            return candidate;
        }
        index += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EventCategory;

    #[test]
    fn embedded_catalog_parses_and_has_unique_ids() {
        let catalog = built_in_catalog();
        assert!(catalog.len() >= 70);
        let mut seen = std::collections::HashSet::new();
        for event in &catalog {
            assert!(seen.insert(event.id.clone()), "duplicate id {}", event.id);
            assert!(is_valid_waypoint_code(&event.waypoint_code));
            assert!(event.duration_minutes > 0);
            assert!(event.map_id > 0);
        }
        let legacy: EventCategory = serde_json::from_str("\"world_boss\"").unwrap();
        assert_eq!(legacy, EventCategory::CoreTyria);
    }

    #[test]
    fn custom_event_validation_checks_fields() {
        let valid = EventDefinition {
            id: "custom_my_meta".to_string(),
            name: "My Meta".to_string(),
            zone: "Wizard's Tower".to_string(),
            bar_name: "Wizard's Tower".to_string(),
            category: EventCategory::Custom,
            kind: crate::model::EventKind::MetaEvent,
            map_id: 1509,
            waypoint_code: "[&BB8OAAA=]".to_string(),
            schedule: EventSchedule::FixedUtcMinutes {
                minutes_of_day: vec![30, 150],
            },
            duration_minutes: 15,
            api_worldboss_id: None,
            api_mapchest_id: None,
            is_custom: true,
        };
        assert!(validate_custom_event(&valid, &[]).is_ok());
        assert_eq!(
            validate_custom_event(&valid, &["custom_my_meta"]),
            Err(ValidationError::DuplicateEventId(
                "custom_my_meta".to_string()
            ))
        );

        let mut bad_wp = valid.clone();
        bad_wp.waypoint_code = "not-a-waypoint".to_string();
        assert_eq!(
            validate_custom_event(&bad_wp, &[]),
            Err(ValidationError::InvalidWaypointCode)
        );
    }

    #[test]
    fn parse_utc_times_list_parses_sorted_unique_minutes() {
        let parsed = parse_utc_times_list("14:30, 00:05, 14:30").unwrap();
        assert_eq!(parsed, vec![5, 870]);
        assert!(parse_utc_times_list("25:00").is_err());
    }
}
