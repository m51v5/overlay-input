//! Keyboard widget: outlined keys, filled and glowing while held, fade on release; colors and shape per theme and key.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use tiny_skia::{Color, FillRule, Paint, Path, Stroke, Transform};

use super::look::{
    self, FontWeight, KeyFont, Kind, Look, PartColors, PressEffect, Theme, color, overrides,
};
use super::{Canvas, StaticLayer, Widget};
use crate::input::{InputEvent, KeyCode};
use crate::render::easing::ease_out;
use crate::render::glow::GlowSpec;
use crate::render::rounded_rect;
use crate::render::text::Font;

// Key sizes the layout tables are written for.
const PADDING: f32 = 10.0; // also room for the glow
const BORDER: f32 = 2.0;
const FONT_PX: f32 = 20.0;
const KEY_GAP: f32 = 4.0; // between keys
const TEXT_EMBOLDEN: f32 = 0.6; // device px
const BOLD_EMBOLDEN: f32 = 0.05; // extra label stroke for bold, per px of font size
const PRESS_INSET: f32 = 3.0; // pressed fill inset for `press_effect = "inset"`

#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeyboardOptions {
    #[serde(default)]
    pub preset: Preset,
    /// Keys not to show, by key name: `KeyW`, `Digit1`, `ShiftLeft`, `Space`, `Numpad7`, ...
    #[serde(default)]
    #[schemars(extend("format" = "key-list"))]
    pub hidden_keys: Vec<String>,
    /// What hidden keys leave behind.
    #[serde(default)]
    pub hide_mode: HideMode,
    /// With hide mode `collapse`: hidden keys at the start of a row keep their room, so rows stay staggered.
    #[serde(default)]
    pub keep_stagger: bool,
    /// What rows shorter than the widest row do.
    #[serde(default)]
    pub row_fill: RowFill,
    /// Colors and shape to start from; the options below override single values.
    #[serde(default)]
    pub theme: Theme,
    /// Key outline.
    #[serde(default)]
    #[schemars(extend("format" = "color"))]
    pub outline_color: Option<[u8; 3]>,
    /// Key names.
    #[serde(default)]
    #[schemars(extend("format" = "color"))]
    pub label_color: Option<[u8; 3]>,
    /// Inside of keys that aren't pressed.
    #[serde(default)]
    #[schemars(extend("format" = "color"))]
    pub fill_color: Option<[u8; 3]>,
    /// 0 leaves keys see-through.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub fill_opacity: Option<f32>,
    /// Inside of held keys.
    #[serde(default)]
    #[schemars(extend("format" = "color"))]
    pub pressed_color: Option<[u8; 3]>,
    /// Key names while held.
    #[serde(default)]
    #[schemars(extend("format" = "color"))]
    pub pressed_label_color: Option<[u8; 3]>,
    /// Color that fades out after a key is let go.
    #[serde(default)]
    #[schemars(extend("format" = "color"))]
    pub release_color: Option<[u8; 3]>,
    /// How long the release color takes to fade; 0 turns it off.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 3000.0))]
    pub release_fade_ms: Option<u64>,
    /// Glow around held keys.
    #[serde(default)]
    pub glow: Option<bool>,
    #[serde(default)]
    #[schemars(extend("format" = "color"))]
    pub glow_color: Option<[u8; 3]>,
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 30.0))]
    pub glow_blur: Option<f32>,
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 12.0))]
    pub glow_spread: Option<f32>,
    /// Dark edge around outlines and names, so they stay readable on light backgrounds.
    #[serde(default)]
    pub outline_shadow: Option<bool>,
    #[serde(default)]
    #[schemars(extend("format" = "color"))]
    pub shadow_color: Option<[u8; 3]>,
    /// 0 gives square corners.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 25.0))]
    pub corner_radius: Option<f32>,
    /// 0 hides the outline.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 6.0))]
    pub outline_width: Option<f32>,
    /// Room between keys; rows get one more px.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 20.0))]
    pub key_gap: Option<f32>,
    /// How a held key looks besides its color.
    #[serde(default)]
    pub press_effect: Option<PressEffect>,
    /// Font of the key names.
    #[serde(default)]
    pub font: Option<KeyFont>,
    #[serde(default)]
    #[schemars(range(min = 8.0, max = 36.0))]
    pub font_size: Option<f32>,
    #[serde(default)]
    pub font_weight: Option<FontWeight>,
    /// Colors of single keys, by key name: `{ KeyW = { pressed = [255, 0, 0], outline = [...], label = [...] } }`.
    #[serde(default)]
    #[schemars(extend("format" = "part-colors"))]
    pub key_colors: BTreeMap<String, PartColors>,
}

#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    serde::Deserialize,
    serde::Serialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum RowFill {
    /// Rows end where their last key ends.
    #[default]
    Off,
    /// Every key of a short row gets wider, so all rows end at the same edge.
    Stretch,
    /// Only the last key of a short row gets wider.
    StretchLast,
    /// Short rows move to the middle.
    Center,
    /// Short rows move to the right edge.
    Right,
}

impl KeyboardOptions {
    /// The theme's look with the set options on top.
    pub fn look(&self) -> Look {
        let mut look = self.theme.look(Kind::Keyboard);
        overrides!(
            look,
            self,
            outline_color,
            label_color,
            fill_color,
            fill_opacity,
            pressed_color,
            pressed_label_color,
            release_color,
            release_fade_ms,
            glow,
            glow_color,
            glow_blur,
            glow_spread,
            outline_shadow,
            shadow_color,
            corner_radius,
            outline_width,
            key_gap,
            press_effect,
            font,
            font_size,
            font_weight,
        );
        look.clamped()
    }
}

/// Border width and gap the keys are placed with.
#[derive(Clone, Copy)]
struct Spacing {
    border: f32,
    gap: f32,
}

impl Spacing {
    const CLASSIC: Spacing = Spacing {
        border: BORDER,
        gap: KEY_GAP,
    };

    /// Change in a key's border box and row pitch from the tables' border; the gap adds to the pitch.
    fn extra_height(self) -> f32 {
        2.0 * (self.border - BORDER)
    }

    fn extra_pitch(self) -> f32 {
        self.extra_height() + self.gap - KEY_GAP
    }
}

#[derive(
    Debug,
    Default,
    Clone,
    Copy,
    PartialEq,
    serde::Deserialize,
    serde::Serialize,
    schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum HideMode {
    /// Shown keys stay where they are; the widget shrinks to fit them.
    #[default]
    Crop,
    /// The widget keeps the whole keyboard's size; hidden keys leave holes.
    Keep,
    /// Shown keys slide left to close the holes; empty rows are removed.
    Collapse,
}

#[derive(
    Debug, Default, Clone, Copy, serde::Deserialize, serde::Serialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Preset {
    /// Left-hand gaming cluster.
    #[default]
    Default,
    /// Full layout with navigation block and numpad.
    Full,
}

/// One key in a row; sizes without the border, which is added on top.
#[derive(Clone, Copy)]
struct Item {
    key: Option<(KeyCode, &'static str)>,
    w: f32,
    h: f32,
    /// Line height: the label is centered in the first line, even on tall keys.
    line: f32,
    font: f32,
}

impl Item {
    const fn w(mut self, w: f32) -> Self {
        self.w = w;
        self
    }
    /// `div.small-button` (F-row).
    const fn small(mut self) -> Self {
        self.h = 30.0;
        self.line = 30.0;
        self
    }
    /// `div.multirow-button` (numpad + / Enter).
    const fn tall(mut self) -> Self {
        self.h = 89.0;
        self
    }
    /// `div.smaller-font`.
    const fn smaller(mut self) -> Self {
        self.font = 18.0;
        self
    }
}

const fn k(code: KeyCode, label: &'static str) -> Item {
    Item {
        key: Some((code, label)),
        w: 40.0,
        h: 40.0,
        line: 40.0,
        font: FONT_PX,
    }
}

/// `div.white-space`.
const fn gap(w: f32) -> Item {
    Item {
        key: None,
        w,
        h: 0.0,
        line: 0.0,
        font: FONT_PX,
    }
}

const BLANK: Item = gap(40.0);

struct Row {
    /// Outer row pitch (`div.buttons` is fixed at 44px; taller keys overflow down).
    height: f32,
    gap_after: f32,
    items: &'static [Item],
}

use KeyCode as C;

const DEFAULT_LAYOUT: &[Row] = &[
    Row {
        height: 34.0,
        gap_after: 15.0,
        items: &[k(C::Escape, "Esc").small(), BLANK, k(C::F1, "F1").small()],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::Backquote, "~"),
            k(C::Digit1, "1"),
            k(C::Digit2, "2"),
            k(C::Digit3, "3"),
            k(C::Digit4, "4"),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::Tab, "Tab").w(60.0),
            k(C::KeyQ, "Q"),
            k(C::KeyW, "W"),
            k(C::KeyE, "E"),
            k(C::KeyR, "R"),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::CapsLock, "Caps").w(70.0),
            k(C::KeyA, "A"),
            k(C::KeyS, "S"),
            k(C::KeyD, "D"),
            k(C::KeyF, "F"),
            k(C::KeyG, "G"),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::ShiftLeft, "Shift").w(90.0),
            k(C::KeyZ, "Z"),
            k(C::KeyX, "X"),
            k(C::KeyC, "C"),
            k(C::KeyV, "V"),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 0.0,
        items: &[
            k(C::ControlLeft, "Ctrl").w(60.0),
            BLANK,
            k(C::AltLeft, "Alt").w(60.0),
            k(C::Space, "Space").w(280.0),
        ],
    },
];

const FULL_LAYOUT: &[Row] = &[
    Row {
        height: 34.0,
        gap_after: 15.0,
        items: &[
            k(C::Escape, "Esc").small(),
            gap(20.0),
            k(C::F1, "F1").small(),
            k(C::F2, "F2").small(),
            k(C::F3, "F3").small(),
            k(C::F4, "F4").small(),
            gap(12.0),
            k(C::F5, "F5").small(),
            k(C::F6, "F6").small(),
            k(C::F7, "F7").small(),
            k(C::F8, "F8").small(),
            gap(12.0),
            k(C::F9, "F9").small(),
            k(C::F10, "F10").small(),
            k(C::F11, "F11").small(),
            k(C::F12, "F12").small(),
            BLANK,
            k(C::PrintScreen, "PtSn").small(),
            k(C::ScrollLock, "ScLk").small(),
            k(C::Pause, "⏸").small(),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::Backquote, "~"),
            k(C::Digit1, "1"),
            k(C::Digit2, "2"),
            k(C::Digit3, "3"),
            k(C::Digit4, "4"),
            k(C::Digit5, "5"),
            k(C::Digit6, "6"),
            k(C::Digit7, "7"),
            k(C::Digit8, "8"),
            k(C::Digit9, "9"),
            k(C::Digit0, "0"),
            k(C::Minus, "-"),
            k(C::Equal, "="),
            k(C::Backspace, "⌫").w(60.0),
            BLANK,
            k(C::Insert, "Ins"),
            k(C::Home, "Hm"),
            k(C::PageUp, "PgUp").smaller(),
            BLANK,
            k(C::NumLock, "NLk"),
            k(C::NumpadDivide, "/"),
            k(C::NumpadMultiply, "*"),
            k(C::NumpadSubtract, "-"),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::Tab, "Tab").w(60.0),
            k(C::KeyQ, "Q"),
            k(C::KeyW, "W"),
            k(C::KeyE, "E"),
            k(C::KeyR, "R"),
            k(C::KeyT, "T"),
            k(C::KeyY, "Y"),
            k(C::KeyU, "U"),
            k(C::KeyI, "I"),
            k(C::KeyO, "O"),
            k(C::KeyP, "P"),
            k(C::BracketLeft, "["),
            k(C::BracketRight, "]"),
            k(C::Backslash, "\\"),
            BLANK,
            k(C::Delete, "Del"),
            k(C::End, "End"),
            k(C::PageDown, "PgDn").smaller(),
            BLANK,
            k(C::Numpad7, "7"),
            k(C::Numpad8, "8"),
            k(C::Numpad9, "9"),
            k(C::NumpadAdd, "+").tall(),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::CapsLock, "Caps").w(70.0),
            k(C::KeyA, "A"),
            k(C::KeyS, "S"),
            k(C::KeyD, "D"),
            k(C::KeyF, "F"),
            k(C::KeyG, "G"),
            k(C::KeyH, "H"),
            k(C::KeyJ, "J"),
            k(C::KeyK, "K"),
            k(C::KeyL, "L"),
            k(C::Semicolon, ";"),
            k(C::Quote, "'"),
            k(C::Enter, "Enter").w(78.0),
            BLANK,
            BLANK,
            BLANK,
            BLANK,
            BLANK,
            k(C::Numpad4, "4"),
            k(C::Numpad5, "5"),
            k(C::Numpad6, "6"),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 5.0,
        items: &[
            k(C::ShiftLeft, "Shift").w(90.0),
            k(C::KeyZ, "Z"),
            k(C::KeyX, "X"),
            k(C::KeyC, "C"),
            k(C::KeyV, "V"),
            k(C::KeyB, "B"),
            k(C::KeyN, "N"),
            k(C::KeyM, "M"),
            k(C::Comma, ","),
            k(C::Period, "."),
            k(C::Slash, "/"),
            k(C::ShiftRight, "Shift").w(106.0),
            BLANK,
            BLANK,
            k(C::ArrowUp, "↑"),
            BLANK,
            BLANK,
            k(C::Numpad1, "1"),
            k(C::Numpad2, "2"),
            k(C::Numpad3, "3"),
            k(C::NumpadEnter, "⏎").tall(),
        ],
    },
    Row {
        height: 44.0,
        gap_after: 0.0,
        items: &[
            k(C::ControlLeft, "Ctrl").w(60.0),
            BLANK,
            k(C::AltLeft, "Alt").w(60.0),
            k(C::Space, "Space").w(280.0),
            k(C::AltRight, "Alt").w(60.0),
            gap(76.0),
            k(C::ControlRight, "Ctrl").w(60.0),
            BLANK,
            k(C::ArrowLeft, "←"),
            k(C::ArrowDown, "↓"),
            k(C::ArrowRight, "→"),
            BLANK,
            k(C::Numpad0, "0").w(88.0),
            k(C::NumpadDecimal, "."),
        ],
    },
];

#[derive(Clone, Copy)]
enum KeyState {
    Idle,
    Held,
    Released(Instant),
}

struct Key {
    code: KeyCode,
    /// Border box in logical px, relative to the widget.
    rect: (f32, f32, f32, f32),
    fill: Path,
    /// Pressed fill for `PressEffect::Inset`.
    inset: Option<Path>,
    border: Option<Path>,
    label: Option<Path>,
    /// This key's own colors from `key_colors`.
    colors: PartColors,
    state: KeyState,
}

pub struct KeyboardWidget {
    keys: Vec<Key>,
    size: (f32, f32),
    look: Look,
    /// Outlines and labels never change; stroking 100 keys every frame was the main cost.
    outlines: StaticLayer,
    /// Fills of keys that aren't pressed, under the pressed fills.
    fills: StaticLayer,
    /// Dark edge under outlines and labels.
    shadow: StaticLayer,
}

impl Preset {
    fn layout(self) -> &'static [Row] {
        match self {
            Preset::Default => DEFAULT_LAYOUT,
            Preset::Full => FULL_LAYOUT,
        }
    }
}

/// A key placed in the layout (logical px, border box).
struct Placed {
    code: KeyCode,
    label: &'static str,
    item: &'static Item,
    row: usize,
    at: (f32, f32),
    size: (f32, f32),
}

/// How `place` treats hidden keys.
#[derive(Clone, Copy, Default)]
struct Hiding {
    collapse: bool,
    keep_stagger: bool,
}

/// Lays out `layout` without the `hidden` keys; returns the keys and the full-keyboard size.
fn place(
    layout: &'static [Row],
    hidden: &[KeyCode],
    hiding: Hiding,
    spacing: Spacing,
) -> (Vec<Placed>, (f32, f32)) {
    let Spacing { border, gap } = spacing;
    let mut placed = Vec::new();
    let (mut width, mut bottom, mut rows_end): (f32, f32, f32) = (0.0, 0.0, 0.0);
    let mut y = PADDING;

    for (row_index, row) in layout.iter().enumerate() {
        let mut x = PADDING;
        let mut shown_in_row = false;
        for item in row.items {
            let w = item.w + 2.0 * border;
            let advance = w + gap;
            match item.key {
                Some((code, label)) if !hidden.contains(&code) => {
                    // Tall keys span the next row, so they grow with its pitch too.
                    let extra = if item.h > row.height {
                        spacing.extra_pitch()
                    } else {
                        0.0
                    };
                    let h = item.h + 2.0 * border + extra;
                    bottom = bottom.max(y + h);
                    placed.push(Placed {
                        code,
                        label,
                        item,
                        row: row_index,
                        at: (x, y),
                        size: (w, h),
                    });
                    shown_in_row = true;
                    x += advance;
                }
                // Collapse: hidden keys and the spacers before the first shown key take no room,
                // except leading ones when the stagger is kept.
                Some(_) | None
                    if hiding.collapse
                        && (item.key.is_some() || !shown_in_row)
                        && !(hiding.keep_stagger && !shown_in_row) => {}
                _ => x += advance,
            }
        }
        width = width.max(x - gap);
        if shown_in_row || !hiding.collapse {
            rows_end = y + row.height + spacing.extra_height();
            y += row.height + row.gap_after + spacing.extra_pitch();
        }
    }
    (placed, (width + PADDING, bottom.max(rows_end) + PADDING))
}

/// Widens or moves the keys of rows that end before the widest row.
fn fill_rows(placed: &mut [Placed], fill: RowFill) {
    if fill == RowFill::Off {
        return;
    }
    let right = placed
        .iter()
        .map(|p| p.at.0 + p.size.0)
        .fold(0.0f32, f32::max);
    let rows: std::collections::BTreeSet<usize> = placed.iter().map(|p| p.row).collect();
    for row in rows {
        let mut keys: Vec<&mut Placed> = placed.iter_mut().filter(|p| p.row == row).collect();
        keys.sort_by(|a, b| a.at.0.total_cmp(&b.at.0));
        let Some(last) = keys.last() else { continue };
        let extra = right - (last.at.0 + last.size.0);
        if extra < 0.5 {
            continue;
        }
        let count = keys.len();
        for (i, key) in keys.iter_mut().enumerate() {
            match fill {
                RowFill::Off => {}
                RowFill::Stretch => {
                    let share = extra / count as f32;
                    key.at.0 += i as f32 * share;
                    key.size.0 += share;
                }
                RowFill::StretchLast if i + 1 == count => key.size.0 += extra,
                RowFill::StretchLast => {}
                RowFill::Center => key.at.0 += extra / 2.0,
                RowFill::Right => key.at.0 += extra,
            }
        }
    }
}

/// Every key name `hidden_keys` accepts (both presets), e.g. `KeyW`.
fn key_by_name(name: &str) -> Option<KeyCode> {
    FULL_LAYOUT
        .iter()
        .flat_map(|row| row.items)
        .filter_map(|item| item.key)
        .map(|(code, _)| code)
        .find(|code| format!("{code:?}") == name)
}

/// Key positions of a preset for the key picker (logical px).
pub struct KeyLayout {
    pub size: [f32; 2],
    pub keys: Vec<KeyInfo>,
}

pub struct KeyInfo {
    /// `hidden_keys` name, e.g. `KeyW`.
    pub name: String,
    pub label: String,
    /// x, y, width, height.
    pub rect: [f32; 4],
}

pub fn layout_info(preset: Preset) -> KeyLayout {
    let (placed, (w, h)) = place(preset.layout(), &[], Hiding::default(), Spacing::CLASSIC);
    let keys = placed
        .iter()
        .map(|p| KeyInfo {
            name: format!("{:?}", p.code),
            label: p.label.to_owned(),
            rect: [p.at.0, p.at.1, p.size.0, p.size.1],
        })
        .collect();
    KeyLayout { size: [w, h], keys }
}

impl KeyboardWidget {
    pub fn new(font: &Font, options: KeyboardOptions) -> anyhow::Result<Self> {
        let by_name = |name: &str, option: &str| {
            key_by_name(name).ok_or_else(|| {
                anyhow::anyhow!(
                    "unknown key {name:?} in {option} (names look like KeyW, Digit1, ShiftLeft, Space, Numpad7)"
                )
            })
        };
        let hidden = options
            .hidden_keys
            .iter()
            .map(|name| by_name(name, "hidden_keys"))
            .collect::<anyhow::Result<Vec<_>>>()?;
        let key_colors = options
            .key_colors
            .iter()
            .map(|(name, colors)| Ok((by_name(name, "key_colors")?, *colors)))
            .collect::<anyhow::Result<BTreeMap<_, _>>>()?;
        let look = options.look();
        anyhow::ensure!(
            look.font_size > 0.0,
            "font_size must be > 0, got {}",
            look.font_size
        );
        let spacing = Spacing {
            border: look.outline_width,
            gap: look.key_gap,
        };
        let mode = options.hide_mode;
        let hiding = Hiding {
            collapse: mode == HideMode::Collapse,
            keep_stagger: options.keep_stagger,
        };
        let (mut placed, mut size) = place(options.preset.layout(), &hidden, hiding, spacing);
        anyhow::ensure!(!placed.is_empty(), "hidden_keys hides every key");

        // Crop (and collapse): move the shown keys to the corner and fit the box to them.
        if mode != HideMode::Keep && !hidden.is_empty() {
            let left = placed.iter().map(|p| p.at.0).fold(f32::MAX, f32::min);
            let top = placed.iter().map(|p| p.at.1).fold(f32::MAX, f32::min);
            let (mut right, mut bottom) = (0.0f32, 0.0f32);
            for p in &mut placed {
                p.at = (p.at.0 - left + PADDING, p.at.1 - top + PADDING);
                right = right.max(p.at.0 + p.size.0);
                bottom = bottom.max(p.at.1 + p.size.1);
            }
            size = (right + PADDING, bottom + PADDING);
        }
        fill_rows(&mut placed, options.row_fill);

        let own_font;
        let font = if look.font == KeyFont::Calibri {
            font
        } else {
            own_font = Font::load_system(&look.font.files())?;
            &own_font
        };
        let keys = placed
            .iter()
            .filter_map(|p| {
                let colors = key_colors.get(&p.code).copied().unwrap_or_default();
                build_key(font, p, &look, colors)
            })
            .collect();
        Ok(Self {
            keys,
            size,
            look,
            outlines: StaticLayer::default(),
            fills: StaticLayer::default(),
            shadow: StaticLayer::default(),
        })
    }

    /// Label stroke on top of the fill, in logical px at `scale`.
    fn label_stroke(&self, scale: f32) -> Option<Stroke> {
        let width = match self.look.font_weight {
            FontWeight::Regular => return None,
            // Light-on-dark DirectWrite text looks heavier than plain AA; a hairline stroke matches it.
            FontWeight::Medium => TEXT_EMBOLDEN / scale,
            FontWeight::Bold => TEXT_EMBOLDEN / scale + BOLD_EMBOLDEN * self.look.font_size,
        };
        Some(Stroke {
            width,
            ..Default::default()
        })
    }

    /// Outline stroke; borders snap to whole device pixels.
    fn border_stroke(&self, scale: f32) -> Stroke {
        Stroke {
            width: (self.look.outline_width * scale).floor().max(1.0) / scale,
            ..Default::default()
        }
    }
}

fn build_key(font: &Font, p: &Placed, look: &Look, colors: PartColors) -> Option<Key> {
    let (x, y) = p.at;
    let (w, h) = p.size;
    let border = look.outline_width;
    let radius = look.corner_radius;
    // The border belongs inside the box; tiny-skia strokes centered on the path.
    let half = border / 2.0;
    let inset = border + PRESS_INSET;
    let px = p.item.font * look.font_size / FONT_PX;
    Some(Key {
        code: p.code,
        rect: (x, y, w, h),
        fill: rounded_rect(x, y, w, h, radius)?,
        inset: (look.press_effect == PressEffect::Inset)
            .then(|| {
                rounded_rect(
                    x + inset,
                    y + inset,
                    w - 2.0 * inset,
                    h - 2.0 * inset,
                    (radius - inset).max(0.0),
                )
            })
            .flatten(),
        border: (border > 0.0)
            .then(|| {
                rounded_rect(
                    x + half,
                    y + half,
                    w - border,
                    h - border,
                    (radius - half).max(0.0),
                )
            })
            .flatten(),
        label: font.text_path(
            p.label,
            px,
            x + border,
            y + border,
            w - 2.0 * border,
            p.item.line,
        ),
        colors,
        state: KeyState::Idle,
    })
}

impl Widget for KeyboardWidget {
    fn size(&self) -> (f32, f32) {
        self.size
    }

    fn on_input(&mut self, event: &InputEvent, now: Instant) -> bool {
        let InputEvent::Key { key, pressed } = *event else {
            return false;
        };
        let Some(k) = self.keys.iter_mut().find(|k| k.code == key) else {
            return false;
        };
        k.state = match (pressed, k.state) {
            (true, _) => KeyState::Held,
            (false, KeyState::Held) => KeyState::Released(now),
            (false, state) => state,
        };
        true
    }

    fn reset(&mut self) {
        for key in &mut self.keys {
            key.state = KeyState::Idle;
        }
    }

    fn is_animating(&self, now: Instant) -> bool {
        let fade = Duration::from_millis(self.look.release_fade_ms);
        self.keys.iter().any(
            |k| matches!(k.state, KeyState::Released(t) if now.saturating_duration_since(t) < fade),
        )
    }

    fn draw(&self, canvas: &mut Canvas, origin: (f32, f32), now: Instant) {
        let s = canvas.scale;
        let ts = Transform::from_row(s, 0.0, 0.0, s, origin.0 * s, origin.1 * s);
        let look = &self.look;
        let label_stroke = self.label_stroke(s);

        // Dark edge first, under everything else.
        if look.outline_shadow {
            self.shadow
                .blit(canvas.pixmap, self.size, origin, s, |layer, ts| {
                    let mut wide = self.border_stroke(s);
                    wide.width += look::SHADOW_WIDTH;
                    let text = Stroke {
                        width: look::SHADOW_WIDTH
                            + label_stroke.as_ref().map_or(0.0, |st| st.width),
                        ..Default::default()
                    };
                    let white = paint(Color::WHITE);
                    for key in &self.keys {
                        if let Some(path) = &key.border {
                            layer.stroke_path(path, &white, &wide, ts, None);
                        }
                        if let Some(label) = &key.label {
                            layer.fill_path(label, &white, FillRule::Winding, ts, None);
                            layer.stroke_path(label, &white, &text, ts, None);
                        }
                    }
                    look::make_shadow(layer, s, look.shadow_color);
                });
        }

        // Key fills go with the highlights, so pressed fills can cover them.
        if look.fill_opacity > 0.0 {
            let fill = paint(color(look.fill_color, look.fill_opacity));
            self.fills
                .blit(canvas.highlight(), self.size, origin, s, |layer, ts| {
                    for key in &self.keys {
                        layer.fill_path(&key.fill, &fill, FillRule::Winding, ts, None);
                    }
                });
        }

        // Pressed fills and glows next, then the cached outlines on top.
        let fade = look.release_fade_ms as f32 / 1000.0;
        for key in &self.keys {
            let own = key.colors.pressed;
            let background = match key.state {
                KeyState::Idle => None,
                KeyState::Held => {
                    if look.glow {
                        let (x, y, w, h) = key.rect;
                        let glow = GlowSpec {
                            blur: look.glow_blur,
                            spread: look.glow_spread,
                            rgb: own.unwrap_or(look.glow_color),
                        };
                        let (layer, cache) = canvas.highlight_and_glow();
                        cache.draw(
                            layer,
                            origin.0 + x,
                            origin.1 + y,
                            w,
                            h,
                            look.corner_radius,
                            glow,
                            s,
                        );
                    }
                    Some(color(own.unwrap_or(look.pressed_color), 1.0))
                }
                KeyState::Released(t) if fade > 0.0 => {
                    let progress = now.saturating_duration_since(t).as_secs_f32() / fade;
                    (progress < 1.0)
                        .then(|| color(own.unwrap_or(look.release_color), 1.0 - ease_out(progress)))
                }
                KeyState::Released(_) => None,
            };
            if let Some(color) = background {
                let shape = key.inset.as_ref().unwrap_or(&key.fill);
                canvas
                    .highlight()
                    .fill_path(shape, &paint(color), FillRule::Winding, ts, None);
            }
        }

        self.outlines
            .blit(canvas.pixmap, self.size, origin, s, |layer, ts| {
                let stroke = self.border_stroke(s);
                for key in &self.keys {
                    if let Some(path) = &key.border {
                        let outline = key.colors.outline.unwrap_or(look.outline_color);
                        layer.stroke_path(path, &paint(color(outline, 1.0)), &stroke, ts, None);
                    }
                    if let Some(label) = &key.label {
                        let text = paint(color(key.colors.label.unwrap_or(look.label_color), 1.0));
                        layer.fill_path(label, &text, FillRule::Winding, ts, None);
                        if let Some(text_stroke) = &label_stroke {
                            layer.stroke_path(label, &text, text_stroke, ts, None);
                        }
                    }
                }
            });

        // Held keys' labels in their own color, over the cached ones; a key's own label color stays.
        if look.pressed_label_color != look.label_color {
            let held = paint(color(look.pressed_label_color, 1.0));
            for key in &self.keys {
                if let (KeyState::Held, Some(label), None) =
                    (key.state, &key.label, key.colors.label)
                {
                    canvas
                        .pixmap
                        .fill_path(label, &held, FillRule::Winding, ts, None);
                    if let Some(text_stroke) = &label_stroke {
                        canvas
                            .pixmap
                            .stroke_path(label, &held, text_stroke, ts, None);
                    }
                }
            }
        }
    }
}

fn paint(color: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(color);
    paint
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::snapshot::render_snapshot;

    fn press(key: KeyCode, pressed: bool) -> InputEvent {
        InputEvent::Key { key, pressed }
    }

    fn font() -> Font {
        Font::load_system(&["calibri.ttf", "seguisym.ttf", "segoeui.ttf", "arial.ttf"]).unwrap()
    }

    /// Renders snapshots to look at: `cargo test snapshot -- --ignored`.
    #[test]
    #[ignore = "writes target/snapshots/*.png"]
    fn snapshot() {
        for (preset, name) in [
            (Preset::Default, "keyboard"),
            (Preset::Full, "keyboard-full"),
        ] {
            let mut widget = KeyboardWidget::new(
                &font(),
                KeyboardOptions {
                    preset,
                    ..Default::default()
                },
            )
            .unwrap();
            let now = Instant::now();
            widget.on_input(&press(KeyCode::KeyW, true), now);
            widget.on_input(&press(KeyCode::NumpadEnter, true), now);
            widget.on_input(&press(KeyCode::KeyA, true), now);
            widget.on_input(
                &press(KeyCode::KeyA, false),
                now - Duration::from_millis(150),
            );
            render_snapshot(&mut widget, name, now);
        }
        for (theme, name) in [
            (Theme::Classic, "classic"),
            (Theme::Square, "square"),
            (Theme::Mono, "mono"),
            (Theme::Neon, "neon"),
            (Theme::Sunset, "sunset"),
            (Theme::SolidKeys, "solid-keys"),
            (Theme::Pill, "pill"),
        ] {
            let mut widget = wasd_block(KeyboardOptions {
                theme,
                keep_stagger: true,
                row_fill: RowFill::Stretch,
                ..Default::default()
            });
            let now = Instant::now();
            widget.on_input(&press(KeyCode::KeyW, true), now);
            widget.on_input(&press(KeyCode::KeyA, true), now);
            widget.on_input(
                &press(KeyCode::KeyA, false),
                now - Duration::from_millis(150),
            );
            render_snapshot(&mut widget, &format!("keyboard-theme-{name}"), now);
        }

        // The requester's mockup: 3 and 4 outlined, Q W D F with their own press colors.
        let part = |pressed: Option<[u8; 3]>, outline: Option<[u8; 3]>| PartColors {
            pressed,
            outline,
            ..Default::default()
        };
        let key_colors = [
            ("Digit3", part(None, Some([60, 180, 75]))),
            ("Digit4", part(None, Some([67, 99, 216]))),
            ("KeyQ", part(Some([123, 43, 255]), None)),
            ("KeyW", part(Some([230, 25, 75]), None)),
            ("KeyD", part(Some([60, 180, 75]), None)),
            ("KeyF", part(Some([255, 225, 25]), None)),
        ]
        .into_iter()
        .map(|(n, c)| (n.to_owned(), c))
        .collect();
        let mut widget = wasd_block(KeyboardOptions {
            outline_shadow: Some(true),
            key_colors,
            ..Default::default()
        });
        let now = Instant::now();
        for code in [KeyCode::KeyQ, KeyCode::KeyW, KeyCode::KeyD, KeyCode::KeyF] {
            widget.on_input(&press(code, true), now);
        }
        render_snapshot(&mut widget, "keyboard-key-colors", now);
    }

    #[test]
    fn full_preset_layout() {
        let widget = KeyboardWidget::new(&font(), full(&[], HideMode::Crop)).unwrap();
        assert_eq!(widget.keys.len(), 101, "every key of the full layout");
        let enter = widget
            .keys
            .iter()
            .find(|k| k.code == KeyCode::NumpadEnter)
            .unwrap();
        assert_eq!(enter.rect.3, 93.0, "tall key spans two rows");
        assert!(
            widget.keys.iter().all(|k| k.label.is_some()),
            "every label has glyphs"
        );
    }

    #[test]
    fn release_fades_then_stops() {
        let mut widget = KeyboardWidget::new(&font(), KeyboardOptions::default()).unwrap();
        let t0 = Instant::now();
        assert!(widget.on_input(&press(KeyCode::KeyW, true), t0));
        assert!(!widget.is_animating(t0), "held key is static");
        widget.on_input(&press(KeyCode::KeyW, false), t0);
        assert!(widget.is_animating(t0 + Duration::from_millis(100)));
        assert!(!widget.is_animating(
            t0 + Duration::from_millis(Theme::Classic.look(Kind::Keyboard).release_fade_ms)
        ));

        let no_fade = KeyboardOptions {
            release_fade_ms: Some(0),
            ..Default::default()
        };
        let mut widget = KeyboardWidget::new(&font(), no_fade).unwrap();
        widget.on_input(&press(KeyCode::KeyW, true), t0);
        widget.on_input(&press(KeyCode::KeyW, false), t0);
        assert!(!widget.is_animating(t0), "fade 0: nothing to animate");
    }

    #[test]
    fn reset_clears_held_and_fading_keys() {
        let mut widget = KeyboardWidget::new(&font(), KeyboardOptions::default()).unwrap();
        let t0 = Instant::now();
        widget.on_input(&press(KeyCode::KeyW, true), t0);
        widget.on_input(&press(KeyCode::KeyA, true), t0);
        widget.on_input(&press(KeyCode::KeyA, false), t0);
        widget.reset();
        assert!(!widget.is_animating(t0));
        assert!(
            widget
                .keys
                .iter()
                .all(|k| matches!(k.state, KeyState::Idle))
        );
    }

    fn full(hidden: &[&str], hide_mode: HideMode) -> KeyboardOptions {
        KeyboardOptions {
            preset: Preset::Full,
            hidden_keys: hidden.iter().map(|s| s.to_string()).collect(),
            hide_mode,
            ..Default::default()
        }
    }

    /// Default preset with the keys from the feature request hidden: 1-4, Tab Q W R, A S D F, Space shown.
    fn wasd_block(options: KeyboardOptions) -> KeyboardWidget {
        let hidden = [
            "Escape",
            "F1",
            "Backquote",
            "KeyE",
            "CapsLock",
            "KeyG",
            "ShiftLeft",
            "KeyZ",
            "KeyX",
            "KeyC",
            "KeyV",
            "ControlLeft",
            "AltLeft",
        ];
        KeyboardWidget::new(
            &font(),
            KeyboardOptions {
                hidden_keys: hidden.iter().map(|s| s.to_string()).collect(),
                hide_mode: HideMode::Collapse,
                ..options
            },
        )
        .unwrap()
    }

    #[test]
    fn keep_stagger_keeps_leading_room() {
        let flat = wasd_block(KeyboardOptions::default());
        assert_eq!(
            rect_of(&flat, KeyCode::Tab).0,
            rect_of(&flat, KeyCode::KeyA).0
        );
        let staggered = wasd_block(KeyboardOptions {
            keep_stagger: true,
            ..Default::default()
        });
        let (tab, a) = (
            rect_of(&staggered, KeyCode::Tab),
            rect_of(&staggered, KeyCode::KeyA),
        );
        assert_eq!(tab.0, PADDING, "Tab row starts at the edge");
        assert_eq!(
            a.0,
            tab.0 + 74.0 + KEY_GAP,
            "A sits right of the hidden Caps"
        );
    }

    #[test]
    fn row_fill_lines_up_the_right_edge() {
        let right = |w: &KeyboardWidget, code| {
            let r = rect_of(w, code);
            r.0 + r.2
        };
        let off = wasd_block(KeyboardOptions::default());
        assert!(right(&off, KeyCode::Digit4) < right(&off, KeyCode::Space));

        for fill in [RowFill::Stretch, RowFill::StretchLast, RowFill::Right] {
            let w = wasd_block(KeyboardOptions {
                row_fill: fill,
                ..Default::default()
            });
            let edge = right(&w, KeyCode::Space);
            for code in [KeyCode::Digit4, KeyCode::KeyR, KeyCode::KeyF] {
                assert!((right(&w, code) - edge).abs() < 0.01, "{fill:?}: {code:?}");
            }
            assert_eq!(w.size, off.size, "{fill:?}: same box");
        }

        let stretch = wasd_block(KeyboardOptions {
            row_fill: RowFill::Stretch,
            ..Default::default()
        });
        let (one, two) = (
            rect_of(&stretch, KeyCode::Digit1),
            rect_of(&stretch, KeyCode::Digit2),
        );
        assert_eq!(one.2, two.2, "stretch: keys of a row stay equal");
        assert!((two.0 - (one.0 + one.2) - KEY_GAP).abs() < 0.01, "gap kept");
    }

    #[test]
    fn border_and_gap_change_the_spacing() {
        let w = KeyboardWidget::new(
            &font(),
            KeyboardOptions {
                outline_width: Some(3.0),
                key_gap: Some(10.0),
                ..Default::default()
            },
        )
        .unwrap();
        let (q, wk, a) = (
            rect_of(&w, KeyCode::KeyQ),
            rect_of(&w, KeyCode::KeyW),
            rect_of(&w, KeyCode::KeyA),
        );
        assert_eq!(q.2, 46.0, "40 + 2 borders");
        assert_eq!(wk.0 - q.0, 46.0 + 10.0);
        assert_eq!(
            a.1 - q.1,
            46.0 + 11.0,
            "rows one px further apart than keys"
        );

        let full = KeyboardWidget::new(
            &font(),
            KeyboardOptions {
                preset: Preset::Full,
                outline_width: Some(3.0),
                key_gap: Some(10.0),
                ..Default::default()
            },
        )
        .unwrap();
        let (plus, n9, n3) = (
            rect_of(&full, KeyCode::NumpadAdd),
            rect_of(&full, KeyCode::Numpad9),
            rect_of(&full, KeyCode::Numpad3),
        );
        assert_eq!(plus.1, n9.1);
        assert_eq!(plus.1 + plus.3, n3.1 - 11.0, "tall key spans two rows");
    }

    #[test]
    fn theme_with_overrides() {
        let options = KeyboardOptions {
            theme: Theme::Neon,
            outline_color: Some([1, 2, 3]),
            fill_opacity: Some(2.0),
            ..Default::default()
        };
        let look = options.look();
        assert_eq!(look.outline_color, [1, 2, 3], "option wins");
        assert_eq!(
            look.pressed_color,
            Theme::Neon.look(Kind::Keyboard).pressed_color
        );
        assert_eq!(look.fill_opacity, 1.0, "clamped");
        assert_eq!(
            KeyboardOptions::default().look(),
            Theme::Classic.look(Kind::Keyboard)
        );
    }

    fn red_w() -> KeyboardOptions {
        let mut key_colors = BTreeMap::new();
        key_colors.insert(
            "KeyW".to_owned(),
            PartColors {
                pressed: Some([255, 0, 0]),
                ..Default::default()
            },
        );
        KeyboardOptions {
            key_colors,
            ..Default::default()
        }
    }

    #[test]
    fn key_colors_reach_their_key() {
        let w = KeyboardWidget::new(&font(), red_w()).unwrap();
        let colors = |code| w.keys.iter().find(|k| k.code == code).unwrap().colors;
        assert_eq!(colors(KeyCode::KeyW).pressed, Some([255, 0, 0]));
        assert_eq!(colors(KeyCode::KeyA), PartColors::default());

        let mut bad = red_w();
        bad.key_colors
            .insert("KeyWW".to_owned(), PartColors::default());
        let err = KeyboardWidget::new(&font(), bad).err().unwrap();
        assert!(err.to_string().contains("KeyWW") && err.to_string().contains("key_colors"));
    }

    #[test]
    fn held_key_uses_its_own_color() {
        let mut w = KeyboardWidget::new(&font(), red_w()).unwrap();
        let now = Instant::now();
        w.on_input(&press(KeyCode::KeyW, true), now);
        w.on_input(&press(KeyCode::KeyA, true), now);
        let (x, y, ..) = rect_of(&w, KeyCode::KeyW);
        let (ax, ay, ..) = rect_of(&w, KeyCode::KeyA);
        let (pw, ph) = (w.size.0.ceil() as u32, w.size.1.ceil() as u32);
        let mut pixmap = tiny_skia::Pixmap::new(pw, ph).unwrap();
        w.draw(
            &mut Canvas {
                pixmap: &mut pixmap,
                highlight: None,
                scale: 1.0,
                glow: &mut crate::render::glow::GlowCache::default(),
            },
            (0.0, 0.0),
            now,
        );
        // Corner of the fill, clear of the label.
        let at = |x: f32, y: f32| {
            pixmap
                .pixel(x as u32 + 6, y as u32 + 6)
                .unwrap()
                .demultiply()
        };
        let (wp, ap) = (at(x, y), at(ax, ay));
        assert_eq!((wp.red(), wp.green(), wp.blue()), (255, 0, 0), "W: own red");
        assert_eq!(
            (ap.red(), ap.green(), ap.blue()),
            (45, 160, 38),
            "A: theme green"
        );
    }

    #[test]
    fn outline_shadow_darkens_around_the_outline() {
        let render = |shadow: bool| {
            let w = KeyboardWidget::new(
                &font(),
                KeyboardOptions {
                    outline_shadow: Some(shadow),
                    ..Default::default()
                },
            )
            .unwrap();
            let (pw, ph) = (w.size.0.ceil() as u32, w.size.1.ceil() as u32);
            let mut pixmap = tiny_skia::Pixmap::new(pw, ph).unwrap();
            w.draw(
                &mut Canvas {
                    pixmap: &mut pixmap,
                    highlight: None,
                    scale: 1.0,
                    glow: &mut crate::render::glow::GlowCache::default(),
                },
                (0.0, 0.0),
                Instant::now(),
            );
            let (x, y, ..) = rect_of(&w, KeyCode::KeyQ);
            // Just outside the key's top edge.
            pixmap.pixel(x as u32 + 20, y as u32 - 1).unwrap()
        };
        assert_eq!(render(false).alpha(), 0);
        let dark = render(true);
        assert!(dark.alpha() > 100 && dark.red() < 20, "{dark:?}");
    }

    #[test]
    fn every_theme_builds_with_both_presets() {
        for theme in [
            Theme::Classic,
            Theme::Square,
            Theme::Mono,
            Theme::Neon,
            Theme::Sunset,
            Theme::SolidKeys,
            Theme::Pill,
        ] {
            for preset in [Preset::Default, Preset::Full] {
                let w = KeyboardWidget::new(
                    &font(),
                    KeyboardOptions {
                        preset,
                        theme,
                        ..Default::default()
                    },
                )
                .unwrap();
                assert!(w.keys.iter().all(|k| k.label.is_some()), "{theme:?}");
            }
        }
    }

    fn rect_of(widget: &KeyboardWidget, code: KeyCode) -> (f32, f32, f32, f32) {
        widget.keys.iter().find(|k| k.code == code).unwrap().rect
    }

    #[test]
    fn hidden_keys_by_mode() {
        let all = KeyboardWidget::new(&font(), full(&[], HideMode::Crop)).unwrap();
        let wasd = ["KeyW", "KeyA", "KeyS", "KeyD"];
        let others: Vec<&str> = all
            .keys
            .iter()
            .map(|k| format!("{:?}", k.code))
            .filter(|n| !wasd.contains(&n.as_str()))
            .map(|n| &*n.leak())
            .collect();

        let keep = KeyboardWidget::new(&font(), full(&others, HideMode::Keep)).unwrap();
        assert_eq!(keep.keys.len(), 4);
        assert_eq!(keep.size, all.size, "keep: full size");
        assert_eq!(rect_of(&keep, KeyCode::KeyW), rect_of(&all, KeyCode::KeyW));

        let crop = KeyboardWidget::new(&font(), full(&others, HideMode::Crop)).unwrap();
        let (a, w) = (rect_of(&crop, KeyCode::KeyA), rect_of(&crop, KeyCode::KeyW));
        assert_eq!(
            (a.0, w.1),
            (PADDING, PADDING),
            "crop: shown keys moved to the corner"
        );
        assert!(w.0 > a.0, "crop keeps the stagger: W sits right of A");
        assert!(crop.size.0 < all.size.0 / 3.0 && crop.size.1 < all.size.1 / 2.0);

        let collapse = KeyboardWidget::new(&font(), full(&others, HideMode::Collapse)).unwrap();
        let (a, w) = (
            rect_of(&collapse, KeyCode::KeyA),
            rect_of(&collapse, KeyCode::KeyW),
        );
        assert_eq!(a.0, w.0, "collapse: both rows start at the left edge");
        assert_eq!(a.1 - w.1, 49.0, "collapse: empty rows removed");
    }

    #[test]
    fn hidden_key_names_are_checked() {
        let err = KeyboardWidget::new(&font(), full(&["KeyWW"], HideMode::Crop))
            .err()
            .unwrap();
        assert!(err.to_string().contains("KeyWW"));
        // Full-layout names are fine on the small preset too (ignored there).
        let small = KeyboardOptions {
            hidden_keys: vec!["Numpad7".into()],
            ..Default::default()
        };
        assert!(KeyboardWidget::new(&font(), small).is_ok());
        let everything: Vec<String> = KeyboardWidget::new(&font(), KeyboardOptions::default())
            .unwrap()
            .keys
            .iter()
            .map(|k| format!("{:?}", k.code))
            .collect();
        let none_left = KeyboardOptions {
            hidden_keys: everything,
            ..Default::default()
        };
        assert!(KeyboardWidget::new(&font(), none_left).is_err());
    }

    #[test]
    fn layout_info_lists_every_key() {
        let info = layout_info(Preset::Default);
        assert_eq!(info.keys.len(), 26);
        assert_eq!(info.keys[0].name, "Escape");
        assert_eq!(info.keys[0].label, "Esc");
    }

    #[test]
    fn unknown_key_is_ignored() {
        let mut widget = KeyboardWidget::new(&font(), KeyboardOptions::default()).unwrap();
        assert!(!widget.on_input(&press(KeyCode::F12, true), Instant::now()));
    }
}
