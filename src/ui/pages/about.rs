//! About page: what this is, where the project lives, how to get help, and who made it.

use std::time::{Duration, Instant};

use egui::{
    Align2, Color32, ColorImage, CursorIcon, FontId, Image, OpenUrl, Sense, Stroke, TextureHandle,
    TextureOptions, Ui, vec2,
};

use super::icons::{self, Icon};
use super::{
    AppUi, BLUE, BORDER, CHIP_BUTTON, CHIP_BUTTON_HOVER, MUTED, PANEL_2, TEXT, bold, card, muted,
};
use crate::ui::host::{Command, HostView};

const REPOSITORY: &str = "https://github.com/m51v5/overlay-input";
const WEBSITE: &str = "https://m51v5.com";
const CONTACT: &str = "https://m51v5.com/contact";
const TELEGRAM: &str = "https://t.me/m51v5";
const HANDLE: &str = "@m51v5";
const AUTHOR: &str = "Mustafa Jassem";

const ICON_FILE: &[u8] = include_bytes!("../../../assets/windows/app.ico");
const ICON_SIZE: f32 = 88.0;
const TAGLINE_WIDTH: f32 = 460.0;
const ROW_HEIGHT: f32 = 36.0;
/// Every card is as tall as the longest one.
const CARD_ROWS: f32 = 4.0;
const COPIED_FOR: Duration = Duration::from_secs(2);

#[cfg(test)]
impl AboutState {
    pub fn copied(&self) -> bool {
        self.copied_at.is_some()
    }
}

fn card_height(ui: &Ui) -> f32 {
    CARD_ROWS * ROW_HEIGHT + (CARD_ROWS - 1.0) * ui.spacing().item_spacing.y
}

/// The icon as a texture, made when the page first opens; when the version was last copied.
#[derive(Default)]
pub struct AboutState {
    icon: Option<TextureHandle>,
    copied_at: Option<Instant>,
}

impl AppUi {
    pub(super) fn about(&mut self, ui: &mut Ui, host: &HostView) {
        let icon = self
            .about
            .icon
            .get_or_insert_with(|| load_icon(ui.ctx()))
            .clone();
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_space(10.0);
            ui.add(Image::new(&icon).fit_to_exact_size(vec2(ICON_SIZE, ICON_SIZE)));
            ui.label(bold("Overlay Input").size(22.0).color(TEXT));
            self.version_chip(ui, host.version);
            ui.allocate_ui(vec2(TAGLINE_WIDTH, 0.0), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add(
                        egui::Label::new(muted(
                            "Shows your keyboard, mouse and gamepad input on top of any app or game.",
                        ))
                        .wrap(),
                    );
                });
            });
            ui.add_space(22.0);
        });

        ui.spacing_mut().item_spacing.x = 14.0;
        ui.columns(3, |columns| {
            card(&mut columns[0], "Project", |ui| {
                ui.set_min_height(card_height(ui));
                link_row(
                    ui,
                    Icon::Star,
                    "What's new",
                    None,
                    &format!("{REPOSITORY}/releases"),
                );
                link_row(ui, Icon::Code, "Source code", None, REPOSITORY);
                link_row(
                    ui,
                    Icon::Shield,
                    "Privacy",
                    None,
                    &format!("{REPOSITORY}/blob/main/SECURITY.md"),
                );
                link_row(
                    ui,
                    Icon::Doc,
                    "License",
                    Some("MIT"),
                    &format!("{REPOSITORY}/blob/main/LICENSE"),
                );
            });
            card(&mut columns[1], "Help", |ui| {
                ui.set_min_height(card_height(ui));
                link_row(
                    ui,
                    Icon::Bug,
                    "Report a problem",
                    None,
                    &report_link(host.version),
                );
                if row(
                    ui,
                    Icon::Folder,
                    "Open logs folder",
                    None,
                    "Log files are here if you report a problem",
                ) {
                    self.commands.push(Command::OpenLogsFolder);
                }
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.add(
                        egui::Label::new(
                            muted("Attach the latest log file when you report a problem.").small(),
                        )
                        .wrap(),
                    );
                });
            });
            card(&mut columns[2], "Made by", |ui| {
                ui.set_min_height(card_height(ui));
                link_row(ui, Icon::User, AUTHOR, Some(HANDLE), WEBSITE);
                link_row(ui, Icon::Send, "Telegram", Some(HANDLE), TELEGRAM);
                link_row(ui, Icon::Globe, "Other platforms", None, CONTACT);
            });
        });
        ui.add_space(18.0);
        ui.vertical_centered(|ui| {
            ui.label(muted(format!("© 2026 {HANDLE}. MIT License.")).small());
        });
        ui.add_space(8.0);
    }

    /// "Version x.y.z" with a button that copies it, for bug reports.
    fn version_chip(&mut self, ui: &mut Ui, version: &str) {
        let copied = self
            .about
            .copied_at
            .is_some_and(|t| t.elapsed() < COPIED_FOR);
        // Drawn by hand so it stays as wide as its text inside a centered column.
        let font = FontId::proportional(12.0);
        let layout = |text: &str| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font.clone(), TEXT)
        };
        let text = layout(&format!("Version {version}"));
        let button = layout(if copied { "✔ Copied" } else { "Copy" });
        // Room for the copy icon before "Copy", or the check mark in "✔ Copied".
        let button_size = vec2(layout("✔ Copied").size().x + 16.0, 20.0);
        let (rect, _) = ui.allocate_exact_size(
            vec2(10.0 + text.size().x + 8.0 + button_size.x + 3.0, 26.0),
            Sense::hover(),
        );
        let painter = ui.painter();
        painter.rect(
            rect,
            13,
            PANEL_2,
            Stroke::new(1.0, BORDER),
            egui::StrokeKind::Inside,
        );
        painter.galley(
            egui::pos2(rect.left() + 10.0, rect.center().y - text.size().y / 2.0),
            text,
            TEXT,
        );
        let button_rect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - 3.0 - button_size.x, rect.top() + 3.0),
            button_size,
        );
        let response = ui
            .interact(
                button_rect,
                ui.make_persistent_id("copy-version"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Copy the version, for a bug report");
        let fill = if response.hovered() {
            CHIP_BUTTON_HOVER
        } else {
            CHIP_BUTTON
        };
        ui.painter().rect_filled(button_rect, 10, fill);
        if copied {
            ui.painter()
                .galley(button_rect.center() - button.size() / 2.0, button, TEXT);
        } else {
            let icon = 13.0;
            let width = icon + 4.0 + button.size().x;
            let left = button_rect.center().x - width / 2.0;
            icons::paint(
                ui.painter(),
                egui::Rect::from_center_size(
                    egui::pos2(left + icon / 2.0, button_rect.center().y),
                    vec2(icon, icon),
                ),
                Icon::Copy,
                TEXT,
            );
            ui.painter().galley(
                egui::pos2(
                    left + icon + 4.0,
                    button_rect.center().y - button.size().y / 2.0,
                ),
                button,
                TEXT,
            );
        }
        if response.clicked() {
            ui.ctx().copy_text(format!("Overlay Input {version}"));
            self.about.copied_at = Some(Instant::now());
        }
        if copied {
            ui.ctx().request_repaint_after(COPIED_FOR);
        }
    }
}

/// The bug form with the version already filled in.
fn report_link(version: &str) -> String {
    format!("{REPOSITORY}/issues/new?template=bug_report.yml&version={version}")
}

fn link_row(ui: &mut Ui, icon: Icon, label: &str, value: Option<&str>, url: &str) {
    if row(ui, icon, label, value, url) {
        ui.ctx().open_url(OpenUrl::new_tab(url));
    }
}

/// A full-width clickable row; true when clicked. `hint` shows on hover.
fn row(ui: &mut Ui, icon: Icon, label: &str, value: Option<&str>, hint: &str) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 6, PANEL_2);
    }
    let font = FontId::proportional(14.0);
    let left = rect.left_center() + vec2(8.0, 0.0);
    let right = rect.right_center() - vec2(10.0, 0.0);
    let painter = ui.painter();
    icons::paint(
        painter,
        egui::Rect::from_min_size(left - vec2(0.0, 8.0), vec2(16.0, 16.0)),
        icon,
        MUTED,
    );
    painter.text(
        left + vec2(26.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        font.clone(),
        TEXT,
    );
    painter.text(right, Align2::RIGHT_CENTER, "›", font.clone(), MUTED);
    if let Some(value) = value {
        painter.text(
            right - vec2(18.0, 0.0),
            Align2::RIGHT_CENTER,
            value,
            font,
            BLUE,
        );
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(hint)
        .clicked()
}

fn load_icon(ctx: &egui::Context) -> TextureHandle {
    let image = png_in_ico(ICON_FILE)
        .and_then(|png| eframe::icon_data::from_png_bytes(png).ok())
        .map(|icon| {
            let size = [icon.width as usize, icon.height as usize];
            ColorImage::from_rgba_unmultiplied(size, &icon.rgba)
        })
        // Without it the page still works.
        .unwrap_or_else(|| ColorImage::filled([1, 1], Color32::TRANSPARENT));
    ctx.load_texture("app-icon", image, TextureOptions::LINEAR)
}

/// The PNG stored inside an `.ico` file, if it has one.
fn png_in_ico(file: &[u8]) -> Option<&[u8]> {
    const SIGNATURE: &[u8] = b"\x89PNG";
    let count = u16::from_le_bytes([*file.get(4)?, *file.get(5)?]) as usize;
    (0..count).find_map(|i| {
        let entry = file.get(6 + i * 16..6 + (i + 1) * 16)?;
        let size = u32::from_le_bytes(entry[8..12].try_into().ok()?) as usize;
        let offset = u32::from_le_bytes(entry[12..16].try_into().ok()?) as usize;
        file.get(offset..offset + size)
            .filter(|data| data.starts_with(SIGNATURE))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_icon_decodes() {
        let icon = eframe::icon_data::from_png_bytes(png_in_ico(ICON_FILE).unwrap()).unwrap();
        assert_eq!((icon.width, icon.height), (256, 256));
    }

    #[test]
    fn a_broken_ico_has_no_png() {
        assert!(png_in_ico(b"").is_none());
        assert!(png_in_ico(&[0, 0, 1, 0, 9, 0]).is_none(), "entries cut off");
    }

    #[test]
    fn the_report_link_carries_the_version() {
        let link = report_link("1.2.3");
        assert!(
            link.ends_with("/issues/new?template=bug_report.yml&version=1.2.3"),
            "{link}"
        );
    }
}
