//! Headless egui frames: pages draw, clicks ask for the right commands, opening changes nothing.

use super::*;
use crate::ui::process::system_fonts;

pub(super) fn host_view(profiles: &[&str]) -> HostView {
    HostView {
        version: "test",
        profiles_dir: std::path::PathBuf::from("assets/profiles"),
        profiles: profiles.iter().map(|p| (*p).to_owned()).collect(),
        modified: Default::default(),
        pinned: Vec::new(),
        recent: Vec::new(),
        active: profiles.first().map(|p| (*p).to_owned()),
        previewing: false,
        monitors: crate::overlay::monitor_infos(),
        hotkey: "Ctrl+Alt+F12".into(),
        hotkey_registered: true,
        default_hotkey: "Ctrl+Alt+F12",
        display: crate::settings::Display::Screen,
        hide_from_capture: false,
        window_background: [255, 0, 255],
        show_window_at_start: false,
        start_with_windows: false,
    }
}

/// Runs frames without a window; answers `Open` with `file`, everything else with `Done`.
fn frames(ui_state: &mut AppUi, host: &HostView, text: &str, count: usize) -> Vec<Command> {
    let ctx = context();
    let mut seen = Vec::new();
    for _ in 0..count {
        seen.extend(frame(&ctx, ui_state, host, text, Vec::new()));
    }
    seen
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    ctx.set_fonts(system_fonts().unwrap());
    style(&ctx);
    ctx
}

fn frame(
    ctx: &egui::Context,
    ui_state: &mut AppUi,
    host: &HostView,
    text: &str,
    events: Vec<egui::Event>,
) -> Vec<Command> {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(1600.0, 1000.0),
        )),
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| ui_state.show(ui, host));
    output.textures_delta.clear();
    let mut seen = Vec::new();
    for command in ui_state.take_commands() {
        let outcome = match &command {
            Command::Open(_) => {
                let value: toml::Value = toml::from_str(text).unwrap();
                Ok(Reply::Profile(serde_json::to_value(value).unwrap()))
            }
            _ => Ok(Reply::Done),
        };
        seen.push(command.clone());
        ui_state.on_result(command, outcome, host.active.as_deref());
    }
    seen
}

/// A real egui click: hover, press and release in their own frames.
fn click(
    ctx: &egui::Context,
    ui_state: &mut AppUi,
    host: &HostView,
    text: &str,
    pos: egui::Pos2,
) -> Vec<Command> {
    let button = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let mut seen = Vec::new();
    for events in [
        vec![egui::Event::PointerMoved(pos)],
        vec![button(true)],
        vec![button(false)],
        Vec::new(),
    ] {
        seen.extend(frame(ctx, ui_state, host, text, events));
    }
    seen
}

/// Clicks down several columns of the page; what the page asked for, wherever its controls are.
fn commands_down_columns(page: Page, xs: &[f32]) -> Vec<Command> {
    xs.iter()
        .flat_map(|&x| commands_down_column(page, x))
        .collect()
}

/// Clicks down a column of the page; what the page asked for, wherever its controls are.
fn commands_down_column(page: Page, x: f32) -> Vec<Command> {
    let text = std::fs::read_to_string("assets/profiles/default.toml").unwrap();
    let host = host_view(&["default"]);
    let mut seen = Vec::new();
    for y in (0..700).step_by(8) {
        let ctx = context();
        let mut state = AppUi::new();
        state.page = page;
        frame(&ctx, &mut state, &host, &text, Vec::new());
        seen.extend(click(
            &ctx,
            &mut state,
            &host,
            &text,
            egui::pos2(x, y as f32),
        ));
    }
    seen
}

#[test]
fn opening_a_profile_changes_nothing() {
    // No opacity: the slider shows the f32 default (0.6000000238), which must not count as an edit.
    let bare = "scale = 0.6\n[layout]\nwidget = \"keyboard\"\n".to_owned();
    let files = [
        (
            "default",
            std::fs::read_to_string("assets/profiles/default.toml").unwrap(),
        ),
        (
            "gamepad",
            std::fs::read_to_string("assets/profiles/gamepad.toml").unwrap(),
        ),
        ("bare", bare),
    ];
    for (name, text) in files {
        let mut state = AppUi::new();
        state.page = Page::Profiles;
        state.gallery = false;
        let host = host_view(&[name]);
        let seen = frames(&mut state, &host, &text, 4);
        assert!(state.profile.is_some(), "{name} loaded");
        assert!(
            !state.dirty(),
            "{name}: opening marked it changed: {}",
            serde_json::to_string(state.profile.as_ref().unwrap()).unwrap()
        );
        assert!(
            !seen.iter().any(|c| matches!(c, Command::Preview(_))),
            "{name}: no preview without edits"
        );
    }
}

#[test]
fn widget_forms_with_part_colors_open_unchanged() {
    let text = r#"
[layout]
column = [
  { widget = "keyboard", theme = "neon", outline_shadow = true, key_colors = { KeyW = { pressed = [255, 0, 0] }, Digit3 = { outline = [0, 255, 0] } } },
  { widget = "mouse", button_colors = { left = { pressed = [255, 0, 0] } } },
  { widget = "gamepad", theme = "mono", button_colors = { a = { pressed = [0, 200, 0], label = [0, 0, 0] } } },
]
"#;
    for path in [[0], [1], [2]] {
        for tab in 0..3 {
            let mut state = AppUi::new();
            state.page = Page::Profiles;
            state.gallery = false;
            state.layout.select(&path);
            state.inspector.set_tab(tab);
            frames(&mut state, &host_view(&["colors"]), text, 4);
            assert!(state.profile.is_some(), "{path:?} loaded");
            assert!(
                !state.dirty(),
                "{path:?} tab {tab}: opening marked it changed: {}",
                serde_json::to_string(state.profile.as_ref().unwrap()).unwrap()
            );
        }
    }
}

#[test]
fn every_page_draws() {
    let text = std::fs::read_to_string("assets/profiles/default.toml").unwrap();
    for page in [Page::Home, Page::Profiles, Page::Settings, Page::About] {
        for gallery in [true, false] {
            let mut state = AppUi::new();
            state.page = page;
            state.gallery = gallery;
            frames(&mut state, &host_view(&["default"]), &text, 2);
            assert!(
                state.profile.is_some(),
                "the profile on the overlay loads in the background"
            );
        }
    }
}

#[test]
fn tabs_switch_pages() {
    let text = std::fs::read_to_string("assets/profiles/default.toml").unwrap();
    let host = host_view(&["default"]);
    let ctx = context();
    let mut state = AppUi::new();
    frame(&ctx, &mut state, &host, &text, Vec::new());
    let mut pages = Vec::new();
    for x in (100..520).step_by(6) {
        click(&ctx, &mut state, &host, &text, egui::pos2(x as f32, 22.0));
        if pages.last() != Some(&state.page) {
            pages.push(state.page);
        }
    }
    for page in [Page::Home, Page::Profiles, Page::Settings, Page::About] {
        assert!(pages.contains(&page), "{pages:?}");
    }
}

#[test]
fn the_profiles_tab_opens_on_the_gallery() {
    let text = std::fs::read_to_string("assets/profiles/default.toml").unwrap();
    let host = host_view(&["default", "gamepad"]);
    let mut state = AppUi::new();
    frames(&mut state, &host, &text, 2);
    state.gallery = false;
    state.go_to_gallery();
    assert!(state.gallery && state.page == Page::Profiles);
    state.open("gamepad".into());
    assert!(!state.gallery);
    assert_eq!(state.selected.as_deref(), Some("gamepad"));
}

#[test]
fn going_to_the_gallery_with_changes_asks_and_can_save_first() {
    let mut state = AppUi::new();
    state.page = Page::Profiles;
    state.gallery = false;
    state.selected = Some("x".into());
    state.saved = serde_json::json!({ "gap": 1 });
    state.profile = Some(serde_json::json!({ "gap": 2 }));
    state.go_to_gallery();
    assert!(!state.gallery, "asks first");
    assert!(matches!(
        state.confirm,
        Some(Confirm::Discard(Then::Gallery))
    ));
    // "Save and go": the save goes out, the gallery waits for it.
    state.confirm = None;
    state.after_save = Some(Then::Gallery);
    state.save();
    let save = state
        .take_commands()
        .into_iter()
        .find(|c| matches!(c, Command::Save { .. }))
        .unwrap();
    state.on_result(save, Ok(Reply::Done), None);
    assert!(state.gallery && !state.dirty());
}

#[test]
fn home_mode_rows_ask_for_each_display() {
    use crate::settings::Display;
    // The mode rows fill the right column; Screen is on already, so its row asks for nothing.
    let seen = commands_down_column(Page::Home, 1000.0);
    for display in [Display::Window, Display::Hidden] {
        assert!(
            seen.iter()
                .any(|c| matches!(c, Command::SetDisplay(d) if *d == display)),
            "{display:?}: {seen:?}"
        );
    }
    assert!(
        !seen
            .iter()
            .any(|c| matches!(c, Command::SetDisplay(Display::Screen)))
    );
}

#[test]
fn settings_toggles_ask_for_their_setting() {
    let seen = commands_down_columns(Page::Settings, &[1160.0, 1175.0, 1190.0]);
    for (name, found) in [
        (
            "hide from recordings",
            seen.iter()
                .any(|c| matches!(c, Command::SetHideFromCapture(true))),
        ),
        (
            "show window at start",
            seen.iter()
                .any(|c| matches!(c, Command::SetShowWindowAtStart(true))),
        ),
        (
            "start with windows",
            seen.iter()
                .any(|c| matches!(c, Command::SetStartWithWindows(true))),
        ),
    ] {
        assert!(found, "{name}: {seen:?}");
    }
}

#[test]
fn closing_a_dirty_profile_ends_its_preview_without_waiting_for_status() {
    let text = std::fs::read_to_string("assets/profiles/default.toml").unwrap();
    // The overlay hasn't reported the preview yet: `previewing` is still false.
    let host = host_view(&["default"]);
    let mut state = AppUi::new();
    frames(&mut state, &host, &text, 2);
    state.previewed = Some(serde_json::json!({ "gap": 2 }));
    let seen = frames(&mut state, &host, &text, 1);
    assert!(seen.iter().any(|c| matches!(c, Command::EndPreview)));
}

#[test]
fn about_can_open_the_logs_folder() {
    let seen = commands_down_column(Page::About, 800.0);
    assert!(
        seen.iter().any(|c| matches!(c, Command::OpenLogsFolder)),
        "{seen:?}"
    );
}

#[test]
fn about_copies_the_version() {
    let host = host_view(&["default"]);
    let ctx = context();
    let mut state = AppUi::new();
    state.page = Page::About;
    frame(&ctx, &mut state, &host, "", Vec::new());
    'scan: for y in (150..350).step_by(4) {
        for x in (700..900).step_by(12) {
            click(&ctx, &mut state, &host, "", egui::pos2(x as f32, y as f32));
            if state.about.copied() {
                break 'scan;
            }
        }
    }
    assert!(state.about.copied());
}

#[test]
fn quit_closes_at_once_without_changes() {
    let mut state = AppUi::new();
    state.request_quit();
    assert!(state.quitting());
    assert!(state.take_close());
}

#[test]
fn quit_with_changes_asks_and_can_be_cancelled() {
    let mut state = AppUi::new();
    state.saved = serde_json::json!({ "gap": 1 });
    state.profile = Some(serde_json::json!({ "gap": 2 }));
    state.request_quit();
    assert!(!state.take_close(), "asks first");
    assert!(matches!(state.confirm, Some(Confirm::Close)));
    state.on_result(
        Command::Save {
            name: "x".into(),
            profile: serde_json::json!({}),
        },
        Err("disk full".into()),
        None,
    );
    assert!(
        state.quitting(),
        "only a save started by the prompt cancels"
    );
}
