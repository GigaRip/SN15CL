// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! The calculator's face: the case, the bezel and its LCD window, the keyboard panel
//! and its 39 keys. (Port of CalculatorView.swift and KeyView.swift.)
//!
//! The layout is computed once from the area it is given and drawn with the painter;
//! the keys are hit-tested against the same rectangles. Every measure is the Swift
//! view's, in points, scaled to the area.

use egui::epaint::Vertex;
use egui::{Color32, Mesh, Painter, Pos2, Rect, Rounding, Shape, Stroke, Vec2};

use super::layout::{self, KeySpec};
use super::lcd;
use super::legend::{self, Face, Weight};
use super::Model;
use sn15c::calculator::Key;

// MARK: - Metrics (points, after CalculatorView.Metrics)

pub const KEY_W: f32 = 56.0;
pub const KEY_H: f32 = 54.0;
pub const LEGEND_H: f32 = 26.0;
pub const PITCH_X: f32 = 74.0;
pub const PITCH_Y: f32 = 88.0;
pub const KEYBOARD_W: f32 = PITCH_X * 9.0 + KEY_W;
pub const KEYBOARD_H: f32 = PITCH_Y * 3.0 + LEGEND_H + KEY_H;
/// Black case visible either side of the bezel and keyboard.
const BODY_MARGIN: f32 = 16.0;
const PANEL_PAD: f32 = 24.0;
const FRAME_W: f32 = 3.0;
const LCD_W: f32 = 400.0;
const NAMEPLATE_H: f32 = 13.0;
const BEND_H: f32 = 11.0;
const BODY_BOTTOM: f32 = 8.0;
/// The gap between the bezel and the keyboard panel.
const STACK_GAP: f32 = 14.0;

const PANEL_W: f32 = KEYBOARD_W + 2.0 * PANEL_PAD;
const PANEL_TOP_PAD: f32 = 12.0;
const PANEL_H: f32 = PANEL_TOP_PAD + KEYBOARD_H + NAMEPLATE_H + 11.0;
const LCD_H: f32 = LCD_W / lcd::ASPECT_RATIO;
/// The LCD window: the glass inside its bevelled silver lip.
const LCD_FRAME: Vec2 = Vec2::new(LCD_W + 36.0, LCD_H + 9.0);
const LCD_LEFT: f32 = 89.0;
const LCD_TOP: f32 = 26.0 + BEND_H;
const BEZEL_H: f32 = LCD_TOP + LCD_FRAME.y + 26.0;
const BADGE: Vec2 = Vec2::new(66.0, 4.0 + 34.0 + 3.0 + 22.0 + 4.0);
const CASE_W: f32 = PANEL_W + 2.0 * BODY_MARGIN;
const CASE_H: f32 = BEZEL_H + STACK_GAP + PANEL_H + BODY_BOTTOM;
/// The size the whole face is laid out at.
pub const DESIGN: Vec2 = Vec2::new(CASE_W, CASE_H);

/// The key cap's faces (KeyCapStyle).
const FRONT_H: f32 = 19.0;
const BEVEL_H: f32 = 3.15;
const RIDGE_H: f32 = 9.8;
const CAP_RADIUS: f32 = 4.5;
const WELL_MARGIN: f32 = 3.5;

// MARK: - Palette (after CalculatorView.Palette)

const fn grey(white: f32) -> Color32 {
    let v = (white * 255.0 + 0.5) as u8;
    Color32::from_rgb(v, v, v)
}

const fn rgb(r: f32, g: f32, b: f32) -> Color32 {
    Color32::from_rgb((r * 255.0 + 0.5) as u8, (g * 255.0 + 0.5) as u8, (b * 255.0 + 0.5) as u8)
}

pub const PANEL: Color32 = rgb(0.115, 0.115, 0.12);
pub const GOLD: Color32 = rgb(0.91, 0.66, 0.22);
pub const BLUE: Color32 = rgb(0.22, 0.62, 0.90);
pub const LEGEND: Color32 = grey(0.91);
const SILVER_TEXT: Color32 = rgb(0.74, 0.74, 0.77);

/// The 15C's trim is silver, as the other Voyagers' is: a plain grey of this
/// brightness. (The 12C tints it gold.)
fn metal(white: f32) -> Color32 {
    rgb(white, white, white)
}

/// Polished metal trim, lit unevenly along its length (left to right).
fn silver() -> [(f32, Color32); 5] {
    [
        (0.0, metal(0.62)),
        (0.25, metal(0.88)),
        (0.5, metal(0.70)),
        (0.75, metal(0.92)),
        (1.0, metal(0.66)),
    ]
}

fn black(opacity: f32) -> Color32 {
    Color32::from_black_alpha((opacity * 255.0 + 0.5) as u8)
}

/// White at an opacity, blended as SwiftUI blends it: in sRGB. (egui's
/// `Color32::from_white_alpha` takes the alpha as linear light, which makes a faint
/// white several times brighter than the Mac draws it.)
fn white(opacity: f32) -> Color32 {
    let a = (opacity * 255.0 + 0.5) as u8;
    Color32::from_rgba_premultiplied(a, a, a, a)
}

// MARK: - Layout

/// Where every piece of the face sits, computed from the area it is drawn in.
pub struct Layout {
    /// Points to pixels-in-the-area.
    pub scale: f32,
    pub case: Rect,
    pub bezel: Rect,
    /// The silver frame around the glass.
    pub lcd_frame: Rect,
    /// The glass itself.
    pub lcd: Rect,
    pub panel: Rect,
    pub badge: Rect,
    pub keys: Vec<KeyRect>,
}

/// One key's rectangles.
pub struct KeyRect {
    pub spec: &'static KeySpec,
    /// The key cap itself.
    pub cap: Rect,
}

impl Layout {
    /// Lays the face out inside `area`, keeping its proportions and centring it.
    pub fn new(area: Rect) -> Layout {
        let scale = (area.width() / DESIGN.x).min(area.height() / DESIGN.y);
        let case = Rect::from_center_size(area.center(), DESIGN * scale);
        let s = |v: f32| v * scale;
        let at = |x: f32, y: f32| case.min + Vec2::new(s(x), s(y));

        let bezel = Rect::from_min_size(at(BODY_MARGIN, 0.0), Vec2::new(s(PANEL_W), s(BEZEL_H)));
        let lcd_frame = Rect::from_min_size(at(BODY_MARGIN + LCD_LEFT, LCD_TOP), LCD_FRAME * scale);
        let lcd = Rect::from_min_size(
            lcd_frame.min + Vec2::new(s(18.0), s(4.0)),
            Vec2::new(s(LCD_W), s(LCD_H)),
        );
        let badge = Rect::from_min_size(
            at(BODY_MARGIN + PANEL_W - 16.0 - BADGE.x, 20.0 + BEND_H),
            BADGE * scale,
        );
        let panel = Rect::from_min_size(
            at(BODY_MARGIN, BEZEL_H + STACK_GAP),
            Vec2::new(s(PANEL_W), s(PANEL_H)),
        );

        // The keyboard sits inside the panel's padding; each cap is below its legend strip.
        let keyboard = panel.min + Vec2::new(s(PANEL_PAD), s(PANEL_TOP_PAD));
        let keys = layout::KEYS
            .iter()
            .map(|spec| {
                let x = keyboard.x + s(PITCH_X * spec.col as f32);
                let y = keyboard.y + s(LEGEND_H + PITCH_Y * spec.row as f32);
                // The ENTER key is tall: it reaches down into the row below.
                let height = if spec.key == Key::Enter { KEY_H + PITCH_Y } else { KEY_H };
                KeyRect {
                    spec,
                    cap: Rect::from_min_size(Pos2::new(x, y), Vec2::new(s(KEY_W), s(height))),
                }
            })
            .collect();

        Layout {
            scale,
            case,
            bezel,
            lcd_frame,
            lcd,
            panel,
            badge,
            keys,
        }
    }

    /// The key whose cap contains `pos`, if any.
    pub fn key_at(&self, pos: Pos2) -> Option<&'static KeySpec> {
        self.keys.iter().find(|k| k.cap.contains(pos)).map(|k| k.spec)
    }
}

// MARK: - Drawing

/// Draws the whole face. `pressed` is the key the pointer is holding, to sink it.
///
/// The face is drawn in design points, then scaled to the layout: everything below
/// works in points offset from the case's corner, through `Pen`.
pub fn draw(ui: &egui::Ui, layout: &Layout, model: &Model, pressed: Option<Key>) {
    let painter = ui.painter();
    let pen = Pen {
        painter,
        scale: layout.scale,
    };

    draw_case(&pen, layout);
    draw_bezel(&pen, layout);
    draw_lcd_window(ui, &pen, layout, model);
    draw_badge(&pen, layout);
    draw_keyboard_panel(&pen, layout);
    draw_brackets(&pen, layout);
    for key in &layout.keys {
        draw_key(&pen, key, pressed == Some(key.spec.key));
    }
}

/// The painter and the scale from points to the area.
struct Pen<'a> {
    painter: &'a Painter,
    scale: f32,
}

impl Pen<'_> {
    fn s(&self, v: f32) -> f32 {
        v * self.scale
    }
}

/// The black case: a soft vertical gradient, the bend along the top catching a
/// little more light, and an edge lit from above.
fn draw_case(pen: &Pen, layout: &Layout) {
    let r = layout.case;
    let radius = pen.s(12.0);
    rounded_gradient(pen.painter, r, radius, &[(0.0, grey(0.30)), (1.0, grey(0.04))], true);
    let inner = r.shrink(pen.s(1.0));
    rounded_gradient(
        pen.painter,
        inner,
        radius - pen.s(1.0),
        &[(0.0, grey(0.13)), (0.5, grey(0.075)), (1.0, grey(0.05))],
        true,
    );
    let bend = pen.s(BEND_H - 1.0) / inner.height();
    rounded_gradient(
        pen.painter,
        inner,
        radius - pen.s(1.0),
        &[(0.0, white(0.07)), (bend, white(0.07)), (bend, Color32::TRANSPARENT), (1.0, Color32::TRANSPARENT)],
        true,
    );
}

/// The brushed-silver bezel, folded back along a crease at the top of the case.
fn draw_bezel(pen: &Pen, layout: &Layout) {
    let r = layout.bezel;
    let painter = pen.painter;
    rounded_gradient(
        painter,
        r,
        0.0,
        &[(0.0, metal(0.86)), (0.35, metal(0.74)), (0.6, metal(0.80)), (1.0, metal(0.66))],
        true,
    );

    // Fine horizontal streaks. A fixed seed keeps the grain identical on every redraw.
    let mut seed: u64 = 0x15C;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f32 / (1u64 << 31) as f32
    };
    // Swift's streaks: one every half point, half a point tall. Each is drawn
    // into the physical pixel row it falls in, weighted by how much of the row it
    // covers, which is how the Mac's renderer resolves them: on a Retina screen a
    // streak is one pixel, on a 1x screen two streaks share a pixel and average.
    // They are a plain mesh: the painter's anti-aliased rectangles would feather
    // each streak across two or three rows, and the overlaps build into bands.
    let pixel = 1.0 / painter.ctx().pixels_per_point();
    let step = pen.s(0.5);
    let coverage = (step / pixel).min(1.0);
    let w = r.width();
    let mut mesh = Mesh::default();
    let mut y = 0.0;
    while y < r.height() {
        let start = if random() < 0.7 { 0.0 } else { random() * w };
        let length = if random() < 0.7 { w } else { random() * w };
        let light = random() < 0.5;
        let alpha = ((0.03 + random() * 0.07) * coverage * 255.0).round() as u8;
        let colour = if light {
            Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
        } else {
            Color32::from_black_alpha(alpha)
        };
        // The pixel row this streak falls in.
        let row = ((r.min.y + y) / pixel).floor() * pixel;
        let x0 = r.min.x + start;
        let x1 = (x0 + length).min(r.max.x);
        let rect = Rect::from_min_max(Pos2::new(x0, row.max(r.min.y)), Pos2::new(x1, (row + pixel).min(r.max.y)));
        mesh.add_colored_rect(rect, colour);
        y += step;
    }
    painter.add(Shape::mesh(mesh));

    // The crease: a shadow over the folded part, a dark line and a lit edge.
    let fold = pen.s(BEND_H - 1.0);
    let band = Rect::from_min_size(r.min, Vec2::new(r.width(), fold));
    rounded_gradient(painter, band, 0.0, &[(0.0, black(0.16)), (1.0, black(0.07))], true);
    painter.rect_filled(
        Rect::from_min_size(Pos2::new(r.min.x, r.min.y + fold), Vec2::new(r.width(), pen.s(0.5))),
        0.0,
        black(0.22),
    );
    painter.rect_filled(
        Rect::from_min_size(Pos2::new(r.min.x, r.min.y + fold + pen.s(0.5)), Vec2::new(r.width(), pen.s(1.0))),
        0.0,
        white(0.55),
    );
    // A shadow along the bottom.
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(r.min.x, r.max.y - pen.s(1.5)), r.max),
        0.0,
        black(0.45),
    );
}

/// The glass, sunk behind a bevelled silver lip.
fn draw_lcd_window(ui: &egui::Ui, pen: &Pen, layout: &Layout, model: &Model) {
    let painter = pen.painter;
    let frame = layout.lcd_frame;
    // The lip: a silver gradient, lighter towards the bottom, inside a lit edge.
    let radius = pen.s(7.0);
    rounded_gradient(painter, frame, radius, &[(0.0, grey(0.36)), (1.0, grey(1.0))], true);
    rounded_gradient(
        painter,
        frame.shrink(pen.s(1.0)),
        radius - pen.s(1.0),
        &[(0.0, metal(0.52)), (0.5, metal(0.78)), (1.0, metal(0.95))],
        true,
    );

    // The glass, with its held or blinking display.
    let glass = layout.lcd;
    lcd::draw(ui, glass, &model.lcd());
    // The lip's shadow falls on the glass along the top and the left.
    let top = Rect::from_min_size(glass.min, Vec2::new(glass.width(), pen.s(7.0)));
    rounded_gradient(painter, top, 0.0, &[(0.0, black(0.30)), (1.0, Color32::TRANSPARENT)], true);
    let left = Rect::from_min_size(glass.min, Vec2::new(pen.s(5.0), glass.height()));
    rounded_gradient(painter, left, 0.0, &[(0.0, black(0.18)), (1.0, Color32::TRANSPARENT)], false);
    painter.rect_stroke(glass, pen.s(3.0), Stroke::new(pen.s(1.0), black(0.45)));
}

/// The dark keyboard panel in its silver frame, whose bottom edge thickens into a bar
/// with the maker's name set into it.
fn draw_keyboard_panel(pen: &Pen, layout: &Layout) {
    let painter = pen.painter;
    let r = layout.panel;
    let radius = pen.s(8.0);
    // The frame is the panel filled with silver, the dark panel inset within it.
    rounded_gradient(painter, r, radius, &silver(), false);
    let frame = pen.s(FRAME_W);
    let inner = Rect::from_min_max(
        r.min + Vec2::splat(frame),
        Pos2::new(r.max.x - frame, r.max.y - pen.s(NAMEPLATE_H)),
    );
    painter.rect_filled(
        inner,
        Rounding {
            nw: radius - frame,
            ne: radius - frame,
            sw: 0.0,
            se: 0.0,
        },
        PANEL,
    );

    // The nameplate: a short bar, the name on the panel's black, then a long bar.
    let font = legend::font(Face::Sans, pen.s(12.5));
    let mut job = egui::text::LayoutJob::default();
    job.append(
        "S O F T W A R E \u{2022} N E R D",
        0.0,
        egui::TextFormat {
            font_id: font,
            extra_letter_spacing: pen.s(7.0),
            color: SILVER_TEXT,
            ..Default::default()
        },
    );
    let galley = painter.layout_job(job);
    let left = r.min.x + pen.s(26.0);
    let plate = Rect::from_min_max(
        Pos2::new(left, r.max.y - pen.s(NAMEPLATE_H)),
        Pos2::new(left + pen.s(14.0) + galley.size().x + pen.s(8.0), r.max.y),
    );
    painter.rect_filled(plate, 0.0, PANEL);
    let text_pos = Pos2::new(left + pen.s(14.0), plate.center().y - galley.size().y / 2.0);
    painter.galley(text_pos, galley, SILVER_TEXT);

    painter.rect_stroke(r, radius, Stroke::new(pen.s(0.5), black(0.6)));
}

/// The gold bracket grouping the CLEAR legends, with
/// its title set into the top line.
fn draw_brackets(pen: &Pen, layout: &Layout) {
    let painter = pen.painter;
    let stroke = Stroke::new(pen.s(1.0), GOLD);
    for group in layout::GROUPS {
        let first = &layout.keys[group.row * 10 + group.first_col];
        let last = &layout.keys[group.row * 10 + group.last_col];
        let left = first.cap.min.x;
        let right = last.cap.max.x;
        // The bracket's frame starts 3 points above the legend strip over the caps.
        let frame_top = first.cap.min.y - pen.s(LEGEND_H + 3.0);
        let top = frame_top + pen.s(5.0);
        let bottom = frame_top + pen.s(11.0);
        painter.add(Shape::line(
            vec![
                Pos2::new(left, bottom),
                Pos2::new(left, top),
                Pos2::new(right, top),
                Pos2::new(right, bottom),
            ],
            stroke,
        ));
        // The title on a patch of panel that breaks the line.
        let size = pen.s(10.0);
        let title = legend::Legend::new(painter, group.title, size, Weight::Medium, pen.s(0.5), GOLD);
        let centre_y = frame_top + pen.s(5.5);
        let (ascent, height) = legend::line_box(painter, legend::font(Face::SansBold, size));
        let centre_x = (left + right) / 2.0;
        let patch = Rect::from_center_size(
            Pos2::new(centre_x, centre_y),
            Vec2::new(title.width() + pen.s(10.0), height),
        );
        painter.rect_filled(patch, 0.0, PANEL);
        title.draw(painter, centre_x, centre_y - height / 2.0 + ascent);
    }
}

/// The shades for a key cap's faces.
struct KeyColors {
    bevel: Color32,
    face: Color32,
    ridge: Color32,
    front_top: Color32,
    front_bottom: Color32,
    legend: Color32,
}

fn colors_for(key: Key) -> KeyColors {
    match key {
        Key::ShiftF => KeyColors {
            bevel: rgb(0.98, 0.76, 0.36),
            face: rgb(0.92, 0.64, 0.15),
            ridge: rgb(0.95, 0.69, 0.22),
            front_top: rgb(0.80, 0.54, 0.10),
            front_bottom: rgb(0.84, 0.58, 0.13),
            legend: Color32::BLACK,
        },
        Key::ShiftG => KeyColors {
            bevel: rgb(0.52, 0.78, 0.97),
            face: rgb(0.22, 0.60, 0.90),
            ridge: rgb(0.30, 0.66, 0.93),
            front_top: rgb(0.11, 0.47, 0.78),
            front_bottom: rgb(0.14, 0.51, 0.82),
            legend: Color32::BLACK,
        },
        _ => KeyColors {
            bevel: grey(0.34),
            face: grey(0.19),
            ridge: grey(0.25),
            front_top: grey(0.085),
            front_bottom: grey(0.12),
            legend: LEGEND,
        },
    }
}

/// A colour with its brightness lowered by `amount` (SwiftUI's `.brightness`).
fn dim(c: Color32, amount: f32) -> Color32 {
    let d = (amount * 255.0) as u8;
    Color32::from_rgba_premultiplied(c.r().saturating_sub(d), c.g().saturating_sub(d), c.b().saturating_sub(d), c.a())
}

/// One Voyager key: a recessed well holding a cap with a top face for the main
/// legend and a slanted front face for the blue g-legend, and the gold f-legend
/// above it.
fn draw_key(pen: &Pen, key: &KeyRect, pressed: bool) {
    let painter = pen.painter;
    let spec = key.spec;
    let mut c = colors_for(spec.key);
    if pressed {
        for colour in [&mut c.bevel, &mut c.face, &mut c.ridge, &mut c.front_top, &mut c.front_bottom, &mut c.legend] {
            *colour = dim(*colour, 0.06);
        }
    }

    // The well: black, its rim lit along the bottom.
    let well = key.cap.expand(pen.s(WELL_MARGIN));
    let well_radius = pen.s(CAP_RADIUS + WELL_MARGIN);
    rounded_gradient(painter, well.expand(pen.s(0.5)), well_radius, &[(0.0, Color32::BLACK), (1.0, grey(0.24))], true);
    painter.rect_filled(well.shrink(pen.s(0.5)), well_radius, Color32::BLACK);

    // The cap, sunk a little while it is held.
    let cap = key.cap.translate(Vec2::new(0.0, if pressed { pen.s(1.5) } else { 0.0 }));
    // ON has a single face; every other key has a front face, even with no legend.
    let has_front = spec.key != Key::On;
    let h = cap.height();
    let top_h = if has_front { h - pen.s(FRONT_H) } else { h };
    // The bevel and ridge are fixed heights, so the tall ENTER key gets the same edges.
    let mut stops = vec![
        (0.0, c.bevel),
        (pen.s(BEVEL_H) / h, c.bevel),
        (pen.s(BEVEL_H + 1.75) / h, c.face),
        ((top_h - pen.s(RIDGE_H)) / h, c.face),
        (top_h / h, if has_front { c.ridge } else { c.face }),
    ];
    if has_front {
        stops.push((top_h / h, c.front_top));
        stops.push((1.0, c.front_bottom));
    }
    rounded_gradient(painter, cap, pen.s(CAP_RADIUS), &stops, true);

    // The main legend, on the top face.
    let face_centre = Pos2::new(cap.center().x, cap.min.y + top_h / 2.0);
    draw_main_legend(pen, spec, face_centre, c.legend);

    // The blue g-legend, on the front face. A lone lowercase s looks small beside
    // the capitals, so it is set a size up.
    if let Some(g) = spec.g_label {
        let small_s = g == "s";
        legend::draw_centred(
            painter,
            g,
            pen.s(if small_s { 12.5 } else { 10.5 }),
            Weight::Bold,
            pen.s(0.7),
            if pressed { dim(BLUE, 0.06) } else { BLUE },
            Pos2::new(cap.center().x, cap.max.y - pen.s(FRONT_H) / 2.0 + pen.s(if small_s { 0.5 } else { 1.5 })),
        );
    }

    // The gold f-legend, standing 4 points above the cap.
    if let Some(f) = spec.f_label {
        let size = pen.s(11.5);
        let (ascent, height) = legend::line_box(painter, legend::font(Face::SansBold, size));
        let baseline = key.cap.min.y - pen.s(4.0) - (height - ascent);
        legend::Legend::new(painter, f, size, Weight::Medium, pen.s(0.5), GOLD).draw(painter, key.cap.center().x, baseline);
    }
}

/// A key's main legend, centred on its top face (KeyCapStyle.mainLegend).
fn draw_main_legend(pen: &Pen, spec: &KeySpec, centre: Pos2, colour: Color32) {
    let painter = pen.painter;
    match spec.key {
        Key::Enter => {
            // The letters stacked one above the other.
            let size = pen.s(16.0);
            let (_, line) = legend::line_box(painter, legend::font(Face::SansBold, size));
            let letters: Vec<char> = spec.label.chars().collect();
            let top = centre.y - line * letters.len() as f32 / 2.0;
            for (i, letter) in letters.iter().enumerate() {
                let y = top + line * (i as f32 + 0.5);
                legend::draw_centred(painter, &letter.to_string(), size, Weight::Medium, 0.0, colour, Pos2::new(centre.x, y));
            }
        }
        Key::ShiftF | Key::ShiftG => {
            // The f, as tall as a capital, sits on the plain legends' baseline. The g is
            // raised so that the whole letter, tail included, is centred in the same band.
            let dy = if spec.key == Key::ShiftG { -2.1 } else { 1.3 };
            legend::draw_centred(
                painter,
                spec.label,
                pen.s(17.5),
                Weight::Medium,
                0.0,
                colour,
                centre + Vec2::new(0.0, pen.s(dy)),
            );
        }
        Key::Divide => {
            // The font's sign has square dots. The original's are round.
            let r = Rect::from_center_size(centre + Vec2::new(pen.s(0.5), pen.s(1.5)), Vec2::new(pen.s(15.0), pen.s(14.6)));
            let bar = r.height() * 0.25;
            let dot = r.height() * 0.33;
            painter.rect_filled(
                Rect::from_center_size(r.center(), Vec2::new(r.width(), bar)),
                0.0,
                colour,
            );
            painter.circle_filled(Pos2::new(r.center().x, r.min.y + dot / 2.0), dot / 2.0, colour);
            painter.circle_filled(Pos2::new(r.center().x, r.max.y - dot / 2.0), dot / 2.0, colour);
        }
        Key::Multiply => {
            // Drawn to the plus sign's size and stroke width, which the font's sign lacks.
            let r = Rect::from_center_size(centre + Vec2::new(pen.s(0.5), pen.s(1.5)), Vec2::splat(pen.s(15.0)));
            let stroke = pen.s(3.9);
            let inset = stroke / (2.0 * 2f32.sqrt());
            let st = Stroke::new(stroke, colour);
            painter.line_segment([r.min + Vec2::splat(inset), r.max - Vec2::splat(inset)], st);
            painter.line_segment(
                [Pos2::new(r.max.x - inset, r.min.y + inset), Pos2::new(r.min.x + inset, r.max.y - inset)],
                st,
            );
        }
        Key::Add | Key::Subtract => {
            legend::draw_centred(painter, spec.label, pen.s(28.0), Weight::Bold, 0.0, colour, centre + Vec2::new(0.0, pen.s(1.0)));
        }
        _ => {
            // The bevel takes the top of the face, so nudge down to centre on what is left.
            let count = spec.label.chars().count();
            let size = if spec.key == Key::Swap {
                // The exchange key's legend is a little larger than the other variable legends.
                16.5
            } else if spec.label.contains('{') || spec.label.contains('«') {
                15.5
            } else if count > 1 {
                17.5
            } else {
                20.5
            };
            let dx = if spec.key == Key::Swap { 0.25 } else { 0.0 };
            legend::draw_centred(
                painter,
                spec.label,
                pen.s(size),
                Weight::Medium,
                pen.s(if count > 1 { 0.5 } else { 0.0 }),
                colour,
                centre + Vec2::new(pen.s(dx), pen.s(1.3)),
            );
        }
    }
}

/// The corner badge: an "sn" roundel on a silver panel above the model number. It
/// turns the calculator over.
fn draw_badge(pen: &Pen, layout: &Layout) {
    let painter = pen.painter;
    let r = layout.badge;
    let panel_stops = [(0.0, metal(0.60)), (0.33, metal(0.90)), (0.67, metal(0.72)), (1.0, metal(0.86))];

    // A soft shadow, the black surround and its fine edge.
    painter.rect_filled(r.translate(Vec2::new(0.0, pen.s(1.0))), pen.s(7.0), black(0.35));
    painter.rect_filled(r, pen.s(7.0), grey(0.05));
    painter.rect_stroke(r.shrink(pen.s(0.25)), pen.s(7.0), Stroke::new(pen.s(0.5), grey(0.35)));

    let inner_w = r.width() - pen.s(8.0);
    let roundel = Rect::from_min_size(r.min + Vec2::splat(pen.s(4.0)), Vec2::new(inner_w, pen.s(34.0)));
    rounded_gradient(painter, roundel, pen.s(4.0), &panel_stops, false);
    let disc = (roundel.height() - pen.s(4.0)) / 2.0;
    painter.circle_filled(roundel.center(), disc, grey(0.07));
    // The lettering, lit from above.
    let sn = painter.layout_no_wrap("sn".into(), legend::font(Face::SansBoldItalic, pen.s(21.0)), grey(0.9));
    let pos = roundel.center() - sn.size() / 2.0 + Vec2::new(0.0, pen.s(-1.5));
    painter.galley(pos, sn, grey(0.9));

    let plate = Rect::from_min_size(
        Pos2::new(roundel.min.x, roundel.max.y + pen.s(3.0)),
        Vec2::new(inner_w, pen.s(22.0)),
    );
    rounded_gradient(painter, plate, pen.s(4.0), &panel_stops, false);
    // A black, expanded "15C": the bold face set wide, struck twice side by side.
    let mut job = egui::text::LayoutJob::default();
    job.append(
        "15C",
        0.0,
        egui::TextFormat {
            font_id: legend::font(Face::SansBold, pen.s(17.0)),
            extra_letter_spacing: pen.s(1.2),
            color: grey(0.07),
            ..Default::default()
        },
    );
    let galley = painter.layout_job(job);
    let pos = plate.center() - galley.size() / 2.0 + Vec2::new(pen.s(0.6) - pen.s(0.4), pen.s(0.5));
    painter.galley(pos, galley.clone(), grey(0.07));
    painter.galley(pos + Vec2::new(pen.s(0.8), 0.0), galley, grey(0.07));
}

// MARK: - Gradients

/// Fills a rounded rectangle with a linear gradient: top to bottom if `vertical`,
/// else left to right. `stops` are (fraction, colour) in order; two stops at the
/// same fraction make a hard edge.
pub(super) fn rounded_gradient(painter: &Painter, rect: Rect, radius: f32, stops: &[(f32, Color32)], vertical: bool) {
    let length = if vertical { rect.height() } else { rect.width() };
    let across = if vertical { rect.width() } else { rect.height() };
    if length <= 0.0 || across <= 0.0 || stops.is_empty() {
        return;
    }
    let radius = radius.min(length / 2.0).min(across / 2.0);

    // Cut the shape into slices at every stop, and finely through the corners.
    let mut cuts: Vec<f32> = stops.iter().map(|(t, _)| t.clamp(0.0, 1.0) * length).collect();
    cuts.push(0.0);
    cuts.push(length);
    if radius > 0.0 {
        let steps = (radius * 1.5).ceil().max(2.0) as usize;
        for i in 0..=steps {
            let d = radius * i as f32 / steps as f32;
            cuts.push(d);
            cuts.push(length - d);
        }
    }
    cuts.sort_by(|a, b| a.partial_cmp(b).unwrap());
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-4);

    // How far the rounded corners pull the edge in at a distance along the axis.
    let inset = |d: f32| {
        let from_end = d.min(length - d);
        if from_end >= radius {
            0.0
        } else {
            let k = radius - from_end;
            radius - (radius * radius - k * k).max(0.0).sqrt()
        }
    };
    // The colour at `d` within the stop segment that holds `mid`.
    let colour = |d: f32, mid: f32| {
        let t = d / length;
        let m = mid / length;
        let mut i = 0;
        while i + 1 < stops.len() && stops[i + 1].0 < m {
            i += 1;
        }
        if i + 1 >= stops.len() || m < stops[0].0 {
            return if m < stops[0].0 { stops[0].1 } else { stops[stops.len() - 1].1 };
        }
        let (t0, c0) = stops[i];
        let (t1, c1) = stops[i + 1];
        let f = if t1 > t0 { ((t - t0) / (t1 - t0)).clamp(0.0, 1.0) } else { 0.0 };
        lerp(c0, c1, f)
    };

    let mut mesh = Mesh::default();
    let point = |along: f32, side: f32| {
        if vertical {
            Pos2::new(rect.min.x + side, rect.min.y + along)
        } else {
            Pos2::new(rect.min.x + along, rect.min.y + side)
        }
    };
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b - a < 1e-4 {
            continue;
        }
        let mid = (a + b) / 2.0;
        let (ca, cb) = (colour(a, mid), colour(b, mid));
        let (ia, ib) = (inset(a), inset(b));
        let base = mesh.vertices.len() as u32;
        for (pos, c) in [
            (point(a, ia), ca),
            (point(a, across - ia), ca),
            (point(b, across - ib), cb),
            (point(b, ib), cb),
        ] {
            mesh.vertices.push(Vertex {
                pos,
                uv: egui::epaint::WHITE_UV,
                color: c,
            });
        }
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
    painter.add(Shape::mesh(mesh));
}

/// Linear blend between two (premultiplied) colours.
fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_places_thirty_nine_keys() {
        let area = Rect::from_min_size(Pos2::ZERO, DESIGN);
        let layout = Layout::new(area);
        assert_eq!(layout.keys.len(), 39);
        for key in &layout.keys {
            assert!(layout.panel.contains(key.cap.center()), "key {:?} is outside", key.spec.key);
        }
    }

    #[test]
    fn the_lcd_sits_in_its_frame_in_the_bezel() {
        let area = Rect::from_min_size(Pos2::ZERO, DESIGN);
        let layout = Layout::new(area);
        assert!(layout.bezel.contains_rect(layout.lcd_frame));
        assert!(layout.lcd_frame.contains_rect(layout.lcd));
        assert!(layout.bezel.contains_rect(layout.badge));
    }

    #[test]
    fn a_key_is_found_under_its_centre() {
        let area = Rect::from_min_size(Pos2::ZERO, DESIGN);
        let layout = Layout::new(area);
        let centre = layout.keys[0].cap.center();
        let found = layout.key_at(centre).expect("a key at its own centre");
        assert_eq!(found.key, layout.keys[0].spec.key);
        assert!(layout.key_at(Pos2::new(-100.0, -100.0)).is_none());
    }

    #[test]
    fn the_design_keeps_its_proportions_when_scaled() {
        let area = Rect::from_min_size(Pos2::ZERO, DESIGN * 0.5);
        let layout = Layout::new(area);
        let ratio = layout.case.width() / layout.case.height();
        assert!((ratio - DESIGN.x / DESIGN.y).abs() < 0.01);
    }

    #[test]
    fn the_keyboard_fits_above_the_nameplate() {
        let layout = Layout::new(Rect::from_min_size(Pos2::ZERO, DESIGN));
        let lowest = layout.keys.iter().map(|k| k.cap.max.y).fold(0.0, f32::max);
        assert!(lowest + WELL_MARGIN < layout.panel.max.y - NAMEPLATE_H);
    }
}
