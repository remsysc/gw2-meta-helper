use gw2_meta_helper_core::catalog::all_events;
use gw2_meta_helper_core::model::{EventCategory, EventKind, RepeatMode};
use gw2_meta_helper_core::schedule::{event_timing, format_countdown};
use nexus::imgui::{
    ChildWindow, Condition, Selectable, StyleColor, TabBar, TabItem, TableColumnFlags,
    TableColumnSetup, TableFlags, Ui, Window,
};

use crate::state::{AddonState, CustomEventDraft, CustomScheduleKind, KindFilter};

pub fn render_add_modal(ui: &Ui, state: &mut AddonState) {
    let mut opened = state.add_modal_open;
    Window::new("Add Meta or World Boss")
        .opened(&mut opened)
        .size([620.0, 440.0], Condition::FirstUseEver)
        .size_constraints([460.0, 320.0], [1100.0, 850.0])
        .build(ui, || {
            TabBar::new("add_event_tabs").build(ui, || {
                TabItem::new("Catalog").build(ui, || {
                    render_catalog_tab(ui, state);
                });
                TabItem::new("Custom Event").build(ui, || {
                    render_custom_tab(ui, state);
                });
            });
        });
    state.add_modal_open = opened;
}

fn render_catalog_tab(ui: &Ui, state: &mut AddonState) {
    ui.set_next_item_width(220.0);
    ui.input_text("##catalog_search", &mut state.catalog_search)
        .hint("Search boss, meta, or zone...")
        .build();

    ui.same_line();
    let all_known = all_events(&state.builtin_catalog, &state.persisted.custom_events);
    let mut categories: Vec<Option<EventCategory>> = vec![None];
    for &cat in EventCategory::all() {
        if all_known.iter().any(|ev| ev.category == cat) {
            categories.push(Some(cat));
        }
    }
    let category_labels: Vec<&str> = categories
        .iter()
        .map(|opt| match opt {
            None => "All Categories",
            Some(c) => c.label(),
        })
        .collect();
    let mut cat_idx = categories
        .iter()
        .position(|c| *c == state.catalog_category_filter)
        .unwrap_or(0);
    ui.set_next_item_width(165.0);
    if ui.combo_simple_string("##cat_filter", &mut cat_idx, &category_labels) {
        state.catalog_category_filter = categories.get(cat_idx).copied().flatten();
    }

    ui.same_line();
    let repeat_labels: Vec<&str> = RepeatMode::all().iter().map(|r| r.label()).collect();
    let mut repeat_idx = RepeatMode::all()
        .iter()
        .position(|r| *r == state.catalog_default_repeat)
        .unwrap_or(1);
    ui.set_next_item_width(95.0);
    if ui.combo_simple_string("Add as", &mut repeat_idx, &repeat_labels) {
        if let Some(&mode) = RepeatMode::all().get(repeat_idx) {
            state.catalog_default_repeat = mode;
        }
    }

    ui.text_disabled("Type:");
    for &kind in KindFilter::all() {
        ui.same_line();
        let selected = state.kind_filter == kind;
        let tok = if selected {
            Some(ui.push_style_color(StyleColor::Button, [0.22, 0.44, 0.58, 1.0]))
        } else {
            None
        };
        if ui.small_button(format!("{}##cat_kind", kind.label())) {
            state.kind_filter = kind;
        }
        if let Some(t) = tok {
            t.pop();
        }
    }

    ui.separator();

    let query = state.catalog_search.trim().to_lowercase();
    let filter_cat = state.catalog_category_filter;
    let kind_filter = state.kind_filter;
    let now_utc = state.now_utc;

    let mut matching: Vec<_> = all_events(&state.builtin_catalog, &state.persisted.custom_events)
        .into_iter()
        .filter(|ev| filter_cat.is_none_or(|c| ev.category == c))
        .filter(|ev| kind_filter.matches(ev.kind))
        .filter(|ev| {
            query.is_empty()
                || ev.name.to_lowercase().contains(&query)
                || ev.zone.to_lowercase().contains(&query)
                || ev.category.label().to_lowercase().contains(&query)
        })
        .cloned()
        .collect();

    matching.sort_by_key(|ev| {
        let timing = event_timing(&ev.schedule, ev.duration_minutes, now_utc);
        let live_rank = if timing.active_start_utc.is_some() {
            0_u8
        } else {
            1_u8
        };
        (live_rank, timing.seconds_until_next)
    });

    let mut toggle_watch: Option<(String, bool)> = None;
    let mut copy_wp: Option<String> = None;

    ChildWindow::new("catalog_scroll")
        .size([0.0, 0.0])
        .build(ui, || {
            let table_flags = TableFlags::ROW_BG
                | TableFlags::BORDERS_INNER_H
                | TableFlags::SIZING_STRETCH_PROP;
            let Some(_table) = ui.begin_table_with_flags("catalog_table", 4, table_flags) else {
                return;
            };

            ui.table_setup_column_with(TableColumnSetup {
                name: "Next",
                flags: TableColumnFlags::WIDTH_FIXED,
                init_width_or_weight: 72.0,
                ..TableColumnSetup::new("Next")
            });
            ui.table_setup_column("Event");
            ui.table_setup_column("Zone");
            ui.table_setup_column_with(TableColumnSetup {
                name: "Action",
                flags: TableColumnFlags::WIDTH_FIXED,
                init_width_or_weight: 84.0,
                ..TableColumnSetup::new("Action")
            });
            ui.table_headers_row();

            for event in &matching {
                let _id = ui.push_id(&event.id);
                let timing = event_timing(&event.schedule, event.duration_minutes, now_utc);
                let watched = state.is_watched(&event.id);

                ui.table_next_row();
                ui.table_next_column();
                if let Some(rem) = timing.seconds_remaining_active {
                    ui.text_colored([0.32, 0.88, 0.48, 1.0], format!("LIVE {}", format_countdown(rem)));
                } else {
                    ui.text(format_countdown(timing.seconds_until_next));
                }

                ui.table_next_column();
                if Selectable::new(&event.name).build(ui)
                    && !event.waypoint_code.trim().is_empty()
                {
                    copy_wp = Some(event.waypoint_code.clone());
                }
                if ui.is_item_hovered() && !event.waypoint_code.trim().is_empty() {
                    ui.tooltip_text(format!("Click to copy {}", event.waypoint_code));
                }

                ui.table_next_column();
                ui.text_disabled(&event.zone);

                ui.table_next_column();
                if watched {
                    let color = ui.push_style_color(StyleColor::Button, [0.22, 0.45, 0.28, 1.0]);
                    if ui.small_button("Watching") {
                        toggle_watch = Some((event.id.clone(), false));
                    }
                    color.pop();
                } else if ui.small_button("Watch") {
                    toggle_watch = Some((event.id.clone(), true));
                }
            }
        });

    if let Some((id, should_watch)) = toggle_watch {
        if should_watch {
            state.watch_event(&id, state.catalog_default_repeat);
        } else {
            state.unwatch_event(&id);
        }
    }
    if let Some(wp) = copy_wp {
        state.queue_clipboard(wp);
    }
}

fn render_custom_tab(ui: &Ui, state: &mut AddonState) {
    let current_map_id = state.current_map_id;
    let draft = &mut state.custom_draft;

    ui.set_next_item_width(280.0);
    ui.input_text("Event Name", &mut draft.name)
        .hint("e.g. Convergences (Public)")
        .build();

    ui.set_next_item_width(280.0);
    ui.input_text("Zone / Label", &mut draft.zone)
        .hint("e.g. Wizard's Tower")
        .build();

    let kind_labels: Vec<&str> = EventKind::all().iter().map(|k| k.label()).collect();
    let mut kind_idx = EventKind::all()
        .iter()
        .position(|k| *k == draft.kind)
        .unwrap_or(0);
    ui.set_next_item_width(140.0);
    if ui.combo_simple_string("Event Type", &mut kind_idx, &kind_labels) {
        if let Some(&selected_kind) = EventKind::all().get(kind_idx) {
            draft.kind = selected_kind;
        }
    }

    ui.set_next_item_width(140.0);
    ui.input_int("Map ID", &mut draft.map_id).build();
    ui.same_line();
    if let Some(map_id) = current_map_id {
        if ui.button(format!("Use Current Map ({map_id})")) {
            draft.map_id = map_id as i32;
        }
    } else {
        ui.text_disabled("(Join a map to auto-fill)");
    }

    ui.set_next_item_width(200.0);
    ui.input_text("Waypoint Link", &mut draft.waypoint_code)
        .hint("[&BNABAAA=]")
        .build();

    ui.separator();
    ui.text("Schedule");
    let mut is_cycle = draft.schedule_kind == CustomScheduleKind::Cycle;
    if ui.checkbox("Repeating cycle", &mut is_cycle) {
        draft.schedule_kind = if is_cycle {
            CustomScheduleKind::Cycle
        } else {
            CustomScheduleKind::FixedUtc
        };
    }

    match draft.schedule_kind {
        CustomScheduleKind::Cycle => {
            ui.set_next_item_width(110.0);
            ui.input_int("Start offset (min past 00:00 UTC)", &mut draft.cycle_offset_minutes)
                .build();
            ui.set_next_item_width(110.0);
            ui.input_int("Repeat every (min)", &mut draft.cycle_interval_minutes)
                .build();
        }
        CustomScheduleKind::FixedUtc => {
            ui.set_next_item_width(300.0);
            ui.input_text("UTC times (HH:MM)", &mut draft.fixed_utc_times)
                .hint("01:00, 05:30, 14:00")
                .build();
        }
    }

    ui.set_next_item_width(110.0);
    ui.input_int("Duration (min)", &mut draft.duration_minutes)
        .build();

    let repeat_labels: Vec<&str> = RepeatMode::all().iter().map(|r| r.label()).collect();
    let mut repeat_idx = RepeatMode::all()
        .iter()
        .position(|r| *r == draft.repeat_mode)
        .unwrap_or(1);
    ui.set_next_item_width(120.0);
    if ui.combo_simple_string("Reset / Repeat", &mut repeat_idx, &repeat_labels) {
        if let Some(&mode) = RepeatMode::all().get(repeat_idx) {
            draft.repeat_mode = mode;
        }
    }

    ui.text("Reminders:");
    ui.same_line();
    ui.checkbox("10m", &mut draft.remind_10m);
    ui.same_line();
    ui.checkbox("5m", &mut draft.remind_5m);
    ui.same_line();
    ui.checkbox("1m", &mut draft.remind_1m);

    if let Some(err) = &draft.error_message {
        ui.text_colored([1.0, 0.4, 0.35, 1.0], err);
    }

    ui.spacing();
    let save_color = ui.push_style_color(StyleColor::Button, [0.18, 0.52, 0.34, 1.0]);
    let clicked_save = ui.button("Save & Watch");
    save_color.pop();
    ui.same_line();
    if ui.button("Reset Form") {
        *draft = CustomEventDraft::default();
    }

    if clicked_save {
        match state.add_custom_event_from_draft() {
            Ok(()) => {
                state.custom_draft = CustomEventDraft::default();
            }
            Err(err) => {
                state.custom_draft.error_message = Some(err);
            }
        }
    }
}
