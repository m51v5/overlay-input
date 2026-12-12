//! The stage: the open profile drawn by the overlay's own renderer, big, on a background you pick;
//! click a widget to select it, empty space for placement. "On screen" shows it on its monitor.

use std::time::{Duration, Instant};

use egui::epaint::StrokeKind;
use egui::{
    Color32, ColorImage, Rect, Sense, Stroke, TextureHandle, TextureOptions, Ui, pos2, vec2,
};
use serde_json::Value;

use super::layout::widgets_with_paths;
use super::{BLUE, BORDER, CANVAS, DANGER};
use crate::overlay::MonitorInfo;
use crate::ui::host::{Command, HostView, Outcome, Reply};
use crate::ui::schema::{Forms, humanize};
use crate::ui::tree;

/// Edits settle this long before a new render.
const RENDER_DEBOUNCE: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Background {
    Dark,
    Snow,
    Game,
    Checker,
}

pub struct StageState {
    sample: bool,
    background: Background,
    on_screen: bool,
    texture: Option<TextureHandle>,
    /// Each widget's box in the texture, image px.
    rects: Vec<[f32; 4]>,
    /// Rendered image waiting for upload (results arrive outside the frame).
    pending: Option<(ColorImage, Vec<[f32; 4]>)>,
    /// What was last asked to render, and what the page last showed.
    tried: Option<(Value, bool)>,
    seen: Option<(Value, bool)>,
    changed_at: Instant,
    error: Option<String>,
}

impl Default for StageState {
    fn default() -> Self {
        Self {
            sample: true,
            background: Background::Dark,
            on_screen: false,
            texture: None,
            rects: Vec::new(),
            pending: None,
            tried: None,
            seen: None,
            changed_at: Instant::now(),
            error: None,
        }
    }
}

/// What a frame of the stage asks for.
#[derive(Default)]
pub struct StageOut {
    pub command: Option<Command>,
    /// `Some(None)`: empty space was clicked (placement).
    pub select: Option<Option<Vec<usize>>>,
}

impl StageState {
    pub fn on_result(&mut self, outcome: Outcome) {
        match outcome {
            Ok(Reply::Image { pixmap, rects }) => {
                let size = [pixmap.width() as usize, pixmap.height() as usize];
                self.pending = Some((
                    ColorImage::from_rgba_premultiplied(size, pixmap.data()),
                    rects,
                ));
                self.error = None;
            }
            Ok(_) => {}
            Err(e) => self.error = Some(e),
        }
    }

    /// Close-up / On screen, the backgrounds and sample input.
    pub fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.on_screen, false, "Close-up");
            ui.selectable_value(&mut self.on_screen, true, "On screen");
            ui.separator();
            for (bg, label) in [
                (Background::Dark, "Dark"),
                (Background::Snow, "Snow"),
                (Background::Game, "Game"),
                (Background::Checker, "Checker"),
            ] {
                ui.selectable_value(&mut self.background, bg, label)
                    .on_hover_text("Check it stays readable on this background");
            }
            ui.separator();
            ui.checkbox(&mut self.sample, "Sample input")
                .on_hover_text("Some keys, buttons and a stick held, to judge colors and glow");
        });
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        profile: &Value,
        forms: &Forms,
        host: &HostView,
        selected: Option<&[usize]>,
    ) -> StageOut {
        if let Some((image, rects)) = self.pending.take() {
            match &mut self.texture {
                Some(texture) => texture.set(image, TextureOptions::LINEAR),
                None => {
                    self.texture = Some(ui.ctx().load_texture(
                        "stage",
                        image,
                        TextureOptions::LINEAR,
                    ));
                }
            }
            self.rects = rects;
        }
        let get = |key: &str| {
            profile
                .get(key)
                .filter(|v| !v.is_null())
                .or_else(|| forms.profile_field(key)?.default.as_ref())
                .cloned()
                .unwrap_or(Value::Null)
        };
        let opacity = get("opacity").as_f64().unwrap_or(1.0);
        // Two opacities can't be one image tint: the renderer bakes them in then.
        let split = get("highlight_opacity")
            .as_f64()
            .is_some_and(|h| h != opacity);
        let mut out = StageOut {
            command: self.request(ui, render_json(profile, split)),
            select: None,
        };

        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click());
        let painter = ui.painter_at(rect);
        self.paint_background(&painter, rect);

        if self.on_screen {
            let wanted = get("monitor").as_u64().unwrap_or(0) as usize;
            let monitor = host
                .monitors
                .iter()
                .find(|m| m.index == wanted)
                .or_else(|| host.monitors.iter().find(|m| m.primary))
                .or(host.monitors.first());
            let tint = Color32::from_white_alpha(if split {
                255
            } else {
                (opacity.clamp(0.0, 1.0) * 255.0) as u8
            });
            if let Some(m) = monitor {
                let anchor = get("anchor").as_str().unwrap_or("bottom-left").to_owned();
                let offset = [0, 1].map(|i| get("offset")[i].as_f64().unwrap_or(0.0));
                self.screen(&painter, rect.shrink(24.0), m, &anchor, offset, tint);
            }
            if response.clicked() {
                out.select = Some(None);
            }
        } else if let Some(texture) = &self.texture {
            let [tw, th] = texture.size().map(|v| v as f32);
            let ppp = ui.pixels_per_point();
            let (w, h) = (tw / ppp, th / ppp);
            let fit = ((rect.width() - 48.0) / w)
                .min((rect.height() - 48.0) / h)
                .min(1.5);
            let image = Rect::from_center_size(rect.center(), vec2(w * fit, h * fit));
            painter.image(
                texture.id(),
                image,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            let k = image.width() / tw;
            let to_screen = |r: &[f32; 4]| {
                Rect::from_min_size(
                    image.min + vec2(r[0] * k, r[1] * k),
                    vec2(r[2] * k, r[3] * k),
                )
            };
            let paths: Vec<(Vec<usize>, String)> = profile
                .get("layout")
                .map(|root| {
                    widgets_with_paths(root)
                        .into_iter()
                        .map(|(p, n)| (p, humanize(n["widget"].as_str().unwrap_or(""))))
                        .collect()
                })
                .unwrap_or_default();
            let hit = |pos: egui::Pos2| {
                // The smallest box under the pointer: nested widgets win over big neighbours.
                self.rects
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| to_screen(r).contains(pos))
                    .min_by(|a, b| (a.1[2] * a.1[3]).total_cmp(&(b.1[2] * b.1[3])))
                    .map(|(i, _)| i)
            };
            if let Some(pos) = response.hover_pos()
                && let Some(i) = hit(pos)
            {
                painter.rect_stroke(
                    to_screen(&self.rects[i]).expand(4.0),
                    6,
                    Stroke::new(1.0, BLUE.gamma_multiply(0.5)),
                    StrokeKind::Outside,
                );
            }
            if let Some(sel) = selected
                && let Some(i) = paths.iter().position(|(p, _)| p.as_slice() == sel)
                && let Some(r) = self.rects.get(i)
            {
                let r = to_screen(r).expand(4.0);
                painter.rect_stroke(r, 6, Stroke::new(2.0, BLUE), StrokeKind::Outside);
                painter.text(
                    r.left_top() - vec2(0.0, 4.0),
                    egui::Align2::LEFT_BOTTOM,
                    &paths[i].1,
                    egui::FontId::proportional(12.0),
                    BLUE,
                );
            }
            if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                out.select = Some(hit(pos).and_then(|i| paths.get(i).map(|(p, _)| p.clone())));
            }
            response
                .on_hover_text_at_pointer("Click a widget to edit it; empty space for placement");
        } else {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Rendering…",
                egui::FontId::proportional(14.0),
                BORDER,
            );
        }
        if let Some(e) = &self.error {
            painter.text(
                rect.left_bottom() + vec2(12.0, -12.0),
                egui::Align2::LEFT_BOTTOM,
                format!("● {e}"),
                egui::FontId::proportional(13.0),
                DANGER,
            );
        }
        out
    }

    fn paint_background(&self, painter: &egui::Painter, rect: Rect) {
        match self.background {
            Background::Dark => {
                painter.rect_filled(rect, 0, Color32::from_rgb(0x17, 0x1a, 0x20));
            }
            Background::Snow => {
                painter.rect_filled(rect, 0, Color32::from_rgb(0xf7, 0xf9, 0xfb));
                let lower = Rect::from_min_max(pos2(rect.left(), rect.center().y), rect.max);
                painter.rect_filled(lower, 0, Color32::from_rgb(0xe3, 0xe9, 0xee));
            }
            Background::Game => {
                painter.rect_filled(rect, 0, Color32::from_rgb(0xa8, 0xd4, 0xff));
                let ground = Rect::from_min_max(
                    pos2(rect.left(), rect.top() + rect.height() * 0.55),
                    rect.max,
                );
                painter.rect_filled(ground, 0, Color32::from_rgb(0x5e, 0x9a, 0x4f));
            }
            Background::Checker => {
                painter.rect_filled(rect, 0, Color32::from_rgb(0x2a, 0x2a, 0x2a));
                let tile = 14.0;
                let (cols, rows) = (
                    (rect.width() / tile).ceil() as i32,
                    (rect.height() / tile).ceil() as i32,
                );
                for y in 0..rows {
                    for x in (y % 2..cols).step_by(2) {
                        let r = Rect::from_min_size(
                            rect.min + vec2(x as f32 * tile, y as f32 * tile),
                            vec2(tile, tile),
                        );
                        painter.rect_filled(r, 0, Color32::from_rgb(0x3a, 0x3a, 0x3a));
                    }
                }
            }
        }
    }

    /// Asks for a render once edits settle.
    fn request(&mut self, ui: &Ui, json: Value) -> Option<Command> {
        let empty = json
            .get("layout")
            .is_none_or(|l| tree::widget_count(l) == 0);
        let want = (json, self.sample);
        if self.seen.as_ref() != Some(&want) {
            self.seen = Some(want.clone());
            self.changed_at = Instant::now();
        }
        if self.tried.as_ref() == Some(&want) || empty {
            return None;
        }
        let waited = self.changed_at.elapsed();
        if self.tried.is_some() && waited < RENDER_DEBOUNCE {
            ui.ctx().request_repaint_after(RENDER_DEBOUNCE - waited);
            return None;
        }
        self.tried = Some(want.clone());
        Some(Command::Render {
            profile: want.0,
            sample: want.1,
        })
    }

    /// The monitor in miniature with the overlay where the anchor and offset put it.
    fn screen(
        &self,
        painter: &egui::Painter,
        area: Rect,
        m: &MonitorInfo,
        anchor: &str,
        offset: [f64; 2],
        tint: Color32,
    ) {
        let (mw, mh) = (
            (m.bounds[2] - m.bounds[0]) as f32,
            (m.bounds[3] - m.bounds[1]) as f32,
        );
        let k = (area.width() / mw.max(1.0)).min(area.height() / mh.max(1.0));
        let screen = Rect::from_center_size(area.center(), vec2(mw * k, mh * k));
        painter.rect_filled(screen, 6, CANVAS);
        let rel = |x: i32, y: i32| {
            pos2(
                screen.left() + (x - m.bounds[0]) as f32 * k,
                screen.top() + (y - m.bounds[1]) as f32 * k,
            )
        };
        let work = Rect::from_min_max(
            rel(m.work_area[0], m.work_area[1]),
            rel(m.work_area[2], m.work_area[3]),
        );
        painter.rect_filled(work, 4, Color32::from_rgb(0x1e, 0x2a, 0x3a));
        painter.rect_stroke(screen, 6, Stroke::new(1.0, BORDER), StrokeKind::Inside);
        painter.text(
            screen.left_top() + vec2(8.0, 6.0),
            egui::Align2::LEFT_TOP,
            format!(
                "Monitor #{} · {}×{} · {}%",
                m.index,
                mw as i32,
                mh as i32,
                (m.scale * 100.0).round()
            ),
            egui::FontId::proportional(12.0),
            Color32::from_gray(140),
        );

        let Some(texture) = &self.texture else {
            return;
        };
        let [iw, ih] = texture.size().map(|v| v as i32);
        let ox = (offset[0] * m.scale as f64).round() as i32;
        let oy = (offset[1] * m.scale as f64).round() as i32;
        let [x, y] = place(anchor, m.work_area, iw, ih, ox, oy);
        let rect = Rect::from_min_size(rel(x, y), vec2(iw as f32 * k, ih as f32 * k));
        painter.image(
            texture.id(),
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            tint,
        );
    }
}

/// The profile without what the stage applies itself (placement, single opacity), so dragging those
/// never waits for a render.
fn render_json(profile: &Value, split: bool) -> Value {
    let mut json = profile.clone();
    if let Some(map) = json.as_object_mut() {
        map.remove("anchor");
        map.remove("offset");
        if !split {
            map.remove("opacity");
            map.remove("highlight_opacity");
        }
    }
    json
}

/// Same as `Anchor::position` in the overlay: top-left of the image, physical px.
fn place(anchor: &str, area: [i32; 4], w: i32, h: i32, ox: i32, oy: i32) -> [i32; 2] {
    let [l, t, r, b] = area;
    match anchor {
        "top-left" => [l + ox, t + oy],
        "top-right" => [r - ox - w, t + oy],
        "bottom-right" => [r - ox - w, b - oy - h],
        "center" => [l + (r - l - w) / 2 + ox, t + (b - t - h) / 2 + oy],
        _ => [l + ox, b - oy - h],
    }
}
