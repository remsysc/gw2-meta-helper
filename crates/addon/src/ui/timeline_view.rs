use gw2_meta_helper_core::catalog::all_events;
use gw2_meta_helper_core::model::{EventCategory, EventDefinition, EventKind, RepeatMode};
use gw2_meta_helper_core::schedule::{format_countdown, format_utc_hm, occurrences_in_window};
use nexus::imgui::{ChildWindow, MouseButton, StyleColor, Ui};

use crate::state::AddonState;

const LABEL_COLUMN_WIDTH: f32 = 148.0;
const ROW_HEIGHT: f32 = 24.0;
const ROW_GAP: f32 = 4.0;
const WINDOW_DURATION_SECONDS: i64 = 7_200;

struct TimelineGroup {
    category: EventCategory,
    bar_name: String,
    events: Vec<EventDefinition>,
}

pub fn render_timeline_view(ui: &Ui, state: &mut AddonState) {
    render_timeline_controls(ui, state);
    ui.separator();

    let now_utc = state.now_utc;
    let base_start = ((now_utc - 900).div_euclid(900)) * 900;
    let window_start = base_start + (state.timeline_offset_minutes as i64) * 60;
    let window_end = window_start + WINDOW_DURATION_SECONDS;

    let query = state.timeline_search.trim().to_lowercase();
    let kind_filter = state.kind_filter;
    let watched_only = state.timeline_watched_only;

    let mut groups: Vec<TimelineGroup> = Vec::new();
    for event in all_events(&state.builtin_catalog, &state.persisted.custom_events) {
        if !kind_filter.matches(event.kind) {
            continue;
        }
        if watched_only && !state.is_watched(&event.id) {
            continue;
        }
        let bar_name = event.display_bar_name().to_string();
        if !query.is_empty()
            && !event.name.to_lowercase().contains(&query)
            && !event.zone.to_lowercase().contains(&query)
            && !bar_name.to_lowercase().contains(&query)
            && !event.category.label().to_lowercase().contains(&query)
        {
            continue;
        }

        if let Some(existing) = groups
            .iter_mut()
            .find(|g| g.category == event.category && g.bar_name == bar_name)
        {
            existing.events.push(event.clone());
        } else {
            groups.push(TimelineGroup {
                category: event.category,
                bar_name,
                events: vec![event.clone()],
            });
        }
    }

    if groups.is_empty() {
        ui.spacing();
        ui.text_disabled("No events match the current filter.");
        return;
    }

    render_time_ruler(ui, window_start, window_end, now_utc);

    let mut toggle_watch: Option<(String, bool)> = None;
    let mut copy_wp: Option<String> = None;

    ChildWindow::new("timeline_scroll")
        .size([0.0, 0.0])
        .build(ui, || {
            let avail = ui.content_region_avail();
            let track_width = (avail[0] - LABEL_COLUMN_WIDTH - 8.0).max(160.0);
            let draw_list = ui.get_window_draw_list();
            let mut last_category: Option<EventCategory> = None;

            for (group_idx, group) in groups.iter().enumerate() {
                if last_category != Some(group.category) {
                    if last_category.is_some() {
                        ui.spacing();
                    }
                    ui.text_colored([0.85, 0.75, 0.42, 1.0], group.category.label());
                    last_category = Some(group.category);
                }

                let row_origin = ui.cursor_screen_pos();
                let track_x = row_origin[0] + LABEL_COLUMN_WIDTH;
                let row_y = row_origin[1];

                draw_list.with_clip_rect_intersect(
                    [row_origin[0], row_y],
                    [track_x - 6.0, row_y + ROW_HEIGHT],
                    || {
                        draw_list.add_text(
                            [row_origin[0] + 4.0, row_y + 4.0],
                            [0.86, 0.88, 0.92, 1.0],
                            &group.bar_name,
                        );
                    },
                );

                draw_list
                    .add_rect(
                        [track_x, row_y],
                        [track_x + track_width, row_y + ROW_HEIGHT],
                        [0.12, 0.13, 0.16, 0.92],
                    )
                    .filled(true)
                    .rounding(3.0)
                    .build();

                for step in 0..=4 {
                    let frac = (step as f32) / 4.0;
                    let gx = track_x + frac * track_width;
                    draw_list
                        .add_line(
                            [gx, row_y],
                            [gx, row_y + ROW_HEIGHT],
                            [0.25, 0.27, 0.32, 0.45],
                        )
                        .thickness(1.0)
                        .build();
                }

                for (ev_idx, event) in group.events.iter().enumerate() {
                    let is_watched = state.is_watched(&event.id);
                    let spans = occurrences_in_window(
                        &event.schedule,
                        event.duration_minutes,
                        window_start,
                        window_end,
                    );

                    for (occ_idx, (start_utc, end_utc)) in spans.into_iter().enumerate() {
                        let clamped_start = start_utc.max(window_start);
                        let clamped_end = end_utc.min(window_end);
                        if clamped_end <= clamped_start {
                            continue;
                        }

                        let start_frac = (clamped_start - window_start) as f32
                            / WINDOW_DURATION_SECONDS as f32;
                        let end_frac = (clamped_end - window_start) as f32
                            / WINDOW_DURATION_SECONDS as f32;
                        let x0 = track_x + start_frac * track_width;
                        let x1 = (track_x + end_frac * track_width).max(x0 + 4.0);

                        let is_live = start_utc <= now_utc && now_utc < end_utc;
                        let (fill_color, border_color) =
                            segment_colors(event.kind, ev_idx, is_watched, is_live);

                        draw_list
                            .add_rect([x0, row_y + 1.0], [x1, row_y + ROW_HEIGHT - 1.0], fill_color)
                            .filled(true)
                            .rounding(2.0)
                            .build();

                        draw_list
                            .add_rect(
                                [x0, row_y + 1.0],
                                [x1, row_y + ROW_HEIGHT - 1.0],
                                border_color,
                            )
                            .thickness(if is_live || is_watched { 1.5 } else { 1.0 })
                            .rounding(2.0)
                            .build();

                        if x1 - x0 >= 22.0 {
                            let text_color = if is_watched || is_live {
                                [0.98, 0.99, 1.0, 1.0]
                            } else {
                                [0.90, 0.92, 0.95, 0.95]
                            };
                            draw_list.with_clip_rect_intersect(
                                [x0 + 3.0, row_y + 1.0],
                                [x1 - 3.0, row_y + ROW_HEIGHT - 1.0],
                                || {
                                    draw_list.add_text(
                                        [x0 + 4.0, row_y + 4.0],
                                        text_color,
                                        &event.name,
                                    );
                                },
                            );
                        }

                        ui.set_cursor_screen_pos([x0, row_y]);
                        let btn_id = format!("##tl_{group_idx}_{ev_idx}_{occ_idx}");
                        ui.invisible_button(&btn_id, [(x1 - x0).max(4.0), ROW_HEIGHT]);

                        if ui.is_item_hovered() {
                            let start_hm = format_utc_hm(start_utc);
                            let end_hm = format_utc_hm(end_utc);
                            let timing_line = if is_live {
                                format!("LIVE ({} left)", format_countdown(end_utc - now_utc))
                            } else if start_utc > now_utc {
                                format!("Starts in {}", format_countdown(start_utc - now_utc))
                            } else {
                                "Ended".to_string()
                            };
                            let watch_hint = if is_watched {
                                "Watching (Left-click: Unwatch)"
                            } else {
                                "Not watched (Left-click: Watch Daily)"
                            };
                            ui.tooltip_text(format!(
                                "{} ({})\n{} - {}  |  {}\nWaypoint: {}\n{}\nRight-click: Copy Waypoint",
                                event.name,
                                event.zone,
                                start_hm,
                                end_hm,
                                timing_line,
                                event.waypoint_code,
                                watch_hint
                            ));
                        }

                        if ui.is_item_clicked() {
                            toggle_watch = Some((event.id.clone(), !is_watched));
                        } else if ui.is_item_clicked_with_button(MouseButton::Right)
                            && !event.waypoint_code.trim().is_empty()
                        {
                            copy_wp = Some(event.waypoint_code.clone());
                        }
                    }
                }

                if now_utc >= window_start && now_utc <= window_end {
                    let now_frac =
                        (now_utc - window_start) as f32 / WINDOW_DURATION_SECONDS as f32;
                    let now_x = track_x + now_frac * track_width;
                    draw_list
                        .add_line(
                            [now_x, row_y],
                            [now_x, row_y + ROW_HEIGHT],
                            [1.0, 0.25, 0.25, 0.95],
                        )
                        .thickness(2.0)
                        .build();
                }

                ui.set_cursor_screen_pos([row_origin[0], row_y + ROW_HEIGHT + ROW_GAP]);
                ui.dummy([LABEL_COLUMN_WIDTH + track_width, 0.0]);
            }
        });

    if let Some((event_id, should_watch)) = toggle_watch {
        if should_watch {
            state.watch_event(&event_id, RepeatMode::Daily);
        } else {
            state.unwatch_event(&event_id);
        }
    }
    if let Some(wp) = copy_wp {
        state.queue_clipboard(wp);
    }
}

fn render_timeline_controls(ui: &Ui, state: &mut AddonState) {
    if ui.small_button("-2h") {
        state.timeline_offset_minutes -= 120;
    }
    ui.same_line();
    let now_btn_color = if state.timeline_offset_minutes == 0 {
        Some(ui.push_style_color(StyleColor::Button, [0.28, 0.48, 0.34, 1.0]))
    } else {
        None
    };
    if ui.small_button("Now") {
        state.timeline_offset_minutes = 0;
    }
    if let Some(tok) = now_btn_color {
        tok.pop();
    }
    ui.same_line();
    if ui.small_button("+2h") {
        state.timeline_offset_minutes += 120;
    }

    ui.same_line();
    ui.checkbox("Watched only", &mut state.timeline_watched_only);

    ui.same_line();
    ui.set_next_item_width(160.0);
    ui.input_text("##tl_search", &mut state.timeline_search)
        .hint("Filter event or zone...")
        .build();

    ui.same_line();
    ui.text_disabled("L-click: Watch  R-click: Copy WP");
}

fn render_time_ruler(ui: &Ui, window_start: i64, window_end: i64, now_utc: i64) {
    let avail = ui.content_region_avail();
    let track_width = (avail[0] - LABEL_COLUMN_WIDTH - 24.0).max(160.0);
    let origin = ui.cursor_screen_pos();
    let track_x = origin[0] + LABEL_COLUMN_WIDTH;
    let ruler_y = origin[1];
    let ruler_h = 18.0;
    let draw_list = ui.get_window_draw_list();

    draw_list.add_text([origin[0] + 4.0, ruler_y], [0.70, 0.74, 0.80, 1.0], "Map / Group");

    for step in 0..=4 {
        let frac = (step as f32) / 4.0;
        let tick_time = window_start + (step * WINDOW_DURATION_SECONDS) / 4;
        let label = format_utc_hm(tick_time).replace(" UTC", "");
        let gx = track_x + frac * track_width;
        let text_x = if step == 4 {
            (gx - 34.0).max(track_x)
        } else {
            gx
        };
        draw_list.add_text([text_x, ruler_y], [0.75, 0.80, 0.86, 1.0], label);
    }

    if now_utc >= window_start && now_utc <= window_end {
        let now_frac = (now_utc - window_start) as f32 / WINDOW_DURATION_SECONDS as f32;
        let now_x = track_x + now_frac * track_width;
        draw_list.add_text([now_x + 3.0, ruler_y], [1.0, 0.35, 0.35, 1.0], "NOW");
    }

    ui.dummy([LABEL_COLUMN_WIDTH + track_width, ruler_h]);
}

fn segment_colors(
    kind: EventKind,
    variant_index: usize,
    is_watched: bool,
    is_live: bool,
) -> ([f32; 4], [f32; 4]) {
    let base: [f32; 4] = match kind {
        EventKind::WorldBoss => match variant_index % 3 {
            0 => [0.56, 0.24, 0.24, 0.90],
            1 => [0.62, 0.33, 0.20, 0.90],
            _ => [0.50, 0.26, 0.34, 0.90],
        },
        EventKind::MetaEvent => match variant_index % 4 {
            0 => [0.18, 0.42, 0.50, 0.90],
            1 => [0.24, 0.48, 0.34, 0.90],
            2 => [0.46, 0.40, 0.20, 0.90],
            _ => [0.32, 0.34, 0.54, 0.90],
        },
    };

    let fill = if is_live {
        [
            (base[0] + 0.12).min(1.0),
            (base[1] + 0.14).min(1.0),
            (base[2] + 0.08).min(1.0),
            0.96,
        ]
    } else if is_watched {
        [
            (base[0] + 0.08).min(1.0),
            (base[1] + 0.08).min(1.0),
            (base[2] + 0.06).min(1.0),
            0.95,
        ]
    } else {
        base
    };

    let border = if is_live {
        [0.35, 0.95, 0.50, 1.0]
    } else if is_watched {
        [0.98, 0.80, 0.28, 0.95]
    } else {
        [0.10, 0.10, 0.12, 0.90]
    };

    (fill, border)
}
