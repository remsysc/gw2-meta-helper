use gw2_meta_helper_core::catalog::find_event;
use gw2_meta_helper_core::model::{EventDefinition, RepeatMode, WatchEntry};
use gw2_meta_helper_core::schedule::{
    event_timing, format_countdown, format_utc_hm, is_completed_for_current_window, EventTiming,
};
use nexus::imgui::{
    Condition, Selectable, StyleColor, TableColumnFlags, TableColumnSetup, TableFlags, Ui, Window,
};

use crate::state::{AddonState, KindFilter, TrackerTab};
use crate::ui::timeline_view::render_timeline_view;

const COLOR_LIVE: [f32; 4] = [0.32, 0.88, 0.48, 1.0];
const COLOR_URGENT: [f32; 4] = [1.0, 0.36, 0.32, 1.0];
const COLOR_WARNING: [f32; 4] = [1.0, 0.78, 0.25, 1.0];
const COLOR_MUTED: [f32; 4] = [0.58, 0.62, 0.68, 1.0];
const COLOR_ACCENT: [f32; 4] = [0.38, 0.78, 0.96, 1.0];

struct DisplayRow {
    event: EventDefinition,
    entry: WatchEntry,
    timing: EventTiming,
    is_done: bool,
    on_map: bool,
}

pub fn render_tracker_window(ui: &Ui, state: &mut AddonState) {
    let mut opened = state.window_open;
    Window::new("GW2 Meta Helper")
        .opened(&mut opened)
        .size([720.0, 460.0], Condition::FirstUseEver)
        .size_constraints([460.0, 280.0], [1400.0, 960.0])
        .build(ui, || {
            render_header_bar(ui, state);
            render_kind_filter_bar(ui, state);
            ui.separator();
            if state.active_tab == TrackerTab::Timeline {
                render_timeline_view(ui, state);
            } else if state.persisted.watchlist.is_empty() {
                render_onboarding(ui, state);
            } else {
                render_watchlist_table(ui, state);
            }
        });
    state.window_open = opened;
}

fn render_header_bar(ui: &Ui, state: &mut AddonState) {
    let btn_color = ui.push_style_color(StyleColor::Button, [0.16, 0.45, 0.56, 1.0]);
    if ui.button("+ Add Event") {
        state.add_modal_open = true;
    }
    btn_color.pop();

    ui.same_line();
    render_tab_button(ui, &mut state.active_tab, TrackerTab::Upcoming, "Upcoming");
    ui.same_line();
    render_tab_button(ui, &mut state.active_tab, TrackerTab::Timeline, "Timeline");
    ui.same_line();
    render_tab_button(ui, &mut state.active_tab, TrackerTab::All, "All");
    ui.same_line();
    render_tab_button(ui, &mut state.active_tab, TrackerTab::Done, "Done");

    ui.same_line();
    if let Some((code, _)) = &state.clipboard_feedback {
        ui.text_colored(COLOR_LIVE, format!("Copied {code}"));
    } else if let Some(map_id) = state.current_map_id {
        ui.text_disabled(format!("Map {map_id}"));
    } else {
        ui.text_disabled("No map");
    }
}

fn render_kind_filter_bar(ui: &Ui, state: &mut AddonState) {
    ui.text_disabled("Filter:");
    for &kind in KindFilter::all() {
        ui.same_line();
        let selected = state.kind_filter == kind;
        let tok = if selected {
            Some(ui.push_style_color(StyleColor::Button, [0.22, 0.44, 0.58, 1.0]))
        } else {
            None
        };
        if ui.small_button(kind.label()) {
            state.kind_filter = kind;
        }
        if let Some(t) = tok {
            t.pop();
        }
    }

    ui.same_line();
    if ui.checkbox("Auto-copy WP", &mut state.persisted.settings.auto_copy_waypoint) {
        state.dirty = true;
    }
    if ui.is_item_hovered() {
        ui.tooltip_text("Automatically copy waypoint to clipboard when an alert fires off-map");
    }

    if !state.persisted.settings.gw2_api_key.trim().is_empty() {
        ui.same_line();
        let sync_status = state.api_sync.status();
        if sync_status.in_flight {
            ui.text_disabled("Syncing...");
        } else if ui.small_button("Sync") {
            state.trigger_manual_sync();
        }
        if ui.is_item_hovered() {
            if let Some(err) = &sync_status.last_error {
                ui.tooltip_text(format!("API sync error: {err}"));
            } else if let (Some(at), Some((bosses, chests))) =
                (sync_status.last_synced_at, sync_status.last_counts)
            {
                let secs = at.elapsed().as_secs();
                ui.tooltip_text(format!(
                    "Synced {secs}s ago ({bosses} bosses, {chests} chests)\nClick to refresh now"
                ));
            } else {
                ui.tooltip_text("Sync GW2 API completions now");
            }
        }
    }
}

fn render_tab_button(ui: &Ui, active: &mut TrackerTab, tab: TrackerTab, label: &str) {
    let selected = *active == tab;
    let token = if selected {
        Some(ui.push_style_color(StyleColor::Button, [0.28, 0.48, 0.34, 1.0]))
    } else {
        None
    };
    if ui.button(label) {
        *active = tab;
    }
    if let Some(t) = token {
        t.pop();
    }
}

fn render_onboarding(ui: &Ui, state: &mut AddonState) {
    ui.spacing();
    ui.text_colored(COLOR_ACCENT, "Your watchlist is empty.");
    ui.text_wrapped(
        "Add meta events or world bosses to track countdowns, show 5m/1m alerts, and auto-copy waypoints when you are not on the map.",
    );
    ui.spacing();
    if ui.button("Quick Add Popular Bosses & Metas") {
        state.quick_add_starter_pack();
    }
    ui.same_line();
    if ui.button("Browse Full Catalog") {
        state.add_modal_open = true;
    }
}

fn render_watchlist_table(ui: &Ui, state: &mut AddonState) {
    let now_utc = state.now_utc;
    let current_map_id = state.current_map_id;
    let mut rows: Vec<DisplayRow> = state
        .persisted
        .watchlist
        .iter()
        .filter_map(|entry| {
            let event = find_event(
                &entry.event_id,
                &state.builtin_catalog,
                &state.persisted.custom_events,
            )?
            .clone();
            let timing = event_timing(&event.schedule, event.duration_minutes, now_utc);
            let is_done =
                is_completed_for_current_window(entry.repeat_mode, entry.completed_at_utc, now_utc);
            let on_map = current_map_id.is_some_and(|m| m != 0 && m == event.map_id);
            Some(DisplayRow {
                event,
                entry: entry.clone(),
                timing,
                is_done,
                on_map,
            })
        })
        .collect();

    rows.retain(|row| {
        if !state.kind_filter.matches(row.event.kind) {
            return false;
        }
        match state.active_tab {
            TrackerTab::Upcoming => !row.is_done && !row.entry.muted,
            TrackerTab::All => state.persisted.settings.show_completed_in_main || !row.is_done,
            TrackerTab::Done => row.is_done,
            TrackerTab::Timeline => true,
        }
    });

    rows.sort_by_key(|row| {
        let done_rank = if row.is_done { 2_u8 } else { 0_u8 };
        let live_rank = if row.timing.active_start_utc.is_some() {
            0_u8
        } else {
            1_u8
        };
        (done_rank, live_rank, row.timing.seconds_until_next)
    });

    if rows.is_empty() {
        ui.spacing();
        match state.active_tab {
            TrackerTab::Upcoming => {
                ui.text_disabled("All watched events are done or muted for this reset.");
            }
            TrackerTab::Done => {
                ui.text_disabled("No completed daily or weekly events yet.");
            }
            TrackerTab::All | TrackerTab::Timeline => {
                ui.text_disabled("No events match the current view.");
            }
        }
        return;
    }

    let table_flags = TableFlags::ROW_BG
        | TableFlags::BORDERS_INNER_H
        | TableFlags::SIZING_STRETCH_PROP
        | TableFlags::SCROLL_Y;

    let Some(_table) = ui.begin_table_with_flags("watchlist_table", 4, table_flags) else {
        return;
    };

    ui.table_setup_column_with(TableColumnSetup {
        name: "Timer",
        flags: TableColumnFlags::WIDTH_FIXED,
        init_width_or_weight: 86.0,
        ..TableColumnSetup::new("Timer")
    });
    ui.table_setup_column("Event");
    ui.table_setup_column_with(TableColumnSetup {
        name: "Repeat",
        flags: TableColumnFlags::WIDTH_FIXED,
        init_width_or_weight: 76.0,
        ..TableColumnSetup::new("Repeat")
    });
    ui.table_setup_column_with(TableColumnSetup {
        name: "Actions",
        flags: TableColumnFlags::WIDTH_FIXED,
        init_width_or_weight: 126.0,
        ..TableColumnSetup::new("Actions")
    });
    ui.table_headers_row();

    let mut action_copy: Option<String> = None;
    let mut action_done: Option<String> = None;
    let mut action_undo: Option<String> = None;
    let mut action_toggle_mute: Option<String> = None;
    let mut action_remove: Option<String> = None;
    let mut action_repeat: Option<(String, RepeatMode)> = None;

    for row in &rows {
        let _id = ui.push_id(&row.event.id);
        ui.table_next_row();

        ui.table_next_column();
        render_timer_cell(ui, row);

        ui.table_next_column();
        if render_event_cell(ui, row) && !row.event.waypoint_code.trim().is_empty() {
            action_copy = Some(row.event.waypoint_code.clone());
        }

        ui.table_next_column();
        let mut repeat_idx = RepeatMode::all()
            .iter()
            .position(|r| *r == row.entry.repeat_mode)
            .unwrap_or(1);
        let repeat_labels: Vec<&str> = RepeatMode::all().iter().map(|r| r.label()).collect();
        ui.set_next_item_width(-1.0);
        if ui.combo_simple_string("##repeat", &mut repeat_idx, &repeat_labels) {
            if let Some(&new_mode) = RepeatMode::all().get(repeat_idx) {
                action_repeat = Some((row.event.id.clone(), new_mode));
            }
        }

        ui.table_next_column();
        if row.entry.repeat_mode != RepeatMode::Always {
            if row.is_done {
                if ui.small_button("Undo") {
                    action_undo = Some(row.event.id.clone());
                }
            } else if ui.small_button("Done") {
                action_done = Some(row.event.id.clone());
            }
            ui.same_line();
        }

        let mute_label = if row.entry.muted { "Unmute" } else { "Mute" };
        if ui.small_button(mute_label) {
            action_toggle_mute = Some(row.event.id.clone());
        }
        ui.same_line();
        if ui.small_button("X") {
            action_remove = Some(row.event.id.clone());
        }
        if ui.is_item_hovered() {
            ui.tooltip_text("Remove from watchlist");
        }
    }

    drop(_table);

    if let Some(wp) = action_copy {
        state.queue_clipboard(wp);
    }
    if let Some(id) = action_done {
        state.mark_done(&id);
    }
    if let Some(id) = action_undo {
        state.undo_done(&id);
    }
    if let Some(id) = action_toggle_mute {
        if let Some(entry) = state
            .persisted
            .watchlist
            .iter_mut()
            .find(|e| e.event_id == id)
        {
            entry.muted = !entry.muted;
            state.dirty = true;
        }
    }
    if let Some(id) = action_remove {
        state.unwatch_event(&id);
    }
    if let Some((id, mode)) = action_repeat {
        if let Some(entry) = state
            .persisted
            .watchlist
            .iter_mut()
            .find(|e| e.event_id == id)
        {
            entry.repeat_mode = mode;
            if mode == RepeatMode::Always {
                entry.completed_at_utc = None;
            }
            state.dirty = true;
        }
    }
}

fn render_timer_cell(ui: &Ui, row: &DisplayRow) {
    if row.is_done {
        ui.text_colored(COLOR_MUTED, "DONE");
    } else if let Some(rem) = row.timing.seconds_remaining_active {
        ui.text_colored(COLOR_LIVE, format!("LIVE {}", format_countdown(rem)));
    } else {
        let secs = row.timing.seconds_until_next;
        let color = if secs <= 60 {
            COLOR_URGENT
        } else if secs <= 300 {
            COLOR_WARNING
        } else {
            [0.92, 0.94, 0.96, 1.0]
        };
        ui.text_colored(color, format_countdown(secs));
    }

    if ui.is_item_hovered() {
        ui.tooltip_text(format!("Next start: {}", format_utc_hm(row.timing.next_start_utc)));
    }
}

fn render_event_cell(ui: &Ui, row: &DisplayRow) -> bool {
    let label = if row.on_map {
        format!("{} [On map]", row.event.name)
    } else if row.entry.muted {
        format!("{} [Muted]", row.event.name)
    } else {
        row.event.name.clone()
    };

    let color_tok = if row.is_done || row.entry.muted {
        Some(ui.push_style_color(StyleColor::Text, COLOR_MUTED))
    } else if row.on_map {
        Some(ui.push_style_color(StyleColor::Text, COLOR_ACCENT))
    } else {
        None
    };

    let clicked = Selectable::new(&label).build(ui);
    if let Some(tok) = color_tok {
        tok.pop();
    }

    if ui.is_item_hovered() {
        if row.event.waypoint_code.trim().is_empty() {
            ui.tooltip_text(format!("{} | Map {}", row.event.zone, row.event.map_id));
        } else {
            ui.tooltip_text(format!(
                "Click to copy {} | {} | Map {}",
                row.event.waypoint_code, row.event.zone, row.event.map_id
            ));
        }
    }

    clicked
}
