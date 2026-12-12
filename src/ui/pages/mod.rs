//! App window contents: `AppUi`, the tabs and status chip on top, and what ties the pages together.

mod about;
mod fields;
mod gallery;
mod gradient;
mod home;
mod icons;
mod inspector;
mod keys;
mod layout;
mod parts;
mod placement;
mod profiles;
mod settings;
mod stage;
mod switcher;
#[cfg(test)]
mod tests;
mod theme;

use std::time::Instant;

use egui::{Align, Frame, Id, Layout, Margin, RichText, Ui};
use serde_json::Value;

use super::host::{Command, HostView, Outcome, Reply};
use super::schema::Forms;
use super::thumbs::Thumbs;
use crate::settings::Display;
use profiles::{Naming, NamingMode};
pub use theme::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Home,
    Profiles,
    Settings,
    About,
}

enum Confirm {
    /// Unsaved changes; then do this (after a save or a discard).
    Discard(Then),
    Delete(String),
    /// The window's close button with unsaved changes.
    Close,
}

enum Then {
    Open(String),
    Name(NamingMode),
    Gallery,
}

pub struct AppUi {
    page: Page,
    /// A setting the overlay or Windows refused; shown on Home and Settings.
    page_error: Option<String>,
    forms: Forms,
    started: bool,
    selected: Option<String>,
    /// Working copy being edited.
    profile: Option<Value>,
    /// Last saved (or opened) version, to tell unsaved changes.
    saved: Value,
    error: Option<String>,
    notice: Option<String>,
    naming: Option<Naming>,
    confirm: Option<Confirm>,
    /// What to do once the save the unsaved-changes question asked for succeeds.
    after_save: Option<Then>,
    /// Profiles shows the gallery, not the editor.
    gallery: bool,
    gallery_query: String,
    gallery_by_name: bool,
    switcher: switcher::SwitcherState,
    thumbs: Thumbs,
    /// Show unsaved changes on the real overlay.
    on_screen: bool,
    /// Last sent on-screen preview (`None` = the saved profile is shown).
    previewed: Option<Value>,
    preview_error: Option<String>,
    /// Profile as of the last frame, and when it last changed.
    last_seen: Option<Value>,
    edited_at: Instant,
    layout: layout::LayoutState,
    inspector: inspector::InspectorState,
    stage: stage::StageState,
    hotkey: settings::HotkeyState,
    background: settings::BackgroundState,
    about: about::AboutState,
    commands: Vec<Command>,
    /// Close after the pending save succeeds.
    close_after_save: bool,
    close: bool,
    /// Closing quits the whole app, not just this window.
    quit: bool,
}

impl AppUi {
    pub fn new() -> Self {
        Self {
            page: Page::Home,
            page_error: None,
            forms: Forms::build(),
            started: false,
            selected: None,
            profile: None,
            saved: Value::Null,
            error: None,
            notice: None,
            naming: None,
            confirm: None,
            after_save: None,
            gallery: true,
            gallery_query: String::new(),
            gallery_by_name: false,
            switcher: switcher::SwitcherState::default(),
            thumbs: Thumbs::default(),
            on_screen: true,
            previewed: None,
            preview_error: None,
            last_seen: None,
            edited_at: Instant::now(),
            layout: layout::LayoutState::default(),
            inspector: inspector::InspectorState::default(),
            stage: stage::StageState::default(),
            hotkey: settings::HotkeyState::default(),
            background: settings::BackgroundState::default(),
            about: about::AboutState::default(),
            commands: Vec::new(),
            close_after_save: false,
            close: false,
            quit: false,
        }
    }

    fn dirty(&self) -> bool {
        self.profile.as_ref().is_some_and(|p| *p != self.saved)
    }

    /// The window's close button: true to close now; with unsaved changes, asks first.
    pub fn request_close(&mut self) -> bool {
        if self.dirty() {
            self.confirm = Some(Confirm::Close);
            false
        } else {
            true
        }
    }

    /// Quit Overlay Input; with unsaved changes, asks first.
    pub fn request_quit(&mut self) {
        self.quit = true;
        if self.request_close() {
            self.close = true;
        }
    }

    pub fn quitting(&self) -> bool {
        self.quit
    }

    /// True once the user chose to close (after a save or discard).
    pub fn take_close(&mut self) -> bool {
        std::mem::take(&mut self.close)
    }

    pub fn take_commands(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.commands)
    }

    pub fn show(&mut self, ui: &mut Ui, host: &HostView) {
        if !self.started {
            self.started = true;
            // The profile on the overlay loads in the background, ready for Edit.
            if let Some(name) = host.active.clone() {
                self.load(name);
            }
        }
        self.track_edits();

        self.top_bar(ui, host);
        match self.page {
            Page::Profiles => self.profiles_page(ui, host),
            page => {
                egui::CentralPanel::default()
                    .frame(Frame::new().fill(BG).inner_margin(Margin::same(20)))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let error = |ui: &mut Ui, error: &Option<String>| {
                                    if let Some(error) = error {
                                        ui.label(RichText::new(format!("● {error}")).color(DANGER));
                                        ui.add_space(8.0);
                                    }
                                };
                                match page {
                                    Page::Home => centered(ui, 960.0, |ui| {
                                        error(ui, &self.page_error);
                                        self.home(ui, host);
                                    }),
                                    Page::Settings => centered(ui, 820.0, |ui| {
                                        error(ui, &self.page_error);
                                        self.settings(ui, host);
                                    }),
                                    _ => centered(ui, 960.0, |ui| {
                                        error(ui, &self.page_error);
                                        self.about(ui, host);
                                    }),
                                }
                            });
                    });
            }
        }

        self.name_dialog(ui.ctx(), host);
        self.dialogs(ui.ctx());
        self.shortcuts(ui.ctx());
        self.sync_preview(ui.ctx());
        self.thumbs.end_frame(ui.ctx());
    }

    /// Tabs across the top, the status chip on the right.
    fn top_bar(&mut self, ui: &mut Ui, host: &HostView) {
        egui::Panel::top("tabs")
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(14, 0)),
            )
            .exact_size(44.0)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.label(RichText::new("Overlay Input").size(16.0).strong());
                    ui.add_space(14.0);
                    let dirty = self.dirty();
                    for (page, label) in [
                        (Page::Home, "Home"),
                        (
                            Page::Profiles,
                            if dirty { "Profiles ●" } else { "Profiles" },
                        ),
                        (Page::Settings, "Settings"),
                        (Page::About, "About"),
                    ] {
                        let on = self.page == page;
                        let text = RichText::new(label).size(15.0);
                        let tab = ui.add(egui::Button::selectable(
                            on,
                            if on { text.strong() } else { text.color(MUTED) },
                        ));
                        if tab.clicked() {
                            self.page_error = None;
                            if page == Page::Profiles {
                                // The Profiles tab opens on the gallery.
                                self.go_to_gallery();
                            } else {
                                self.page = page;
                            }
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.status_chip(ui, host);
                    });
                });
            });
    }

    /// Mode, profile and hotkey; click to switch the mode.
    fn status_chip(&mut self, ui: &mut Ui, host: &HostView) {
        let (mode, led) = match host.display {
            Display::Screen => ("On screen", GREEN_LIGHT),
            Display::Window => ("In a window", GREEN_LIGHT),
            Display::Hidden => ("Hidden", MUTED),
        };
        let led = if host.previewing { BLUE } else { led };
        let mut text = mode.to_string();
        if host.display != Display::Hidden {
            text.push_str(&format!(
                " · {}",
                host.active.as_deref().unwrap_or("built-in")
            ));
        }
        if !host.hotkey.is_empty() {
            text.push_str(&format!("   {}", host.hotkey));
        }
        let chip = ui
            .add(
                egui::Button::new(egui::text::LayoutJob::simple_singleline(
                    format!("● {text}"),
                    egui::FontId::proportional(13.0),
                    TEXT,
                ))
                .corner_radius(14)
                .fill(PANEL_2),
            )
            .on_hover_text("Where the overlay shows; click to change");
        // The dot carries the state color.
        ui.painter()
            .circle_filled(chip.rect.left_center() + egui::vec2(12.5, 0.5), 4.5, led);
        egui::Popup::from_toggle_button_response(&chip)
            .id(Id::unique("status"))
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(300.0)
            .show(|ui| {
                ui.label(RichText::new(mode).strong());
                ui.horizontal(|ui| {
                    for (display, label) in [
                        (Display::Screen, "Screen"),
                        (Display::Window, "Window"),
                        (Display::Hidden, "Hidden"),
                    ] {
                        if ui
                            .selectable_label(host.display == display, label)
                            .clicked()
                            && host.display != display
                        {
                            self.commands.push(Command::SetDisplay(display));
                        }
                    }
                });
                ui.label(muted(match host.display {
                    Display::Screen => "Over everything, and click-through.",
                    Display::Window => "On a solid color, to capture in OBS.",
                    Display::Hidden => "Nothing shows; input isn't read.",
                }));
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "Showing {}",
                        host.active.as_deref().unwrap_or("the built-in default")
                    ));
                    if let Some(active) = host.active.clone()
                        && ui.button("Edit").clicked()
                    {
                        self.open(active);
                        ui.close();
                    }
                });
                if !host.hotkey.is_empty() {
                    ui.label(muted(format!("{} shows or hides it.", host.hotkey)));
                }
            });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(confirm) = &self.confirm else {
            return;
        };
        let name = self.selected.as_deref().unwrap_or_default();
        let (title, text, yes, alt) = match confirm {
            Confirm::Discard(then) => (
                "Unsaved changes",
                format!("\"{name}\" has unsaved changes."),
                "Discard",
                Some(match then {
                    Then::Open(_) => "Save and open",
                    Then::Gallery => "Save and go",
                    Then::Name(_) => "Save and continue",
                }),
            ),
            Confirm::Delete(name) => (
                "Delete profile",
                format!("Delete \"{name}\"? This removes {name}.toml from the profiles folder."),
                "Delete",
                None,
            ),
            Confirm::Close => (
                "Unsaved changes",
                format!("\"{name}\" has unsaved changes."),
                "Discard and close",
                Some("Save and close"),
            ),
        };
        let mut choice = None;
        let modal = egui::Modal::new(Id::unique("confirm")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(title).strong().size(16.0));
            ui.add_space(6.0);
            ui.label(text);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if let Some(alt) = alt
                    && ui.button(RichText::new(alt).strong()).clicked()
                {
                    choice = Some(2);
                }
                let danger = egui::Button::new(RichText::new(yes).color(DANGER));
                if ui.add(danger).clicked() {
                    choice = Some(1);
                }
                if ui.button("Cancel").clicked() {
                    choice = Some(0);
                }
            });
        });
        if modal.should_close() && choice.is_none() {
            choice = Some(0);
        }
        let Some(choice) = choice else {
            return;
        };
        let confirm = self.confirm.take().expect("checked above");
        match (confirm, choice) {
            (Confirm::Close, 0) => self.quit = false,
            (_, 0) => {}
            (Confirm::Discard(then), 1) => {
                self.discard();
                self.then(then);
            }
            (Confirm::Discard(then), _) => {
                self.after_save = Some(then);
                self.save();
            }
            (Confirm::Delete(name), _) => self.commands.push(Command::Delete(name)),
            (Confirm::Close, 1) => {
                self.discard();
                self.close = true;
            }
            (Confirm::Close, _) => {
                self.close_after_save = true;
                self.save();
            }
        }
    }

    /// Applies what the overlay answered to `command`.
    pub fn on_result(&mut self, command: Command, outcome: Outcome, host_active: Option<&str>) {
        match (command, outcome) {
            (Command::Open(name), Ok(Reply::Profile(profile))) => {
                if self.selected.as_deref() == Some(name.as_str()) {
                    self.saved = profile.clone();
                    self.profile = Some(profile);
                    self.last_seen = self.profile.clone();
                }
            }
            (Command::Open(name), Err(e)) => {
                if self.selected.as_deref() == Some(name.as_str()) {
                    self.error = Some(e);
                }
            }
            (Command::Save { name, profile }, Ok(_)) => {
                self.saved = profile;
                self.previewed = None;
                self.notice = Some(if host_active == Some(name.as_str()) {
                    "Saved — the overlay updated.".into()
                } else {
                    "Saved.".into()
                });
                if std::mem::take(&mut self.close_after_save) {
                    self.close = true;
                }
                if let Some(then) = self.after_save.take() {
                    self.then(then);
                }
            }
            (Command::Save { .. }, Err(e)) => {
                self.error = Some(e);
                self.after_save = None;
                if std::mem::take(&mut self.close_after_save) {
                    self.quit = false;
                }
            }
            (Command::Preview(_), result) => {
                self.preview_error = result.err();
            }
            (Command::Render { .. }, result) => self.stage.on_result(result),
            (Command::Activate(name), Ok(_)) => {
                self.page_error = None;
                self.notice = Some(format!("\"{name}\" is now on the overlay."));
            }
            (Command::Activate(_), Err(e)) => {
                self.page_error = Some(e.clone());
                self.error = Some(e);
            }
            (Command::Create(to), result) => self.named(to, result, "Created"),
            (Command::Duplicate { to, .. }, result) => self.named(to, result, "Copied to"),
            (Command::Rename { to, .. }, result) => self.named(to, result, "Renamed to"),
            (Command::Delete(name), Ok(_)) => {
                self.profile = None;
                self.selected = None;
                self.gallery = true;
                self.notice = Some(format!("Deleted \"{name}\"."));
            }
            (Command::SetHotkey(spec), result) => self.hotkey.on_result(&spec, result),
            (
                Command::SetDisplay(_)
                | Command::SetWindowBackground(_)
                | Command::SetHideFromCapture(_)
                | Command::SetShowWindowAtStart(_)
                | Command::SetStartWithWindows(_)
                | Command::SetPinned { .. }
                | Command::OpenProfilesFolder
                | Command::OpenLogsFolder,
                result,
            ) => self.page_error = result.err(),
            (_, Err(e)) => self.error = Some(e),
            (_, Ok(_)) => {}
        }
    }
}
