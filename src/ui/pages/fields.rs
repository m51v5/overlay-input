//! One schema-driven option control per field; unset fields show their default.

use egui::{Grid, RichText, Ui};
use serde_json::{Map, Value};

use super::{gradient, keys, muted, parts};
use crate::ui::schema::{FieldKind, FieldSpec, tidy};

/// Width of the control column, so a form fits the inspector.
const CONTROL_WIDTH: f32 = 210.0;

/// Option controls in a label | control grid; the key picker, gradient bar and part colors get full-width rows.
/// `fallback` gives the value an unset option shows (what "auto" or a style means now).
pub fn form(
    ui: &mut Ui,
    id: impl egui::AsIdSalt,
    specs: &[FieldSpec],
    map: &mut Map<String, Value>,
    fallback: impl Fn(&str) -> Option<Value>,
) {
    let wide = |s: &FieldSpec| {
        matches!(
            s.kind,
            FieldKind::Keys | FieldKind::Gradient | FieldKind::Parts
        )
    };
    ui.push_id(id, |ui| {
        let mut rest = specs;
        let mut chunk = 0;
        while !rest.is_empty() {
            let split = rest.iter().position(wide).unwrap_or(rest.len());
            let (narrow, after) = rest.split_at(split);
            if !narrow.is_empty() {
                Grid::new(chunk)
                    .num_columns(2)
                    .spacing([16.0, 10.0])
                    .min_col_width(120.0)
                    .show(ui, |ui| {
                        for spec in narrow {
                            label(ui, spec, map);
                            ui.vertical(|ui| {
                                // Grid cells don't limit width: help text wraps at a set width.
                                ui.set_max_width(CONTROL_WIDTH);
                                control(ui, spec, map, fallback(&spec.key));
                                if let Some(help) = &spec.help {
                                    ui.add(egui::Label::new(muted(help.as_str()).small()).wrap());
                                }
                            });
                            ui.end_row();
                        }
                    });
                chunk += 1;
            }
            let Some((spec, after)) = after.split_first() else {
                break;
            };
            ui.add_space(8.0);
            label(ui, spec, map);
            if let Some(help) = &spec.help {
                ui.label(muted(help.as_str()).small());
            }
            if spec.kind == FieldKind::Parts {
                parts_control(ui, spec, map, &fallback);
            } else {
                control(ui, spec, map, None);
            }
            ui.add_space(8.0);
            rest = after;
        }
    });
}

/// Option name (help on hover); while it's set, an "edited" tag and a reset button.
fn label(ui: &mut Ui, spec: &FieldSpec, map: &mut Map<String, Value>) {
    let is_set = map.get(&spec.key).is_some_and(|v| !v.is_null());
    ui.horizontal(|ui| {
        let label = ui.label(if is_set {
            RichText::new(&spec.label)
        } else {
            RichText::new(&spec.label).color(super::MUTED)
        });
        if let Some(help) = &spec.help {
            label.on_hover_text(help);
        }
        if !is_set {
            return;
        }
        ui.label(RichText::new("edited").small().color(super::BLUE))
            .on_hover_text("Set in this profile: changing the theme keeps it");
        if (spec.default.is_some() || spec.optional)
            && ui
                .small_button("↺")
                .on_hover_text("Undo the edit: back to the default or the theme's value")
                .clicked()
        {
            map.remove(&spec.key);
        }
    });
}

fn control(ui: &mut Ui, spec: &FieldSpec, map: &mut Map<String, Value>, fallback: Option<Value>) {
    let key = spec.key.as_str();
    let set = map.get(key).filter(|v| !v.is_null()).cloned();
    let is_set = set.is_some();
    let current = set
        .or(fallback)
        .or_else(|| spec.default.clone().filter(|v| !v.is_null()))
        .unwrap_or(Value::Null);
    match spec.kind {
        FieldKind::Boolean => {
            let mut on = current.as_bool().unwrap_or(false);
            if ui.checkbox(&mut on, "").changed() {
                map.insert(key.to_owned(), on.into());
            }
        }
        FieldKind::Enum => {
            let value = current.as_str().unwrap_or_default().to_owned();
            let label = spec
                .options
                .iter()
                .find(|o| o.value == value)
                .map_or(value.clone(), |o| o.label.clone());
            egui::ComboBox::from_id_salt(ui.scope_id().with(key))
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for option in &spec.options {
                        let r = ui.selectable_label(option.value == value, &option.label);
                        let r = match &option.help {
                            Some(help) => r.on_hover_text(help),
                            None => r,
                        };
                        if r.clicked() {
                            map.insert(key.to_owned(), option.value.clone().into());
                        }
                    }
                });
        }
        FieldKind::Color => {
            let mut rgb = rgb_of(&current);
            ui.horizontal(|ui| {
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    map.insert(key.to_owned(), rgb_value(rgb));
                }
                ui.label(muted(format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])).monospace());
            });
        }
        FieldKind::Pair => {
            let mut pair = [0, 1].map(|i| current[i].as_f64().unwrap_or(0.0));
            let mut changed = false;
            ui.horizontal(|ui| {
                for v in &mut pair {
                    changed |= ui
                        .add(egui::DragValue::new(v).speed(0.5).max_decimals(2))
                        .changed();
                }
            });
            if changed {
                map.insert(key.to_owned(), Value::Array(pair.map(number).to_vec()));
            }
        }
        FieldKind::Number | FieldKind::Integer => number_control(ui, spec, map, &current, is_set),
        FieldKind::String => {
            let mut text = current.as_str().unwrap_or_default().to_owned();
            let edit = egui::TextEdit::singleline(&mut text).desired_width(240.0);
            if ui.add(edit).changed() {
                if text.is_empty() && spec.optional {
                    map.remove(key);
                } else {
                    map.insert(key.to_owned(), text.into());
                }
            }
        }
        FieldKind::Gradient => {
            let mut stops = current.as_array().cloned().unwrap_or_default();
            if gradient::editor(ui, ui.scope_id().with(key), &mut stops) {
                map.insert(key.to_owned(), Value::Array(stops));
            }
        }
        FieldKind::Keys => {
            let preset = map
                .get("preset")
                .and_then(Value::as_str)
                .unwrap_or("default")
                .to_owned();
            let mut hidden: Vec<String> = current
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect();
            if keys::picker(ui, &preset, &mut hidden) {
                if hidden.is_empty() {
                    map.remove(key);
                } else {
                    map.insert(key.to_owned(), hidden.into());
                }
            }
        }
        FieldKind::Unknown | FieldKind::Parts => {
            ui.label(muted(current.to_string()).monospace());
        }
    }
}

/// Per-key or per-button colors; unset ones show the theme's pressed, outline and label color.
fn parts_control(
    ui: &mut Ui,
    spec: &FieldSpec,
    map: &mut Map<String, Value>,
    fallback: &impl Fn(&str) -> Option<Value>,
) {
    let key = spec.key.as_str();
    let names: Vec<(String, String)> = if spec.options.is_empty() {
        let preset = map
            .get("preset")
            .and_then(Value::as_str)
            .unwrap_or("default");
        keys::names(preset)
    } else {
        spec.options
            .iter()
            .map(|o| (o.value.clone(), o.label.clone()))
            .collect()
    };
    // The widget-wide color (set or from the theme) is what an unset part shows.
    let theme = |option: &str| {
        map.get(option)
            .filter(|v| !v.is_null())
            .cloned()
            .or_else(|| fallback(option))
            .map_or([255, 255, 255], |v| rgb_of(&v))
    };
    let slots: Vec<parts::Slot> = spec
        .slots
        .iter()
        .filter_map(|slot| {
            let (key, label, option) = match slot.as_str() {
                "pressed" => ("pressed", "Pressed", "pressed_color"),
                "outline" => ("outline", "Outline", "outline_color"),
                "label" => ("label", "Label", "label_color"),
                _ => return None,
            };
            Some(parts::Slot {
                key,
                label,
                theme: theme(option),
            })
        })
        .collect();
    let mut value = match map.get(key) {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    if parts::editor(ui, ui.scope_id().with(key), &names, &slots, &mut value) {
        if value.is_empty() {
            map.remove(key);
        } else {
            map.insert(key.to_owned(), Value::Object(value));
        }
    }
}

fn number_control(
    ui: &mut Ui,
    spec: &FieldSpec,
    map: &mut Map<String, Value>,
    current: &Value,
    is_set: bool,
) {
    let key = spec.key.as_str();
    let integer = spec.kind == FieldKind::Integer;
    // Tidied, so the slider's step snapping doesn't count f32 noise (0.6000000238) as an edit.
    let shown = current.as_f64().map(tidy);
    let Some(mut v) = shown else {
        // Optional, no default: "auto" until the user sets it.
        ui.horizontal(|ui| {
            ui.label(muted("auto"));
            if ui.small_button("Set").clicked() {
                map.insert(key.to_owned(), number(spec.min.unwrap_or(0.0)));
            }
        });
        return;
    };
    let changed = match (spec.min, spec.max) {
        (Some(lo), Some(hi)) => {
            let mut slider = egui::Slider::new(&mut v, lo..=hi);
            if let Some(step) = spec.step {
                slider = slider.step_by(step);
            }
            if integer {
                slider = slider.integer();
            }
            ui.add(slider).changed()
        }
        (lo, hi) => {
            let speed = spec.step.unwrap_or(if integer {
                1.0
            } else {
                // Small values (e.g. 0.00002) need a small step to show their digits.
                if v == 0.0 { 0.01 } else { v.abs() * 0.01 }
            });
            let mut drag = egui::DragValue::new(&mut v).speed(speed);
            drag = drag.range(lo.unwrap_or(f64::NEG_INFINITY)..=hi.unwrap_or(f64::INFINITY));
            if integer {
                drag = drag.max_decimals(0);
            }
            ui.add(drag).changed()
        }
    };
    let v = if integer { v.round() } else { tidy(v) };
    if changed && shown != Some(v) {
        map.insert(key.to_owned(), number(v));
    }
    if spec.optional && !is_set {
        ui.label(muted("not set: the default applies").small());
    }
}

/// Whole numbers as integers (like a hand-written file), others trimmed of f32 noise.
pub fn number(v: f64) -> Value {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        Value::from(v as i64)
    } else {
        Value::from(tidy(v))
    }
}

pub fn rgb_of(value: &Value) -> [u8; 3] {
    [0, 1, 2].map(|i| value[i].as_f64().unwrap_or(255.0).clamp(0.0, 255.0) as u8)
}

pub fn rgb_value(rgb: [u8; 3]) -> Value {
    Value::Array(rgb.iter().map(|&c| Value::from(c)).collect())
}
