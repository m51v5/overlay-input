//! Colors and shape shared by the keyboard, mouse and gamepad: themes, per-part colors, the outline shadow.

use std::collections::BTreeMap;

use tiny_skia::{
    Color, FillRule, Mask, Paint, Pixmap, PixmapPaint, PremultipliedColorU8, Stroke, Transform,
};

use crate::render::glow::{Sprite, blur_into_color};
use crate::render::svg::SvgShape;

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
pub enum Theme {
    /// Today's look: white outlines, green press.
    #[default]
    Classic,
    /// Classic with square key corners.
    Square,
    /// White on a dark fill; held parts turn white.
    Mono,
    /// Cyan outlines, pink press, strong glow.
    Neon,
    /// Warm orange and red.
    Sunset,
    /// Dark filled parts with a thin grey outline, blue press.
    SolidKeys,
    /// Round keys, yellow press, bold labels.
    Pill,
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
pub enum PressEffect {
    /// Only the color changes.
    #[default]
    None,
    /// The pressed color sits a little inside the outline.
    Inset,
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
pub enum KeyFont {
    #[default]
    Calibri,
    SegoeUi,
    Bahnschrift,
    Consolas,
    Verdana,
    ArialBlack,
}

impl KeyFont {
    /// Font file in `%WINDIR%\Fonts`, then fallbacks for symbols and missing fonts.
    pub fn files(self) -> [&'static str; 4] {
        let primary = match self {
            KeyFont::Calibri => "calibri.ttf",
            KeyFont::SegoeUi => "segoeui.ttf",
            KeyFont::Bahnschrift => "bahnschrift.ttf",
            KeyFont::Consolas => "consola.ttf",
            KeyFont::Verdana => "verdana.ttf",
            KeyFont::ArialBlack => "ariblk.ttf",
        };
        [primary, "seguisym.ttf", "segoeui.ttf", "arial.ttf"]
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
pub enum FontWeight {
    Regular,
    #[default]
    Medium,
    Bold,
}

/// Every color and shape value; a theme gives all of them, options override single ones.
/// Field names match the options, so the settings page can show a theme's values.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct Look {
    pub outline_color: [u8; 3],
    pub label_color: [u8; 3],
    pub fill_color: [u8; 3],
    pub fill_opacity: f32,
    pub pressed_color: [u8; 3],
    pub pressed_label_color: [u8; 3],
    pub release_color: [u8; 3],
    pub release_fade_ms: u64,
    pub glow: bool,
    pub glow_color: [u8; 3],
    pub glow_blur: f32,
    pub glow_spread: f32,
    pub outline_shadow: bool,
    pub shadow_color: [u8; 3],
    /// Mouse and gamepad: line width times the art's.
    pub outline_scale: f32,
    // Keyboard only.
    pub corner_radius: f32,
    pub outline_width: f32,
    pub key_gap: f32,
    pub press_effect: PressEffect,
    pub font: KeyFont,
    pub font_size: f32,
    pub font_weight: FontWeight,
}

const CLASSIC: Look = Look {
    outline_color: [255, 255, 255],
    label_color: [255, 255, 255],
    fill_color: [0, 0, 0],
    fill_opacity: 0.0,
    pressed_color: [45, 160, 38],
    pressed_label_color: [255, 255, 255],
    release_color: [150, 207, 19],
    release_fade_ms: 500,
    glow: true,
    glow_color: [35, 173, 255],
    glow_blur: 8.0,
    glow_spread: 3.0,
    outline_shadow: false,
    shadow_color: [0, 0, 0],
    outline_scale: 1.0,
    corner_radius: 10.0,
    outline_width: 2.0,
    key_gap: 4.0,
    press_effect: PressEffect::None,
    font: KeyFont::Calibri,
    font_size: 20.0,
    font_weight: FontWeight::Medium,
};

/// Which widget a look is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Keyboard,
    /// Mouse and gamepad, drawn from SVG art.
    Art,
}

impl Theme {
    pub fn look(self, kind: Kind) -> Look {
        let look = match self {
            Theme::Classic => CLASSIC,
            Theme::Square => Look {
                corner_radius: 0.0,
                ..CLASSIC
            },
            Theme::Mono => Look {
                fill_opacity: 0.35,
                pressed_color: [255, 255, 255],
                pressed_label_color: [17, 17, 17],
                release_color: [255, 255, 255],
                glow_color: [255, 255, 255],
                glow_blur: 12.0,
                glow_spread: 1.0,
                ..CLASSIC
            },
            Theme::Neon => Look {
                outline_color: [0, 229, 255],
                label_color: [159, 246, 255],
                fill_color: [0, 26, 34],
                fill_opacity: 0.45,
                pressed_color: [255, 43, 214],
                release_color: [122, 43, 255],
                glow_color: [255, 43, 214],
                glow_blur: 16.0,
                glow_spread: 4.0,
                corner_radius: 6.0,
                ..CLASSIC
            },
            Theme::Sunset => Look {
                outline_color: [255, 184, 107],
                label_color: [255, 231, 194],
                fill_color: [42, 16, 32],
                fill_opacity: 0.5,
                pressed_color: [255, 94, 91],
                release_color: [255, 184, 107],
                glow_color: [255, 94, 91],
                corner_radius: 14.0,
                ..CLASSIC
            },
            Theme::SolidKeys => Look {
                outline_color: [58, 63, 75],
                label_color: [230, 232, 238],
                fill_color: [28, 31, 38],
                fill_opacity: 0.9,
                pressed_color: [79, 140, 255],
                release_color: [79, 140, 255],
                glow_color: [79, 140, 255],
                glow_blur: 10.0,
                glow_spread: 2.0,
                corner_radius: 8.0,
                outline_width: 1.0,
                press_effect: PressEffect::Inset,
                ..CLASSIC
            },
            Theme::Pill => Look {
                fill_color: [255, 255, 255],
                fill_opacity: 0.08,
                pressed_color: [255, 210, 63],
                pressed_label_color: [26, 26, 26],
                release_color: [255, 210, 63],
                glow_color: [255, 210, 63],
                glow_blur: 12.0,
                glow_spread: 2.0,
                corner_radius: 22.0,
                key_gap: 6.0,
                font: KeyFont::Bahnschrift,
                font_weight: FontWeight::Bold,
                ..CLASSIC
            },
        };
        match kind {
            Kind::Keyboard => look,
            // Today's mouse and gamepad: green glow, short fade; thin dark lines vanish on the art.
            Kind::Art => Look {
                release_fade_ms: 250,
                glow_color: match self {
                    Theme::Classic | Theme::Square => look.pressed_color,
                    _ => look.glow_color,
                },
                outline_color: match self {
                    Theme::SolidKeys => [138, 147, 166],
                    _ => look.outline_color,
                },
                ..look
            },
        }
    }
}

/// Value an unset look option has under `theme` (a profile value such as `"neon"`), for the settings page.
pub fn theme_value(
    widget: &str,
    theme: Option<&serde_json::Value>,
    key: &str,
) -> Option<serde_json::Value> {
    let kind = match widget {
        "keyboard" => Kind::Keyboard,
        "mouse" | "gamepad" => Kind::Art,
        _ => return None,
    };
    let theme: Theme = theme
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    serde_json::to_value(theme.look(kind))
        .ok()?
        .get(key)
        .cloned()
}

/// Copies every set option onto the look: `overrides!(look, options, field, ...)`.
macro_rules! overrides {
    ($look:ident, $options:expr, $($field:ident),* $(,)?) => {
        $(if let Some(v) = $options.$field {
            $look.$field = v;
        })*
    };
}
pub(crate) use overrides;

impl Look {
    /// Keeps values in range after options were applied.
    pub fn clamped(mut self) -> Self {
        self.fill_opacity = self.fill_opacity.clamp(0.0, 1.0);
        for v in [
            &mut self.glow_blur,
            &mut self.glow_spread,
            &mut self.corner_radius,
            &mut self.outline_width,
            &mut self.key_gap,
        ] {
            *v = v.max(0.0);
        }
        self.outline_scale = self.outline_scale.max(0.1);
        self
    }
}

/// Colors of one key or button; unset ones follow the theme.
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
#[serde(deny_unknown_fields)]
pub struct PartColors {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressed: Option<[u8; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline: Option<[u8; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<[u8; 3]>,
}

/// Errors on a part name that isn't in `known`.
pub fn check_parts(
    parts: &BTreeMap<String, PartColors>,
    known: &[&str],
    option: &str,
) -> anyhow::Result<()> {
    if let Some(name) = parts.keys().find(|n| !known.contains(&n.as_str())) {
        anyhow::bail!(
            "unknown part {name:?} in {option} (known: {})",
            known.join(", ")
        );
    }
    Ok(())
}

pub fn color(rgb: [u8; 3], alpha: f32) -> Color {
    let [r, g, b] = rgb.map(|c| c as f32 / 255.0);
    Color::from_rgba(r, g, b, alpha.clamp(0.0, 1.0)).unwrap_or(Color::TRANSPARENT)
}

/// `top` source-over `bottom`, both straight alpha.
pub fn over(top: Color, bottom: Color) -> Color {
    let (ta, ba) = (top.alpha(), bottom.alpha());
    let a = ta + ba * (1.0 - ta);
    if a <= 0.0 {
        return Color::TRANSPARENT;
    }
    let mix = |t: f32, b: f32| (t * ta + b * ba * (1.0 - ta)) / a;
    Color::from_rgba(
        mix(top.red(), bottom.red()),
        mix(top.green(), bottom.green()),
        mix(top.blue(), bottom.blue()),
        a,
    )
    .unwrap_or(top)
}

/// Logical px the shadow's lines are wider than the outlines, in total.
pub const SHADOW_WIDTH: f32 = 3.0;
const SHADOW_BLUR: f32 = 0.8; // sigma, logical px
const SHADOW_GAIN: f32 = 1.6;

/// Recolors art drawn in white: white lines take `outline`, white fills `label`; line widths times `scale`.
pub fn recolor(shape: &mut SvgShape, outline: [u8; 3], label: [u8; 3], scale: f32) {
    let white = |c: &Color| c.red() > 0.99 && c.green() > 0.99 && c.blue() > 0.99;
    let with = |rgb: [u8; 3], c: &Color| color(rgb, c.alpha());
    if let Some((c, stroke)) = &mut shape.stroke {
        if white(c) {
            *c = with(outline, c);
        }
        stroke.width *= scale;
    }
    if let Some(c) = &mut shape.fill
        && white(c)
    {
        *c = with(label, c);
    }
}

/// Draws `shapes` (with `ts`) as the shadow's wide white lines; `make_shadow` darkens them after.
pub fn draw_shadow_lines<'a>(
    layer: &mut Pixmap,
    ts: Transform,
    shapes: impl IntoIterator<Item = &'a SvgShape>,
) {
    let mut white = Paint::default();
    white.set_color(Color::WHITE);
    for shape in shapes {
        if let Some((_, stroke)) = &shape.stroke {
            let wide = Stroke {
                width: stroke.width + SHADOW_WIDTH,
                ..stroke.clone()
            };
            layer.stroke_path(&shape.path, &white, &wide, ts, None);
        }
        if shape.fill.is_some() {
            let edge = Stroke {
                width: SHADOW_WIDTH,
                ..Default::default()
            };
            layer.fill_path(&shape.path, &white, FillRule::Winding, ts, None);
            layer.stroke_path(&shape.path, &white, &edge, ts, None);
        }
    }
}

/// Shadow of moving parts as a sprite, drawn wherever the parts are; offset is from the widget origin.
pub fn shadow_sprite(parts: &[&SvgShape], scale: f32, rgb: [u8; 3]) -> Sprite {
    let pad = (SHADOW_WIDTH + 4.0 * SHADOW_BLUR) * scale;
    let bounds = parts
        .iter()
        .map(|s| s.path.bounds())
        .reduce(|a, b| a.join(&b).unwrap_or(a));
    let Some(bounds) = bounds else {
        return Sprite {
            pixmap: Pixmap::new(1, 1).expect("1x1"),
            offset: (0, 0),
        };
    };
    let (bx, by) = (
        (bounds.left() * scale).floor(),
        (bounds.top() * scale).floor(),
    );
    let w = (bounds.width() * scale).ceil() + 2.0 * pad + 2.0;
    let h = (bounds.height() * scale).ceil() + 2.0 * pad + 2.0;
    let mut pixmap = Pixmap::new(w as u32, h as u32).expect("shadow sprite size");
    let ts = Transform::from_row(scale, 0.0, 0.0, scale, pad - bx, pad - by);
    draw_shadow_lines(&mut pixmap, ts, parts.iter().copied());
    make_shadow(&mut pixmap, scale, rgb);
    Sprite {
        pixmap,
        offset: ((bx - pad) as i32, (by - pad) as i32),
    }
}

/// Draws a sprite with its owner's origin at physical `(x, y)`, through an optional clip mask.
pub fn blit_masked(
    pixmap: &mut Pixmap,
    sprite: &Sprite,
    x: f32,
    y: f32,
    opacity: f32,
    mask: Option<&Mask>,
) {
    pixmap.draw_pixmap(
        x.round() as i32 + sprite.offset.0,
        y.round() as i32 + sprite.offset.1,
        sprite.pixmap.as_ref(),
        &PixmapPaint {
            opacity,
            ..Default::default()
        },
        Transform::identity(),
        mask,
    );
}

/// Turns lines drawn (in any color, `SHADOW_WIDTH` wider) into `layer` into a soft dark edge of `rgb`.
pub fn make_shadow(layer: &mut Pixmap, scale: f32, rgb: [u8; 3]) {
    blur_into_color(layer, SHADOW_BLUR * scale, rgb);
    for px in layer.pixels_mut() {
        let a = ((px.alpha() as f32 * SHADOW_GAIN).min(255.0)) as u8;
        let pm = |c: u8| ((c as u16 * a as u16 + 127) / 255) as u8;
        *px = PremultipliedColorU8::from_rgba(pm(rgb[0]), pm(rgb[1]), pm(rgb[2]), a)
            .unwrap_or(PremultipliedColorU8::TRANSPARENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn art_keeps_todays_green_glow() {
        let art = Theme::Classic.look(Kind::Art);
        assert_eq!(art.glow_color, CLASSIC.pressed_color);
        assert_eq!(art.release_fade_ms, 250);
        assert_eq!(Theme::Neon.look(Kind::Art).glow_color, [255, 43, 214]);
        assert_eq!(Theme::Classic.look(Kind::Keyboard), CLASSIC);
    }

    #[test]
    fn theme_values_for_the_settings_page() {
        assert_eq!(
            theme_value("keyboard", Some(&"neon".into()), "outline_color"),
            Some(serde_json::json!([0, 229, 255]))
        );
        assert_eq!(
            theme_value("mouse", None, "release_fade_ms"),
            Some(serde_json::json!(250))
        );
        assert_eq!(
            theme_value("keyboard", Some(&"solid-keys".into()), "press_effect"),
            Some(serde_json::json!("inset"))
        );
        assert_eq!(theme_value("keyboard", None, "preset"), None);
        assert_eq!(theme_value("mouse-speed", None, "outline_color"), None);
    }

    #[test]
    fn over_blends_straight_alpha() {
        let red = color([255, 0, 0], 0.5);
        let blue = color([0, 0, 255], 1.0);
        let out = over(red, blue);
        assert_eq!(out.alpha(), 1.0);
        assert!((out.red() - 0.5).abs() < 1e-4 && (out.blue() - 0.5).abs() < 1e-4);
        assert_eq!(over(red, Color::TRANSPARENT), red);
    }

    #[test]
    fn part_names_are_checked() {
        let mut parts = BTreeMap::new();
        parts.insert("left".to_owned(), PartColors::default());
        assert!(check_parts(&parts, &["left", "right"], "button_colors").is_ok());
        parts.insert("lefty".to_owned(), PartColors::default());
        let err = check_parts(&parts, &["left", "right"], "button_colors").unwrap_err();
        assert!(err.to_string().contains("lefty"));
    }
}
