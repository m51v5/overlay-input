//! Profile switcher: a pop-up on the profile name (or Ctrl+P) to find and open a profile by typing.
//! Pinned first, then the last few shown, then all A–Z; only the rows in view are laid out.

use egui::{Id, RichText, Sense, Ui};

use super::gallery::ordered;
use super::profiles::NamingMode;
use super::{AppUi, GREEN_LIGHT, MUTED, PIN, muted};
use crate::ui::host::{Command, HostView};

pub const SWITCHER: &str = "profile-switcher";
/// Pins listed before "Show all N pinned".
const PINS_SHOWN: usize = 10;
const RECENT_SHOWN: usize = 5;
const ROW: f32 = 22.0;

#[derive(Default)]
pub struct SwitcherState {
    query: String,
    all_pins: bool,
    /// Ctrl+P opened it: the search box takes focus.
    pub focus: bool,
}

enum Row {
    Head(String),
    Profile(String),
    MorePins(usize),
}

pub fn id() -> Id {
    Id::unique(SWITCHER)
}

impl AppUi {
    /// The profile name as a button that opens the switcher.
    pub(super) fn switcher(&mut self, ui: &mut Ui, host: &HostView, name: &str) {
        let button = ui
            .add(egui::Button::new(RichText::new(format!("{name}  ▾")).heading()).frame(false))
            .on_hover_text("Switch profile (Ctrl+P)");
        let opening = button.clicked() || std::mem::take(&mut self.switcher.focus);
        let mut open = None;
        let mut pins = Vec::new();
        let mut action = None;
        egui::Popup::from_toggle_button_response(&button)
            .id(id())
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(340.0)
            .show(|ui| {
                let search = ui.add(
                    egui::TextEdit::singleline(&mut self.switcher.query)
                        .hint_text(format!("Find a profile ({})…", host.profiles.len()))
                        .desired_width(f32::INFINITY),
                );
                if opening {
                    search.request_focus();
                }
                let rows = self.switcher_rows(host);
                if search.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && let Some(Row::Profile(first)) =
                        rows.iter().find(|r| matches!(r, Row::Profile(_)))
                {
                    open = Some(first.clone());
                }
                if rows.is_empty() {
                    ui.label(muted("No profile matches."));
                }
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .auto_shrink([false, true])
                    .show_rows(ui, ROW, rows.len(), |ui, range| {
                        for row in &rows[range] {
                            match row {
                                Row::Head(text) => {
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(ui.available_width(), ROW),
                                        Sense::hover(),
                                    );
                                    ui.painter().text(
                                        rect.left_center() + egui::vec2(4.0, 2.0),
                                        egui::Align2::LEFT_CENTER,
                                        text,
                                        egui::FontId::proportional(11.0),
                                        MUTED,
                                    );
                                }
                                Row::MorePins(n) => {
                                    if ui
                                        .add_sized(
                                            [ui.available_width(), ROW],
                                            egui::Button::new(muted(format!(
                                                "Show all {n} pinned"
                                            )))
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        self.switcher.all_pins = true;
                                    }
                                }
                                Row::Profile(name) => {
                                    let (go, pin) = profile_row(
                                        ui,
                                        host,
                                        name,
                                        self.selected.as_deref() == Some(name.as_str()),
                                    );
                                    if go {
                                        open = Some(name.clone());
                                    }
                                    if let Some(p) = pin {
                                        pins.push((name.clone(), p));
                                    }
                                }
                            }
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("All profiles").clicked() {
                        action = Some(0);
                    }
                    if ui.button("+ New").clicked() {
                        action = Some(1);
                    }
                    if ui.button("Open folder").clicked() {
                        action = Some(2);
                    }
                    ui.label(muted("Enter opens the first").small());
                });
            });
        for (name, pinned) in pins {
            self.commands.push(Command::SetPinned { name, pinned });
        }
        let close = |ui: &Ui| egui::Popup::close_id(ui.ctx(), id());
        if let Some(name) = open {
            close(ui);
            self.switcher.query.clear();
            self.open(name);
        }
        match action {
            Some(0) => {
                close(ui);
                self.go_to_gallery();
            }
            Some(1) => {
                close(ui);
                self.start_naming(NamingMode::New);
            }
            Some(_) => self.commands.push(Command::OpenProfilesFolder),
            None => {}
        }
    }

    fn switcher_rows(&self, host: &HostView) -> Vec<Row> {
        let query = self.switcher.query.trim();
        if !query.is_empty() {
            return ordered(host, query, true)
                .into_iter()
                .map(Row::Profile)
                .collect();
        }
        let exists = |n: &&String| host.profiles.iter().any(|p| p.eq_ignore_ascii_case(n));
        let pinned: Vec<&String> = host.pinned.iter().filter(exists).collect();
        let recent: Vec<&String> = host
            .recent
            .iter()
            .filter(exists)
            .filter(|n| !pinned.contains(n))
            .take(RECENT_SHOWN)
            .collect();
        let mut rows = Vec::new();
        if !pinned.is_empty() {
            rows.push(Row::Head("Pinned".into()));
            let shown = if self.switcher.all_pins {
                pinned.len()
            } else {
                PINS_SHOWN
            };
            rows.extend(
                pinned
                    .iter()
                    .take(shown)
                    .map(|n| Row::Profile((*n).clone())),
            );
            if pinned.len() > shown {
                rows.push(Row::MorePins(pinned.len()));
            }
        }
        if !recent.is_empty() {
            rows.push(Row::Head("Recent".into()));
            rows.extend(recent.iter().map(|n| Row::Profile((*n).clone())));
        }
        rows.push(Row::Head(format!("All {}, A–Z", host.profiles.len())));
        let mut all = host.profiles.clone();
        all.sort_by_key(|n| n.to_lowercase());
        rows.extend(all.into_iter().map(Row::Profile));
        rows
    }
}

/// A profile row: open on click, star to pin. Returns (open, pin change).
fn profile_row(ui: &mut Ui, host: &HostView, name: &str, open_now: bool) -> (bool, Option<bool>) {
    let pinned = host.pinned.iter().any(|p| p.eq_ignore_ascii_case(name));
    let (rect, row) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), Sense::click());
    let star_rect = egui::Rect::from_min_size(rect.min, egui::vec2(22.0, ROW));
    let star = ui
        .interact(
            star_rect,
            ui.scope_id().with(("star", name)),
            Sense::click(),
        )
        .on_hover_text(if pinned { "Unpin" } else { "Pin to the top" });
    let painter = ui.painter();
    if open_now {
        painter.rect_filled(rect, 4, super::BLUE.gamma_multiply(0.3));
    } else if row.hovered() {
        painter.rect_filled(rect, 4, super::PANEL_2);
    }
    painter.text(
        star_rect.center(),
        egui::Align2::CENTER_CENTER,
        if pinned { "★" } else { "☆" },
        egui::FontId::proportional(13.0),
        if pinned { PIN } else { MUTED },
    );
    painter.text(
        rect.left_center() + egui::vec2(26.0, 0.0),
        egui::Align2::LEFT_CENTER,
        name,
        egui::FontId::proportional(14.0),
        super::TEXT,
    );
    if host.active.as_deref() == Some(name) {
        painter.text(
            rect.right_center() - egui::vec2(8.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            "●",
            egui::FontId::proportional(11.0),
            GREEN_LIGHT,
        );
    }
    let pin = star.clicked().then_some(!pinned);
    (row.clicked() && pin.is_none(), pin)
}
