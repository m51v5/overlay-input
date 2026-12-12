//! Mouse widget, drawn from `mouse.svg`: held button fills and glows, fades on release;
//! wheel arrows slide and fade. Addition: scrolling lights the wheel half in the scroll direction.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use anyhow::Result;
use tiny_skia::{Color, FillRule, Mask, Paint, PathBuilder, Rect, Transform};

use super::look::{self, Kind, Look, PartColors, Theme, color, over, overrides};
use super::{Canvas, StaticLayer, Widget};
use crate::input::{InputEvent, MouseButton};
use crate::render::glow::{GlowCache, Sprite};
use crate::render::svg::{self, SvgShape};

const SVG: &str = include_str!("../../assets/widgets/mouse.svg");
const MARGIN: f32 = 10.0; // div.mouse margin
const WIDTH: f32 = 200.0; // object width
const SCROLL_TIME: Duration = Duration::from_millis(250);
const SCROLL_FADE: Duration = Duration::from_millis(250);
const SCROLL_SHIFT: f32 = 10.0; // svg units
const GLOW_STD_DEV: f32 = 10.0; // svg units

/// Element ids in mouse.svg and their `button_colors` names; Mouse4/5 = X1/X2.
const BUTTONS: [(&str, MouseButton, &str); 5] = [
    ("Mouse1", MouseButton::Left, "left"),
    ("Mouse2", MouseButton::Right, "right"),
    ("Mouse3", MouseButton::Middle, "middle"),
    ("Mouse4", MouseButton::Back, "back"),
    ("Mouse5", MouseButton::Forward, "forward"),
];
const MIDDLE: usize = 2;
const SCROLL_UP: usize = 0;
const SCROLL_DOWN: usize = 1;

#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct MouseOptions {
    /// Light the wheel half in the scroll direction while scrolling, then fade.
    pub scroll_highlight: bool,
    /// Scroll highlight color; differs from the click green so the two never look alike.
    #[schemars(extend("format" = "color"))]
    pub scroll_color: [u8; 3],
    /// Colors to start from; the options below override single values.
    pub theme: Theme,
    /// Lines of the mouse.
    #[schemars(extend("format" = "color"))]
    pub outline_color: Option<[u8; 3]>,
    /// Line width, times the drawing's.
    #[schemars(range(min = 0.5, max = 3.0))]
    pub outline_scale: Option<f32>,
    /// Dark edge around the lines, so they stay readable on light backgrounds.
    pub outline_shadow: Option<bool>,
    #[schemars(extend("format" = "color"))]
    pub shadow_color: Option<[u8; 3]>,
    /// Inside of buttons that aren't pressed.
    #[schemars(extend("format" = "color"))]
    pub fill_color: Option<[u8; 3]>,
    /// 0 leaves buttons see-through.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub fill_opacity: Option<f32>,
    /// Inside of held buttons.
    #[schemars(extend("format" = "color"))]
    pub pressed_color: Option<[u8; 3]>,
    /// Color that fades out after a button is let go.
    #[schemars(extend("format" = "color"))]
    pub release_color: Option<[u8; 3]>,
    /// How long the release color takes to fade; 0 turns it off.
    #[schemars(range(min = 0.0, max = 3000.0))]
    pub release_fade_ms: Option<u64>,
    /// Glow around held buttons.
    pub glow: Option<bool>,
    #[schemars(extend("format" = "color"))]
    pub glow_color: Option<[u8; 3]>,
    /// Colors of single buttons: `{ left = { pressed = [255, 0, 0], outline = [...] } }`; no `label` (the mouse has none).
    #[schemars(extend(
        "format" = "part-colors",
        "x-parts" = ["left", "right", "middle", "back", "forward"],
        "x-slots" = ["pressed", "outline"]
    ))]
    pub button_colors: BTreeMap<String, PartColors>,
}

impl Default for MouseOptions {
    fn default() -> Self {
        Self {
            scroll_highlight: true,
            scroll_color: [35, 173, 255], // keyboard glow blue
            theme: Theme::Classic,
            outline_color: None,
            outline_scale: None,
            outline_shadow: None,
            shadow_color: None,
            fill_color: None,
            fill_opacity: None,
            pressed_color: None,
            release_color: None,
            release_fade_ms: None,
            glow: None,
            glow_color: None,
            button_colors: BTreeMap::new(),
        }
    }
}

impl MouseOptions {
    /// The theme's look with the set options on top.
    pub fn look(&self) -> Look {
        let mut look = self.theme.look(Kind::Art);
        overrides!(
            look,
            self,
            outline_color,
            outline_scale,
            outline_shadow,
            shadow_color,
            fill_color,
            fill_opacity,
            pressed_color,
            release_color,
            release_fade_ms,
            glow,
            glow_color,
        );
        look.clamped()
    }
}

type MaskKey = (u32, u32, [u32; 6]);

enum Role {
    Static,
    Button(usize),
    Scroll(usize),
}

#[derive(Clone, Copy)]
enum ButtonState {
    Idle,
    Held,
    Released(Instant),
}

pub struct MouseWidget {
    shapes: Vec<(SvgShape, Role)>,
    buttons: [ButtonState; 5],
    scroll: [Option<Instant>; 2],
    scroll_highlight: bool,
    scroll_color: [u8; 3],
    look: Look,
    /// Each button's own colors from `button_colors`.
    colors: [PartColors; 5],
    /// Wheel top/bottom halves as clip masks, cached per target size and transform.
    half_masks: RefCell<Option<(MaskKey, [Option<Mask>; 2])>>,
    /// Shadow of everything but the wheel arrows.
    shadow: StaticLayer,
    size: (f32, f32),
    /// SVG user unit in logical px.
    unit: f32,
}

impl MouseWidget {
    pub fn new(options: MouseOptions) -> Result<Self> {
        let names: Vec<&str> = BUTTONS.iter().map(|(_, _, n)| *n).collect();
        look::check_parts(&options.button_colors, &names, "button_colors")?;
        let colors: [PartColors; 5] = std::array::from_fn(|i| {
            let name = BUTTONS[i].2;
            options.button_colors.get(name).copied().unwrap_or_default()
        });
        let look = options.look();
        let image = svg::load(SVG, WIDTH, (MARGIN, MARGIN))?;
        let shapes = image
            .shapes
            .into_iter()
            .map(|mut shape| {
                let role = if shape.has_id("MouseScrollUp") {
                    Role::Scroll(SCROLL_UP)
                } else if shape.has_id("MouseScrollDown") {
                    Role::Scroll(SCROLL_DOWN)
                } else if let Some(i) = BUTTONS.iter().position(|(id, ..)| shape.has_id(id)) {
                    Role::Button(i)
                } else {
                    Role::Static
                };
                let own = match role {
                    Role::Button(i) => colors[i],
                    _ => PartColors::default(),
                };
                look::recolor(
                    &mut shape,
                    own.outline.unwrap_or(look.outline_color),
                    own.label.unwrap_or(look.label_color),
                    look.outline_scale,
                );
                (shape, role)
            })
            .collect();
        Ok(Self {
            shapes,
            buttons: [ButtonState::Idle; 5],
            scroll: [None; 2],
            scroll_highlight: options.scroll_highlight,
            scroll_color: options.scroll_color,
            look,
            colors,
            half_masks: RefCell::new(None),
            shadow: StaticLayer::default(),
            size: (WIDTH + 2.0 * MARGIN, image.size.1 + 2.0 * MARGIN),
            unit: image.unit,
        })
    }

    fn release_fade(&self) -> Duration {
        Duration::from_millis(self.look.release_fade_ms)
    }

    /// Scroll highlight strength for a direction: full while scrolling, then fades out.
    fn scroll_alpha(&self, dir: usize, now: Instant) -> f32 {
        let Some(t) = self.scroll[dir].filter(|_| self.scroll_highlight) else {
            return 0.0;
        };
        let elapsed = now.saturating_duration_since(t);
        if elapsed < SCROLL_TIME {
            1.0
        } else {
            1.0 - progress(now, t + SCROLL_TIME, SCROLL_FADE)
        }
    }

    /// Fills the wheel half for each active scroll direction (top = up, bottom = down).
    fn draw_scroll_halves(
        &self,
        canvas: &mut Canvas,
        wheel: &SvgShape,
        ts: Transform,
        now: Instant,
    ) {
        let alphas = [
            self.scroll_alpha(SCROLL_UP, now),
            self.scroll_alpha(SCROLL_DOWN, now),
        ];
        if alphas.iter().all(|a| *a <= 0.0) {
            return;
        }
        let (w, h) = (canvas.pixmap.width(), canvas.pixmap.height());
        let key: MaskKey = (
            w,
            h,
            [ts.sx, ts.kx, ts.ky, ts.sy, ts.tx, ts.ty].map(f32::to_bits),
        );
        let mut cache = self.half_masks.borrow_mut();
        if cache.as_ref().is_none_or(|(k, _)| *k != key) {
            let b = wheel.path.bounds();
            let half = |top: f32| {
                let rect =
                    Rect::from_xywh(b.left() - 1.0, top, b.width() + 2.0, b.height() / 2.0 + 1.0)?;
                let mut mask = Mask::new(w, h)?;
                mask.fill_path(&PathBuilder::from_rect(rect), FillRule::Winding, true, ts);
                Some(mask)
            };
            let mid = b.top() + b.height() / 2.0;
            *cache = Some((key, [half(b.top() - 1.0), half(mid)]));
        }
        let Some((_, masks)) = cache.as_ref() else {
            return;
        };
        let [r, g, bl] = self.scroll_color;
        for (dir, alpha) in alphas.into_iter().enumerate() {
            if let (true, Some(mask)) = (alpha > 0.0, &masks[dir]) {
                let mut paint = Paint::default();
                paint.set_color(Color::from_rgba8(r, g, bl, (alpha * 255.0).round() as u8));
                canvas.highlight().fill_path(
                    &wheel.path,
                    &paint,
                    FillRule::Winding,
                    ts,
                    Some(mask),
                );
            }
        }
    }

    fn parts(&self, f: impl Fn(&Role) -> bool) -> Vec<&SvgShape> {
        self.shapes
            .iter()
            .filter(|(_, r)| f(r))
            .map(|(s, _)| s)
            .collect()
    }

    fn glow_color(&self, button: usize) -> [u8; 3] {
        self.colors[button].pressed.unwrap_or(self.look.glow_color)
    }

    fn glow_sprite(&self, button: usize, scale: f32) -> Sprite {
        let parts = self.parts(|r| matches!(r, Role::Button(b) if *b == button));
        svg::glow_sprite(
            &parts,
            self.glow_color(button),
            GLOW_STD_DEV,
            self.unit,
            scale,
        )
    }

    /// Fill of a button shape: pressed, fading, or the idle fill.
    fn button_fill(&self, b: usize, now: Instant) -> Option<Color> {
        let look = &self.look;
        let own = self.colors[b].pressed;
        let idle = (look.fill_opacity > 0.0).then(|| color(look.fill_color, look.fill_opacity));
        match self.buttons[b] {
            ButtonState::Idle => idle,
            ButtonState::Held => Some(color(own.unwrap_or(look.pressed_color), 1.0)),
            ButtonState::Released(t) => {
                let p = progress(now, t, self.release_fade());
                if p < 1.0 {
                    let fade = color(own.unwrap_or(look.release_color), 1.0 - p);
                    Some(idle.map_or(fade, |idle| over(fade, idle)))
                } else {
                    idle
                }
            }
        }
    }

    /// Dark edges: the cached still parts, then the wheel arrows where they are now.
    fn draw_shadow(&self, canvas: &mut Canvas, origin: (f32, f32), now: Instant) {
        let s = canvas.scale;
        let rgb = self.look.shadow_color;
        self.shadow
            .blit(canvas.pixmap, self.size, origin, s, |layer, ts| {
                let still = self
                    .shapes
                    .iter()
                    .filter(|(_, r)| !matches!(r, Role::Scroll(_)))
                    .map(|(s, _)| s);
                look::draw_shadow_lines(layer, ts, still);
                look::make_shadow(layer, s, rgb);
            });
        for dir in [SCROLL_UP, SCROLL_DOWN] {
            let Some((p, shift)) = self.arrow(dir, now) else {
                continue;
            };
            let (pixmap, cache) = (&mut *canvas.pixmap, &mut *canvas.glow);
            let sprite = cache.sprite(&format!("mouse-shadow-arrow-{dir}-{rgb:?}"), s, || {
                look::shadow_sprite(
                    &self.parts(|r| matches!(r, Role::Scroll(d) if *d == dir)),
                    s,
                    rgb,
                )
            });
            look::blit_masked(
                pixmap,
                sprite,
                origin.0 * s,
                (origin.1 + shift) * s,
                1.0 - p,
                None,
            );
        }
    }

    /// Wheel arrow animation: progress and vertical shift in logical px, while it shows.
    fn arrow(&self, dir: usize, now: Instant) -> Option<(f32, f32)> {
        let t = self.scroll[dir]?;
        let p = progress(now, t, SCROLL_TIME);
        let sign = if dir == SCROLL_UP { -1.0 } else { 1.0 };
        (p < 1.0).then_some((p, sign * SCROLL_SHIFT * p * self.unit))
    }
}

impl Widget for MouseWidget {
    fn size(&self) -> (f32, f32) {
        self.size
    }

    fn on_input(&mut self, event: &InputEvent, now: Instant) -> bool {
        match *event {
            InputEvent::MouseButton { button, pressed } => {
                let Some(i) = BUTTONS.iter().position(|(_, b, _)| *b == button) else {
                    return false;
                };
                self.buttons[i] = match (pressed, self.buttons[i]) {
                    (true, _) => ButtonState::Held,
                    (false, ButtonState::Held) => ButtonState::Released(now),
                    (false, state) => state,
                };
                true
            }
            InputEvent::MouseWheel { y, .. } if y != 0.0 => {
                self.scroll[if y > 0.0 { SCROLL_UP } else { SCROLL_DOWN }] = Some(now);
                true
            }
            _ => false,
        }
    }

    fn reset(&mut self) {
        self.buttons = [ButtonState::Idle; 5];
        self.scroll = [None; 2];
    }

    fn is_animating(&self, now: Instant) -> bool {
        let fade = self.release_fade();
        let fading = self.buttons.iter().any(
            |b| matches!(b, ButtonState::Released(t) if now.saturating_duration_since(*t) < fade),
        );
        let scrolling = self
            .scroll
            .iter()
            .flatten()
            .any(|t| now.saturating_duration_since(*t) < SCROLL_TIME);
        let wheel_lit = (0..2).any(|dir| self.scroll_alpha(dir, now) > 0.0);
        fading || scrolling || wheel_lit
    }

    fn draw(&self, canvas: &mut Canvas, origin: (f32, f32), now: Instant) {
        let s = canvas.scale;
        let ts = Transform::from_row(s, 0.0, 0.0, s, origin.0 * s, origin.1 * s);
        if self.look.outline_shadow {
            self.draw_shadow(canvas, origin, now);
        }

        for (shape, role) in &self.shapes {
            match *role {
                Role::Static => shape.draw(canvas.pixmap, ts, 1.0, None, None),
                Role::Button(b) => {
                    if matches!(self.buttons[b], ButtonState::Held) && self.look.glow {
                        let (layer, glow) = canvas.highlight_and_glow();
                        let key = format!("mouse-glow-{b}-{:?}", self.glow_color(b));
                        let sprite = glow.sprite(&key, s, || self.glow_sprite(b, s));
                        GlowCache::blit(layer, sprite, origin.0 * s, origin.1 * s, 1.0);
                    }
                    // Wheel halves go over the idle fill but under a press or its fade.
                    let pressed = !matches!(self.buttons[b], ButtonState::Idle);
                    if b == MIDDLE && pressed {
                        self.draw_scroll_halves(canvas, shape, ts, now);
                    }
                    match self.button_fill(b, now) {
                        Some(fill) => {
                            shape.draw_fill(canvas.highlight(), ts, 1.0, Some(fill), None)
                        }
                        None => shape.draw_fill(canvas.pixmap, ts, 1.0, None, None),
                    }
                    if b == MIDDLE && !pressed {
                        self.draw_scroll_halves(canvas, shape, ts, now);
                    }
                    shape.draw_stroke(canvas.pixmap, ts, 1.0, None);
                }
                Role::Scroll(dir) => {
                    if let Some((p, shift)) = self.arrow(dir, now) {
                        let moved = ts.pre_translate(0.0, shift);
                        shape.draw(canvas.highlight(), moved, 1.0 - p, None, None);
                    }
                }
            }
        }
    }
}

/// Linear 0..=1 progress of an animation that started at `start`.
fn progress(now: Instant, start: Instant, duration: Duration) -> f32 {
    if duration.is_zero() {
        return 1.0;
    }
    (now.saturating_duration_since(start).as_secs_f32() / duration.as_secs_f32()).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::snapshot::render_snapshot;

    #[test]
    fn svg_ids_are_found() {
        let widget = MouseWidget::new(MouseOptions::default()).unwrap();
        for b in 0..BUTTONS.len() {
            assert!(
                widget
                    .shapes
                    .iter()
                    .any(|(_, r)| matches!(r, Role::Button(i) if *i == b)),
                "button {b}"
            );
        }
        assert_eq!(
            widget
                .shapes
                .iter()
                .filter(|(_, r)| matches!(r, Role::Scroll(_)))
                .count(),
            6
        );
        assert_eq!(widget.size, (220.0, 300.0));
    }

    #[test]
    fn scroll_lights_its_half_not_the_click_state() {
        let mut widget = MouseWidget::new(MouseOptions::default()).unwrap();
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        widget.on_input(&InputEvent::MouseWheel { x: 0.0, y: -1.0 }, t0);
        assert!(
            matches!(widget.buttons[MIDDLE], ButtonState::Idle),
            "scroll is not a click"
        );
        assert_eq!(widget.scroll_alpha(SCROLL_DOWN, at(100)), 1.0);
        assert_eq!(widget.scroll_alpha(SCROLL_UP, at(100)), 0.0);
        let fading = widget.scroll_alpha(SCROLL_DOWN, at(375));
        assert!(fading > 0.0 && fading < 1.0, "{fading}");
        assert!(widget.is_animating(at(400)));
        assert!(!widget.is_animating(at(500)));

        let off = MouseWidget::new(MouseOptions {
            scroll_highlight: false,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(off.scroll_alpha(SCROLL_DOWN, t0), 0.0);
    }

    #[test]
    fn wheel_animates_then_stops() {
        let mut widget = MouseWidget::new(MouseOptions::default()).unwrap();
        let t0 = Instant::now();
        assert!(widget.on_input(&InputEvent::MouseWheel { x: 0.0, y: 1.0 }, t0));
        assert!(widget.is_animating(t0 + Duration::from_millis(100)));
        assert!(!widget.is_animating(t0 + SCROLL_TIME + SCROLL_FADE));
    }

    fn render(widget: &MouseWidget, now: Instant) -> tiny_skia::Pixmap {
        let (w, h) = (widget.size.0.ceil() as u32, widget.size.1.ceil() as u32);
        let mut pixmap = tiny_skia::Pixmap::new(w, h).unwrap();
        widget.draw(
            &mut Canvas {
                pixmap: &mut pixmap,
                highlight: None,
                scale: 1.0,
                glow: &mut GlowCache::default(),
            },
            (0.0, 0.0),
            now,
        );
        pixmap
    }

    #[test]
    fn colors_reach_lines_and_buttons() {
        let mut button_colors = BTreeMap::new();
        button_colors.insert(
            "left".to_owned(),
            PartColors {
                pressed: Some([255, 0, 0]),
                outline: Some([0, 0, 255]),
                ..Default::default()
            },
        );
        let mut widget = MouseWidget::new(MouseOptions {
            outline_color: Some([0, 255, 0]),
            button_colors,
            ..Default::default()
        })
        .unwrap();
        let stroke_of = |role: fn(&Role) -> bool| {
            let (shape, _) = widget
                .shapes
                .iter()
                .find(|(s, r)| role(r) && s.stroke.is_some())
                .unwrap();
            shape.stroke.as_ref().unwrap().0
        };
        let left = stroke_of(|r| matches!(r, Role::Button(0)));
        let right = stroke_of(|r| matches!(r, Role::Button(1)));
        assert_eq!((left.red(), left.blue()), (0.0, 1.0), "left: own outline");
        assert_eq!(
            (right.red(), right.green()),
            (0.0, 1.0),
            "right: outline_color"
        );
        assert_eq!(
            widget.glow_color(0),
            [255, 0, 0],
            "glow takes the button's color"
        );
        assert_eq!(
            widget.glow_color(1),
            Theme::Classic.look(Kind::Art).glow_color
        );

        let now = Instant::now();
        let press = |button| InputEvent::MouseButton {
            button,
            pressed: true,
        };
        widget.on_input(&press(MouseButton::Left), now);
        let fill = widget.button_fill(0, now).unwrap();
        assert_eq!((fill.red(), fill.green()), (1.0, 0.0));

        let bad = MouseWidget::new(MouseOptions {
            button_colors: [("thumb".to_owned(), PartColors::default())].into(),
            ..Default::default()
        });
        assert!(bad.err().unwrap().to_string().contains("thumb"));
    }

    #[test]
    fn idle_fill_and_fade_time() {
        let widget = MouseWidget::new(MouseOptions {
            fill_opacity: Some(0.5),
            release_fade_ms: Some(0),
            ..Default::default()
        })
        .unwrap();
        let now = Instant::now();
        assert_eq!(widget.button_fill(0, now).unwrap().alpha(), 0.5);
        let mut widget = widget;
        let click = |pressed| InputEvent::MouseButton {
            button: MouseButton::Right,
            pressed,
        };
        widget.on_input(&click(true), now);
        widget.on_input(&click(false), now);
        assert!(!widget.is_animating(now), "fade 0: nothing to animate");
        assert_eq!(
            widget.button_fill(1, now).unwrap().alpha(),
            0.5,
            "back to idle"
        );
    }

    #[test]
    fn outline_shadow_darkens_around_lines() {
        let now = Instant::now();
        let plain = render(&MouseWidget::new(MouseOptions::default()).unwrap(), now);
        let shadowed = render(
            &MouseWidget::new(MouseOptions {
                outline_shadow: Some(true),
                ..Default::default()
            })
            .unwrap(),
            now,
        );
        let dark = |p: &tiny_skia::Pixmap| {
            p.pixels()
                .iter()
                .filter(|px| px.alpha() > 100 && px.red() < 40)
                .count()
        };
        assert_eq!(dark(&plain), 0);
        assert!(dark(&shadowed) > 500, "{}", dark(&shadowed));
    }

    #[test]
    #[ignore = "writes target/snapshots/mouse.png"]
    fn snapshot() {
        let mut widget = MouseWidget::new(MouseOptions::default()).unwrap();
        let now = Instant::now();
        let press = |button, pressed| InputEvent::MouseButton { button, pressed };
        widget.on_input(&press(MouseButton::Left, true), now);
        widget.on_input(&press(MouseButton::Back, true), now);
        widget.on_input(
            &press(MouseButton::Back, false),
            now - Duration::from_millis(80),
        );
        widget.on_input(
            &InputEvent::MouseWheel { x: 0.0, y: -1.0 },
            now - Duration::from_millis(60),
        );
        render_snapshot(&mut widget, "mouse", now);

        let wheel = |y: f32, name: &str| {
            let mut w = MouseWidget::new(MouseOptions::default()).unwrap();
            w.on_input(
                &InputEvent::MouseWheel { x: 0.0, y },
                now - Duration::from_millis(60),
            );
            render_snapshot(&mut w, name, now);
        };
        wheel(1.0, "mouse-scroll-up");
        wheel(-1.0, "mouse-scroll-down");
        let mut click = MouseWidget::new(MouseOptions::default()).unwrap();
        click.on_input(&press(MouseButton::Middle, true), now);
        render_snapshot(&mut click, "mouse-middle-click", now);

        let mut colored = MouseWidget::new(MouseOptions {
            outline_shadow: Some(true),
            button_colors: [("left", [230, 25, 75]), ("right", [67, 99, 216])]
                .into_iter()
                .map(|(n, rgb)| {
                    let colors = PartColors {
                        pressed: Some(rgb),
                        ..Default::default()
                    };
                    (n.to_owned(), colors)
                })
                .collect(),
            ..Default::default()
        })
        .unwrap();
        colored.on_input(&press(MouseButton::Left, true), now);
        colored.on_input(&press(MouseButton::Right, true), now);
        render_snapshot(&mut colored, "mouse-colors", now);
    }
}
