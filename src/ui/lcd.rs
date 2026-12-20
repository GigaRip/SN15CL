// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! The Voyager LCD: a sign position and ten seven-segment digits, each followed by a
//! decimal point and comma tail, over a row of annunciators. (Port of LCDView.swift.)
//!
//! Geometry is in millimetres, taken from the display's engineering drawing (Kinpo
//! BF12A), and scaled to the rectangle it is drawn in at draw time.

use egui::{Color32, Pos2, Rect, Vec2};
use sn15c::calculator::Lcd;

/// The glass and ink, as the original's photograph shows them.
const INK: Color32 = Color32::from_rgb(28, 31, 28);
const GLASS_TOP: Color32 = Color32::from_rgb(128, 138, 122);
const GLASS_BOTTOM: Color32 = Color32::from_rgb(140, 150, 135);

/// The soft shadow the lit segments cast on the glass.
/// Premultiplied in sRGB, as the Mac blends it; egui's `from_rgba_unmultiplied`
/// premultiplies in linear light, which lightens a translucent colour.
fn shadow() -> Color32 {
    let a = 204u16;
    let p = |c: u16| (c * a / 255) as u8;
    Color32::from_rgba_premultiplied(p(92), p(102), p(87), a as u8)
}

/// The drawing's metrics, in millimetres.
mod metric {
    pub const VIEW_WIDTH: f32 = 62.20;
    pub const VIEW_HEIGHT: f32 = 13.63;
    pub const FIRST_DIGIT_X: f32 = 6.40;
    pub const DIGIT_TOP: f32 = 3.24;
    pub const PITCH: f32 = 5.40;
    pub const DIGIT_WIDTH: f32 = 3.28;
    pub const DIGIT_HEIGHT: f32 = 5.05;
    pub const STROKE: f32 = 0.80;
    pub const GAP: f32 = 0.13;
    /// Digits lean 5° to the right.
    pub const SLANT: f32 = 0.0875;
    pub const POINT_X: f32 = 3.50;
    pub const POINT_SIZE: f32 = 0.95;
    pub const POINT_LIFT: f32 = 0.38;
    pub const TAIL_DROP: f32 = 0.92;
    pub const ANNUNCIATOR_BASELINE: f32 = 11.19;
    pub const ANNUNCIATOR_SIZE: f32 = 2.0;
    pub const SHADOW_OFFSET: f32 = 0.16;
}

/// The width-to-height ratio the glass keeps.
pub const ASPECT_RATIO: f32 = metric::VIEW_WIDTH / metric::VIEW_HEIGHT;

/// Which segments each character lights: a top, b upper-right, c lower-right,
/// d bottom, e lower-left, f upper-left, g middle.
fn segments_for(c: char) -> &'static str {
    match c {
        '0' => "abcdef",
        '1' => "bc",
        '2' => "abdeg",
        '3' => "abcdg",
        '4' => "bcfg",
        '5' => "acdfg",
        '6' => "acdefg",
        '7' => "abc",
        '8' => "abcdefg",
        '9' => "abcdfg",
        'A' => "abcefg",
        'b' => "cdefg",
        'C' => "adef",
        'd' => "bcdeg",
        'E' => "adefg",
        'F' => "aefg",
        'h' => "cefg",
        'o' => "cdeg",
        'r' => "eg",
        'P' => "abefg",
        '-' => "g",
        // "running" is spelled with letters raised into the top half of each position.
        'R' => "af",
        'u' => "bfg",
        'U' => "cde",
        'H' => "bcefg",
        'L' => "def",
        'n' => "abf",
        'i' => "b",
        'g' => "abcdfg",
        _ => "",
    }
}

/// The seven segment outlines in millimetres, relative to the digit's top-left
/// corner, mitred where they meet, separated by the drawing's gap, and slanted.
fn segment_shapes() -> Vec<(char, Vec<[f32; 2]>)> {
    let t = metric::STROKE;
    let h = metric::DIGIT_HEIGHT;
    // Upright width before the lean.
    let w = metric::DIGIT_WIDTH - h * metric::SLANT;
    let m = h / 2.0;
    // How far the middle bar's points stop short of the outer edges.
    let tip = t * 0.15;

    let outlines: [(char, Vec<[f32; 2]>); 7] = [
        ('a', vec![[0.0, 0.0], [w, 0.0], [w - t, t], [t, t]]),
        ('b', vec![[w, 0.0], [w, m], [w - t, m - t / 2.0], [w - t, t]]),
        ('c', vec![[w, m], [w, h], [w - t, h - t], [w - t, m + t / 2.0]]),
        ('d', vec![[t, h - t], [w - t, h - t], [w, h], [0.0, h]]),
        ('e', vec![[0.0, m], [t, m + t / 2.0], [t, h - t], [0.0, h]]),
        ('f', vec![[0.0, 0.0], [t, t], [t, m - t / 2.0], [0.0, m]]),
        (
            'g',
            vec![
                [tip, m],
                [t, m - t / 2.0],
                [w - t, m - t / 2.0],
                [w - tip, m],
                [w - t, m + t / 2.0],
                [t, m + t / 2.0],
            ],
        ),
    ];

    outlines
        .into_iter()
        .map(|(name, points)| {
            let inset = inset_polygon(&points, metric::GAP / 2.0);
            let slanted = slant(&inset);
            (name, slanted)
        })
        .collect()
}

/// Slants a polygon 5° to the right, as the digits lean.
fn slant(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    points
        .iter()
        .map(|[x, y]| [*x + (metric::DIGIT_HEIGHT - *y) * metric::SLANT, *y])
        .collect()
}

/// Shrinks a convex polygon by moving every edge inward by `distance`, so the
/// segments stand apart as separate bars. (Port of LCDView.inset.)
fn inset_polygon(points: &[[f32; 2]], distance: f32) -> Vec<[f32; 2]> {
    let count = points.len();
    let mut area = 0.0;
    for i in 0..count {
        let p = points[i];
        let q = points[(i + 1) % count];
        area += p[0] * q[1] - q[0] * p[1];
    }
    let direction = if area > 0.0 { 1.0 } else { -1.0 };

    // Each edge as a point on the moved line plus its direction.
    let edges: Vec<([f32; 2], [f32; 2])> = (0..count)
        .map(|i| {
            let p = points[i];
            let q = points[(i + 1) % count];
            let dx = q[0] - p[0];
            let dy = q[1] - p[1];
            let length = (dx * dx + dy * dy).sqrt();
            let normal = [-dy / length * direction, dx / length * direction];
            ([p[0] + normal[0] * distance, p[1] + normal[1] * distance], [dx, dy])
        })
        .collect();

    (0..count)
        .map(|i| {
            let previous = edges[(i + count - 1) % count];
            let next = edges[i];
            let cross = previous.1[0] * next.1[1] - previous.1[1] * next.1[0];
            if cross.abs() <= 1e-9 {
                return next.0;
            }
            let dx = next.0[0] - previous.0[0];
            let dy = next.0[1] - previous.0[1];
            let along = (dx * next.1[1] - dy * next.1[0]) / cross;
            [
                previous.0[0] + previous.1[0] * along,
                previous.0[1] + previous.1[1] * along,
            ]
        })
        .collect()
}
/// Draws the LCD glass, its lit segments and the annunciators into `rect`.
///
/// The whole face is scaled from millimetres to the rectangle, so the display keeps
/// its proportions at any size.
pub fn draw(ui: &egui::Ui, rect: Rect, lcd: &Lcd) {
    let scale = rect.width() / metric::VIEW_WIDTH;
    let to_view = |x: f32, y: f32| egui::pos2(rect.min.x + x * scale, rect.min.y + y * scale);

    // The glass, a soft vertical gradient, filled in one piece so no seams show.
    super::front::rounded_gradient(ui.painter(), rect, 0.0, &[(0.0, GLASS_TOP), (1.0, GLASS_BOTTOM)], true);

    let shapes = segment_shapes();
    let offset = metric::SHADOW_OFFSET * scale;

    // The lit segments, first their soft shadow, then the ink.
    for pass in 0..2 {
        let ink = if pass == 0 { shadow() } else { INK };
        let (dx, dy) = if pass == 0 { (offset, offset) } else { (0.0, 0.0) };

        for (index, cell) in lcd.cells.iter().enumerate() {
            if index == 0 {
                // The sign position: a bar at mid-height left of the first digit.
                if cell.char == '-' {
                    let middle = metric::DIGIT_TOP + metric::DIGIT_HEIGHT / 2.0;
                    let lean = metric::DIGIT_HEIGHT / 2.0 * metric::SLANT;
                    let x = 2.44 + lean;
                    let y = middle - metric::STROKE / 2.0 + metric::GAP / 2.0;
                    let poly = [
                        [x, y],
                        [x + 2.35, y],
                        [x + 2.35, y + metric::STROKE - metric::GAP],
                        [x, y + metric::STROKE - metric::GAP],
                    ];
                    add_polygon(ui, &poly, to_view, dx, dy, ink);
                }
                continue;
            }
            let origin_x = metric::FIRST_DIGIT_X + (index as f32 - 1.0) * metric::PITCH;
            let origin_y = metric::DIGIT_TOP;
            for name in segments_for(cell.char).chars() {
                if let Some((_, points)) = shapes.iter().find(|(n, _)| *n == name) {
                    add_polygon_origin(ui, points, origin_x, origin_y, to_view, dx, dy, ink);
                }
            }
            // The decimal point and the comma tail.
            if cell.dot || cell.comma {
                let top = metric::DIGIT_HEIGHT - metric::POINT_LIFT - metric::POINT_SIZE;
                let point = [
                    [metric::POINT_X, top],
                    [metric::POINT_X + metric::POINT_SIZE, top],
                    [metric::POINT_X + metric::POINT_SIZE, top + metric::POINT_SIZE],
                    [metric::POINT_X, top + metric::POINT_SIZE],
                ];
                add_polygon_origin(ui, &point, origin_x, origin_y, to_view, dx, dy, ink);
            }
            if cell.comma {
                let top = metric::DIGIT_HEIGHT - metric::POINT_LIFT + metric::GAP;
                let bottom = metric::DIGIT_HEIGHT + metric::TAIL_DROP;
                let x = metric::POINT_X;
                let tail = [
                    [x + 0.34, top],
                    [x + 0.95, top],
                    [x + 0.38, bottom],
                    [x - 0.08, bottom],
                ];
                add_polygon_origin(ui, &tail, origin_x, origin_y, to_view, dx, dy, ink);
            }
        }
    }

    // The annunciators, in a small face under the digits.
    let font = super::legend::font(super::legend::Face::SansBold, metric::ANNUNCIATOR_SIZE * scale);
    let annunciators = [
        ("USER", lcd.user, 2.2),
        ("f", lcd.f, 11.05),
        ("g", lcd.g, 14.45),
        ("BEGIN", lcd.begin, 17.9),
        ("G", lcd.grad, 28.25),
        ("RAD", lcd.rad || lcd.grad, 29.9),
        ("D.MY", lcd.dmy, 35.25),
        ("C", lcd.complex, 43.15),
        ("PRGM", lcd.prgm, 47.15),
    ];
    for (label, on, x) in annunciators {
        if on {
            let pos = to_view(metric::FIRST_DIGIT_X + x, metric::ANNUNCIATOR_BASELINE);
            ui.painter().text(
                pos,
                egui::Align2::LEFT_CENTER,
                label,
                font.clone(),
                INK,
            );
        }
    }
}

/// Adds one polygon given in millimetres, already placed at the digit's origin.
fn add_polygon_origin(
    ui: &egui::Ui,
    points: &[[f32; 2]],
    origin_x: f32,
    origin_y: f32,
    to_view: impl Fn(f32, f32) -> Pos2,
    dx: f32,
    dy: f32,
    colour: Color32,
) {
    let placed: Vec<[f32; 2]> = points
        .iter()
        .map(|[x, y]| [x + origin_x, y + origin_y])
        .collect();
    add_polygon(ui, &placed, to_view, dx, dy, colour);
}

/// Adds a convex polygon of millimetre points, scaled and shifted into the view.
fn add_polygon(
    ui: &egui::Ui,
    points: &[[f32; 2]],
    to_view: impl Fn(f32, f32) -> Pos2,
    dx: f32,
    dy: f32,
    colour: Color32,
) {
    let shape: Vec<Pos2> = points.iter().map(|[x, y]| to_view(*x, *y) + Vec2::new(dx, dy)).collect();
    if shape.len() >= 3 {
        ui.painter().add(egui::Shape::convex_polygon(shape, colour, egui::Stroke::NONE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_seven_segments() {
        let shapes = segment_shapes();
        assert_eq!(shapes.len(), 7);
        for (name, points) in &shapes {
            assert!(*name == 'a' || *name == 'b' || *name == 'c' || *name == 'd' || *name == 'e' || *name == 'f' || *name == 'g');
            assert!(points.len() == 4 || points.len() == 6, "segment {} has {} points", name, points.len());
            for [x, y] in points {
                assert!(x.is_finite() && y.is_finite());
            }
        }
    }

    #[test]
    fn the_inset_shrinks_a_polygon() {
        // A unit square, inset by a quarter, has half the area.
        let square = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let inset = inset_polygon(&square, 0.25);
        let area = |p: &[[f32; 2]]| {
            let mut a = 0.0;
            for i in 0..p.len() {
                let [x0, y0] = p[i];
                let [x1, y1] = p[(i + 1) % p.len()];
                a += x0 * y1 - x1 * y0;
            }
            (a / 2.0).abs()
        };
        assert!((area(&inset) - 0.25).abs() < 1e-3, "inset area was {}", area(&inset));
    }

    #[test]
    fn the_slant_leans_right() {
        // The lean moves the top of the digit further right than its foot, so the
        // digit leans to the right as the drawing's 5° slant does.
        let h = metric::DIGIT_HEIGHT;
        let points = [[0.0, 0.0], [0.0, h]];
        let slanted = slant(&points);
        let top_shift = slanted[0][0] - points[0][0];
        let foot_shift = slanted[1][0] - points[1][0];
        assert!(top_shift > foot_shift);
        assert!((foot_shift).abs() < 1e-6, "the foot should not move");
    }

    #[test]
    fn characters_light_the_right_segments() {
        assert_eq!(segments_for('8'), "abcdefg");
        assert_eq!(segments_for('1'), "bc");
        assert_eq!(segments_for('0'), "abcdef");
        assert_eq!(segments_for('-'), "g");
        assert_eq!(segments_for(' '), "");
    }
}
