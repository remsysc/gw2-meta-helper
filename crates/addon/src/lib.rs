mod api_client;
mod clipboard;
mod state;
mod ui;

use std::sync::{Mutex, OnceLock};

use nexus::{
    AddonFlags, UpdateProvider,
    data_link::get_mumble_link,
    gui::{RenderType, register_render, render},
    imgui::MenuItem,
    keybind::{keybind_handler, register_keybind_with_string},
    paths::get_addon_dir,
    quick_access::add_quick_access_context_menu,
};

use crate::state::AddonState;

const KEYBIND_TOGGLE_ID: &str = "GW2_META_HELPER_TOGGLE";
const QUICK_MENU_ID: &str = "GW2_META_HELPER_MENU";

static STATE: OnceLock<Mutex<AddonState>> = OnceLock::new();

nexus::export! {
    name: "GW2 Meta Helper",
    signature: -0x4D455441,
    load,
    unload,
    flags: AddonFlags::None,
    provider: UpdateProvider::GitHub,
}

fn with_state<F: FnOnce(&mut AddonState)>(f: F) {
    if let Some(mutex) = STATE.get() {
        if let Ok(mut guard) = mutex.lock() {
            f(&mut guard);
        }
    }
}

fn read_current_map_id() -> Option<u32> {
    let mumble = get_mumble_link()?;
    let context = mumble.read_context();
    if context.map_id == 0 {
        None
    } else {
        Some(context.map_id)
    }
}

fn load() {
    let storage_path = get_addon_dir("gw2_meta_helper")
        .ok()
        .map(|dir| dir.join("state.json"));
    let _ = STATE.set(Mutex::new(AddonState::new(storage_path)));

    let toggle_handler = keybind_handler!(|_id, is_release| {
        if !is_release {
            with_state(|state| {
                state.window_open = !state.window_open;
            });
        }
    });
    register_keybind_with_string(KEYBIND_TOGGLE_ID, toggle_handler, "ALT+SHIFT+M").revert_on_unload();

    add_quick_access_context_menu(
        QUICK_MENU_ID,
        None::<&str>,
        render!(|ui| {
            with_state(|state| {
                let label = if state.window_open {
                    "Hide Meta Helper"
                } else {
                    "Open Meta Helper"
                };
                if MenuItem::new(label).build(ui) {
                    state.window_open = !state.window_open;
                }
                if MenuItem::new("Add Meta / World Boss...").build(ui) {
                    state.window_open = true;
                    state.add_modal_open = true;
                }
            });
        }),
    )
    .revert_on_unload();

    register_render(
        RenderType::Render,
        render!(|ui| {
            let map_id = read_current_map_id();
            with_state(|state| {
                state.update_frame(map_id);
                ui::render_main_and_alerts(ui, state);
            });
        }),
    )
    .revert_on_unload();

    register_render(
        RenderType::OptionsRender,
        render!(|ui| {
            with_state(|state| {
                ui::render_options(ui, state);
            });
        }),
    )
    .revert_on_unload();
}

fn unload() {
    with_state(|state| {
        state.save_now();
    });
}
