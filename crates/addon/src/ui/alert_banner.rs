use std::time::Instant;

use gw2_meta_helper_core::model::AlertSeverity;
use gw2_meta_helper_core::schedule::format_countdown;
use nexus::imgui::{
    Condition, Selectable, StyleColor, StyleVar, TableColumnFlags, TableColumnSetup, TableFlags,
    Ui, Window, WindowFlags,
};

use crate::state::AddonState;

const MAX_COLLAPSED_ALERTS: usize = 3;

pub fn render_alert_banners(ui: &Ui, state: &mut AddonState) {
    if state.banners.is_empty() {
        state.alerts_expanded = false;
        return;
    }

    let now_instant = Instant::now();
    let max_age_secs = state.persisted.settings.banner_auto_dismiss_seconds.max(5) as f32;
    let now_utc = state.now_utc;

    let mut banners = state.banners.clone();
    banners.sort_by(|a, b| {
        severity_rank(a.severity)
            .cmp(&severity_rank(b.severity))
            .then_with(|| a.occurrence_utc.cmp(&b.occurrence_utc))
            .then_with(|| a.event_name.cmp(&b.event_name))
    });

    let has_urgent = banners.iter().any(|b| b.severity == AlertSeverity::Urgent);
    let accent_color = if has_urgent {
        [0.86, 0.32, 0.28, 0.82]
    } else {
        [0.88, 0.68, 0.22, 0.78]
    };

    let display_size = ui.io().display_size;
    let base_x = (display_size[0] * 0.5).max(200.0);

    let pad_tok = ui.push_style_var(StyleVar::WindowPadding([8.0, 5.0]));
    let spacing_tok = ui.push_style_var(StyleVar::ItemSpacing([6.0, 3.0]));
    let frame_tok = ui.push_style_var(StyleVar::FramePadding([4.0, 2.0]));
    let round_tok = ui.push_style_var(StyleVar::WindowRounding(4.0));
    let border_size_tok = ui.push_style_var(StyleVar::WindowBorderSize(1.0));
    let border_tok = ui.push_style_color(StyleColor::Border, accent_color);
    let bg_tok = ui.push_style_color(StyleColor::WindowBg, [0.08, 0.09, 0.11, 0.86]);

    let flags = WindowFlags::NO_TITLE_BAR
        | WindowFlags::ALWAYS_AUTO_RESIZE
        | WindowFlags::NO_FOCUS_ON_APPEARING
        | WindowFlags::NO_SAVED_SETTINGS;

    let mut hovered = false;
    let mut dismiss_all = false;
    let mut dismiss_ids: Vec<String> = Vec::new();
    let mut copy_target: Option<(String, String)> = None;
    let mut mark_done_id: Option<String> = None;

    Window::new("##meta_alert_tray")
        .flags(flags)
        .position([base_x, 28.0], Condition::FirstUseEver)
        .position_pivot([0.5, 0.0])
        .build(ui, || {
            hovered = ui.is_window_hovered();

            let header_label = if banners.len() == 1 {
                if has_urgent {
                    "STARTING SOON".to_string()
                } else {
                    "UPCOMING".to_string()
                }
            } else if has_urgent {
                format!("{} EVENTS SOON", banners.len())
            } else {
                format!("{} UPCOMING", banners.len())
            };
            ui.text_colored(accent_color, header_label);

            if banners.len() > MAX_COLLAPSED_ALERTS {
                ui.same_line();
                let toggle_label = if state.alerts_expanded {
                    "Less".to_string()
                } else {
                    format!("+{} more", banners.len() - MAX_COLLAPSED_ALERTS)
                };
                if ui.small_button(&toggle_label) {
                    state.alerts_expanded = !state.alerts_expanded;
                }
            }

            ui.same_line();
            if ui.small_button("X##dismiss_all") {
                dismiss_all = true;
            }
            if ui.is_item_hovered() {
                let tip = if banners.len() > 1 {
                    "Dismiss all alerts"
                } else {
                    "Dismiss"
                };
                ui.tooltip_text(tip);
            }

            ui.separator();

            let table_flags = TableFlags::ROW_BG | TableFlags::SIZING_FIXED_FIT;
            if let Some(_table) = ui.begin_table_with_flags("##meta_alert_rows", 3, table_flags) {
                ui.table_setup_column_with(TableColumnSetup {
                    name: "Timer",
                    flags: TableColumnFlags::WIDTH_FIXED,
                    init_width_or_weight: 52.0,
                    ..TableColumnSetup::new("Timer")
                });
                ui.table_setup_column_with(TableColumnSetup {
                    name: "Event",
                    flags: TableColumnFlags::WIDTH_FIXED,
                    init_width_or_weight: 220.0,
                    ..TableColumnSetup::new("Event")
                });
                ui.table_setup_column_with(TableColumnSetup {
                    name: "Actions",
                    flags: TableColumnFlags::WIDTH_FIXED,
                    init_width_or_weight: 98.0,
                    ..TableColumnSetup::new("Actions")
                });

                let visible_count = if state.alerts_expanded {
                    banners.len()
                } else {
                    banners.len().min(MAX_COLLAPSED_ALERTS)
                };

                for banner in banners.iter().take(visible_count) {
                    let _id = ui.push_id(&banner.event_id);
                    ui.table_next_row();

                    ui.table_next_column();
                    let secs_left = (banner.occurrence_utc - now_utc).max(0);
                    let row_color = if banner.severity == AlertSeverity::Urgent {
                        [1.0, 0.38, 0.34, 1.0]
                    } else {
                        [0.98, 0.78, 0.28, 1.0]
                    };
                    let timer_text = if banner.on_target_map {
                        format!("{}*", format_countdown(secs_left))
                    } else {
                        format_countdown(secs_left)
                    };
                    ui.text_colored(row_color, timer_text);
                    if banner.on_target_map && ui.is_item_hovered() {
                        ui.tooltip_text("Already on target map");
                    }

                    ui.table_next_column();
                    if Selectable::new(&banner.event_name).build(ui)
                        && !banner.waypoint_code.trim().is_empty()
                    {
                        copy_target =
                            Some((banner.event_id.clone(), banner.waypoint_code.clone()));
                    }
                    if ui.is_item_hovered() {
                        if banner.waypoint_code.trim().is_empty() {
                            ui.tooltip_text(format!("{} ({})", banner.event_name, banner.zone));
                        } else if banner.copied_waypoint {
                            ui.tooltip_text(format!(
                                "{} ({})\n{} (copied)",
                                banner.event_name, banner.zone, banner.waypoint_code
                            ));
                        } else {
                            ui.tooltip_text(format!(
                                "{} ({})\nClick to copy {}",
                                banner.event_name, banner.zone, banner.waypoint_code
                            ));
                        }
                    }

                    ui.table_next_column();
                    let mut has_prev_btn = false;
                    if !banner.waypoint_code.trim().is_empty() {
                        let wp_tok = if banner.copied_waypoint {
                            Some(ui.push_style_color(StyleColor::Button, [0.22, 0.48, 0.30, 1.0]))
                        } else {
                            None
                        };
                        if ui.small_button("WP") {
                            copy_target =
                                Some((banner.event_id.clone(), banner.waypoint_code.clone()));
                        }
                        if let Some(tok) = wp_tok {
                            tok.pop();
                        }
                        if ui.is_item_hovered() {
                            if banner.copied_waypoint {
                                ui.tooltip_text(format!("Copied {}", banner.waypoint_code));
                            } else {
                                ui.tooltip_text(format!(
                                    "Copy {} (Ctrl+V in chat)",
                                    banner.waypoint_code
                                ));
                            }
                        }
                        has_prev_btn = true;
                    }

                    if !banner.is_test {
                        if has_prev_btn {
                            ui.same_line();
                        }
                        if ui.small_button("Done") {
                            mark_done_id = Some(banner.event_id.clone());
                        }
                        if ui.is_item_hovered() {
                            ui.tooltip_text("Mark done for this reset");
                        }
                        has_prev_btn = true;
                    }

                    if has_prev_btn {
                        ui.same_line();
                    }
                    if ui.small_button("X") {
                        dismiss_ids.push(banner.event_id.clone());
                    }
                    if ui.is_item_hovered() {
                        ui.tooltip_text("Dismiss");
                    }
                }
            }
        });

    bg_tok.pop();
    border_tok.pop();
    border_size_tok.pop();
    round_tok.pop();
    frame_tok.pop();
    spacing_tok.pop();
    pad_tok.pop();

    if let Some((event_id, wp)) = copy_target {
        state.copy_banner_waypoint(&event_id, wp);
    }
    if let Some(id) = mark_done_id {
        state.mark_done(&id);
    }
    if dismiss_all {
        state.dismiss_all_banners();
    } else if !dismiss_ids.is_empty() {
        state.banners.retain(|b| !dismiss_ids.contains(&b.event_id));
    }

    if !hovered {
        state
            .banners
            .retain(|b| now_instant.duration_since(b.created_at).as_secs_f32() < max_age_secs);
    }

    if state.banners.is_empty() {
        state.alerts_expanded = false;
    }
}

fn severity_rank(severity: AlertSeverity) -> u8 {
    match severity {
        AlertSeverity::Urgent => 0,
        AlertSeverity::Warning => 1,
    }
}
