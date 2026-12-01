use std::time::Instant;

use gw2_meta_helper_core::model::AlertSeverity;
use gw2_meta_helper_core::schedule::format_countdown;
use nexus::imgui::{Condition, Selectable, StyleColor, Ui, Window, WindowFlags};

use crate::state::AddonState;

pub fn render_alert_banners(ui: &Ui, state: &mut AddonState) {
    let now_instant = Instant::now();
    let max_age_secs = state.persisted.settings.banner_auto_dismiss_seconds.max(5) as f32;
    let now_utc = state.now_utc;

    let mut dismiss_id: Option<String> = None;
    let mut copy_wp: Option<String> = None;
    let mut mark_done_id: Option<String> = None;

    let display_size = ui.io().display_size;
    let base_x = (display_size[0] * 0.5).max(200.0);
    let mut y_offset = 64.0_f32;

    let banners = state.banners.clone();
    for banner in &banners {
        let mut hovered = false;
        let is_urgent = banner.severity == AlertSeverity::Urgent;
        let border_color = if is_urgent {
            [1.0, 0.32, 0.28, 0.95]
        } else {
            [0.98, 0.76, 0.22, 0.92]
        };
        let bg_color = if is_urgent {
            [0.14, 0.05, 0.05, 0.92]
        } else {
            [0.10, 0.10, 0.12, 0.90]
        };

        let border_tok = ui.push_style_color(StyleColor::Border, border_color);
        let bg_tok = ui.push_style_color(StyleColor::WindowBg, bg_color);

        let window_title = format!("##meta_alert_{}", banner.event_id);
        let flags = WindowFlags::NO_TITLE_BAR
            | WindowFlags::ALWAYS_AUTO_RESIZE
            | WindowFlags::NO_FOCUS_ON_APPEARING
            | WindowFlags::NO_SAVED_SETTINGS;

        Window::new(&window_title)
            .flags(flags)
            .position([base_x, y_offset], Condition::FirstUseEver)
            .position_pivot([0.5, 0.0])
            .build(ui, || {
                hovered = ui.is_window_hovered();

                let secs_left = (banner.occurrence_utc - now_utc).max(0);
                let header = if is_urgent && banner.on_target_map {
                    format!("STARTING SOON (ON MAP)  {}", format_countdown(secs_left))
                } else if is_urgent {
                    format!("STARTING SOON  {}", format_countdown(secs_left))
                } else {
                    format!("UPCOMING  {}", format_countdown(secs_left))
                };
                ui.text_colored(border_color, header);

                let title = format!("{} ({})", banner.event_name, banner.zone);
                if Selectable::new(&title).build(ui) && !banner.waypoint_code.is_empty() {
                    copy_wp = Some(banner.waypoint_code.clone());
                }
                if ui.is_item_hovered() && !banner.waypoint_code.is_empty() {
                    ui.tooltip_text(format!("Click to copy {}", banner.waypoint_code));
                }

                if banner.copied_waypoint && !banner.waypoint_code.is_empty() {
                    ui.text_colored(
                        [0.35, 0.90, 0.50, 1.0],
                        format!("Waypoint copied: {}  (Ctrl+V in chat)", banner.waypoint_code),
                    );
                } else if !banner.waypoint_code.is_empty() {
                    ui.text_disabled(format!("Waypoint: {}", banner.waypoint_code));
                }

                if !banner.is_test {
                    if ui.small_button("Mark Done") {
                        mark_done_id = Some(banner.event_id.clone());
                    }
                    ui.same_line();
                }

                if ui.small_button("Dismiss") {
                    dismiss_id = Some(banner.event_id.clone());
                }
            });

        bg_tok.pop();
        border_tok.pop();

        if !hovered
            && now_instant.duration_since(banner.created_at).as_secs_f32() >= max_age_secs
        {
            dismiss_id = Some(banner.event_id.clone());
        }

        y_offset += 112.0;
    }

    if let Some(wp) = copy_wp {
        state.queue_clipboard(wp);
    }
    if let Some(id) = mark_done_id {
        state.mark_done(&id);
    }
    if let Some(id) = dismiss_id {
        state.banners.retain(|b| b.event_id != id);
    }
}
