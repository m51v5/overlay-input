//! Inspector: the selection, edited on the right. Nothing selected: placement. A row or column:
//! direction, align, add inside. A widget: tabs Look (themes, main colors, more), Keys or Buttons, Setup.

use egui::epaint::StrokeKind;
use egui::{Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, Ui, vec2};
use serde_json::{Value, json};

use super::layout::{Action, LayoutState, add_menu};
use super::{BLUE, BORDER, DANGER, PANEL_2, fields, muted, placement};
use crate::ui::host::HostView;
use crate::ui::schema::{FieldSpec, Forms, humanize};
use crate::ui::tree::{self, Kind};
use crate::widgets::look;

const THEMES: [&str; 7] = [
    "classic",
    "square",
    "mono",
    "neon",
    "sunset",
    "solid-keys",
    "pill",
];

/// Color and shape options; `theme` is shown as cards, not in the form.
const LOOK: [&str; 22] = [
    "outline_color",
    "label_color",
    "fill_color",
    "fill_opacity",
    "pressed_color",
    "pressed_label_color",
    "release_color",
    "release_fade_ms",
    "glow",
    "glow_color",
    "glow_blur",
    "glow_spread",
    "outline_shadow",
    "shadow_color",
    "outline_scale",
    "corner_radius",
    "outline_width",
    "key_gap",
    "press_effect",
    "font",
    "font_size",
    "font_weight",
];
/// Shown up front on the Look tab; the rest of `LOOK` folds under More.
const ESSENTIAL: [&str; 7] = [
    "pressed_color",
    "outline_color",
    "label_color",
    "fill_color",
    "fill_opacity",
    "outline_shadow",
    "shadow_color",
];
/// The Keys tab (keyboard) and the Buttons tab (mouse, gamepad).
const PARTS: [&str; 7] = [
    "preset",
    "hidden_keys",
    "hide_mode",
    "keep_stagger",
    "row_fill",
    "key_colors",
    "button_colors",
];

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Look,
    Parts,
    Setup,
}

#[derive(Default)]
pub struct InspectorState {
    tab: Tab,
}

impl InspectorState {
    #[cfg(test)]
    pub fn set_tab(&mut self, i: usize) {
        self.tab = [Tab::Look, Tab::Parts, Tab::Setup][i % 3];
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        profile: &mut Value,
        layout: &mut LayoutState,
        forms: &Forms,
        host: &HostView,
    ) {
        ui.spacing_mut().slider_width = 120.0;
        ui.set_max_width(ui.available_width());
        let selected = layout.selected().map(<[usize]>::to_vec);
        let node = selected
            .as_deref()
            .and_then(|p| profile.get("layout").and_then(|r| tree::get(r, p)));
        let kind = node.and_then(tree::kind);
        let mut actions = Vec::new();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match (selected, kind) {
                (Some(path), Some(Kind::Widget)) => {
                    self.widget(ui, profile, &path, forms, &mut actions);
                }
                (Some(path), Some(kind)) => {
                    container(ui, profile, &path, kind, forms, &mut actions)
                }
                _ => {
                    ui.label(RichText::new("Placement").strong().size(16.0));
                    ui.label(muted(
                        "Nothing selected: where and how big the whole overlay is.",
                    ));
                    ui.add_space(6.0);
                    placement::show(ui, profile, forms, host);
                }
            });
        for action in actions {
            layout.apply(profile, action);
        }
    }

    fn widget(
        &mut self,
        ui: &mut Ui,
        profile: &mut Value,
        path: &[usize],
        forms: &Forms,
        actions: &mut Vec<Action>,
    ) {
        let Some(node) = profile
            .get_mut("layout")
            .and_then(|r| tree::get_mut(r, path))
        else {
            return;
        };
        let name = node["widget"].as_str().unwrap_or_default().to_owned();
        let set = node.as_object().map_or(0, |m| m.len().saturating_sub(1));
        ui.horizontal(|ui| {
            ui.label(RichText::new(humanize(&name)).strong().size(16.0));
            ui.label(muted(if set == 0 {
                "defaults".to_owned()
            } else {
                format!("{set} option{} set", if set == 1 { "" } else { "s" })
            }));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                move_tools(ui, path, actions);
            });
        });

        let Some(specs) = forms.widget(&name) else {
            ui.label(RichText::new(format!("Unknown widget \"{name}\".")).color(DANGER));
            return;
        };
        let has = |keys: &[&str]| specs.iter().any(|s| keys.contains(&s.key.as_str()));
        let mut tabs = Vec::new();
        if has(&LOOK) {
            tabs.push((Tab::Look, "Look"));
        }
        if has(&PARTS) {
            tabs.push((
                Tab::Parts,
                if name == "keyboard" {
                    "Keys"
                } else {
                    "Buttons"
                },
            ));
        }
        let setup: Vec<FieldSpec> = specs
            .iter()
            .filter(|s| {
                s.key != "theme"
                    && !LOOK.contains(&s.key.as_str())
                    && !PARTS.contains(&s.key.as_str())
            })
            .cloned()
            .collect();
        if !setup.is_empty() {
            tabs.push((Tab::Setup, "Setup"));
        }
        if !tabs.iter().any(|(t, _)| *t == self.tab) {
            self.tab = tabs.first().map_or(Tab::Setup, |(t, _)| *t);
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for (tab, label) in &tabs {
                ui.selectable_value(&mut self.tab, *tab, *label);
            }
        });
        ui.separator();

        let Some(map) = node.as_object_mut() else {
            return;
        };
        let theme = map.get("theme").cloned();
        let fallback = |key: &str| look::theme_value(&name, theme.as_ref(), key);
        let pick = |keys: &[&str]| -> Vec<FieldSpec> {
            keys.iter()
                .filter_map(|k| specs.iter().find(|s| s.key == *k))
                .cloned()
                .collect()
        };
        match self.tab {
            Tab::Look => {
                theme_cards(ui, &name, map);
                ui.add_space(8.0);
                ui.label(RichText::new("Colors").strong());
                fields::form(ui, ("look", path), &pick(&ESSENTIAL), map, fallback);
                let more: Vec<FieldSpec> = LOOK
                    .iter()
                    .filter(|k| !ESSENTIAL.contains(k))
                    .filter_map(|k| specs.iter().find(|s| s.key == *k))
                    .cloned()
                    .collect();
                if !more.is_empty() {
                    ui.add_space(6.0);
                    let label = if name == "keyboard" {
                        "More: fade, glow, shape, font"
                    } else {
                        "More: fade, glow, line width"
                    };
                    egui::CollapsingHeader::new(label)
                        .id_salt(("more", path))
                        .show(ui, |ui| {
                            fields::form(ui, ("more", path), &more, map, fallback);
                        });
                }
            }
            Tab::Parts => {
                fields::form(ui, ("parts", path), &pick(&PARTS), map, fallback);
            }
            Tab::Setup => {
                fields::form(ui, ("setup", path), &setup, map, fallback);
            }
        }
    }
}

/// Theme cards with a small swatch each; edits stay when the theme changes.
fn theme_cards(ui: &mut Ui, widget: &str, map: &mut serde_json::Map<String, Value>) {
    let current = map
        .get("theme")
        .and_then(Value::as_str)
        .unwrap_or("classic")
        .to_owned();
    let edits = map.keys().filter(|k| LOOK.contains(&k.as_str())).count();
    ui.horizontal(|ui| {
        ui.label(RichText::new("Theme").strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if edits > 0 {
                if ui
                    .small_button(format!(
                        "Reset {edits} edit{}",
                        if edits == 1 { "" } else { "s" }
                    ))
                    .on_hover_text("Back to the theme's colors and shape")
                    .clicked()
                {
                    map.retain(|k, _| !LOOK.contains(&k.as_str()));
                }
            } else {
                ui.label(muted("no edits").small());
            }
        });
    });
    let gap = ui.spacing().item_spacing.x;
    let width = ((ui.available_width() - 3.0 * gap) / 4.0 - 4.0).max(56.0);
    let mut chosen = None;
    for row in THEMES.chunks(4) {
        ui.horizontal(|ui| {
            for theme in row {
                if theme_card(ui, widget, theme, *theme == current, width) {
                    chosen = Some(*theme);
                }
            }
        });
    }
    if let Some(theme) = chosen {
        if theme == "classic" {
            map.remove("theme");
        } else {
            map.insert("theme".into(), json!(theme));
        }
    }
    ui.label(muted("Edits stay when you switch themes; an “edited” tag marks them.").small());
}

/// One theme card; true when clicked.
fn theme_card(ui: &mut Ui, widget: &str, theme: &str, on: bool, width: f32) -> bool {
    let value = |key: &str| look::theme_value(widget, Some(&json!(theme)), key);
    let color = |key: &str| {
        let v = value(key).unwrap_or(Value::Null);
        let c = [0, 1, 2].map(|i| v[i].as_u64().unwrap_or(255) as u8);
        Color32::from_rgb(c[0], c[1], c[2])
    };
    let (outline, pressed, label) = (
        color("outline_color"),
        color("pressed_color"),
        color("label_color"),
    );
    let fill_opacity = value("fill_opacity")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let fill = color("fill_color").gamma_multiply(fill_opacity as f32);
    let radius = value("corner_radius")
        .and_then(|v| v.as_f64())
        .unwrap_or(10.0);
    let response = Frame::new()
        .fill(PANEL_2)
        .stroke(Stroke::new(
            if on { 1.5 } else { 1.0 },
            if on { BLUE } else { BORDER },
        ))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(4, 6))
        .show(ui, |ui| {
            ui.set_width(width - 11.0);
            ui.vertical_centered(|ui| {
                let (swatch, _) = ui.allocate_exact_size(vec2(54.0, 16.0), Sense::hover());
                let r = CornerRadius::same((radius / 3.0).min(7.0) as u8);
                for (i, key_fill) in [fill, pressed, fill].into_iter().enumerate() {
                    let rect = egui::Rect::from_min_size(
                        swatch.min + vec2(i as f32 * 19.0, 0.0),
                        vec2(16.0, 16.0),
                    );
                    ui.painter().rect_filled(rect, r, key_fill);
                    let stroke = if i == 1 { pressed } else { outline };
                    ui.painter()
                        .rect_stroke(rect, r, Stroke::new(1.5, stroke), StrokeKind::Inside);
                    if i != 1 {
                        ui.painter().circle_filled(rect.center(), 2.0, label);
                    }
                }
                ui.label(RichText::new(theme).small().color(if on {
                    Color32::WHITE
                } else {
                    super::MUTED
                }));
            });
        })
        .response
        .interact(Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.clicked() && !on
}

/// Row or column: direction, align, add inside, move and remove.
fn container(
    ui: &mut Ui,
    profile: &Value,
    path: &[usize],
    kind: Kind,
    forms: &Forms,
    actions: &mut Vec<Action>,
) {
    let node = profile.get("layout").and_then(|r| tree::get(r, path));
    let count = node.and_then(tree::children).map_or(0, Vec::len);
    let align = node
        .and_then(|n| n["align"].as_str())
        .unwrap_or("start")
        .to_owned();
    ui.horizontal(|ui| {
        let title = if kind == Kind::Row {
            "⇢ Row"
        } else {
            "⇣ Column"
        };
        ui.label(RichText::new(title).strong().size(16.0));
        ui.label(muted(format!(
            "{count} item{}",
            if count == 1 { "" } else { "s" }
        )));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            move_tools(ui, path, actions);
        });
    });
    ui.add_space(8.0);
    egui::Grid::new(("container", path))
        .num_columns(2)
        .spacing([12.0, 10.0])
        .show(ui, |ui| {
            ui.label(muted("Direction"));
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(kind == Kind::Row, "Side by side")
                    .clicked()
                    && kind != Kind::Row
                {
                    actions.push(Action::SetKind(path.to_vec(), Kind::Row));
                }
                if ui
                    .selectable_label(kind == Kind::Column, "Stacked")
                    .clicked()
                    && kind != Kind::Column
                {
                    actions.push(Action::SetKind(path.to_vec(), Kind::Column));
                }
            });
            ui.end_row();
            ui.label(muted("Align"));
            ui.horizontal(|ui| {
                // Cross axis: a row aligns heights, a column aligns widths.
                let labels = if kind == Kind::Row {
                    ["Top", "Middle", "Bottom"]
                } else {
                    ["Left", "Center", "Right"]
                };
                for (value, label) in ["start", "center", "end"].into_iter().zip(labels) {
                    if ui.selectable_label(align == value, label).clicked() {
                        actions.push(Action::SetAlign(
                            path.to_vec(),
                            (value != "start").then_some(value),
                        ));
                    }
                }
            });
            ui.end_row();
        });
    ui.add_space(8.0);
    ui.menu_button("Add inside…", |ui| {
        if let Some(a) = add_menu(ui, forms) {
            actions.push(a);
        }
    });
}

/// Move up / down / remove; the root has none.
fn move_tools(ui: &mut Ui, path: &[usize], actions: &mut Vec<Action>) {
    if path.is_empty() {
        return;
    }
    if ui
        .small_button(RichText::new("✕").color(DANGER))
        .on_hover_text("Remove")
        .clicked()
    {
        actions.push(Action::Remove(path.to_vec()));
    }
    if ui.small_button("↓").on_hover_text("Move down").clicked() {
        actions.push(Action::Shift(path.to_vec(), 1));
    }
    if ui.small_button("↑").on_hover_text("Move up").clicked() {
        actions.push(Action::Shift(path.to_vec(), -1));
    }
}
