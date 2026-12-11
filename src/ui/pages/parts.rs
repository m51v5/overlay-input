//! Editor for per-key and per-button colors: one row per part, each color set or left to the theme.

use egui::{RichText, Ui};
use serde_json::{Map, Value};

use super::fields::{rgb_of, rgb_value};
use super::muted;

/// A color a part can set: option key, label, and the theme's value shown while unset.
pub struct Slot {
    pub key: &'static str,
    pub label: &'static str,
    pub theme: [u8; 3],
}

/// Edits `parts` (`{ name: { pressed: [r, g, b], ... } }`); `names` are `(name, label)` in display order.
/// True when changed.
pub fn editor(
    ui: &mut Ui,
    id: egui::Id,
    names: &[(String, String)],
    slots: &[Slot],
    parts: &mut Map<String, Value>,
) -> bool {
    let mut changed = false;
    let label_of = |name: &str| {
        names
            .iter()
            .find(|(n, _)| n == name)
            .map_or(name.to_owned(), |(_, l)| l.clone())
    };
    let order = |name: &str| {
        names
            .iter()
            .position(|(n, _)| n == name)
            .unwrap_or(usize::MAX)
    };
    let mut set: Vec<String> = parts.keys().cloned().collect();
    set.sort_by_key(|n| order(n));

    for name in &set {
        ui.horizontal_wrapped(|ui| {
            ui.add_sized(
                [72.0, 20.0],
                egui::Label::new(RichText::new(label_of(name)).strong()),
            )
            .on_hover_text(name);
            let Some(Value::Object(entry)) = parts.get_mut(name) else {
                return;
            };
            for slot in slots {
                ui.label(muted(slot.label));
                match entry.get(slot.key).filter(|v| !v.is_null()) {
                    Some(value) => {
                        let mut rgb = rgb_of(value);
                        if ui.color_edit_button_srgb(&mut rgb).changed() {
                            entry.insert(slot.key.to_owned(), rgb_value(rgb));
                            changed = true;
                        }
                        if ui
                            .small_button("↺")
                            .on_hover_text("Back to the theme's color")
                            .clicked()
                        {
                            entry.remove(slot.key);
                            changed = true;
                        }
                    }
                    None => {
                        if ui
                            .small_button("theme")
                            .on_hover_text("Uses the theme's color; click to pick one")
                            .clicked()
                        {
                            entry.insert(slot.key.to_owned(), rgb_value(slot.theme));
                            changed = true;
                        }
                    }
                }
                ui.add_space(6.0);
            }
            if ui.small_button("✕").on_hover_text("Remove").clicked() {
                parts.remove(name);
                changed = true;
            }
        });
    }

    let free: Vec<&(String, String)> = names
        .iter()
        .filter(|(n, _)| !parts.contains_key(n))
        .collect();
    if !free.is_empty() {
        egui::ComboBox::from_id_salt(id.with("add"))
            .selected_text(if set.is_empty() {
                "Pick one…"
            } else {
                "Add another…"
            })
            .height(320.0)
            .show_ui(ui, |ui| {
                for (name, label) in free {
                    let text = if label == name {
                        label.clone()
                    } else {
                        format!("{label}  ·  {name}")
                    };
                    if ui.selectable_label(false, text).clicked() {
                        parts.insert(name.clone(), Value::Object(Map::new()));
                        changed = true;
                    }
                }
            });
    }
    changed
}
