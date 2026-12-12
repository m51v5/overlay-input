//! Settings page: the three display modes as cards (the current one shows its own settings),
//! then the hotkey (record new keys, remove, or reset) and start options.

use std::str::FromStr;
use std::time::{Duration, Instant};

use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Color32, CursorIcon, Event, FontFamily, FontId, Frame, Key, Layout, Margin, RichText,
    Sense, Stroke, Ui, vec2,
};
use global_hotkey::hotkey::HotKey;

use super::icons::{self, Icon};
use super::{
    AppUi, BLUE, BLUE_HOVER, BORDER, DANGER, GREEN_LIGHT, KNOB, MUTED, PANEL, PANEL_2, SEMIBOLD,
    TEXT, TRACK, TRACK_HOVER, bold, muted,
};
use crate::settings::Display;
use crate::ui::host::{Command, HostView, Outcome};

/// While dragging in the color picker, the overlay hears about it this often.
const BACKGROUND_INTERVAL: Duration = Duration::from_millis(50);
/// Space between the cards.
const GAP: f32 = 14.0;

pub(super) const MODES: [(Display, Icon, &str, &str); 3] = [
    (
        Display::Screen,
        Icon::Screen,
        "On screen",
        "On top of every app and game.",
    ),
    (
        Display::Window,
        Icon::Window,
        "In a window",
        "Its own window, for a capture or streaming app to pick up.",
    ),
    (
        Display::Hidden,
        Icon::EyeOff,
        "Hidden",
        "Nothing shows; the hotkey or the tray brings it back.",
    ),
];

/// Window background presets: what each suits in a capture app.
const SWATCHES: [([u8; 3], &str); 3] = [
    ([255, 0, 255], "Magenta: color key"),
    ([0, 0, 0], "Black: Screen blending"),
    ([0, 255, 0], "Green: chroma key"),
];

impl AppUi {
    pub(super) fn settings(&mut self, ui: &mut Ui, host: &HostView) {
        ui.label(bold("Settings").size(20.0).color(TEXT));
        ui.label(muted("How the overlay shows, and how the app starts."));
        ui.add_space(GAP);
        for (display, icon, title, text) in MODES {
            let current = host.display == display;
            let chosen = mode_card(ui, current, icon, title, text, |ui| match display {
                Display::Screen => setting_row(
                    ui,
                    Icon::Record,
                    "Hide from recordings",
                    "You see it; screenshots and recordings don't. Turn off to record it with your screen.",
                    |ui| {
                        let mut hide = host.hide_from_capture;
                        if toggle(ui, &mut hide).changed() {
                            self.commands.push(Command::SetHideFromCapture(hide));
                        }
                    },
                ),
                Display::Window => self.window_steps(ui, host),
                Display::Hidden => {}
            });
            if chosen {
                self.commands.push(Command::SetDisplay(display));
            }
            ui.add_space(GAP);
        }
        panel(ui, |ui| {
            setting_row(
                ui,
                Icon::Keyboard,
                "Show/hide hotkey",
                "Works everywhere, even in games.",
                |ui| {
                    ui.with_layout(Layout::top_down(Align::Max), |ui| {
                        if let Some(command) = self.hotkey.show(ui, host) {
                            self.commands.push(command);
                        }
                    });
                },
            );
            hline(ui);
            setting_row(
                ui,
                Icon::Power,
                "Start with Windows",
                "Starts in the tray when you sign in.",
                |ui| {
                    let mut with_windows = host.start_with_windows;
                    if toggle(ui, &mut with_windows).changed() {
                        self.commands
                            .push(Command::SetStartWithWindows(with_windows));
                    }
                },
            );
            hline(ui);
            setting_row(
                ui,
                Icon::AppWindow,
                "Open this window at start",
                "Otherwise only the tray icon shows.",
                |ui| {
                    let mut at_start = host.show_window_at_start;
                    if toggle(ui, &mut at_start).changed() {
                        self.commands.push(Command::SetShowWindowAtStart(at_start));
                    }
                },
            );
        });
    }

    /// How to capture the overlay's window, and its background color.
    fn window_steps(&mut self, ui: &mut Ui, host: &HostView) {
        let color = self.background.editing.unwrap_or(host.window_background);
        let key: &[(&str, bool)] = if color == [0, 0, 0] {
            &[
                ("2.  On that capture, set its blending to ", false),
                ("Screen", true),
                (".", false),
            ]
        } else {
            &[
                ("2.  On that capture, add a ", false),
                ("color key", true),
                (" for this color.", false),
            ]
        };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let side = 150.0;
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - side - 16.0).max(240.0));
                ui.spacing_mut().item_spacing.y = 4.0;
                rich(
                    ui,
                    &[
                        (
                            "1.  In your capture app, add a window capture and pick ",
                            false,
                        ),
                        ("Overlay Input — Window", true),
                        (".", false),
                    ],
                );
                rich(ui, key);
                rich(
                    ui,
                    &[("3.  The window can stay behind your other windows.", false)],
                );
                ui.add_space(4.0);
                ui.label(
                    muted("For example, in OBS: Window Capture, then a Color Key filter.").small(),
                );
            });
            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(muted("Background").small());
                self.background_row(ui, host);
            });
        });
    }

    /// Color of the overlay's window: presets, or any color; applies while the picker is open.
    pub(super) fn background_row(&mut self, ui: &mut Ui, host: &HostView) {
        let color = self.background.editing.unwrap_or(host.window_background);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            // A right-aligned parent lays this row out right to left: add in reverse there.
            let rtl = ui.layout().prefer_right_to_left();
            let mut chosen = None;
            let any = |ui: &mut Ui| {
                let mut c = color;
                egui::color_picker::color_edit_button_srgb(ui, &mut c)
                    .on_hover_text("Any color")
                    .changed()
                    .then_some(c)
            };
            if rtl {
                chosen = any(ui);
            }
            let mut presets = SWATCHES.to_vec();
            if rtl {
                presets.reverse();
            }
            for (preset, hint) in presets {
                if swatch(ui, preset, color == preset)
                    .on_hover_text(hint)
                    .clicked()
                {
                    chosen = Some(preset);
                }
            }
            if !rtl {
                chosen = any(ui).or(chosen);
            }
            if chosen.is_some() {
                self.background.editing = chosen;
            }
        });
        let Some(color) = self.background.editing else {
            return;
        };
        if color == host.window_background {
            self.background.editing = None;
            return;
        }
        if self.background.sent_at.elapsed() >= BACKGROUND_INTERVAL {
            self.background.sent_at = Instant::now();
            self.commands.push(Command::SetWindowBackground(color));
        }
        ui.ctx().request_repaint_after(BACKGROUND_INTERVAL);
    }
}

/// The color being picked, until the overlay has it.
pub struct BackgroundState {
    editing: Option<[u8; 3]>,
    sent_at: Instant,
}

impl Default for BackgroundState {
    fn default() -> Self {
        Self {
            editing: None,
            sent_at: Instant::now(),
        }
    }
}

#[derive(Default)]
pub struct HotkeyState {
    capturing: bool,
    /// Recorded keys waiting for "Use it".
    pending: Option<String>,
    message: Option<(bool, String)>,
}

impl HotkeyState {
    pub fn on_result(&mut self, spec: &str, outcome: Outcome) {
        self.message = Some(match outcome {
            Ok(_) if spec.is_empty() => (true, "Hotkey removed.".into()),
            Ok(_) => (true, format!("Hotkey is now {spec}.")),
            Err(e) => (false, e),
        });
        if self.message.as_ref().is_some_and(|(ok, _)| *ok) {
            self.pending = None;
        }
    }

    /// The hotkey controls, laid out from the right.
    pub fn show(&mut self, ui: &mut Ui, host: &HostView) -> Option<Command> {
        let mut command = None;
        // Right to left: each row is added last-first so it reads left to right.
        if self.capturing {
            Frame::new()
                .fill(PANEL_2)
                .stroke(Stroke::new(1.0, BLUE))
                .corner_radius(12)
                .inner_margin(Margin::symmetric(10, 4))
                .show(ui, |ui| {
                    let mut job = LayoutJob::default();
                    job.append("Press the new keys…  ", 0.0, format(13.0, false, TEXT));
                    job.append("Esc cancels", 0.0, format(13.0, false, MUTED));
                    ui.label(job);
                });
            self.capture(ui);
        } else if let Some(pending) = self.pending.clone() {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Cancel").clicked() {
                    self.pending = None;
                }
                if ui
                    .add(
                        egui::Button::new(bold("Use it").color(Color32::WHITE))
                            .fill(BLUE.gamma_multiply(0.6))
                            .stroke(Stroke::new(1.0, BLUE)),
                    )
                    .clicked()
                {
                    command = Some(Command::SetHotkey(pending.clone()));
                }
                keys(ui, &pending);
            });
        } else {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if host.hotkey != host.default_hotkey
                    && ui
                        .add(egui::Button::new("Reset").frame_when_inactive(false))
                        .on_hover_text(format!("Back to {}", host.default_hotkey))
                        .clicked()
                {
                    command = Some(Command::SetHotkey(host.default_hotkey.to_owned()));
                }
                if !host.hotkey.is_empty()
                    && ui
                        .add(egui::Button::new("Remove").frame_when_inactive(false))
                        .on_hover_text("No hotkey; show and hide from here or the tray")
                        .clicked()
                {
                    command = Some(Command::SetHotkey(String::new()));
                }
                if ui.button("Change").clicked() {
                    self.capturing = true;
                    self.message = None;
                }
                if host.hotkey.is_empty() {
                    ui.label(muted("none"));
                } else {
                    keys(ui, &host.hotkey);
                }
            });
            if !host.hotkey.is_empty() && !host.hotkey_registered {
                ui.label(
                    RichText::new("Not active: another app may use it. Pick another.")
                        .color(DANGER)
                        .small(),
                );
            }
        }
        if let Some((ok, text)) = &self.message {
            ui.label(
                RichText::new(text)
                    .color(if *ok { GREEN_LIGHT } else { DANGER })
                    .small(),
            );
        }
        command
    }

    fn capture(&mut self, ui: &mut Ui) {
        let events = ui.input(|i| i.events.clone());
        for event in events {
            let Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                continue;
            };
            if key == Key::Escape && !modifiers.any() {
                self.capturing = false;
                return;
            }
            let mut parts: Vec<&str> = Vec::new();
            if modifiers.ctrl {
                parts.push("Ctrl");
            }
            if modifiers.alt {
                parts.push("Alt");
            }
            if modifiers.shift {
                parts.push("Shift");
            }
            let name = key.name();
            let f_key = name.starts_with('F') && name[1..].parse::<u8>().is_ok();
            // A bare letter or digit would stop that key from typing anywhere.
            if parts.is_empty() && !f_key {
                self.message = Some((
                    false,
                    "Add Ctrl, Alt or Shift, or use an F-key alone.".into(),
                ));
                continue;
            }
            parts.push(name);
            let spec = parts.join("+");
            if HotKey::from_str(&spec).is_err() {
                self.message = Some((false, format!("{spec} can't be used as a hotkey.")));
                continue;
            }
            self.pending = Some(spec);
            self.capturing = false;
            self.message = None;
            return;
        }
        // Clicking elsewhere ends recording.
        if ui.input(|i| i.pointer.any_pressed()) {
            self.capturing = false;
        }
    }
}

fn format(size: f32, semibold: bool, color: Color32) -> TextFormat {
    let family = if semibold {
        FontFamily::Name(SEMIBOLD.into())
    } else {
        FontFamily::Proportional
    };
    TextFormat {
        font_id: FontId::new(size, family),
        color,
        ..Default::default()
    }
}

/// One wrapping line of small text; the `true` parts are semibold.
fn rich(ui: &mut Ui, parts: &[(&str, bool)]) {
    let mut job = LayoutJob::default();
    for &(text, semibold) in parts {
        job.append(text, 0.0, format(12.5, semibold, TEXT));
    }
    job.wrap.max_width = ui.available_width();
    ui.label(job);
}

/// A card holding rows of settings.
fn panel(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(16, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
}

/// A full-width divider line with no space around it.
pub(super) fn hline(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, BORDER));
}

/// A display mode; the current one opens to show `body`. True when another mode is chosen.
fn mode_card(
    ui: &mut Ui,
    current: bool,
    icon: Icon,
    title: &str,
    text: &str,
    body: impl FnOnce(&mut Ui),
) -> bool {
    let mut chosen = false;
    let response = Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, if current { BLUE } else { BORDER }))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                icon_box(ui, icon);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(bold(title).size(15.0).color(TEXT));
                    ui.label(muted(text).small());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if current {
                        ui.label(RichText::new("● Current").color(GREEN_LIGHT).small());
                    } else if ui.button("Choose").clicked() {
                        chosen = true;
                    }
                });
            });
            if current {
                ui.add_space(12.0);
                hline(ui);
                ui.add_space(10.0);
                body(ui);
            }
        })
        .response;
    // The whole card picks the mode; the current card stays free for its own controls.
    if !current
        && response
            .interact(Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
    {
        chosen = true;
    }
    chosen
}

/// A setting: icon, title and one line of why on the left, its control on the right.
fn setting_row(ui: &mut Ui, icon: Icon, title: &str, why: &str, control: impl FnOnce(&mut Ui)) {
    // The control's width from last frame leaves the text the rest of the row.
    let id = ui.make_persistent_id(title);
    let control_width: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(120.0);
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing.x = 14.0;
        icon_box(ui, icon);
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - control_width - 18.0).max(160.0));
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(bold(title).color(TEXT));
            ui.label(muted(why).small());
        });
        let used = ui
            .with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(4.0);
                control(ui);
            })
            .response
            .rect
            .width();
        ui.data_mut(|d| d.insert_temp(id, used));
    });
    ui.add_space(12.0);
}

pub(super) fn icon_box(ui: &mut Ui, icon: Icon) {
    let (rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
    ui.painter().rect_filled(rect, 8, PANEL_2);
    icons::paint(
        ui.painter(),
        egui::Rect::from_center_size(rect.center(), vec2(18.0, 18.0)),
        icon,
        MUTED,
    );
}

/// An on/off switch.
fn toggle(ui: &mut Ui, on: &mut bool) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let track = match (*on, response.hovered()) {
        (true, false) => BLUE,
        (true, true) => BLUE_HOVER,
        (false, false) => TRACK,
        (false, true) => TRACK_HOVER,
    };
    ui.painter().rect_filled(rect, 11, track);
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, t);
    let knob = if *on { Color32::WHITE } else { KNOB };
    ui.painter()
        .circle_filled(egui::pos2(x, rect.center().y), 8.0, knob);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A color preset button; ringed when it is the current color.
fn swatch(ui: &mut Ui, color: [u8; 3], on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let [r, g, b] = color;
    let painter = ui.painter();
    painter.rect_filled(rect, 6, Color32::from_rgb(r, g, b));
    painter.rect_stroke(
        rect,
        6,
        Stroke::new(2.0, if on { Color32::WHITE } else { BORDER }),
        egui::StrokeKind::Inside,
    );
    if on {
        painter.rect_stroke(rect, 8, Stroke::new(2.0, BLUE), egui::StrokeKind::Outside);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A hotkey as key caps joined by "+", e.g. [Ctrl] + [Alt] + [F12].
pub(super) fn keys(ui: &mut Ui, spec: &str) {
    let mut parts: Vec<&str> = spec.split('+').collect();
    if ui.layout().prefer_right_to_left() {
        parts.reverse();
    }
    ui.spacing_mut().item_spacing.x = 4.0;
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            ui.label(muted("+").small());
        }
        keycap(ui, part);
    }
    ui.spacing_mut().item_spacing.x = 8.0;
}

/// One key in a key-shaped box, sized to the text in any layout.
fn keycap(ui: &mut Ui, text: &str) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::monospace(12.0), TEXT);
    let (rect, _) = ui.allocate_exact_size(galley.size() + vec2(14.0, 6.0), Sense::hover());
    let painter = ui.painter();
    // A thicker bottom edge, like a key cap.
    painter.rect_filled(rect, 5, BORDER);
    painter.rect_filled(
        egui::Rect::from_min_max(rect.min + vec2(1.0, 1.0), rect.max - vec2(1.0, 2.0)),
        4,
        PANEL_2,
    );
    painter.galley(
        rect.center() - galley.size() / 2.0 - vec2(0.0, 0.5),
        galley,
        TEXT,
    );
}
