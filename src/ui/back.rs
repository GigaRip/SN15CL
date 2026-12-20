// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! The underside of the calculator: the quick-reference label on the real machine's
//! back, on the moulded case. (Port of BackView.swift.) It has the ISG and DSE loop
//! counter, four unit conversions, the error numbers with the TEST and MATRIX functions
//! beside them, where the statistics are kept, and what each two-number function takes
//! and gives.
//!
//! The Swift view draws on a Canvas 802 × 562 points, scaled to the view; every
//! coordinate here is that Canvas's, and `Canvas` does the scaling.

use std::f32::consts::PI;

use egui::epaint::{Mesh, Vertex};
use egui::{Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use super::legend::{self, Face};

/// The size the label is laid out at. It is scaled to whatever size it is given.
pub const SIZE: Vec2 = Vec2::new(802.0, 562.0);
const LINE: f32 = 1.4;

/// The error table's top, the height of its heading and of each of its rows. The
/// table of functions and the statistics box beside it keep to the same rows.
const TABLE_TOP: f32 = 157.0;
const HEADING: f32 = 23.0;
const ROW: f32 = 23.6;
/// The top of error 3's row, where the tables to its left begin.
const LOWER_TOP: f32 = TABLE_TOP + HEADING + ROW * 3.0;

const fn grey(white: f32) -> Color32 {
    let v = (white * 255.0 + 0.5) as u8;
    Color32::from_rgb(v, v, v)
}

const fn rgb(r: f32, g: f32, b: f32) -> Color32 {
    Color32::from_rgb((r * 255.0 + 0.5) as u8, (g * 255.0 + 0.5) as u8, (b * 255.0 + 0.5) as u8)
}

const INK: Color32 = grey(0.86);

/// Helvetica-Bold, Helvetica-BoldOblique and Times-Bold.
const BOLD: Face = Face::SansBold;
const OBLIQUE: Face = Face::SansBoldItalic;
const SERIF: Face = Face::SerifBold;

/// Draws the back into `rect`.
pub fn draw(ui: &egui::Ui, rect: Rect) {
    let c = Canvas {
        painter: ui.painter(),
        origin: rect.min,
        sx: rect.width() / SIZE.x,
        sy: rect.height() / SIZE.y,
    };
    draw_case(&c);
    draw_battery_diagram(&c);
    draw_counter_box(&c);
    draw_conversions(&c);
    draw_error_table(&c);
    draw_sums_table(&c);
    draw_function_table(&c);
    draw_credit(&c);
}

// MARK: - The canvas

/// A painter working in the label's own points.
struct Canvas<'a> {
    painter: &'a Painter,
    origin: Pos2,
    sx: f32,
    sy: f32,
}

type P = (f32, f32);

impl Canvas<'_> {
    fn p(&self, (x, y): P) -> Pos2 {
        Pos2::new(self.origin.x + x * self.sx, self.origin.y + y * self.sy)
    }

    /// A length: line widths and font sizes, which SwiftUI scales with the drawing.
    fn s(&self, v: f32) -> f32 {
        v * (self.sx + self.sy) / 2.0
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_max(self.p((x, y)), self.p((x + w, y + h)))
    }

    fn stroke(&self, points: &[P], width: f32) {
        self.stroke_in(points, width, INK);
    }

    fn stroke_in(&self, points: &[P], width: f32, color: Color32) {
        let points = points.iter().map(|&q| self.p(q)).collect();
        self.painter.add(Shape::line(points, Stroke::new(self.s(width), color)));
    }

    fn stroke_closed(&self, points: &[P], width: f32, color: Color32) {
        let points = points.iter().map(|&q| self.p(q)).collect();
        self.painter.add(Shape::closed_line(points, Stroke::new(self.s(width), color)));
    }

    fn stroke_rect(&self, x: f32, y: f32, w: f32, h: f32, width: f32) {
        self.stroke_closed(&rect_points(x, y, w, h), width, INK);
    }

    fn dashed(&self, points: &[P], width: f32) {
        let points: Vec<Pos2> = points.iter().map(|&q| self.p(q)).collect();
        self.painter.extend(Shape::dashed_line(
            &points,
            Stroke::new(self.s(width), INK),
            self.s(5.0),
            self.s(3.5),
        ));
    }

    /// Fills a simple polygon, convex or not, in one colour.
    fn fill(&self, points: &[P], color: Color32) {
        self.fill_with(points, |_| color);
    }

    /// Fills a simple polygon with a colour worked out at each corner. Within each
    /// triangle the colour is interpolated, which is exact for a two-colour linear gradient.
    fn fill_with(&self, points: &[P], color: impl Fn(P) -> Color32) {
        let mut mesh = Mesh::default();
        for &q in points {
            mesh.vertices.push(Vertex {
                pos: self.p(q),
                uv: egui::epaint::WHITE_UV,
                color: color(q),
            });
        }
        mesh.indices = triangulate(points);
        self.painter.add(Shape::mesh(mesh));
    }

    /// `text` in Swift's BackView: one string, its point at `anchor` of its frame.
    fn text(&self, string: &str, at: P, size: f32, anchor: Align2) {
        self.painter
            .text(self.p(at), anchor, string, legend::font(BOLD, self.s(size)), INK);
    }

    fn galley(&self, piece: &Piece) -> std::sync::Arc<egui::Galley> {
        self.painter
            .layout_no_wrap(piece.string.clone(), legend::font(piece.face, self.s(piece.size)), INK)
    }

    /// The pieces' width, in the label's points.
    fn width(&self, pieces: &[Piece]) -> f32 {
        pieces.iter().map(|piece| self.galley(piece).size().x).sum::<f32>() / self.sx
    }

    /// Draws the pieces one after another along a line, each centred on it vertically.
    /// `anchor` 0 starts them at the point, 0.5 centres them on it and 1 ends them there.
    /// Returns where they ended.
    fn run(&self, pieces: &[Piece], (x, y): P, anchor: f32) -> f32 {
        let mut x = x - self.width(pieces) * anchor;
        for piece in pieces {
            let galley = self.galley(piece);
            let width = galley.size().x / self.sx;
            let at = self.p((x, y + piece.drop));
            self.painter
                .galley(Pos2::new(at.x, at.y - galley.size().y / 2.0), galley, INK);
            x += width;
        }
        x
    }

    /// A letter with a bar over it, as the mean is written.
    fn barred(&self, letter: &str, (x, y): P, size: f32) {
        let piece = Piece::variable(letter, size);
        let half = self.width(std::slice::from_ref(&piece)) / 2.0;
        self.run(&[piece], (x, y), 0.5);
        self.stroke(&[(x - half + 0.5, y - size * 0.42), (x + half + 0.5, y - size * 0.42)], 1.0);
    }

    /// One thing over another with a line between, centred on the point.
    fn fraction(&self, top: &[Piece], bottom: &[Piece], (x, y): P) {
        let half = self.width(top).max(self.width(bottom)) / 2.0 + 1.0;
        self.run(top, (x, y - 5.6), 0.5);
        self.run(bottom, (x, y + 5.4), 0.5);
        self.stroke(&[(x - half, y), (x + half, y)], 0.9);
    }

    /// A line with an arrowhead at its far end.
    fn arrow(&self, start: P, end: P, head: f32, width: f32) {
        let angle = (end.1 - start.1).atan2(end.0 - start.0);
        let base = (end.0 - angle.cos() * head, end.1 - angle.sin() * head);
        self.stroke(&[start, base], width);
        let tip = vec![
            self.p(end),
            self.p((base.0 - angle.sin() * head * 0.5, base.1 + angle.cos() * head * 0.5)),
            self.p((base.0 + angle.sin() * head * 0.5, base.1 - angle.cos() * head * 0.5)),
        ];
        self.painter.add(Shape::convex_polygon(tip, INK, Stroke::NONE));
    }

    /// A small key legend in its outlined box, centred on the point.
    fn key(&self, pieces: &[Piece], (x, y): P, width: f32, height: f32) {
        self.stroke_rect(x - width / 2.0, y - height / 2.0, width, height, 1.1);
        self.run(pieces, (x, y + 0.3), 0.5);
    }
}

fn rect_points(x: f32, y: f32, w: f32, h: f32) -> Vec<P> {
    vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
}

/// Points along a circular arc, as SwiftUI's `addArc(center:radius:startAngle:endAngle:clockwise:)`
/// draws it in a view's flipped coordinates: `clockwise` false runs the angle up, true down.
fn arc(centre: P, radius: f32, start: f32, end: f32, clockwise: bool) -> Vec<P> {
    let mut end = end;
    if clockwise {
        while end > start {
            end -= 2.0 * PI;
        }
    } else {
        while end < start {
            end += 2.0 * PI;
        }
    }
    let steps = ((end - start).abs() * radius / 2.0).ceil().clamp(8.0, 96.0) as usize;
    (0..=steps)
        .map(|i| {
            let a = start + (end - start) * i as f32 / steps as f32;
            (centre.0 + radius * a.cos(), centre.1 + radius * a.sin())
        })
        .collect()
}

/// Points along a quadratic curve from `a` to `b` with control `c`, `a` left out.
fn quad(a: P, c: P, b: P) -> Vec<P> {
    (1..=12)
        .map(|i| {
            let t = i as f32 / 12.0;
            let u = 1.0 - t;
            (
                u * u * a.0 + 2.0 * u * t * c.0 + t * t * b.0,
                u * u * a.1 + 2.0 * u * t * c.1 + t * t * b.1,
            )
        })
        .collect()
}

/// Ear-clipping triangulation of a simple polygon: indices into `points`.
fn triangulate(points: &[P]) -> Vec<u32> {
    let n = points.len();
    if n < 3 {
        return vec![];
    }
    let cross = |o: P, a: P, b: P| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0);
    let area: f32 = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut left: Vec<usize> = (0..n).collect();
    let mut indices = vec![];
    let mut guard = 0;
    while left.len() > 3 && guard < n * n {
        guard += 1;
        let m = left.len();
        let mut clipped = false;
        for i in 0..m {
            let (ia, ib, ic) = (left[(i + m - 1) % m], left[i], left[(i + 1) % m]);
            let (a, b, c) = (points[ia], points[ib], points[ic]);
            if cross(a, b, c) * sign <= 1e-6 {
                continue;
            }
            let inside = left.iter().any(|&j| {
                if j == ia || j == ib || j == ic {
                    return false;
                }
                let q = points[j];
                cross(a, b, q) * sign >= 0.0 && cross(b, c, q) * sign >= 0.0 && cross(c, a, q) * sign >= 0.0
            });
            if inside {
                continue;
            }
            indices.extend([ia as u32, ib as u32, ic as u32]);
            left.remove(i);
            clipped = true;
            break;
        }
        if !clipped {
            break;
        }
    }
    if left.len() == 3 {
        indices.extend(left.iter().map(|&i| i as u32));
    }
    indices
}

// MARK: - Case

/// The label's outline: one sticker, notched at the corners to clear the feet and
/// stepped at the top left to clear the battery door, every corner rounded a little,
/// as a die-cut label has.
fn sticker() -> Vec<P> {
    // Outer edges line up with the feet's outer edges; each notch clears its foot by 4 points.
    let corners: [P; 12] = [
        (10.0, 110.0),
        (210.0, 110.0),
        (210.0, 54.0),
        (714.0, 54.0),
        (714.0, 110.0),
        (792.0, 110.0),
        (792.0, 448.0),
        (714.0, 448.0),
        (714.0, 522.0),
        (88.0, 522.0),
        (88.0, 448.0),
        (10.0, 448.0),
    ];
    let radius = 5.0;
    let n = corners.len();
    let mut points = vec![];
    for i in 0..n {
        let (a, b, c) = (corners[(i + n - 1) % n], corners[i], corners[(i + 1) % n]);
        let unit = |from: P, to: P| {
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let length = (dx * dx + dy * dy).sqrt();
            (dx / length, dy / length)
        };
        // Every corner is square, so the arc's centre is a radius in along both edges.
        let (ua, uc) = (unit(b, a), unit(b, c));
        let centre = (b.0 + (ua.0 + uc.0) * radius, b.1 + (ua.1 + uc.1) * radius);
        for step in 0..=6 {
            let t = step as f32 / 6.0 * PI / 2.0;
            points.push((
                centre.0 - radius * (uc.0 * t.cos() + ua.0 * t.sin()),
                centre.1 - radius * (uc.1 * t.cos() + ua.1 * t.sin()),
            ));
        }
    }
    points
}

fn draw_case(c: &Canvas) {
    let (w, h) = (SIZE.x, SIZE.y);
    let body = c.rect(0.0, 0.0, w, h);
    let radius = c.s(12.0);
    super::front::rounded_gradient(
        c.painter,
        body,
        radius,
        &[(0.0, grey(0.135)), (0.5, grey(0.115)), (1.0, grey(0.085))],
        true,
    );
    c.painter
        .rect_stroke(body, radius, Stroke::new(c.s(1.0), grey(0.27)));

    // The lip along the front edge.
    c.stroke_in(&[(10.0, 544.0), (w - 10.0, 544.0)], 1.5, grey(0.05));

    // Battery door: it runs up to the top edge, with three grip ridges near the top.
    let door = [(89.0, 0.0), (89.0, 16.0), (94.0, 16.0), (94.0, 106.0), (206.0, 106.0), (206.0, 0.0)];
    c.fill(&door, grey(0.145));
    c.stroke_in(&door, 1.5, grey(0.04));
    for index in 0..3 {
        let y = 41.0 + index as f32 * 7.0;
        c.stroke_in(&[(99.0, y), (201.0, y)], 2.5, grey(0.06));
        c.stroke_in(&[(99.0, y + 2.0), (201.0, y + 2.0)], 0.7, grey(0.22));
    }

    // Along the top the case slopes away to a thinner edge. The slope catches the
    // light, and ends in a crease that runs the full width, door included, just above
    // the grips. The slope is the band above the crease, inside the case's round corners.
    let crease = 33.0;
    let mut slope = arc((12.0, 12.0), 12.0, PI, 1.5 * PI, false);
    slope.extend(arc((w - 12.0, 12.0), 12.0, 1.5 * PI, 2.0 * PI, false));
    slope.extend([(w, crease), (0.0, crease)]);
    // White at that opacity, blended as SwiftUI blends it, in sRGB. (`from_white_alpha`
    // takes the opacity as linear light, which comes out about twice as bright.)
    let white = |opacity: f32| {
        let a = (opacity * 255.0).round() as u8;
        Color32::from_rgba_premultiplied(a, a, a, a)
    };
    let (top, bottom) = (white(0.075), white(0.03));
    c.fill_with(&slope, |(_, y)| lerp(top, bottom, y / crease));
    c.stroke_in(&[(1.0, crease), (w - 1.0, crease)], 1.5, grey(0.05));
    c.stroke_in(&[(1.0, crease + 1.5), (w - 1.0, crease + 1.5)], 0.7, grey(0.2));

    // Rubber feet, one in each corner.
    for (x, y) in [(10.0, 58.0), (718.0, 58.0), (10.0, 452.0), (718.0, 452.0)] {
        let foot = c.rect(x, y, 74.0, 48.0);
        super::front::rounded_gradient(
            c.painter,
            foot,
            c.s(4.0),
            &[(0.0, rgb(0.20, 0.21, 0.24)), (1.0, rgb(0.15, 0.16, 0.18))],
            true,
        );
        c.painter
            .rect_stroke(foot, c.s(4.0), Stroke::new(c.s(1.0), grey(0.05)));
    }

    // The printed label: a matte black sticker, darker than the case it is stuck to.
    let sticker = sticker();
    c.fill(&sticker, grey(0.045));
    c.stroke_closed(&sticker, 0.8, grey(0.17));
}

fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

// MARK: - Drawing pieces

/// One piece of a line of mixed lettering: its font and size, and how far it is
/// dropped below the line, for subscripts, or raised above it.
#[derive(Clone)]
struct Piece {
    string: String,
    face: Face,
    size: f32,
    drop: f32,
}

impl Piece {
    fn new(string: &str, size: f32, drop: f32) -> Piece {
        Piece {
            string: string.into(),
            face: BOLD,
            size,
            drop,
        }
    }

    fn plain(string: &str, size: f32) -> Piece {
        Piece::new(string, size, 0.0)
    }

    fn variable(string: &str, size: f32) -> Piece {
        Piece {
            face: OBLIQUE,
            ..Piece::plain(string, size)
        }
    }

    fn serif(string: &str, size: f32) -> Piece {
        Piece {
            face: SERIF,
            ..Piece::plain(string, size)
        }
    }

    /// A subscript, 7 points unless given.
    fn low(string: &str) -> Piece {
        Piece::new(string, 7.0, 3.0)
    }

    fn low_at(string: &str, size: f32) -> Piece {
        Piece::new(string, size, 3.0)
    }

    /// A superscript, 7 points unless given.
    fn high(string: &str) -> Piece {
        Piece::new(string, 7.0, -3.5)
    }

    fn high_at(string: &str, size: f32) -> Piece {
        Piece::new(string, size, -3.5)
    }
}

// MARK: - Battery

fn draw_battery_diagram(c: &Canvas) {
    // The mark beside the cells, with its number.
    let mark = (36.0, 150.0, 25.0, 25.0);
    let centre = (mark.0 + mark.2 / 2.0, mark.1 + mark.3 / 2.0);
    c.painter
        .circle_stroke(c.p(centre), c.s(12.5), Stroke::new(c.s(1.3), INK));
    c.painter
        .circle_stroke(c.p(centre), c.s(8.5), Stroke::new(c.s(1.0), INK));
    c.stroke(&arc(centre, 4.5, 200f32.to_radians(), 20f32.to_radians(), false), 1.0);
    c.text("871B", (mark.0 + mark.2 + 1.0, mark.1 + mark.3 - 1.0), 7.5, Align2::LEFT_CENTER);

    // Three cells side by side, each with a rounded end and its terminal cap.
    for index in 0..3 {
        let x = 104.0 + index as f32 * 39.0;
        let (top, bottom) = (130.0, 198.0);
        let mut cell = vec![(x, top), (x + 17.0, top)];
        cell.extend(quad((x + 17.0, top), (x + 26.0, top), (x + 26.0, top + 10.0)));
        cell.push((x + 26.0, bottom - 10.0));
        cell.extend(quad((x + 26.0, bottom - 10.0), (x + 26.0, bottom), (x + 17.0, bottom)));
        cell.push((x, bottom));
        c.stroke_closed(&cell, 1.4, INK);
        let mut cap = vec![(x + 26.0, top + 10.0)];
        cap.extend(quad((x + 26.0, top + 10.0), (x + 31.0, top + 10.0), (x + 31.0, top + 16.0)));
        cap.push((x + 31.0, bottom - 16.0));
        cap.extend(quad((x + 31.0, bottom - 16.0), (x + 31.0, bottom - 10.0), (x + 26.0, bottom - 10.0)));
        c.stroke(&cap, 1.1);
    }
    c.text("#1", (195.0, 165.0), 9.5, Align2::CENTER_CENTER);
}

// MARK: - ISG and DSE

/// The loop counter: what ISG and DSE add or take away, what they compare with, and
/// which way each goes on to the next line or past it.
fn draw_counter_box(c: &Canvas) {
    let (bx, by, bw, bh) = (245.0, 69.0, 213.0, 169.0);
    let (mid_x, max_y) = (bx + bw / 2.0, by + bh);
    c.stroke_rect(bx, by, bw, bh, 1.8);
    c.run(&[Piece::plain("R = nnnnn.xxxyy", 10.5)], (mid_x, by + 12.0), 0.5);

    // The three outcomes, each in its own box.
    let outcomes = [("nnnnn + yy", "≤ xxx"), ("nnnnn ± yy", "> xxx"), ("nnnnn − yy", "≤ xxx")];
    for (index, (upper, lower)) in outcomes.iter().enumerate() {
        let (x, y, w) = (bx + 6.0 + index as f32 * 67.5, by + 22.0, 66.0);
        c.stroke_rect(x, y, w, 31.0, 1.1);
        c.run(&[Piece::plain(upper, 9.0)], (x + w / 2.0, y + 9.0), 0.5);
        c.run(&[Piece::plain(lower, 9.0)], (x + w / 2.0, y + 21.5), 0.5);
    }

    let (top, bottom) = (by + 53.0, max_y - 9.0);
    // Each instruction as a line of a program between its neighbours, with the path that
    // goes on to the next line at its left and the one that skips it at its right.
    for (name, centre) in [("ISG", bx + 49.0), ("DSE", bx + 160.0)] {
        let (sx, sy) = (centre - 16.0, top + 13.0);
        c.stroke_rect(sx, sy, 32.0, 75.0, 1.1);
        c.stroke(&[(sx, sy + 25.0), (sx + 32.0, sy + 25.0)], 1.1);
        c.stroke(&[(sx, sy + 50.0), (sx + 32.0, sy + 50.0)], 1.1);
        c.key(&[Piece::plain(name, 8.5)], (sx + 16.0, sy + 37.5), 26.0, 12.0);

        c.arrow((centre - 31.0, top), (centre - 31.0, bottom), 5.0, 1.2);
        let skip = centre + 32.0;
        c.stroke(&[(skip, top), (skip, sy + 46.0)], 1.2);
        c.dashed(&arc((skip, sy + 60.0), 14.0, -PI / 2.0, PI / 2.0, false), 1.2);
        c.arrow((skip, sy + 74.0), (skip, bottom), 5.0, 1.2);
    }
}

// MARK: - Conversions

fn draw_conversions(c: &Canvas) {
    let (bx, by, bw, bh) = (471.0, 66.0, 163.0, 84.0);
    let max_x = bx + bw;
    c.stroke_rect(bx, by, bw, bh, 1.8);
    let rows = [
        ("cm ÷ 2.54", "in"),
        ("kg × 2.204622622", "lbm"),
        ("ℓ ÷ 3.785411784", "gal"),
        ("°C × 1.8 + 32", "°F"),
    ];
    let height = bh / rows.len() as f32;
    for (index, (from, to)) in rows.iter().enumerate() {
        let y = by + height * (index as f32 + 0.5);
        if index > 0 {
            c.stroke(&[(bx, y - height / 2.0), (max_x, y - height / 2.0)], 1.1);
        }
        c.run(&[Piece::plain(from, 10.0)], (bx + 6.0, y), 0.0);
        c.arrow((max_x - 46.0, y), (max_x - 31.0, y), 5.5, 1.4);
        c.run(&[Piece::plain(to, 10.0)], (max_x - 27.0, y), 0.0);
    }
}

// MARK: - Errors, tests and matrix functions

/// The integral sign with its limits, as the label writes ∫ of x and y.
fn integral() -> Vec<Piece> {
    vec![Piece::new("∫", 12.0, 0.0), Piece::high_at("x", 6.5), Piece::new("y", 6.5, 4.0)]
}

fn draw_error_table(c: &Canvas) {
    let (left, right, top) = (471.0, 780.0, TABLE_TOP);
    let (number, test, matrix) = (left + 22.0, left + 191.0, left + 226.0);
    let rows = top + HEADING;
    let shared = rows + ROW * 10.0;
    let bottom = rows + ROW * 12.0;

    // Errors 10 and 11 have no test or matrix function beside them.
    c.stroke(
        &[
            (left, top),
            (right, top),
            (right, shared),
            (test, shared),
            (test, bottom),
            (left, bottom),
            (left, top),
        ],
        1.8,
    );
    c.stroke(&[(number, rows), (number, bottom)], LINE);
    c.stroke(&[(test, rows), (test, shared)], LINE);
    c.stroke(&[(matrix, rows), (matrix, shared)], LINE);
    for index in 0..12 {
        let y = rows + ROW * index as f32;
        c.stroke(&[(left, y), (if index < 11 { right } else { test }, y)], LINE);
    }
    let heading_y = top + HEADING / 2.0 + 0.5;
    c.run(&[Piece::plain("ERROR", 13.0)], ((number + test) / 2.0, heading_y), 0.5);
    c.run(&[Piece::plain("TEST", 13.0)], (test + 20.0, heading_y), 0.5);
    c.run(&[Piece::plain("MATRIX", 13.0)], (right - 40.0, heading_y), 0.5);

    let e = 10.5;
    let mut solve = vec![Piece::plain("SOLVE(SOLVE), ", 10.0)];
    solve.extend(integral());
    solve.push(Piece::plain(" (", 10.0));
    solve.extend(integral());
    solve.push(Piece::plain(")", 10.0));
    let errors: Vec<Vec<Piece>> = vec![
        vec![Piece::plain("y ÷ 0,  LN 0, …", e)],
        vec![Piece::plain("LN A, SIN A, …", e)],
        vec![Piece::plain("Σ Error", e)],
        vec![Piece::plain("R?, A", e), Piece::low("i j"), Piece::plain("?", e)],
        vec![Piece::plain("LBL?,GTO>MEM,PRGM>MEM", 10.0)],
        vec![Piece::plain("> 7 ", e)],
        vec![Piece::plain("SF > 9, CF > 9, F? > 9", e)],
        solve,
        vec![Piece::plain("SOLVE ?", e)],
        vec![],
        vec![Piece::plain("DIM > MEM", e)],
        vec![Piece::plain("DIM A ≠ DIM B", e)],
    ];
    let tests = ["≠0", ">0", "<0", "≥0", "≤0", "=y", "≠y", ">y", "<y", "≥y"];
    let m = 9.5;
    let matrices: Vec<Vec<Piece>> = vec![
        vec![Piece::plain("0 DIM", m)],
        vec![Piece::plain("1→R", m), Piece::low("0"), Piece::plain(",1→R", m), Piece::low("1")],
        vec![Piece::plain("A", m), Piece::high("P"), Piece::plain(" → Ã", m)],
        vec![Piece::plain("Ã → A", m), Piece::high("P")],
        vec![Piece::plain("A", m), Piece::high("T")],
        vec![Piece::plain("A", m), Piece::high("T"), Piece::plain("B", m)],
        vec![Piece::plain("B = B − AC", m)],
        vec![Piece::plain("MAX Σ | a", m), Piece::low("i j"), Piece::plain(" |", m)],
        vec![
            Piece::plain("(Σ | a", m),
            Piece::low("i j"),
            Piece::plain(" |", m),
            Piece::high("2"),
            Piece::plain(") ", m),
            Piece::high_at("½", 9.0),
        ],
        vec![Piece::plain("| A |", m)],
    ];
    for (index, error) in errors.iter().enumerate() {
        let y = rows + ROW * (index as f32 + 0.5) + 0.5;
        c.run(&[Piece::plain(&index.to_string(), 12.5)], ((left + number) / 2.0, y), 0.5);
        let end = c.run(error, (number + 5.0, y), 0.0);
        if index == 5 {
            c.key(&[Piece::plain("RTN", 9.5)], (end + 16.0, y), 30.0, 14.5);
        }
        if index == 9 {
            c.key(&[Piece::plain("ON", 9.5)], (number + 20.0, y), 28.0, 14.5);
            c.stroke(&[(number + 42.0, y + 8.0), (number + 50.0, y - 8.0)], 1.3);
            c.key(&[Piece::plain("×", 11.0)], (number + 64.0, y), 16.0, 14.5);
        }
        if index >= 10 {
            continue;
        }
        let relation = tests[index];
        let first: String = relation.chars().take(1).collect();
        let mut pieces = vec![Piece::serif("x", 15.0), Piece::plain(&first, 12.0)];
        pieces.push(if relation.ends_with('y') {
            Piece::serif("y", 15.0)
        } else {
            Piece::plain("0", 12.5)
        });
        c.run(&pieces, ((test + matrix) / 2.0, y - 0.5), 0.5);
        c.run(&matrices[index], (matrix + 5.0, y), 0.0);
    }
}

// MARK: - Statistics registers

fn draw_sums_table(c: &Canvas) {
    let header = ROW;
    let (bx, by, bw, bh) = (34.0, LOWER_TOP, 94.0, header + 135.0);
    c.stroke_rect(bx, by, bw, bh, 1.8);
    c.stroke(&[(bx, by + header), (bx + bw, by + header)], LINE);
    c.run(&[Piece::serif("Σ", 16.0)], (bx + bw / 2.0, by + header / 2.0), 0.5);
    let size = 11.0;
    let sigma = || Piece::plain("Σ", size);
    let sums: Vec<Vec<Piece>> = vec![
        vec![Piece::variable("n", size)],
        vec![sigma(), Piece::variable("x", size)],
        vec![sigma(), Piece::variable("x", size), Piece::high("2")],
        vec![sigma(), Piece::variable("y", size)],
        vec![sigma(), Piece::variable("y", size), Piece::high("2")],
        vec![sigma(), Piece::variable("xy", size)],
    ];
    let row = (bh - header - 8.0) / sums.len() as f32;
    for (index, sum) in sums.iter().enumerate() {
        let y = by + header + 4.0 + row * (index as f32 + 0.5);
        c.run(sum, (bx + 34.0, y), 1.0);
        c.arrow((bx + 40.0, y), (bx + 58.0, y), 5.5, 1.4);
        c.run(
            &[Piece::plain("R", size), Piece::low_at(&(index + 2).to_string(), 7.5)],
            (bx + 63.0, y),
            0.0,
        );
    }
}

// MARK: - What the two-number functions take and give

fn draw_function_table(c: &Canvas) {
    let (left, right, top) = (135.0, 461.0, LOWER_TOP);
    let (header, row) = (ROW, ROW);
    let bottom = top + header + row * 9.0;
    let keys = left + 53.0;
    let xs = keys + 64.0;
    let ys = xs + 38.0;
    c.stroke_rect(left, top, right - left, bottom - top, 1.8);
    for x in [keys, xs, ys] {
        c.stroke(&[(x, top), (x, bottom)], LINE);
    }
    c.run(&[Piece::serif("x", 17.0)], ((keys + xs) / 2.0, top + header / 2.0 - 1.0), 0.5);
    c.run(&[Piece::serif("y", 17.0)], ((xs + ys) / 2.0, top + header / 2.0 - 1.5), 0.5);

    let (size, legend, tall) = (11.5, 9.5, 14.0);
    let (x_middle, y_middle, key_middle) = ((keys + xs) / 2.0, (xs + ys) / 2.0, (left + keys) / 2.0);
    for index in 0..9 {
        let line_y = top + header + row * index as f32;
        c.stroke(&[(left, line_y), (ys, line_y)], LINE);
        let y = line_y + row / 2.0 + 0.3;
        let (x_at, y_at, key_at) = ((x_middle, y), (y_middle, y), (key_middle, y));
        match index {
            0 => {
                c.key(&[Piece::plain("→P", legend)], key_at, 28.0, tall);
                c.run(&[Piece::variable("r", size)], x_at, 0.5);
                c.run(&[Piece::plain("θ", size)], y_at, 0.5);
            }
            1 => {
                c.key(&[Piece::plain("→R", legend)], key_at, 28.0, tall);
                c.run(&[Piece::variable("x", size)], x_at, 0.5);
                c.run(&[Piece::variable("y", size)], y_at, 0.5);
            }
            2 => {
                c.key(&[], key_at, 18.0, tall);
                c.barred("x", (key_at.0, key_at.1 + 0.8), legend);
                c.barred("x", x_at, size);
                c.barred("y", y_at, size);
            }
            3 => {
                c.key(&[Piece::variable("s", legend)], key_at, 18.0, tall);
                c.run(&[Piece::variable("s", size), Piece::low_at("x", 8.0)], x_at, 0.5);
                c.run(&[Piece::variable("s", size), Piece::low_at("y", 8.0)], y_at, 0.5);
            }
            4 => {
                c.key(
                    &[Piece::variable("ŷ", legend), Piece::plain(", ", legend), Piece::variable("r", legend)],
                    key_at,
                    28.0,
                    tall,
                );
                c.run(&[Piece::variable("ŷ", size)], x_at, 0.5);
                c.run(&[Piece::variable("r", size)], y_at, 0.5);
            }
            5 => {
                c.key(&[Piece::plain("L.R.", legend)], key_at, 30.0, tall);
                c.run(&[Piece::variable("B", size)], x_at, 0.5);
                c.run(&[Piece::variable("A", size)], y_at, 0.5);
            }
            6 => {
                c.key(&[Piece::plain("RCL", 8.5)], (key_at.0 - 12.0, y), 23.0, tall);
                c.key(&[Piece::plain("Σ+", legend)], (key_at.0 + 13.0, y), 22.0, tall);
                c.run(&[Piece::plain("Σ", size), Piece::variable("x", size)], x_at, 0.5);
                c.run(&[Piece::plain("Σ", size), Piece::variable("y", size)], y_at, 0.5);
            }
            7 => {
                c.key(&[Piece::plain("%", legend)], key_at, 20.0, tall);
                c.fraction(&[Piece::variable("x·y", 8.5)], &[Piece::plain("100", 8.0)], x_at);
                c.run(&[Piece::variable("y", size)], y_at, 0.5);
            }
            _ => {
                c.key(&[Piece::plain("Δ%", legend)], key_at, 26.0, tall);
                c.fraction(
                    &[Piece::variable("x−y", 8.5)],
                    &[Piece::variable("y", 8.5)],
                    (x_middle - 15.0, y - 0.5),
                );
                c.run(&[Piece::plain("× 100", 8.5)], (x_middle - 2.0, y), 0.0);
                c.run(&[Piece::variable("y", size)], y_at, 0.5);
            }
        }
    }

    // A brace gathers two rows and points at the picture of what they work out.
    let brace = |first: usize| {
        let from = top + header + row * first as f32 + 3.0;
        let to = from + row * 2.0 - 6.0;
        let middle = (from + to) / 2.0;
        let mut path = vec![(ys + 3.0, from)];
        path.extend(quad((ys + 3.0, from), (ys + 7.0, from), (ys + 7.0, from + 6.0)));
        path.push((ys + 7.0, middle - 5.0));
        path.extend(quad((ys + 7.0, middle - 5.0), (ys + 7.0, middle), (ys + 11.0, middle)));
        path.extend(quad((ys + 11.0, middle), (ys + 7.0, middle), (ys + 7.0, middle + 5.0)));
        path.push((ys + 7.0, to - 6.0));
        path.extend(quad((ys + 7.0, to - 6.0), (ys + 7.0, to), (ys + 3.0, to)));
        c.stroke(&path, 1.2);
        c.arrow((ys + 15.0, middle), (ys + 28.0, middle), 5.5, 1.4);
    };

    // Rectangular and polar: r and θ, or x and y, name the same point.
    brace(0);
    let (plot_left, plot_right) = (ys + 35.0, right - 22.0);
    let (polar_top, polar_bottom) = (top + 31.0, top + 106.0);
    c.stroke(
        &[(plot_left, polar_top - 8.0), (plot_left, polar_bottom), (plot_right + 4.0, polar_bottom)],
        1.2,
    );
    c.dashed(&[(plot_left, polar_top), (plot_right, polar_top), (plot_right, polar_bottom)], 1.2);
    c.stroke(&[(plot_left, polar_bottom), (plot_right, polar_top)], 1.2);
    c.run(&[Piece::variable("x", 10.5)], ((plot_left + plot_right) / 2.0, polar_top - 10.0), 0.5);
    c.run(&[Piece::variable("y", 10.5)], (plot_right + 10.0, (polar_top + polar_bottom) / 2.0), 0.5);
    c.run(&[Piece::variable("r", 10.5)], (plot_left + 42.0, polar_bottom - 42.0), 0.5);
    let slope = (polar_bottom - polar_top).atan2(plot_right - plot_left);
    c.stroke(&arc((plot_left, polar_bottom), 96.0, 0.0, -slope + 0.07, true), 1.1);
    let tip = (plot_left + 96.0 * slope.cos(), polar_bottom - 96.0 * slope.sin());
    c.arrow((tip.0 + 2.6, tip.1 + 6.0), tip, 5.5, 1.0);
    c.run(&[Piece::plain("θ", 10.5)], (plot_left + 80.0, polar_bottom - 17.0), 0.5);

    // Linear regression: the line through the points, its slope A and intercept B.
    brace(4);
    let (fit_top, fit_bottom) = (top + 128.0, bottom - 12.0);
    c.stroke(
        &[(plot_left, fit_top), (plot_left, fit_bottom), (plot_right + 8.0, fit_bottom)],
        1.2,
    );
    let start = (plot_left - 6.0, fit_bottom - 5.0);
    let end = (plot_right + 6.0, fit_top + 2.0);
    c.stroke(&[start, end], 1.2);
    let on = |f: f32| (start.0 + (end.0 - start.0) * f, start.1 + (end.1 - start.1) * f);
    let (intercept, near, far) = (on(6.0 / (end.0 - start.0)), on(0.36), on(0.9));
    for point in [intercept, near, far] {
        c.painter.circle_filled(c.p(point), c.s(2.6), INK);
    }
    c.dashed(&[near, (far.0, near.1), far], 1.2);
    c.run(&[Piece::variable("A = y/x", 10.5)], (plot_left + 14.0, fit_top + 12.0), 0.0);
    c.run(&[Piece::variable("x", 10.5)], ((near.0 + far.0) / 2.0, near.1 + 10.0), 0.5);
    c.run(&[Piece::variable("y", 10.5)], (far.0 + 10.0, (near.1 + far.1) / 2.0), 0.5);
    c.run(&[Piece::variable("B", 9.5)], (plot_left + 13.0, fit_bottom + 6.5), 0.5);
}

// MARK: - Credit

/// Where the real label has its notice of compliance, under the error table.
fn draw_credit(c: &Canvas) {
    let lines = ["\u{201C}Built with admiration and care", "by softwarenerd using AI.\u{201D}"];
    for (index, string) in lines.iter().enumerate() {
        let at = c.p((if index == 0 { 471.0 } else { 476.0 }, 476.0 + index as f32 * 13.5));
        let mut job = egui::text::LayoutJob::default();
        job.append(
            string,
            0.0,
            egui::TextFormat {
                font_id: legend::font(BOLD, c.s(9.5)),
                extra_letter_spacing: c.s(0.6),
                color: INK,
                ..Default::default()
            },
        );
        let galley = c.painter.layout_job(job);
        c.painter.galley(at, galley, INK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_is_two_triangles() {
        assert_eq!(triangulate(&rect_points(0.0, 0.0, 2.0, 2.0)).len(), 6);
    }

    #[test]
    fn the_sticker_and_the_door_triangulate_whole() {
        // A simple polygon of n corners is n − 2 triangles, whichever way it winds.
        let sticker = sticker();
        assert_eq!(triangulate(&sticker).len(), (sticker.len() - 2) * 3);
        let door = [(89.0, 0.0), (89.0, 16.0), (94.0, 16.0), (94.0, 106.0), (206.0, 106.0), (206.0, 0.0)];
        assert_eq!(triangulate(&door).len(), (door.len() - 2) * 3);
        let mut reversed = door.to_vec();
        reversed.reverse();
        assert_eq!(triangulate(&reversed).len(), (door.len() - 2) * 3);
    }

    #[test]
    fn arcs_run_the_way_swiftui_draws_them() {
        // Counterclockwise in angle (clockwise false) from -90° to 90° bulges right.
        let bulge = arc((0.0, 0.0), 10.0, -PI / 2.0, PI / 2.0, false);
        assert!(bulge.iter().all(|&(x, _)| x >= -1e-4));
        // Clockwise from 0 to a negative angle rises (y down).
        let rise = arc((0.0, 0.0), 10.0, 0.0, -0.5, true);
        assert!(rise.iter().all(|&(_, y)| y <= 1e-4));
        assert_eq!(rise.len(), 9);
    }
}
