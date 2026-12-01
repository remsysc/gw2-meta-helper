mod add_modal;
mod alert_banner;
mod options_tab;
mod timeline_view;
mod tracker_window;

use nexus::imgui::Ui;

use crate::state::AddonState;

pub fn render_main_and_alerts(ui: &Ui, state: &mut AddonState) {
    if let Some(code) = state.pending_clipboard.take() {
        crate::clipboard::copy_text_to_clipboard(&code);
        ui.set_clipboard_text(&code);
    }

    alert_banner::render_alert_banners(ui, state);

    if state.window_open {
        tracker_window::render_tracker_window(ui, state);
    }

    if state.add_modal_open {
        add_modal::render_add_modal(ui, state);
    }

    if let Some(code) = state.pending_clipboard.take() {
        crate::clipboard::copy_text_to_clipboard(&code);
        ui.set_clipboard_text(&code);
    }

    if state.dirty {
        state.save_now();
    }
}

pub fn render_options(ui: &Ui, state: &mut AddonState) {
    options_tab::render_options_tab(ui, state);
    if let Some(code) = state.pending_clipboard.take() {
        crate::clipboard::copy_text_to_clipboard(&code);
        ui.set_clipboard_text(&code);
    }
    if state.dirty {
        state.save_now();
    }
}
