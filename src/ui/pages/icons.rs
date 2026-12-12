//! Line icons, drawn from small SVG-style outlines in a 24 × 24 box so they stay sharp at any size.

use std::f32::consts::{PI, TAU};

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Screen,
    Window,
    EyeOff,
    Record,
    Keyboard,
    Power,
    AppWindow,
    Star,
    Code,
    Shield,
    Doc,
    Bug,
    Folder,
    Copy,
    User,
    Send,
    Globe,
}

impl Icon {
    #[cfg(test)]
    const ALL: [Icon; 17] = [
        Icon::Screen,
        Icon::Window,
        Icon::EyeOff,
        Icon::Record,
        Icon::Keyboard,
        Icon::Power,
        Icon::AppWindow,
        Icon::Star,
        Icon::Code,
        Icon::Shield,
        Icon::Doc,
        Icon::Bug,
        Icon::Folder,
        Icon::Copy,
        Icon::User,
        Icon::Send,
        Icon::Globe,
    ];
}

/// One icon: stroked outlines, rounded boxes `(x, y, w, h, r)`, rings `(x, y, r)` and filled dots.
#[derive(Default)]
struct Art {
    paths: &'static [&'static str],
    boxes: &'static [(f32, f32, f32, f32, f32)],
    rings: &'static [(f32, f32, f32)],
    dots: &'static [(f32, f32, f32)],
}

fn art(icon: Icon) -> Art {
    match icon {
        Icon::Screen => Art {
            paths: &["M8 20h8M12 16v4"],
            boxes: &[(3.0, 4.0, 18.0, 12.0, 2.0)],
            ..Art::default()
        },
        Icon::Window => Art {
            paths: &["M3 8h18"],
            boxes: &[(3.0, 4.0, 18.0, 16.0, 2.0)],
            ..Art::default()
        },
        Icon::EyeOff => Art {
            paths: &[
                "M3 3l18 18",
                "M10.6 6.1A9.8 9.8 0 0 1 12 6c5 0 9 6 9 6a16 16 0 0 1-3 3.5",
                "M6.5 7.5C4.3 9 3 12 3 12s4 6 9 6a8.6 8.6 0 0 0 4-1",
            ],
            ..Art::default()
        },
        Icon::Record => Art {
            rings: &[(12.0, 12.0, 8.0)],
            dots: &[(12.0, 12.0, 3.0)],
            ..Art::default()
        },
        Icon::Keyboard => Art {
            paths: &["M7 14h10"],
            boxes: &[(2.0, 6.0, 20.0, 12.0, 2.0)],
            dots: &[
                (6.0, 10.0, 1.0),
                (10.0, 10.0, 1.0),
                (14.0, 10.0, 1.0),
                (18.0, 10.0, 1.0),
            ],
            ..Art::default()
        },
        Icon::Power => Art {
            paths: &["M12 3v8", "M6.3 6.3a8 8 0 1 0 11.4 0"],
            ..Art::default()
        },
        Icon::AppWindow => Art {
            paths: &["M3 9h18M8 4v5"],
            boxes: &[(3.0, 4.0, 18.0, 16.0, 2.0)],
            ..Art::default()
        },
        Icon::Star => Art {
            paths: &["M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z"],
            ..Art::default()
        },
        Icon::Code => Art {
            paths: &["M9 8l-4 4 4 4M15 8l4 4-4 4"],
            ..Art::default()
        },
        Icon::Shield => Art {
            paths: &["M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"],
            ..Art::default()
        },
        Icon::Doc => Art {
            paths: &["M6 3h8l4 4v14H6z", "M14 3v4h4M9 12h6M9 16h6"],
            ..Art::default()
        },
        Icon::Bug => Art {
            paths: &[
                "M12 11v9M7 12H3M21 12h-4M7 17H4M20 17h-3",
                "M9 7a3 3 0 0 1 6 0",
            ],
            boxes: &[(7.0, 7.0, 10.0, 13.0, 5.0)],
            ..Art::default()
        },
        Icon::Folder => Art {
            paths: &["M3 6h6l2 2h10v11H3z"],
            ..Art::default()
        },
        Icon::Copy => Art {
            paths: &["M16 8V4H4v12h4"],
            boxes: &[(8.0, 8.0, 12.0, 12.0, 2.0)],
            ..Art::default()
        },
        Icon::User => Art {
            paths: &["M4 21a8 8 0 0 1 16 0"],
            rings: &[(12.0, 8.0, 4.0)],
            ..Art::default()
        },
        Icon::Send => Art {
            paths: &["M21 3L3 10.5l7 2.5 2.5 7z", "M10 13l11-10"],
            ..Art::default()
        },
        Icon::Globe => Art {
            paths: &[
                "M3 12h18",
                "M12 3a14 14 0 0 1 0 18",
                "M12 3a14 14 0 0 0 0 18",
            ],
            rings: &[(12.0, 12.0, 9.0)],
            ..Art::default()
        },
    }
}

/// Paints `icon` filling the square `rect`.
pub fn paint(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let k = rect.width().min(rect.height()) / 24.0;
    let at = |p: Pos2| rect.min + vec2(p.x, p.y) * k;
    let stroke = Stroke::new((1.8 * k).max(1.0), color);
    let art = art(icon);
    for &(x, y, w, h, r) in art.boxes {
        painter.rect_stroke(
            Rect::from_min_size(at(pos2(x, y)), vec2(w, h) * k),
            r * k,
            stroke,
            egui::StrokeKind::Middle,
        );
    }
    for &(x, y, r) in art.rings {
        painter.circle_stroke(at(pos2(x, y)), r * k, stroke);
    }
    for &(x, y, r) in art.dots {
        painter.circle_filled(at(pos2(x, y)), r * k, color);
    }
    for data in art.paths {
        for (points, closed) in outlines(data) {
            let points: Vec<Pos2> = points.into_iter().map(at).collect();
            painter.add(if closed {
                Shape::closed_line(points, stroke)
            } else {
                Shape::line(points, stroke)
            });
        }
    }
}

/// SVG path data (M L H V C S A Z, absolute and relative) as polylines; true when closed.
fn outlines(data: &str) -> Vec<(Vec<Pos2>, bool)> {
    let tokens = tokens(data);
    let mut out: Vec<(Vec<Pos2>, bool)> = Vec::new();
    let mut line: Vec<Pos2> = Vec::new();
    let mut at = Pos2::ZERO;
    let mut start = Pos2::ZERO;
    let mut last_control: Option<Pos2> = None;
    let mut command = 'M';
    let mut i = 0;
    let finish = |line: &mut Vec<Pos2>, out: &mut Vec<(Vec<Pos2>, bool)>, closed| {
        if line.len() > 1 {
            out.push((std::mem::take(line), closed));
        }
        line.clear();
    };
    while i < tokens.len() {
        if let Token::Command(c) = tokens[i] {
            command = c;
            i += 1;
        }
        let mut num = || next(&tokens, &mut i);
        let relative = command.is_ascii_lowercase();
        let base = if relative { at } else { Pos2::ZERO };
        let point = |x: f32, y: f32| pos2(base.x + x, base.y + y);
        match command.to_ascii_uppercase() {
            'M' => {
                finish(&mut line, &mut out, false);
                at = point(num(), num());
                start = at;
                line.push(at);
                // Pairs after a move are lines.
                command = if relative { 'l' } else { 'L' };
                last_control = None;
                continue;
            }
            'L' => at = point(num(), num()),
            'H' => at.x = if relative { at.x + num() } else { num() },
            'V' => at.y = if relative { at.y + num() } else { num() },
            'C' | 'S' => {
                let c1 = if command.eq_ignore_ascii_case(&'C') {
                    point(num(), num())
                } else {
                    last_control.map_or(at, |c| at + (at - c))
                };
                let c2 = point(num(), num());
                let end = point(num(), num());
                for s in 1..=12 {
                    let t = s as f32 / 12.0;
                    let u = 1.0 - t;
                    line.push(pos2(
                        u * u * u * at.x
                            + 3.0 * u * u * t * c1.x
                            + 3.0 * u * t * t * c2.x
                            + t * t * t * end.x,
                        u * u * u * at.y
                            + 3.0 * u * u * t * c1.y
                            + 3.0 * u * t * t * c2.y
                            + t * t * t * end.y,
                    ));
                }
                at = end;
                last_control = Some(c2);
                continue;
            }
            'A' => {
                let (rx, ry, phi, large, sweep) = (num(), num(), num(), num() != 0.0, num() != 0.0);
                let end = point(num(), num());
                line.extend(arc(at, end, rx, ry, phi, large, sweep));
                at = end;
                last_control = None;
                continue;
            }
            'Z' => {
                finish(&mut line, &mut out, true);
                at = start;
                line.push(at);
                last_control = None;
                continue;
            }
            _ => {
                num();
                continue;
            }
        }
        line.push(at);
        last_control = None;
    }
    finish(&mut line, &mut out, false);
    out
}

/// The number at `i` (0 if there is none), moving past it.
fn next(tokens: &[Token], i: &mut usize) -> f32 {
    let n = match tokens.get(*i) {
        Some(Token::Number(n)) => *n,
        _ => 0.0,
    };
    *i += 1;
    n
}

#[derive(Clone, Copy, Debug)]
enum Token {
    Command(char),
    Number(f32),
}

/// Splits path data into commands and numbers ("6.1.9" is 6.1 then .9; "-4" starts a number).
fn tokens(data: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut number = String::new();
    let flush = |number: &mut String, out: &mut Vec<Token>| {
        if let Ok(n) = number.parse() {
            out.push(Token::Number(n));
        }
        number.clear();
    };
    for c in data.chars() {
        match c {
            '0'..='9' => number.push(c),
            '.' => {
                if number.contains('.') {
                    flush(&mut number, &mut out);
                }
                number.push(c);
            }
            '-' => {
                flush(&mut number, &mut out);
                number.push(c);
            }
            c if c.is_ascii_alphabetic() => {
                flush(&mut number, &mut out);
                out.push(Token::Command(c));
            }
            _ => flush(&mut number, &mut out),
        }
    }
    flush(&mut number, &mut out);
    out
}

/// Points along an SVG elliptical arc from `from` to `to`, `to` included.
fn arc(from: Pos2, to: Pos2, rx: f32, ry: f32, phi: f32, large: bool, sweep: bool) -> Vec<Pos2> {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 || from == to {
        return vec![to];
    }
    let (sin, cos) = phi.to_radians().sin_cos();
    let (dx, dy) = ((from.x - to.x) / 2.0, (from.y - to.y) / 2.0);
    let x1 = cos * dx + sin * dy;
    let y1 = -sin * dx + cos * dy;
    let lambda = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if lambda > 1.0 {
        rx *= lambda.sqrt();
        ry *= lambda.sqrt();
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let sign = if large == sweep { -1.0 } else { 1.0 };
    let coef = sign * (num / den).max(0.0).sqrt();
    let (cxp, cyp) = (coef * rx * y1 / ry, -coef * ry * x1 / rx);
    let cx = cos * cxp - sin * cyp + (from.x + to.x) / 2.0;
    let cy = sin * cxp + cos * cyp + (from.y + to.y) / 2.0;
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let start = angle(1.0, 0.0, (x1 - cxp) / rx, (y1 - cyp) / ry);
    let mut delta = angle(
        (x1 - cxp) / rx,
        (y1 - cyp) / ry,
        (-x1 - cxp) / rx,
        (-y1 - cyp) / ry,
    );
    if !sweep && delta > 0.0 {
        delta -= TAU;
    } else if sweep && delta < 0.0 {
        delta += TAU;
    }
    let steps = ((delta.abs() / (PI / 16.0)).ceil() as usize).max(2);
    (1..=steps)
        .map(|s| {
            let t = start + delta * s as f32 / steps as f32;
            let (st, ct) = t.sin_cos();
            pos2(
                cx + rx * ct * cos - ry * st * sin,
                cy + rx * ct * sin + ry * st * cos,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_draws_inside_its_box() {
        for icon in Icon::ALL {
            let art = art(icon);
            let mut points = 0;
            for data in art.paths {
                for (line, _) in outlines(data) {
                    for p in line {
                        assert!(
                            (-0.5..=24.5).contains(&p.x) && (-0.5..=24.5).contains(&p.y),
                            "{icon:?}: {p:?}"
                        );
                        points += 1;
                    }
                }
            }
            let parts = points + art.boxes.len() + art.rings.len() + art.dots.len();
            assert!(parts > 0, "{icon:?} draws nothing");
        }
    }

    #[test]
    fn paths_read_like_svg() {
        let lines = outlines("M3 3l18 18M8 20h8");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].0, [pos2(3.0, 3.0), pos2(21.0, 21.0)]);
        assert_eq!(lines[1].0, [pos2(8.0, 20.0), pos2(16.0, 20.0)]);
        let star = outlines("M12 3l2.7 5.6 6.1.9z");
        assert!(star[0].1, "closed");
        assert!((star[0].0[2].x - 20.8).abs() < 1e-4 && (star[0].0[2].y - 9.5).abs() < 1e-4);
        // A half circle from (4, 21) to (20, 21) bulges up to y = 13.
        let arc = outlines("M4 21a8 8 0 0 1 16 0");
        let top = arc[0].0.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        assert!((top - 13.0).abs() < 0.1, "{top}");
    }
}
