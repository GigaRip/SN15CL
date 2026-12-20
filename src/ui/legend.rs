// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! Key legends set from the markup in `layout`. (Port of `Legend` and `LegendText`
//! in KeyView.swift.)
//!
//! Markup: `{x}` italic serif variable, `«x»` the heavier serif of a key face,
//! `‹x›` a large serif letter, `<x>` a raised power, `[n]` a subscript, `|I|` an
//! upright serif letter. `²`, `⁻¹` and `π` are set from larger glyphs than the
//! fonts' own. Several symbols are drawn as shapes, because no font has the
//! Voyager forms: `≷` (exchange), `↓` / `↑` (solid arrows), `≤`, `=`, one over
//! (`1/`), `√{x}` (a radical with its bar), the barred x and the hatted y, and
//! `∫[xy]`, a leaning integral sign with its limits stacked beside it.
//!
//! The Mac app sets the legends in Helvetica, Helvetica Neue, Times and Georgia.
//! Liberation Sans and Serif, bundled with the app, are metric clones of Helvetica
//! and Times; Gelasio is one of Georgia. All are under the SIL Open Font License.

use std::sync::Arc;

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontFamily, FontId, Galley, Painter, Pos2, Rect, Shape, Stroke, Vec2};

/// The faces the legends are set in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Face {
    /// Helvetica, Helvetica Neue.
    Sans,
    /// Helvetica-Bold.
    SansBold,
    /// Helvetica Neue Medium, which Liberation has no cut of: the regular face,
    /// struck twice to land between Regular and Bold.
    SansMedium,
    /// Helvetica-BoldOblique.
    SansBoldItalic,
    /// Times New Roman Bold Italic.
    SerifBoldItalic,
    /// Georgia Bold Italic: the heavy, low-contrast letters of the key faces and
    /// of a power's base (Gelasio).
    GeorgiaBoldItalic,
    /// Times New Roman, upright: `|I|` and `π`.
    SerifRegular,
    /// Times Bold: the back label's serif letters.
    SerifBold,
}

impl Face {
    fn name(self) -> &'static str {
        match self {
            Face::Sans => "sans",
            Face::SansBold => "sans-bold",
            Face::SansMedium => "sans-medium",
            Face::SansBoldItalic => "sans-bold-italic",
            Face::SerifBoldItalic => "serif-bold-italic",
            Face::SerifRegular => "serif-regular",
            Face::SerifBold => "serif-bold",
            Face::GeorgiaBoldItalic => "georgia-bold-italic",
        }
    }
}

/// A font of one of the legend faces.
pub fn font(face: Face, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(face.name().into()))
}

/// Registers the bundled faces with egui. Each named family falls back to egui's
/// own fonts for any glyph it lacks; the proportional family, used by the back
/// label, leads with Liberation Sans in place of egui's Ubuntu-Light.
pub fn install(ctx: &egui::Context) {
    const FACES: &[(Face, &[u8])] = &[
        (Face::Sans, include_bytes!("../../assets/fonts/LiberationSans-Regular.ttf")),
        (Face::SansBold, include_bytes!("../../assets/fonts/LiberationSans-Bold.ttf")),
        (Face::SansMedium, include_bytes!("../../assets/fonts/LiberationSans-Regular.ttf")),
        (
            Face::SansBoldItalic,
            include_bytes!("../../assets/fonts/LiberationSans-BoldItalic.ttf"),
        ),
        (
            Face::SerifBoldItalic,
            include_bytes!("../../assets/fonts/LiberationSerif-BoldItalic.ttf"),
        ),
        (
            Face::SerifRegular,
            include_bytes!("../../assets/fonts/LiberationSerif-Regular.ttf"),
        ),
        (Face::SerifBold, include_bytes!("../../assets/fonts/LiberationSerif-Bold.ttf")),
        (
            Face::GeorgiaBoldItalic,
            include_bytes!("../../assets/fonts/Gelasio-BoldItalic.ttf"),
        ),
    ];
    let mut defs = egui::FontDefinitions::default();
    let fallbacks = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for (face, bytes) in FACES {
        defs.font_data
            .insert(face.name().to_owned(), egui::FontData::from_static(bytes));
        let mut list = vec![face.name().to_owned()];
        list.extend(fallbacks.iter().cloned());
        defs.families.insert(FontFamily::Name(face.name().into()), list);
    }
    if let Some(list) = defs.families.get_mut(&FontFamily::Proportional) {
        list.insert(0, Face::Sans.name().to_owned());
    }
    ctx.set_fonts(defs);
}

/// A legend's weight, after `Legend.Weight`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weight {
    #[allow(dead_code)]
    Regular,
    Medium,
    Bold,
}

impl Weight {
    fn face(self) -> Face {
        match self {
            Weight::Regular => Face::Sans,
            Weight::Medium => Face::SansMedium,
            Weight::Bold => Face::SansBold,
        }
    }
}


/// A run of text in one font, raised (or, negative, lowered) off the baseline.
struct Run {
    text: String,
    font: FontId,
    raise: f32,
    kern: f32,
}

/// How far, as a fraction of the font size, a serif legend is struck a second
/// time to the right, standing in for the stem thickening macOS gives text.
const EMBOLDEN: f32 = 0.025;

/// How far, as a fraction of its size, a run in this font is struck again: the
/// serif faces a little, the stand-in medium more, so it reads as a medium.
fn embolden(font: &FontId) -> f32 {
    let FontFamily::Name(name) = &font.family else { return 0.0 };
    if name.as_ref() == Face::SansMedium.name() {
        MEDIUM
    } else if [Face::GeorgiaBoldItalic, Face::SerifBoldItalic, Face::SerifRegular]
        .iter()
        .any(|face| face.name() == name.as_ref())
    {
        EMBOLDEN
    } else {
        0.0
    }
}

/// How far the regular sans is struck again to stand in for a medium weight.
const MEDIUM: f32 = 0.04;

/// Port of `Legend.text`: the styled runs for a piece of markup.
fn runs(markup: &str, size: f32, weight: Weight, tracking: f32) -> Vec<Run> {
    let base = weight.face();
    let mut result = vec![];
    let mut run = String::new();
    let mut style = ' ';

    let flush = |run: &mut String, style: char, result: &mut Vec<Run>| {
        if run.is_empty() {
            return;
        }
        let mut raise = 0.0;
        let font = match style {
            // Serif italics have a smaller x-height, so they are set larger to match.
            '{' => font(Face::SerifBoldItalic, size * 1.3),
            '|' => font(Face::SerifRegular, size * 1.1),
            '«' => {
                // The exchange key's letters are heavy and sturdy. The y that carries a power
                // is set a size up, as the original draws it.
                let power_base = run == "y" && markup.ends_with("<x>");
                font(Face::GeorgiaBoldItalic, size * if power_base { 1.30 } else { 1.12 })
            }
            // Large enough that the lowercase letter stands as tall as a capital of the legend.
            '‹' => font(Face::SerifBoldItalic, size * 1.64),
            '<' => {
                // A key face's superscript: the same heavy letter, at the same size, as a
                // variable. Beside plain digits the legend is set larger, so the power is
                // scaled back to match.
                let b = if markup.contains('«') { size } else { size * 15.5 / 17.5 };
                raise = b * 0.30;
                font(Face::GeorgiaBoldItalic, b * 1.12)
            }
            '[' => {
                raise = -size * 0.16;
                font(base, size * 0.72)
            }
            _ => font(base, size),
        };
        result.push(Run {
            text: std::mem::take(run),
            font,
            raise,
            kern: tracking,
        });
    };

    let mut previous = ' ';
    for c in markup.chars() {
        match c {
            '+' | '−' if previous == 'Σ' => {
                // The sign after a sigma is larger than the font's, centred on the sigma.
                flush(&mut run, style, &mut result);
                result.push(Run {
                    text: c.to_string(),
                    font: font(base, size * 1.25),
                    raise: size * 0.07,
                    kern: tracking,
                });
            }
            '{' | '[' | '<' | '‹' | '«' => {
                flush(&mut run, style, &mut result);
                if c == '<' {
                    // A sliver of space, so the superscript stands clear of its base.
                    result.push(Run {
                        text: " ".into(),
                        font: font(base, size * 0.35),
                        raise: 0.0,
                        kern: 0.0,
                    });
                }
                style = c;
            }
            '}' | ']' | '>' | '›' | '»' => {
                flush(&mut run, style, &mut result);
                style = ' ';
            }
            '|' => {
                flush(&mut run, style, &mut result);
                style = if style == '|' { ' ' } else { '|' };
            }
            '²' => {
                // The font's own superscript two is small, so a raised 2 at a larger size
                // stands in.
                flush(&mut run, style, &mut result);
                result.push(Run {
                    text: "2".into(),
                    font: font(base, size * 0.74),
                    raise: size * 0.38,
                    kern: 0.0,
                });
            }
            '⁻' | '¹' => {
                // The font's own superscripts are too small and light to read, so a raised
                // minus and 1 at a larger size stand in, after a sliver of space.
                flush(&mut run, style, &mut result);
                if c == '⁻' {
                    result.push(Run {
                        text: " ".into(),
                        font: font(base, size * 0.44),
                        raise: 0.0,
                        kern: 0.0,
                    });
                }
                result.push(Run {
                    text: if c == '⁻' { "−" } else { "1" }.into(),
                    font: font(base, size * 0.80),
                    raise: size * 0.30,
                    kern: 0.0,
                });
            }
            'π' => {
                // The sans fonts' π is small and thin. The original's is broad, with a
                // curved bar, which an upright serif gives, as tall as the capitals beside it.
                flush(&mut run, style, &mut result);
                result.push(Run {
                    text: "π".into(),
                    font: font(Face::SerifRegular, size * 1.75),
                    raise: 0.0,
                    kern: 0.0,
                });
            }
            '\u{2009}' | '\u{200A}' => {
                // A thin space and a hair space, each an ordinary space set small.
                flush(&mut run, style, &mut result);
                let gap = if c == '\u{2009}' { 0.88 } else { 0.44 };
                result.push(Run {
                    text: " ".into(),
                    font: font(base, size * gap),
                    raise: 0.0,
                    kern: 0.0,
                });
            }
            _ => run.push(c),
        }
        previous = c;
    }
    flush(&mut run, style, &mut result);
    result
}

/// A shape drawn in place of a font's glyph.
#[derive(Clone, Copy)]
enum Glyph {
    Exchange { stroke: f32 },
    LessOrEqual { stroke: f32 },
    Equals { stroke: f32 },
    Arrow { up: bool },
    Slash { stroke: f32 },
}

/// What a decorated variable carries: a radical over it, a bar or a hat.
#[derive(Clone, Copy)]
enum Mark {
    Radical,
    Bar,
    HatY,
}

/// One piece of a legend's line.
enum Piece {
    Text(Vec<Run>),
    /// A drawn symbol: its frame, the padding either side, and how far its bottom
    /// sits below the baseline.
    Glyph {
        glyph: Glyph,
        size: Vec2,
        pad: (f32, f32),
        drop: f32,
    },
    /// Text with a mark drawn over it, padded either side.
    Marked {
        runs: Vec<Run>,
        mark: Mark,
        pad: (f32, f32),
    },
    /// The integral sign, `sign` set at `scaled`, with its limits.
    Integral {
        sign: Vec<Run>,
        upper: Vec<Run>,
        lower: Vec<Run>,
        scaled: f32,
    },
}

/// Port of `LegendText.pieces` and the layout in its body.
fn pieces(markup: &str, size: f32, weight: Weight, tracking: f32) -> Vec<Piece> {
    let s = size;
    let mut result = vec![];
    let mut run = String::new();
    let chars: Vec<char> = markup.chars().collect();
    let mut i = 0;

    let flush = |run: &mut String, result: &mut Vec<Piece>| {
        if run.is_empty() {
            return;
        }
        // The zero of a comparison is set a size up, to hold its own beside the tall x.
        let zero = run == "0" && markup.contains('‹');
        result.push(Piece::Text(runs(
            run,
            if zero { s * 1.14 } else { s },
            weight,
            tracking,
        )));
        run.clear();
    };
    let rest_starts = |i: usize, prefix: &str| -> bool {
        let p: Vec<char> = prefix.chars().collect();
        chars.len() >= i + p.len() && chars[i..i + p.len()] == p[..]
    };

    while i < chars.len() {
        let c = chars[i];
        i += 1;
        match c {
            '≷' => {
                flush(&mut run, &mut result);
                // Between a key face's heavy letters the sign is heavier and more compact.
                let heavy = markup.contains('«');
                let side = s * if heavy { 0.10 } else { 0.17 };
                result.push(Piece::Glyph {
                    glyph: Glyph::Exchange {
                        stroke: s * if heavy { 0.115 } else { 0.105 },
                    },
                    size: Vec2::new(s * if heavy { 0.42 } else { 0.46 }, s * if heavy { 0.60 } else { 0.76 }),
                    pad: (side, side + if heavy { 0.5 } else { 0.0 }),
                    drop: s * 0.04,
                });
            }
            '≤' => {
                flush(&mut run, &mut result);
                result.push(Piece::Glyph {
                    glyph: Glyph::LessOrEqual { stroke: s * 0.11 },
                    size: Vec2::new(s * 0.64, s * 0.68),
                    // More room on the right, where the tail of an italic letter leans in.
                    pad: (s * 0.12, s * 0.22),
                    drop: -s * 0.02,
                });
            }
            '=' => {
                flush(&mut run, &mut result);
                result.push(Piece::Glyph {
                    glyph: Glyph::Equals { stroke: s * 0.11 },
                    size: Vec2::new(s * 0.64, s * 0.50),
                    pad: (s * 0.08, s * 0.25),
                    drop: -s * 0.12,
                });
            }
            '↓' | '↑' => {
                flush(&mut run, &mut result);
                let up = c == '↑';
                result.push(Piece::Glyph {
                    glyph: Glyph::Arrow { up },
                    size: Vec2::new(s * if up { 0.50 } else { 0.60 }, s * if up { 0.79 } else { 0.75 }),
                    pad: (s * 0.08, 0.0),
                    drop: 0.0,
                });
            }
            '1' if chars.get(i) == Some(&'/') => {
                // One over: a raised 1 against a long slash, as the original draws it.
                flush(&mut run, &mut result);
                let mut one = runs("1", s * 0.96, weight, 0.0);
                one[0].raise = s * 0.17;
                result.push(Piece::Text(one));
                result.push(Piece::Glyph {
                    glyph: Glyph::Slash { stroke: s * 0.12 },
                    size: Vec2::new(s * 0.42, s * 1.06),
                    pad: (-s * 0.06, -s * 0.04),
                    drop: s * 0.14,
                });
                i += 1;
            }
            '√' => {
                flush(&mut run, &mut result);
                // The radical covers the group that follows it.
                let mut group = String::new();
                if let Some(&open) = chars.get(i) {
                    if open == '{' || open == '«' {
                        let close = if open == '{' { '}' } else { '»' };
                        while i < chars.len() {
                            group.push(chars[i]);
                            i += 1;
                            if chars[i - 1] == close {
                                break;
                            }
                        }
                    }
                }
                result.push(Piece::Marked {
                    runs: runs(&group, s, weight, tracking),
                    mark: Mark::Radical,
                    pad: (s * 0.56, s * 0.16),
                });
            }
            '{' if rest_starts(i, "x\u{0304}}") || rest_starts(i, "ŷ}") => {
                // The font's macron and circumflex are narrow and close to the letter, so the
                // bar and the hat are drawn.
                flush(&mut run, &mut result);
                let (letter, mark, skip) = if rest_starts(i, "ŷ}") {
                    ("{y}", Mark::HatY, 2)
                } else {
                    ("{x}", Mark::Bar, 3)
                };
                result.push(Piece::Marked {
                    runs: runs(letter, s, weight, tracking),
                    mark,
                    pad: (0.0, 0.0),
                });
                i += skip;
            }
            // The sign takes the two limits that follow it in brackets.
            '∫' if chars.get(i) == Some(&'[') && chars.get(i + 3) == Some(&']') => {
                flush(&mut run, &mut result);
                // The sign and its limits together are set a little larger than the other
                // gold legends.
                let scaled = s * 1.14;
                let limit = scaled * 0.66;
                result.push(Piece::Integral {
                    sign: runs("∫", scaled * 1.15, weight, 0.0),
                    upper: runs(&chars[i + 1].to_string(), limit, weight, 0.0),
                    lower: runs(&chars[i + 2].to_string(), limit, weight, 0.0),
                    scaled,
                });
                i += 4;
            }
            _ => run.push(c),
        }
    }
    flush(&mut run, &mut result);
    result
}

/// A run laid out: its galley, and where its baseline sits from the galley's top.
struct Laid {
    galley: Arc<Galley>,
    baseline: f32,
    raise: f32,
    /// How far right the run is struck a second time; 0 for none.
    embolden: f32,
}

fn lay(painter: &Painter, run: &Run, color: Color32) -> Laid {
    let mut job = LayoutJob::default();
    job.append(
        &run.text,
        0.0,
        TextFormat {
            font_id: run.font.clone(),
            extra_letter_spacing: run.kern,
            color,
            ..Default::default()
        },
    );
    let galley = painter.layout_job(job);
    let baseline = galley
        .rows
        .first()
        .and_then(|row| row.glyphs.first())
        .map(|g| g.pos.y)
        .unwrap_or(galley.size().y * 0.8);
    Laid {
        galley,
        baseline,
        raise: run.raise,
        embolden: run.font.size * embolden(&run.font),
    }
}

/// Where a font's baseline sits in its line box, and the box's height.
pub fn line_box(painter: &Painter, font: FontId) -> (f32, f32) {
    let laid = lay(
        painter,
        &Run {
            text: "H".into(),
            font,
            raise: 0.0,
            kern: 0.0,
        },
        Color32::WHITE,
    );
    (laid.baseline, laid.galley.size().y)
}

/// The baseline that centres a legend of this size and weight on `centre_y`, as
/// SwiftUI centres a line of text by its line box.
pub fn centred_baseline(painter: &Painter, size: f32, weight: Weight, centre_y: f32) -> f32 {
    let (ascent, height) = line_box(painter, font(weight.face(), size));
    centre_y - height / 2.0 + ascent
}

/// One piece laid out, ready to draw from its left edge.
enum Placed {
    Text(Vec<Laid>),
    Glyph {
        glyph: Glyph,
        size: Vec2,
        pad: (f32, f32),
        drop: f32,
    },
    Marked {
        laid: Vec<Laid>,
        mark: Mark,
        pad: (f32, f32),
    },
    Integral {
        sign: Vec<Laid>,
        upper: Vec<Laid>,
        lower: Vec<Laid>,
        scaled: f32,
    },
}

fn runs_width(laid: &[Laid]) -> f32 {
    laid.iter().map(|l| l.galley.size().x).sum()
}

impl Placed {
    fn width(&self) -> f32 {
        match self {
            Placed::Text(laid) => runs_width(laid),
            Placed::Glyph { size, pad, .. } => pad.0 + size.x + pad.1,
            Placed::Marked { laid, pad, .. } => pad.0 + runs_width(laid) + pad.1,
            // The limits are an overlay: they take no room of their own.
            Placed::Integral { sign, scaled, .. } => integral_sign_width(sign, *scaled) + scaled * 0.70,
        }
    }
}

/// A legend laid out on one line.
pub struct Legend {
    placed: Vec<Placed>,
    size: f32,
    color: Color32,
}

impl Legend {
    pub fn new(painter: &Painter, markup: &str, size: f32, weight: Weight, tracking: f32, color: Color32) -> Legend {
        let placed = pieces(markup, size, weight, tracking)
            .into_iter()
            .map(|piece| match piece {
                Piece::Text(runs) => Placed::Text(runs.iter().map(|r| lay(painter, r, color)).collect()),
                Piece::Glyph { glyph, size, pad, drop } => Placed::Glyph { glyph, size, pad, drop },
                Piece::Marked { runs, mark, pad } => Placed::Marked {
                    laid: runs.iter().map(|r| lay(painter, r, color)).collect(),
                    mark,
                    pad,
                },
                Piece::Integral { sign, upper, lower, scaled } => {
                    let lay_all = |runs: Vec<Run>| runs.iter().map(|r| lay(painter, r, color)).collect();
                    Placed::Integral {
                        sign: lay_all(sign),
                        upper: lay_all(upper),
                        lower: lay_all(lower),
                        scaled,
                    }
                }
            })
            .collect();
        Legend { placed, size, color }
    }

    pub fn width(&self) -> f32 {
        self.placed.iter().map(Placed::width).sum()
    }

    /// Draws the legend centred on `centre_x`, standing on `baseline`.
    pub fn draw(&self, painter: &Painter, centre_x: f32, baseline: f32) {
        let s = self.size;
        let color = self.color;
        let mut x = centre_x - self.width() / 2.0;
        for piece in &self.placed {
            match piece {
                Placed::Text(laid) => {
                    x = draw_runs(painter, laid, x, baseline, color);
                }
                Placed::Glyph { glyph, size, pad, drop } => {
                    let bottom = baseline + drop;
                    let frame = Rect::from_min_size(
                        Pos2::new(x + pad.0, bottom - size.y),
                        *size,
                    );
                    draw_glyph(painter, *glyph, frame, color);
                    x += pad.0 + size.x + pad.1;
                }
                Placed::Marked { laid, mark, pad } => {
                    // The text's frame: the line box of its tallest run.
                    let ascent = laid.iter().map(|l| l.baseline).fold(0.0, f32::max);
                    let height = laid.iter().map(|l| l.galley.size().y).fold(0.0, f32::max);
                    let top = baseline - ascent;
                    let text_x = x + pad.0;
                    let end = draw_runs(painter, laid, text_x, baseline, color);
                    let frame = Rect::from_min_max(Pos2::new(x, top), Pos2::new(end + pad.1, top + height));
                    match mark {
                        Mark::Radical => {
                            // The bar runs half a point past the legend's own width.
                            let r = Rect::from_min_max(frame.min, frame.max + Vec2::new(0.5, 0.0));
                            radical(painter, r, Stroke::new(s * 0.11, color));
                        }
                        Mark::Bar => {
                            let bar = Rect::from_min_size(
                                Pos2::new(frame.min.x - s * 0.01, frame.min.y + s * 0.26),
                                Vec2::new(s * 0.78, s * 0.10),
                            );
                            painter.rect_filled(bar, 0.0, color);
                        }
                        Mark::HatY => {
                            // A hat as wide as the top of the y, standing clear of it.
                            let r = Rect::from_min_size(
                                Pos2::new(frame.min.x + s * 0.11, frame.min.y + s * 0.18),
                                Vec2::new(s * 0.62, s * 0.17),
                            );
                            hat(painter, r, Stroke::new(s * 0.085, color));
                        }
                    }
                    x = end + pad.1;
                }
                Placed::Integral { sign, upper, lower, scaled } => {
                    // The sign leans to the right about its own middle, as the original's
                    // does: SwiftUI's shear (c -0.24) moved right by 0.17 of the size.
                    let sign_ascent = sign.iter().map(|l| l.baseline).fold(0.0, f32::max);
                    let sign_height = sign.iter().map(|l| l.galley.size().y).fold(0.0, f32::max);
                    let top = baseline - sign_ascent;
                    let sign_width = integral_sign_width(sign, *scaled);
                    let mut sx = x + (sign_width - runs_width(sign)) / 2.0;
                    for l in sign {
                        draw_sheared(painter, l, Pos2::new(sx, top), -0.24, scaled * 0.17, color);
                        sx += l.galley.size().x;
                    }
                    let width = sign_width + scaled * 0.70;
                    // The limits, upper first, stacked close and centred on the sign's line
                    // box, in a column as wide as 0.62 of the size at the trailing edge.
                    let limit = scaled * 0.66;
                    let ascent = upper.iter().chain(lower).map(|l| l.baseline).fold(0.0, f32::max);
                    let line = upper.iter().chain(lower).map(|l| l.galley.size().y).fold(0.0, f32::max);
                    let stack = 2.0 * line - limit * 0.34;
                    let stack_top = top + sign_height / 2.0 - stack / 2.0 - scaled * 0.02;
                    let column = x + width - scaled * 0.62;
                    draw_runs(painter, upper, column, stack_top + ascent, color);
                    draw_runs(painter, lower, column, stack_top + line - limit * 0.34 + ascent, color);
                    x += width;
                }
            }
        }
    }
}

/// How wide the integral sign is laid out. The Mac's sign advances about 0.57 of its
/// font's size (measured from SN15C's own screenshot, where the limits stand clear of
/// it); Liberation's advances 0.27, which would pull the limits into the sign. So it is
/// given the Mac's width, and its glyph is centred in it.
fn integral_sign_width(sign: &[Laid], scaled: f32) -> f32 {
    runs_width(sign).max(scaled * 1.15 * 0.57)
}

/// Draws a run's glyphs with a horizontal shear, `x += shear × y` from the top of its
/// line box at `origin`, moved right by `dx`, as SwiftUI's `transformEffect` does.
fn draw_sheared(painter: &Painter, laid: &Laid, origin: Pos2, shear: f32, dx: f32, color: Color32) {
    let [width, height] = painter.ctx().fonts(|fonts| fonts.font_image_size());
    let top = origin.y - laid.raise;
    // Struck a second time a fraction to the right, as `draw_runs` does, where the face
    // calls for it.
    let strikes: &[f32] = if laid.embolden > 0.0 { &[0.0, laid.embolden] } else { &[0.0] };
    for &strike in strikes {
        for row in &laid.galley.rows {
            let mut mesh = egui::Mesh::with_texture(egui::TextureId::default());
            mesh.indices = row.visuals.mesh.indices.clone();
            mesh.vertices = row
                .visuals
                .mesh
                .vertices
                .iter()
                .map(|v| egui::epaint::Vertex {
                    pos: Pos2::new(origin.x + v.pos.x + shear * v.pos.y + dx + strike, top + v.pos.y),
                    uv: Pos2::new(v.uv.x / width as f32, v.uv.y / height as f32),
                    color,
                })
                .collect();
            painter.add(Shape::mesh(mesh));
        }
    }
}

/// Draws runs side by side from `x` on `baseline`; returns where they end.
fn draw_runs(painter: &Painter, laid: &[Laid], mut x: f32, baseline: f32, color: Color32) -> f32 {
    for l in laid {
        let pos = Pos2::new(x, baseline - l.raise - l.baseline);
        painter.galley(pos, l.galley.clone(), color);
        // The Mac thickens text as it draws it, and egui renders it light: thin
        // letters are struck again a fraction of a pixel to the right.
        if l.embolden > 0.0 {
            painter.galley(pos + Vec2::new(l.embolden, 0.0), l.galley.clone(), color);
        }
        x += l.galley.size().x;
    }
    x
}

/// Draws a legend from markup centred on `centre_x`, its line box centred on `centre_y`.
#[allow(clippy::too_many_arguments)]
pub fn draw_centred(
    painter: &Painter,
    markup: &str,
    size: f32,
    weight: Weight,
    tracking: f32,
    color: Color32,
    centre: Pos2,
) {
    let legend = Legend::new(painter, markup, size, weight, tracking, color);
    let baseline = centred_baseline(painter, size, weight, centre.y);
    legend.draw(painter, centre.x, baseline);
}

fn draw_glyph(painter: &Painter, glyph: Glyph, r: Rect, color: Color32) {
    let p = |x: f32, y: f32| Pos2::new(x, y);
    match glyph {
        Glyph::Exchange { stroke } => {
            // A "greater than" stacked over a "less than".
            let half = r.height() * 0.42;
            let st = Stroke::new(stroke, color);
            painter.add(Shape::line(
                vec![p(r.min.x, r.min.y), p(r.max.x, r.min.y + half / 2.0), p(r.min.x, r.min.y + half)],
                st,
            ));
            painter.add(Shape::line(
                vec![p(r.max.x, r.max.y - half), p(r.min.x, r.max.y - half / 2.0), p(r.max.x, r.max.y)],
                st,
            ));
        }
        Glyph::LessOrEqual { stroke } => {
            // The lower bar slanted to run parallel to the lower arm.
            let h = r.height();
            let st = Stroke::new(stroke, color);
            painter.add(Shape::line(
                vec![p(r.max.x, r.min.y), p(r.min.x, r.min.y + h * 0.35), p(r.max.x, r.min.y + h * 0.70)],
                st,
            ));
            painter.line_segment([p(r.min.x, r.min.y + h * 0.65), p(r.max.x, r.max.y)], st);
        }
        Glyph::Equals { stroke } => {
            for level in [0.27, 0.73] {
                let y = r.min.y + r.height() * level;
                painter.line_segment([p(r.min.x, y), p(r.max.x, y)], Stroke::new(stroke, color));
            }
        }
        Glyph::Slash { stroke } => {
            painter.line_segment([p(r.min.x, r.max.y), p(r.max.x, r.min.y)], Stroke::new(stroke, color));
        }
        Glyph::Arrow { up } => {
            // A short thick stem with a broad solid head. Drawn pointing down, then
            // mirrored for up.
            let stem = r.width() * if up { 0.34 } else { 0.30 };
            let neck = r.height() * 0.46;
            let flip = |q: Pos2| if up { p(q.x, r.min.y + r.max.y - q.y) } else { q };
            let cx = r.center().x;
            let stem_poly = vec![
                p(cx - stem / 2.0, r.min.y),
                p(cx + stem / 2.0, r.min.y),
                p(cx + stem / 2.0, r.min.y + neck + 0.5),
                p(cx - stem / 2.0, r.min.y + neck + 0.5),
            ];
            let head = vec![p(r.max.x, r.min.y + neck), p(cx, r.max.y), p(r.min.x, r.min.y + neck)];
            for poly in [stem_poly, head] {
                painter.add(Shape::convex_polygon(
                    poly.into_iter().map(flip).collect(),
                    color,
                    Stroke::NONE,
                ));
            }
        }
    }
}

/// A radical whose bar runs over the text its frame covers.
fn radical(painter: &Painter, r: Rect, stroke: Stroke) {
    let h = r.height();
    let bar = r.min.y + h * 0.235;
    let foot = r.min.y + h * 0.81;
    painter.add(Shape::line(
        vec![
            Pos2::new(r.min.x + h * 0.02, r.min.y + h * 0.52),
            Pos2::new(r.min.x + h * 0.15, foot),
            Pos2::new(r.min.x + h * 0.33, bar),
            Pos2::new(r.max.x, bar),
            Pos2::new(r.max.x, bar + h * 0.13),
        ],
        stroke,
    ));
}

/// The hat over ŷ: a shallow arch.
fn hat(painter: &Painter, r: Rect, stroke: Stroke) {
    let quad = |a: Pos2, c: Pos2, b: Pos2, t: f32| {
        let u = 1.0 - t;
        Pos2::new(
            u * u * a.x + 2.0 * u * t * c.x + t * t * b.x,
            u * u * a.y + 2.0 * u * t * c.y + t * t * b.y,
        )
    };
    let left = Pos2::new(r.min.x, r.max.y);
    let top = Pos2::new(r.center().x, r.min.y);
    let right = Pos2::new(r.max.x, r.max.y);
    let c1 = Pos2::new(r.min.x + r.width() * 0.30, r.min.y + r.height() * 0.15);
    let c2 = Pos2::new(r.max.x - r.width() * 0.30, r.min.y + r.height() * 0.15);
    let mut points = vec![];
    for i in 0..=8 {
        points.push(quad(left, c1, top, i as f32 / 8.0));
    }
    for i in 1..=8 {
        points.push(quad(top, c2, right, i as f32 / 8.0));
    }
    painter.add(Shape::line(points, stroke));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(markup: &str) -> Vec<String> {
        runs(markup, 10.0, Weight::Medium, 0.0).into_iter().map(|r| r.text).collect()
    }

    #[test]
    fn markup_splits_into_styled_runs() {
        assert_eq!(texts("«e»<x>"), ["e", " ", "x"]);
        assert_eq!(texts("Σ+"), ["Σ", "+"]);
        assert_eq!(texts("|I|"), ["I"]);
        // The 12C's refinements are not the 15C's: Δ is the font's own, the sign after
        // "2" is plain, and ~ is an ordinary character.
        assert_eq!(texts("Δ%"), ["Δ%"]);
        assert_eq!(texts("12×"), ["12×"]);
    }

    #[test]
    fn a_power_is_raised() {
        let r = runs("«y»<x>", 10.0, Weight::Medium, 0.0);
        assert_eq!(r.last().unwrap().text, "x");
        assert!(r.last().unwrap().raise > 0.0);
    }

    #[test]
    fn drawn_symbols_become_glyphs() {
        let p = pieces("«x»≷«y»", 16.5, Weight::Medium, 0.5);
        assert_eq!(p.len(), 3);
        assert!(matches!(p[1], Piece::Glyph { glyph: Glyph::Exchange { .. }, .. }));
        let p = pieces("{x̄}\u{2009}w", 10.5, Weight::Bold, 0.7);
        assert!(matches!(p[0], Piece::Marked { mark: Mark::Bar, .. }));
        let p = pieces("√{x}", 10.5, Weight::Bold, 0.7);
        assert_eq!(p.len(), 1);
        assert!(matches!(p[0], Piece::Marked { mark: Mark::Radical, .. }));
        let p = pieces("1/«x»", 15.5, Weight::Medium, 0.5);
        assert!(matches!(p[1], Piece::Glyph { glyph: Glyph::Slash { .. }, .. }));
        let p = pieces("{ŷ}\u{200A},\u{200A}{r}", 10.5, Weight::Medium, 0.5);
        assert!(matches!(p[0], Piece::Marked { mark: Mark::HatY, .. }));
    }

    #[test]
    fn the_upright_serif_sets_i_and_pi() {
        let r = runs("|I|", 10.0, Weight::Medium, 0.0);
        assert_eq!(r[0].font, font(Face::SerifRegular, 11.0));
        let r = runs("π", 10.0, Weight::Bold, 0.0);
        assert_eq!((r[0].text.as_str(), r[0].font.clone()), ("π", font(Face::SerifRegular, 17.5)));
    }

    #[test]
    fn squares_and_inverses_are_raised() {
        let r = runs("‹x›²", 10.0, Weight::Bold, 0.0);
        let two = r.last().unwrap();
        assert_eq!(two.text, "2");
        assert!((two.raise - 3.8).abs() < 1e-4);
        let r = runs("SIN⁻¹", 10.0, Weight::Bold, 0.0);
        let texts: Vec<&str> = r.iter().map(|run| run.text.as_str()).collect();
        assert_eq!(texts, ["SIN", " ", "−", "1"]);
        assert!(r[2].raise > 0.0 && r[3].raise > 0.0);
    }

    #[test]
    fn the_integral_takes_its_limits() {
        let p = pieces("∫[xy]", 10.0, Weight::Medium, 0.5);
        assert_eq!(p.len(), 1);
        let Piece::Integral { sign, upper, lower, scaled } = &p[0] else { panic!("not an integral") };
        assert_eq!((sign[0].text.as_str(), upper[0].text.as_str(), lower[0].text.as_str()), ("∫", "x", "y"));
        assert!((scaled - 11.4).abs() < 1e-4);
        // Without its limits the sign is an ordinary character.
        assert!(matches!(&pieces("∫", 10.0, Weight::Medium, 0.0)[0], Piece::Text(_)));
    }
}

