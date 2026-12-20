// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! The SN-15C desktop app. (Port of SN15CApp.swift and CalculatorView.swift.)
//!
//! The window is the calculator's face: it draws the engine's state and forwards key
//! events, mouse and keyboard, to it. All the calculator's behaviour lives in the
//! library; nothing here decides what a key does.

mod ui;

use egui::Context;
use sn15c::calculator::Key;
use ui::front::{self, Layout};
use ui::Model;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([front::DESIGN.x, front::DESIGN.y])
            .with_resizable(false)
            // Only the case is drawn: around its rounded corners the desktop shows through,
            // as in the Swift app's window and its screenshots.
            .with_transparent(true)
            .with_title("SN-15C")
            // Matches the .desktop file, so launchers and docks pair the window with it.
            .with_app_id("com.gigarip.sn15c"),
        ..Default::default()
    };
    eframe::run_native(
        "SN-15C",
        options,
        Box::new(|cc| {
            ui::legend::install(&cc.egui_ctx);
            Ok(Box::new(App::default()))
        }),
    )
}

struct App {
    model: Model,
    /// True while the calculator is turned over to show its back.
    showing_back: bool,
    /// The key the pointer is holding, so its up can be reported once.
    captured_key: Option<Key>,
}

impl App {
    fn new() -> App {
        App {
            model: Model::load(),
            showing_back: false,
            captured_key: None,
        }
    }

    /// The pointer: a key goes down under it and up when the button is released. Presses
    /// and releases are taken from the frame's events in order, so a quick tap whose
    /// press and release arrive in the same frame still reaches the calculator.
    fn handle_pointer(&mut self, ctx: &Context, layout: &Layout) {
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            let egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                ..
            } = event
            else {
                continue;
            };
            if pressed {
                if self.showing_back {
                    // Any press turns it face up again.
                    self.showing_back = false;
                } else if layout.badge.contains(pos) {
                    // The badge turns the calculator over.
                    self.showing_back = true;
                } else if let Some(spec) = layout.key_at(pos) {
                    self.captured_key = Some(spec.key);
                    self.model.key_down(spec.key);
                }
            } else if self.captured_key.take().is_some() {
                self.model.key_up();
            }
        }
        // A release that never arrived (the pointer left the window, say) still lets go.
        let down = ctx.input(|i| i.pointer.button_down(egui::PointerButton::Primary));
        if !down && self.captured_key.take().is_some() {
            self.model.key_up();
        }
    }

    /// The Mac's keyboard, mapped to the calculator's keys after CalculatorView.shortcut.
    /// Down and up are reported separately so a key can be held; the system's own key
    /// repeat is left out, as in the Swift app.
    fn handle_keyboard(&mut self, ctx: &Context) {
        let events = ctx.input(|i| i.events.clone());
        // Whether the last key reported going down was a repeat. egui-winit sends a
        // key's Text right after its Key event, and only the Key event says it repeats.
        let mut repeating = false;
        for event in events {
            match event {
                // Typed characters, pressed a moment at a time.
                egui::Event::Text(text) => {
                    if repeating {
                        continue;
                    }
                    for c in text.chars() {
                        if let Some(key) = text_shortcut(c) {
                            self.model.press(key);
                        }
                    }
                }
                // The control keys, reported going down and coming up.
                egui::Event::Key {
                    key,
                    pressed,
                    repeat,
                    ..
                } => {
                    if pressed {
                        repeating = repeat;
                    }
                    if repeat {
                        continue;
                    }
                    if let Some(key) = key_shortcut(key) {
                        if pressed {
                            self.model.key_down(key);
                        } else {
                            self.model.key_up();
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

impl eframe::App for App {
    /// Nothing behind the case, so its rounded corners show the desktop.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                let layout = Layout::new(ui.max_rect());
                if self.showing_back {
                    ui::back::draw(ui, layout.case);
                    self.handle_pointer(ctx, &layout);
                } else {
                    front::draw(ui, &layout, &self.model, self.captured_key);
                    self.handle_pointer(ctx, &layout);
                    // The pointer may have turned it over; keys only reach the face.
                    if !self.showing_back {
                        self.handle_keyboard(ctx);
                    }
                }
                if self.model.tick() {
                    ctx.request_repaint();
                }
            });
    }
}

impl Default for App {
    fn default() -> App {
        App::new()
    }
}

/// The calculator key for one of the keyboard's control keys, reported going down and
/// coming up. Backspace is the Mac's delete key: ← on the 15C (the 12C maps it to CLx),
/// held so that f ← shows the mantissa for as long as the key is down.
fn key_shortcut(key: egui::Key) -> Option<Key> {
    Some(match key {
        egui::Key::Enter => Key::Enter,
        egui::Key::Backspace => Key::Bsp,
        egui::Key::Space => Key::Rs,
        _ => return None,
    })
}

/// The calculator key a typed character stands for, and the character it typed.
fn text_shortcut(c: char) -> Option<Key> {
    Some(match c {
        '0' => Key::D0,
        '1' => Key::D1,
        '2' => Key::D2,
        '3' => Key::D3,
        '4' => Key::D4,
        '5' => Key::D5,
        '6' => Key::D6,
        '7' => Key::D7,
        '8' => Key::D8,
        '9' => Key::D9,
        '+' => Key::Add,
        '-' => Key::Subtract,
        '*' => Key::Multiply,
        '/' => Key::Divide,
        '.' => Key::Dot,
        'e' | 'E' => Key::Eex,
        'f' | 'F' => Key::ShiftF,
        'g' | 'G' => Key::ShiftG,
        's' | 'S' => Key::Sto,
        'r' | 'R' => Key::Rcl,
        'n' | 'N' => Key::Chs,
        _ => return None,
    })
}
#[cfg(test)]
mod tests {
    //! Ports of the keyboard-shortcut tests in SN15CTests/AppTests.swift.

    use super::*;
    use sn15c::calculator::Value;
    use sn15c::decimal::DecimalFloat;
    use ui::layout::KEYS;

    #[test]
    fn keyboard_shortcuts_send_their_keys() {
        // A digit is the button with that label.
        for spec in KEYS.iter().filter(|spec| spec.key.digit().is_some()) {
            let c = spec.label.chars().next().unwrap();
            assert_eq!(text_shortcut(c), Some(spec.key));
        }
        assert_eq!(text_shortcut('+'), Some(Key::Add));
        assert_eq!(text_shortcut('-'), Some(Key::Subtract));
        assert_eq!(text_shortcut('*'), Some(Key::Multiply));
        assert_eq!(text_shortcut('/'), Some(Key::Divide));
        assert_eq!(text_shortcut('.'), Some(Key::Dot));
        assert_eq!(key_shortcut(egui::Key::Enter), Some(Key::Enter));
        assert_eq!(key_shortcut(egui::Key::Backspace), Some(Key::Bsp));
        assert_eq!(key_shortcut(egui::Key::Space), Some(Key::Rs));
        // A letter, in either case, is the key it stands for.
        let letters = [
            ('e', Key::Eex),
            ('n', Key::Chs),
            ('f', Key::ShiftF),
            ('g', Key::ShiftG),
            ('s', Key::Sto),
            ('r', Key::Rcl),
        ];
        for (letter, key) in letters {
            assert_eq!(text_shortcut(letter), Some(key));
            assert_eq!(text_shortcut(letter.to_ascii_uppercase()), Some(key));
        }
        // Nothing else is a shortcut.
        for other in ['a', 'b', 'c', 'd', 'h', 'x', '=', ',', '%'] {
            assert_eq!(text_shortcut(other), None, "{other} should not be a shortcut");
        }
    }

    #[test]
    fn shortcuts_work_the_calculator() {
        let path = std::env::temp_dir().join(format!("sn15c-test-{}-shortcuts.json", std::process::id()));
        let mut model = ui::Model::open(path.clone());
        let keys = [
            text_shortcut('2'),
            key_shortcut(egui::Key::Enter),
            text_shortcut('3'),
            text_shortcut('+'),
        ];
        for key in keys {
            model.key_down(key.unwrap());
            model.key_up();
        }
        let _ = std::fs::remove_file(&path);
        assert_eq!(model.calc.x, Value::Number(DecimalFloat::from(5)));
    }
}
