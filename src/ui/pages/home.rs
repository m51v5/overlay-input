//! Home page: what the overlay shows and how, and quick access to the profiles used most.

use egui::{Align, Color32, CursorIcon, Frame, Layout, Margin, RichText, Sense, Stroke, Ui, vec2};

use super::gallery::{self, card};
use super::settings::{MODES, hline, icon_box, keys};
use super::{AppUi, BLUE, BORDER, CANVAS, DANGER, GREEN_LIGHT, MUTED, PANEL, TEXT, bold, muted};
use crate::settings::Display;
use crate::ui::host::{Command, HostView};
use crate::ui::thumbs::Thumb;

const RECENT: usize = 6;
const GAP: f32 = 14.0;

impl AppUi {
    pub(super) fn home(&mut self, ui: &mut Ui, host: &HostView) {
        ui.label(bold("Home").size(20.0).color(TEXT));
        ui.label(muted("What the overlay shows right now, and how."));
        ui.add_space(GAP);
        // The preview matches the height of the mode card beside it (as measured last frame).
        let id = ui.make_persistent_id("home-top");
        let height: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(0.0);
        ui.spacing_mut().item_spacing.x = GAP;
        let measured = ui.columns(2, |columns| {
            self.now_showing(&mut columns[0], host, height);
            self.show_how(&mut columns[1], host)
        });
        ui.data_mut(|d| d.insert_temp(id, measured));
        ui.add_space(GAP);
        self.recent_profiles(ui, host);
        ui.add_space(GAP);
        ui.horizontal(|ui| {
            ui.label(muted("Closing this window leaves the overlay running.").small());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(egui::Button::new("Quit Overlay Input").frame_when_inactive(false))
                    .on_hover_text("Stops the overlay and closes the app")
                    .clicked()
                {
                    self.request_quit();
                }
            });
        });
    }

    /// The profile on the overlay, drawn big, at least `height` tall.
    fn now_showing(&mut self, ui: &mut Ui, host: &HostView, height: f32) {
        Frame::new()
            .fill(PANEL)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(10)
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let hidden = host.display == Display::Hidden;
                ui.horizontal(|ui| {
                    ui.label(RichText::new("●").color(if hidden { MUTED } else { GREEN_LIGHT }));
                    let title = match (&host.active, hidden) {
                        (_, true) => "The overlay is hidden".to_owned(),
                        (Some(name), _) => name.clone(),
                        (None, _) => "Built-in default".to_owned(),
                    };
                    ui.label(bold(title).size(15.0).color(TEXT));
                    if !hidden {
                        ui.label(muted("on the overlay").small());
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(active) = host.active.clone()
                            && ui.button("Edit").clicked()
                        {
                            self.open(active);
                        }
                        if ui
                            .add(egui::Button::new("Switch").frame_when_inactive(false))
                            .on_hover_text("Pick another profile")
                            .clicked()
                        {
                            self.go_to_gallery();
                        }
                    });
                });
                ui.add_space(10.0);
                let width = ui.available_width();
                // Down to the bottom of the card beside it; frame margins are 14 each side.
                let used = ui.min_rect().height();
                let area_height = (height - 28.0 - used).max(140.0);
                let (area, _) = ui.allocate_exact_size(vec2(width, area_height), Sense::hover());
                ui.painter().rect_filled(area, 8, CANVAS);
                let Some(active) = &host.active else {
                    return;
                };
                let path = host.profiles_dir.join(format!("{active}.toml"));
                let modified = host.modified.get(active).copied();
                match self.thumbs.get(active, &path, modified) {
                    Thumb::Ready(texture) => {
                        let [w, h] = texture.size().map(|v| v as f32);
                        let k = ((area.width() - 24.0) / w)
                            .min((area.height() - 24.0) / h)
                            .min(1.5);
                        let rect = egui::Rect::from_center_size(area.center(), vec2(w * k, h * k));
                        ui.painter().image(
                            texture.id(),
                            rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            if hidden {
                                Color32::from_white_alpha(90)
                            } else {
                                Color32::WHITE
                            },
                        );
                    }
                    Thumb::Failed(e) => {
                        // Wrapped and kept inside the preview, however long the error.
                        let galley = ui.painter().layout(
                            format!("⚠ {}", gallery::short_error(e)),
                            egui::FontId::proportional(12.0),
                            DANGER,
                            area.width() - 32.0,
                        );
                        ui.painter_at(area).galley(
                            area.center() - galley.size() / 2.0,
                            galley,
                            DANGER,
                        );
                    }
                    Thumb::Waiting => {}
                }
            });
    }

    /// The three display modes, the hotkey, and the window background in window mode.
    /// Returns the card's height.
    fn show_how(&mut self, ui: &mut Ui, host: &HostView) -> f32 {
        let response = Frame::new()
            .fill(PANEL)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(10)
            .inner_margin(Margin::symmetric(16, 4))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add_space(10.0);
                ui.label(bold("Show the overlay").size(15.0).color(TEXT));
                ui.add_space(8.0);
                for (display, icon, title, text) in MODES {
                    let current = host.display == display;
                    let fill = if current {
                        BLUE.gamma_multiply(0.12)
                    } else {
                        Color32::TRANSPARENT
                    };
                    let response = Frame::new()
                        .fill(fill)
                        .stroke(Stroke::new(1.0, if current { BLUE } else { BORDER }))
                        .corner_radius(8)
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 12.0;
                                icon_box(ui, icon);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.label(bold(title).color(TEXT));
                                    ui.label(muted(text).small());
                                });
                                if current {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new("● Current").color(GREEN_LIGHT).small(),
                                        );
                                    });
                                }
                            });
                        })
                        .response;
                    if !current {
                        let response = response.interact(Sense::click());
                        if response.hovered() {
                            ui.painter().rect_filled(
                                response.rect,
                                8,
                                Color32::from_white_alpha(6),
                            );
                        }
                        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            self.commands.push(Command::SetDisplay(display));
                        }
                    }
                    ui.add_space(8.0);
                }
                if host.display == Display::Window {
                    ui.horizontal(|ui| {
                        ui.label(muted("Window background").small());
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            self.background_row(ui, host);
                        });
                    });
                    ui.label(muted("Capture steps are in Settings.").small());
                    ui.add_space(8.0);
                }
                hline(ui);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if host.hotkey.is_empty() {
                        ui.label(
                            muted("No hotkey: show and hide it here or from the tray.").small(),
                        );
                    } else {
                        keys(ui, &host.hotkey);
                        ui.label(
                            muted(if host.hotkey_registered {
                                "hides it and brings it back."
                            } else {
                                "isn't working: another app may use it."
                            })
                            .small(),
                        );
                    }
                });
                ui.add_space(10.0);
            });
        response.response.rect.height()
    }

    fn recent_profiles(&mut self, ui: &mut Ui, host: &HostView) {
        let dirty = self.dirty();
        Frame::new()
            .fill(PANEL)
            .stroke(Stroke::new(1.0, BORDER))
            .corner_radius(10)
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(bold("Recent profiles").size(15.0).color(TEXT));
                        ui.label(muted("Click one to show it on the overlay.").small());
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .button(format!("All {} profiles", host.profiles.len()))
                            .clicked()
                        {
                            self.go_to_gallery();
                        }
                    });
                });
                ui.add_space(10.0);
                let names: Vec<String> = gallery::ordered(host, "", false)
                    .into_iter()
                    .take(RECENT)
                    .collect();
                if names.is_empty() {
                    ui.label(muted("No profiles yet."));
                    return;
                }
                let cols = 3;
                let gap = 12.0;
                // Each card's 1 px outline adds 2 px to the width it is given.
                let width = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32 - 2.0;
                for (i, row) in names.chunks(cols).enumerate() {
                    if i > 0 {
                        ui.add_space(gap);
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        for name in row {
                            let out = card(ui, &mut self.thumbs, host, name, width);
                            if let Some(pinned) = out.pin {
                                self.commands.push(Command::SetPinned {
                                    name: name.clone(),
                                    pinned,
                                });
                            }
                            if out.open && host.active.as_deref() != Some(name.as_str()) {
                                if dirty {
                                    self.page_error = Some(format!(
                                        "\"{}\" has unsaved changes; save or discard them to switch.",
                                        self.selected.as_deref().unwrap_or_default()
                                    ));
                                } else {
                                    self.commands.push(Command::Activate(name.clone()));
                                }
                            }
                        }
                    });
                }
            });
    }
}
