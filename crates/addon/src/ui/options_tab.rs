use nexus::imgui::{Slider, Ui};

use crate::state::AddonState;

pub fn render_options_tab(ui: &Ui, state: &mut AddonState) {
    if ui.button("Open Meta Helper Window") {
        state.window_open = true;
    }
    ui.same_line();
    ui.text_disabled("Hotkey: ALT+SHIFT+M");

    ui.separator();

    let settings = &mut state.persisted.settings;
    if ui.checkbox(
        "Auto-copy waypoint when alert fires (skipped if already on map)",
        &mut settings.auto_copy_waypoint,
    ) {
        state.dirty = true;
    }

    if ui.checkbox(
        "Auto-complete Daily/Weekly events when on map during active window",
        &mut settings.auto_complete_on_map,
    ) {
        state.dirty = true;
    }

    if ui.checkbox(
        "Show completed events in All tab",
        &mut settings.show_completed_in_main,
    ) {
        state.dirty = true;
    }

    let mut dismiss_secs = settings.banner_auto_dismiss_seconds as i32;
    ui.set_next_item_width(180.0);
    if Slider::new("Alert auto-dismiss (sec)", 10, 120).build(ui, &mut dismiss_secs) {
        settings.banner_auto_dismiss_seconds = dismiss_secs.clamp(10, 120) as u16;
        state.dirty = true;
    }

    ui.separator();
    ui.text("Default reminder lead times for newly watched events:");
    let mut has_10 = settings.default_lead_times_minutes.contains(&10);
    let mut has_5 = settings.default_lead_times_minutes.contains(&5);
    let mut has_1 = settings.default_lead_times_minutes.contains(&1);

    let changed_10 = ui.checkbox("10 min##def10", &mut has_10);
    ui.same_line();
    let changed_5 = ui.checkbox("5 min##def5", &mut has_5);
    ui.same_line();
    let changed_1 = ui.checkbox("1 min##def1", &mut has_1);

    if changed_10 || changed_5 || changed_1 {
        let mut updated = Vec::new();
        if has_10 {
            updated.push(10);
        }
        if has_5 {
            updated.push(5);
        }
        if has_1 {
            updated.push(1);
        }
        if updated.is_empty() {
            updated.push(5);
        }
        settings.default_lead_times_minutes = updated;
        state.dirty = true;
    }

    ui.separator();
    ui.text("Preview on-screen alert:");
    if ui.button("Test 5m Alert") {
        state.trigger_test_alert(5);
    }
    ui.same_line();
    if ui.button("Test 1m Alert") {
        state.trigger_test_alert(1);
    }
}
