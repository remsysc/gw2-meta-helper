use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use gw2_meta_helper_core::catalog::{
    all_events, built_in_catalog, find_event, parse_utc_times_list, slugify_custom_id,
    validate_custom_event,
};
use gw2_meta_helper_core::model::{
    EventCategory, EventDefinition, EventKind, EventSchedule, RepeatMode, WatchEntry,
};
use gw2_meta_helper_core::schedule::{event_timing, is_completed_for_current_window};
use gw2_meta_helper_core::storage::{load_state, save_state};
use gw2_meta_helper_core::tracker::{tick, RuntimeAlertState};
use serde_json::json;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!(
            "Usage: gw2-meta-helper-driver <doctor|catalog|watch|unwatch|add-custom|tick|done|undo|status> [args]"
        );
        process::exit(2);
    }

    let command = args[0].as_str();
    let rest = &args[1..];
    let result = match command {
        "doctor" => cmd_doctor(rest),
        "catalog" => cmd_catalog(rest),
        "watch" => cmd_watch(rest),
        "unwatch" => cmd_unwatch(rest),
        "add-custom" => cmd_add_custom(rest),
        "tick" => cmd_tick(rest),
        "done" => cmd_done(rest),
        "undo" => cmd_undo(rest),
        "status" => cmd_status(rest),
        other => Err(format!("Unknown subcommand: {other}")),
    };

    if let Err(err) = result {
        eprintln!("{err}");
        process::exit(1);
    }
}

fn take_flag(args: &[String], name: &str) -> Result<Option<String>, String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == name {
            let value = args
                .get(i + 1)
                .ok_or_else(|| format!("Missing value for {name}"))?;
            return Ok(Some(value.clone()));
        }
        i += 1;
    }
    Ok(None)
}

fn require_flag(args: &[String], name: &str) -> Result<String, String> {
    take_flag(args, name)?.ok_or_else(|| format!("Missing required flag {name}"))
}

fn parse_repeat(raw: Option<String>) -> Result<RepeatMode, String> {
    match raw.as_deref().unwrap_or("daily") {
        "always" => Ok(RepeatMode::Always),
        "daily" => Ok(RepeatMode::Daily),
        "weekly" => Ok(RepeatMode::Weekly),
        other => Err(format!("Invalid --repeat '{other}', expected always|daily|weekly")),
    }
}

fn parse_category(raw: &str) -> Result<EventCategory, String> {
    match raw {
        "core_tyria" | "world_boss" => Ok(EventCategory::CoreTyria),
        "living_world_season_2" | "living_world_season2" => Ok(EventCategory::LivingWorldSeason2),
        "heart_of_thorns" => Ok(EventCategory::HeartOfThorns),
        "living_world_season_3" | "living_world_season3" => Ok(EventCategory::LivingWorldSeason3),
        "path_of_fire" => Ok(EventCategory::PathOfFire),
        "living_world_season_4" | "living_world_season4" => Ok(EventCategory::LivingWorldSeason4),
        "icebrood_saga" => Ok(EventCategory::IcebroodSaga),
        "end_of_dragons" => Ok(EventCategory::EndOfDragons),
        "secrets_of_the_obscure" => Ok(EventCategory::SecretsOfTheObscure),
        "janthir_wilds" => Ok(EventCategory::JanthirWilds),
        "visions_of_eternity" => Ok(EventCategory::VisionsOfEternity),
        "public_instances" => Ok(EventCategory::PublicInstances),
        "special_events" => Ok(EventCategory::SpecialEvents),
        "custom" => Ok(EventCategory::Custom),
        other => Err(format!("Unknown category: {other}")),
    }
}

fn parse_kind(raw: &str) -> Result<EventKind, String> {
    match raw {
        "world_boss" => Ok(EventKind::WorldBoss),
        "meta_event" => Ok(EventKind::MetaEvent),
        other => Err(format!("Invalid --kind '{other}', expected world_boss|meta_event")),
    }
}

fn parse_u32_flag(args: &[String], name: &str) -> Result<Option<u32>, String> {
    take_flag(args, name)?
        .map(|s| s.parse::<u32>().map_err(|_| format!("Invalid integer for {name}: {s}")))
        .transpose()
}

fn parse_i64_flag(args: &[String], name: &str) -> Result<i64, String> {
    let raw = require_flag(args, name)?;
    raw.parse::<i64>()
        .map_err(|_| format!("Invalid integer for {name}: {raw}"))
}

fn print_json<T: serde::Serialize>(value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    println!("{text}");
    Ok(())
}

fn cmd_doctor(args: &[String]) -> Result<(), String> {
    let state_path = PathBuf::from(require_flag(args, "--state")?);
    let catalog = built_in_catalog();
    let state = load_state(&state_path).map_err(|e| format!("Failed to load state: {e}"))?;
    print_json(&json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "catalog_count": catalog.len(),
        "state_path": state_path.display().to_string(),
        "watchlist_count": state.watchlist.len(),
        "custom_events_count": state.custom_events.len()
    }))
}

fn cmd_catalog(args: &[String]) -> Result<(), String> {
    let search = take_flag(args, "--search")?.map(|s| s.to_lowercase());
    let category = take_flag(args, "--category")?
        .map(|s| parse_category(&s))
        .transpose()?;
    let kind = take_flag(args, "--kind")?.map(|s| parse_kind(&s)).transpose()?;

    let catalog = built_in_catalog();
    let filtered: Vec<_> = catalog
        .into_iter()
        .filter(|ev| category.is_none_or(|cat| ev.category == cat))
        .filter(|ev| kind.is_none_or(|k| ev.kind == k))
        .filter(|ev| {
            search.as_ref().is_none_or(|q| {
                ev.name.to_lowercase().contains(q)
                    || ev.zone.to_lowercase().contains(q)
                    || ev.id.to_lowercase().contains(q)
            })
        })
        .collect();
    print_json(&filtered)
}

fn cmd_watch(args: &[String]) -> Result<(), String> {
    let state_path = PathBuf::from(require_flag(args, "--state")?);
    let event_id = require_flag(args, "--event")?;
    let repeat_mode = parse_repeat(take_flag(args, "--repeat")?)?;

    let builtin = built_in_catalog();
    let mut state = load_state(&state_path).map_err(|e| e.to_string())?;
    if find_event(&event_id, &builtin, &state.custom_events).is_none() {
        return Err(format!("Event not found in catalog or custom events: {event_id}"));
    }

    if let Some(existing) = state.watchlist.iter_mut().find(|w| w.event_id == event_id) {
        existing.repeat_mode = repeat_mode;
    } else {
        state.watchlist.push(WatchEntry {
            event_id: event_id.clone(),
            lead_times_minutes: state.settings.default_lead_times_minutes.clone(),
            repeat_mode,
            auto_copy_waypoint: None,
            auto_complete_on_map: None,
            muted: false,
            completed_at_utc: None,
        });
    }

    save_state(&state_path, &state).map_err(|e| e.to_string())?;
    let entry = state
        .watchlist
        .iter()
        .find(|w| w.event_id == event_id)
        .ok_or_else(|| "Missing entry after save".to_string())?;
    print_json(entry)
}

fn cmd_unwatch(args: &[String]) -> Result<(), String> {
    let state_path = PathBuf::from(require_flag(args, "--state")?);
    let event_id = require_flag(args, "--event")?;

    let mut state = load_state(&state_path).map_err(|e| e.to_string())?;
    let before = state.watchlist.len();
    state.watchlist.retain(|w| w.event_id != event_id);
    save_state(&state_path, &state).map_err(|e| e.to_string())?;

    print_json(&json!({
        "removed": state.watchlist.len() < before,
        "event_id": event_id
    }))
}

fn cmd_add_custom(args: &[String]) -> Result<(), String> {
    let state_path = PathBuf::from(require_flag(args, "--state")?);
    let name = require_flag(args, "--name")?;
    let zone = take_flag(args, "--zone")?.unwrap_or_default();
    let map_id = parse_u32_flag(args, "--map-id")?.unwrap_or(0);
    let waypoint_code = take_flag(args, "--waypoint")?.unwrap_or_default();
    let duration_minutes = parse_u32_flag(args, "--duration")?.unwrap_or(15) as u16;
    let repeat_mode = parse_repeat(take_flag(args, "--repeat")?)?;

    let cycle = take_flag(args, "--cycle")?;
    let fixed = take_flag(args, "--fixed")?;
    let schedule = match (cycle, fixed) {
        (Some(spec), None) => {
            let (offset_s, interval_s) = spec
                .split_once(':')
                .ok_or_else(|| "Invalid --cycle, expected <offset_min>:<interval_min>".to_string())?;
            let offset_minutes = offset_s
                .parse::<u16>()
                .map_err(|_| format!("Invalid cycle offset: {offset_s}"))?;
            let interval_minutes = interval_s
                .parse::<u16>()
                .map_err(|_| format!("Invalid cycle interval: {interval_s}"))?;
            EventSchedule::Cycle {
                offset_minutes,
                interval_minutes,
            }
        }
        (None, Some(times)) => {
            let minutes_of_day = parse_utc_times_list(&times)?;
            EventSchedule::FixedUtcMinutes { minutes_of_day }
        }
        (Some(_), Some(_)) => return Err("Provide either --cycle or --fixed, not both".to_string()),
        (None, None) => return Err("Provide --cycle <offset:interval> or --fixed <HH:MM,...>".to_string()),
    };

    let builtin = built_in_catalog();
    let mut state = load_state(&state_path).map_err(|e| e.to_string())?;
    let existing_ids: Vec<&str> = all_events(&builtin, &state.custom_events)
        .into_iter()
        .map(|e| e.id.as_str())
        .collect();
    let id = slugify_custom_id(&name, &existing_ids);

    let event = EventDefinition {
        id: id.clone(),
        name,
        zone: zone.clone(),
        bar_name: zone,
        category: EventCategory::Custom,
        kind: EventKind::MetaEvent,
        map_id,
        waypoint_code,
        schedule,
        duration_minutes,
        api_worldboss_id: None,
        api_mapchest_id: None,
        is_custom: true,
    };

    validate_custom_event(&event, &existing_ids).map_err(|e| e.to_string())?;

    state.custom_events.push(event.clone());
    state.watchlist.push(WatchEntry {
        event_id: id,
        lead_times_minutes: state.settings.default_lead_times_minutes.clone(),
        repeat_mode,
        auto_copy_waypoint: None,
        auto_complete_on_map: None,
        muted: false,
        completed_at_utc: None,
    });
    save_state(&state_path, &state).map_err(|e| e.to_string())?;
    print_json(&event)
}

fn load_runtime(path: &Path) -> Result<RuntimeAlertState, String> {
    if !path.exists() {
        return Ok(RuntimeAlertState::new());
    }
    let contents = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let keys: Vec<(String, i64, u16)> =
        serde_json::from_str(&contents).map_err(|e| format!("Invalid runtime file: {e}"))?;
    Ok(RuntimeAlertState::from_fired_keys(keys))
}

fn save_runtime(path: &Path, runtime: &RuntimeAlertState) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    let serialized = serde_json::to_string_pretty(&runtime.fired_keys()).map_err(|e| e.to_string())?;
    fs::write(path, serialized).map_err(|e| e.to_string())
}

fn cmd_tick(args: &[String]) -> Result<(), String> {
    let state_path = PathBuf::from(require_flag(args, "--state")?);
    let runtime_path = PathBuf::from(require_flag(args, "--runtime")?);
    let now_utc = parse_i64_flag(args, "--now-utc")?;
    let map_id = parse_u32_flag(args, "--map-id")?;

    let builtin = built_in_catalog();
    let mut state = load_state(&state_path).map_err(|e| e.to_string())?;
    let mut runtime = load_runtime(&runtime_path)?;

    let actions = tick(now_utc, map_id, &mut state, &mut runtime, &builtin);
    save_state(&state_path, &state).map_err(|e| e.to_string())?;
    save_runtime(&runtime_path, &runtime)?;
    print_json(&actions)
}

fn cmd_done(args: &[String]) -> Result<(), String> {
    let state_path = PathBuf::from(require_flag(args, "--state")?);
    let event_id = require_flag(args, "--event")?;
    let now_utc = parse_i64_flag(args, "--now-utc")?;

    let mut state = load_state(&state_path).map_err(|e| e.to_string())?;
    let entry = state
        .watchlist
        .iter_mut()
        .find(|w| w.event_id == event_id)
        .ok_or_else(|| format!("Event not in watchlist: {event_id}"))?;
    entry.completed_at_utc = Some(now_utc);
    let snapshot = entry.clone();
    save_state(&state_path, &state).map_err(|e| e.to_string())?;
    print_json(&snapshot)
}

fn cmd_undo(args: &[String]) -> Result<(), String> {
    let state_path = PathBuf::from(require_flag(args, "--state")?);
    let event_id = require_flag(args, "--event")?;

    let mut state = load_state(&state_path).map_err(|e| e.to_string())?;
    let entry = state
        .watchlist
        .iter_mut()
        .find(|w| w.event_id == event_id)
        .ok_or_else(|| format!("Event not in watchlist: {event_id}"))?;
    entry.completed_at_utc = None;
    let snapshot = entry.clone();
    save_state(&state_path, &state).map_err(|e| e.to_string())?;
    print_json(&snapshot)
}

fn cmd_status(args: &[String]) -> Result<(), String> {
    let state_path = PathBuf::from(require_flag(args, "--state")?);
    let now_utc = parse_i64_flag(args, "--now-utc")?;
    let map_id = parse_u32_flag(args, "--map-id")?;

    let builtin = built_in_catalog();
    let state = load_state(&state_path).map_err(|e| e.to_string())?;

    let rows: Vec<_> = state
        .watchlist
        .iter()
        .filter_map(|entry| {
            let event = find_event(&entry.event_id, &builtin, &state.custom_events)?;
            let timing = event_timing(&event.schedule, event.duration_minutes, now_utc);
            let is_done =
                is_completed_for_current_window(entry.repeat_mode, entry.completed_at_utc, now_utc);
            let on_map = map_id.is_some_and(|m| m != 0 && m == event.map_id);
            Some(json!({
                "event_id": event.id,
                "name": event.name,
                "zone": event.zone,
                "kind": event.kind,
                "map_id": event.map_id,
                "waypoint_code": event.waypoint_code,
                "repeat_mode": entry.repeat_mode,
                "next_start_utc": timing.next_start_utc,
                "seconds_until_next": timing.seconds_until_next,
                "is_live": timing.active_start_utc.is_some(),
                "is_done": is_done,
                "on_map": on_map,
                "muted": entry.muted,
                "completed_at_utc": entry.completed_at_utc
            }))
        })
        .collect();

    print_json(&rows)
}
