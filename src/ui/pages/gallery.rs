//! All profiles: a searchable grid of cards in an endless scroll that lays out only the rows in view.
//! Cards show still thumbnails (live while hovered), pins, and a warning for files that can't be read.

use std::cmp::Reverse;
use std::time::SystemTime;

use egui::epaint::StrokeKind;
use egui::{Color32, Frame, Margin, RichText, Sense, Stroke, Ui, vec2};

use super::profiles::NamingMode;
use super::{AppUi, BORDER, CANVAS, DANGER, GREEN, GREEN_LIGHT, MUTED, PANEL_2, PIN, TEXT, muted};
use crate::ui::host::{Command, HostView};
use crate::ui::thumbs::{Thumb, Thumbs};

pub const CARD: [f32; 2] = [210.0, 168.0];
const GAP: f32 = 12.0;

/// Profile names in display order: pins first (pin order), then by name, or by most recently
/// shown and then most recently edited.
pub fn ordered(host: &HostView, query: &str, by_name: bool) -> Vec<String> {
    let needle = query.trim().to_lowercase();
    let mut names: Vec<&String> = host
        .profiles
        .iter()
        .filter(|n| needle.is_empty() || n.to_lowercase().contains(&needle))
        .collect();
    let place = |list: &[String], n: &str| {
        list.iter()
            .position(|p| p.eq_ignore_ascii_case(n))
            .unwrap_or(usize::MAX)
    };
    // Each name's key is worked out once, not on every comparison.
    names.sort_by_cached_key(|n| {
        let pin = place(&host.pinned, n);
        if by_name {
            (pin, 0, n.to_lowercase(), Reverse(SystemTime::UNIX_EPOCH))
        } else {
            let modified = host
                .modified
                .get(n.as_str())
                .copied()
                .unwrap_or(SystemTime::UNIX_EPOCH);
            (
                pin,
                place(&host.recent, n),
                String::new(),
                Reverse(modified),
            )
        }
    });
    names.into_iter().cloned().collect()
}

/// "edited 3 h ago".
pub fn edited_ago(host: &HostView, name: &str) -> String {
    let Some(t) = host.modified.get(name) else {
        return String::new();
    };
    let secs = SystemTime::now()
        .duration_since(*t)
        .map_or(0, |d| d.as_secs());
    let ago = match secs {
        0..60 => "just now".to_owned(),
        60..3600 => format!("{} min ago", secs / 60),
        3600..86400 => format!("{} h ago", secs / 3600),
        _ => format!("{} d ago", secs / 86400),
    };
    format!("edited {ago}")
}

/// What a click on a card asks for.
#[derive(Default)]
pub struct CardOut {
    pub open: bool,
    pub pin: Option<bool>,
}

/// One profile card.
pub fn card(ui: &mut Ui, thumbs: &mut Thumbs, host: &HostView, name: &str, width: f32) -> CardOut {
    let mut out = CardOut::default();
    let active = host.active.as_deref() == Some(name);
    let pinned = host.pinned.iter().any(|p| p.eq_ignore_ascii_case(name));
    let path = host.profiles_dir.join(format!("{name}.toml"));
    let modified = host.modified.get(name).copied();
    let response = Frame::new()
        .fill(PANEL_2)
        .stroke(Stroke::new(1.0, if active { GREEN } else { BORDER }))
        .corner_radius(9)
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(width - 16.0);
                let (area, _) =
                    ui.allocate_exact_size(vec2(width - 16.0, CARD[1] - 58.0), Sense::hover());
                ui.painter().rect_filled(area, 6, CANVAS);
                let live = thumbs.live(name).cloned();
                match (live, thumbs.get(name, &path, modified)) {
                    (Some(texture), _) => {
                        fit_image(ui, area, &texture);
                        ui.painter().text(
                            area.right_top() + vec2(-6.0, 6.0),
                            egui::Align2::RIGHT_TOP,
                            "● live",
                            egui::FontId::proportional(10.0),
                            super::BLUE,
                        );
                    }
                    (None, Thumb::Ready(texture)) => {
                        let texture = texture.clone();
                        fit_image(ui, area, &texture);
                    }
                    (None, Thumb::Failed(error)) => {
                        let mut first = short_error(error);
                        if first.chars().count() > 90 {
                            first = first.chars().take(88).collect::<String>() + "…";
                        }
                        ui.painter().text(
                            area.center() - vec2(0.0, 10.0),
                            egui::Align2::CENTER_CENTER,
                            "⚠ Can't be read",
                            egui::FontId::proportional(13.0),
                            DANGER,
                        );
                        let galley = ui.painter().layout(
                            first,
                            egui::FontId::proportional(11.0),
                            MUTED,
                            area.width() - 16.0,
                        );
                        ui.painter_at(area).galley(
                            area.center_top()
                                + vec2(-galley.size().x / 2.0, area.height() / 2.0 + 4.0),
                            galley,
                            MUTED,
                        );
                    }
                    (None, Thumb::Waiting) => {
                        ui.painter().text(
                            area.center(),
                            egui::Align2::CENTER_CENTER,
                            "…",
                            egui::FontId::proportional(16.0),
                            MUTED,
                        );
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::Label::new(RichText::new(name).strong().color(TEXT))
                            .truncate()
                            .selectable(false),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let star = ui
                            .add(
                                egui::Label::new(
                                    RichText::new(if pinned { "★" } else { "☆" })
                                        .color(if pinned { PIN } else { MUTED }),
                                )
                                .sense(Sense::click()),
                            )
                            .on_hover_text(if pinned { "Unpin" } else { "Pin to the top" });
                        if star.clicked() {
                            out.pin = Some(!pinned);
                        }
                    });
                });
                if active {
                    ui.label(RichText::new("on the overlay").small().color(GREEN_LIGHT));
                } else {
                    ui.label(muted(edited_ago(host, name)).small());
                }
            })
        })
        .response
        .interact(Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.hovered() {
        thumbs.hover(name, &path);
        ui.painter().rect_stroke(
            response.rect,
            9,
            Stroke::new(1.0, super::BLUE),
            StrokeKind::Inside,
        );
    }
    if response.clicked() && out.pin.is_none() {
        out.open = true;
    }
    out
}

/// The first line of a load error, without the file path the card already names.
pub fn short_error(error: &str) -> String {
    let first = error.lines().next().unwrap_or(error);
    // `profile "C:\...\x.toml": ...` or `read "C:\...\x.toml": ...`: drop up to the path's end.
    match first.split_once("\": ") {
        Some((head, rest)) if head.contains('\\') || head.contains('/') => rest.to_owned(),
        _ => first.to_owned(),
    }
}

fn fit_image(ui: &Ui, area: egui::Rect, texture: &egui::TextureHandle) {
    let [w, h] = texture.size().map(|v| v as f32);
    let k = ((area.width() - 8.0) / w)
        .min((area.height() - 8.0) / h)
        .min(1.0);
    let rect = egui::Rect::from_center_size(area.center(), vec2(w * k, h * k));
    ui.painter().image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}

impl AppUi {
    pub(super) fn gallery(&mut self, ui: &mut Ui, host: &HostView) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("All profiles").heading());
            ui.label(muted(host.profiles.len().to_string()));
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.gallery_query)
                    .hint_text(format!("Search {} profiles…", host.profiles.len()))
                    .desired_width(300.0),
            );
            ui.selectable_value(&mut self.gallery_by_name, false, "Recent");
            ui.selectable_value(&mut self.gallery_by_name, true, "A–Z");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Open folder").clicked() {
                    self.commands.push(Command::OpenProfilesFolder);
                }
                if ui.button("+ New profile").clicked() {
                    self.start_naming(NamingMode::New);
                }
            });
        });
        ui.add_space(10.0);

        let names = ordered(host, &self.gallery_query, self.gallery_by_name);
        if names.is_empty() {
            ui.label(muted(if host.profiles.is_empty() {
                "No profiles yet."
            } else {
                "No profile matches."
            }));
            return;
        }
        let cols = ((ui.available_width() + GAP) / (CARD[0] + GAP))
            .floor()
            .max(1.0) as usize;
        // Each card's 1 px outline adds 2 px to the width it is given.
        let width = (ui.available_width() - GAP * (cols as f32 - 1.0)) / cols as f32 - 2.0;
        let rows = names.len().div_ceil(cols);
        let mut chosen = None;
        let mut pins = Vec::new();
        ui.spacing_mut().item_spacing.y = GAP;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, CARD[1], rows, |ui, range| {
                for r in range {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = GAP;
                        for name in names.iter().skip(r * cols).take(cols) {
                            let out = card(ui, &mut self.thumbs, host, name, width);
                            if out.open {
                                chosen = Some(name.clone());
                            }
                            if let Some(pinned) = out.pin {
                                pins.push((name.clone(), pinned));
                            }
                        }
                    });
                }
            });
        for (name, pinned) in pins {
            self.commands.push(Command::SetPinned { name, pinned });
        }
        if let Some(name) = chosen {
            self.open(name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::time::Duration;

    #[test]
    fn errors_drop_the_path() {
        let e = "profile \"D:\\p\\x.toml\": TOML parse error at line 9\nmore";
        assert_eq!(short_error(e), "TOML parse error at line 9");
        let missing = "read \"D:\\p\\profiles\\default.toml\": The system cannot find the file";
        assert_eq!(short_error(missing), "The system cannot find the file");
        assert_eq!(
            short_error("unknown field \"glo\": expected one of ..."),
            "unknown field \"glo\": expected one of ...",
            "a message without a path stays whole"
        );
        assert_eq!(short_error("something else"), "something else");
    }

    #[test]
    fn pins_first_then_recent_then_newest_edit() {
        let t = |s| SystemTime::UNIX_EPOCH + Duration::from_secs(s);
        let host = HostView {
            profiles: ["a", "b", "c", "d", "e"].map(str::to_owned).to_vec(),
            modified: HashMap::from([("a".into(), t(1)), ("e".into(), t(9)), ("d".into(), t(5))]),
            pinned: vec!["d".into(), "B".into()],
            recent: vec!["c".into(), "a".into()],
            ..super::super::tests::host_view(&[])
        };
        assert_eq!(ordered(&host, "", false), ["d", "b", "c", "a", "e"]);
        assert_eq!(ordered(&host, "", true), ["d", "b", "a", "c", "e"]);
        assert_eq!(ordered(&host, "A", true), ["a"]);
    }
}
