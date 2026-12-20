// -----------------------------------------------------------------------------
// Copyright © 2026 GigaRip LLC.
//
// Licensed under the MIT License or the Apache License, Version 2.0, at your
// option. See LICENSE-MIT and LICENSE-APACHE in the repository root.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
// -----------------------------------------------------------------------------

//! Replays the recordings of the HP-15C's own firmware in `tests/fixtures`.
//!
//! Each file holds sequences of keys with what the original machine showed after
//! every key: the display's eleven positions, with `.` and `,` after the position
//! they belong to, and the annunciators lit — U (USER), f, g, G and R (GRAD is
//! the two together), C (complex), P (PRGM), and `*` for a blinking display.
//! Where the display differs while the key is down, the entry carries the held
//! display and annunciators too. A sequence starting from a freshly reset
//! calculator is replayed key by key; any program a key starts is run to its end
//! before the display is compared, as the recordings were made.

use std::fs;
use std::path::Path;

use sn15c::calculator::{Calculator, Key, LcdCell};

/// One recorded key: the display after the key is up, and the display while it
/// is down where that differs.
struct Entry {
    display: String,
    annunciators: String,
    held: Option<(String, String)>,
}

fn parse_entry(text: &str) -> Entry {
    let fields: Vec<&str> = text.split('|').collect();
    assert!(
        fields.len() == 2 || fields.len() == 5,
        "entry has {} fields: {:?}",
        fields.len(),
        text
    );
    let held = if fields.len() == 5 {
        Some((fields[2].to_string(), fields[3].to_string()))
    } else {
        None
    };
    Entry {
        display: fields[0].to_string(),
        annunciators: fields[1].to_string(),
        held,
    }
}

/// The cells as the recordings write them.
fn render(cells: &[LcdCell]) -> String {
    let mut text = String::new();
    for cell in cells {
        text.push(cell.char);
        if cell.dot {
            text.push('.');
        }
        if cell.comma {
            text.push(',');
        }
    }
    text
}

/// The annunciators lit, in the order the recordings write them.
fn annunciators(calculator: &Calculator) -> String {
    let display = calculator.lcd();
    let mut text = String::new();
    if display.user {
        text.push('U');
    }
    if display.f {
        text.push('f');
    }
    if display.g {
        text.push('g');
    }
    if display.grad {
        text.push('G');
        text.push('R');
    } else if display.rad {
        text.push('R');
    }
    if display.complex {
        text.push('C');
    }
    if display.prgm {
        text.push('P');
    }
    if calculator.blinking() {
        text.push('*');
    }
    text
}

/// Runs any program a key started to its end, as the recordings were made.
fn finish(calculator: &mut Calculator) {
    let mut steps = 0;
    while calculator.running && steps < 5_000_000 {
        calculator.step();
        steps += 1;
    }
    assert!(!calculator.running, "the program never stopped");
}

fn replay(file: &str, sequence: usize, keys: &[Key], entries: &[Entry], problems: &mut Vec<String>) {
    assert_eq!(keys.len(), entries.len(), "{} sequence {}: keys and entries differ", file, sequence);
    let mut calculator = Calculator::default();
    let mut failed = false;
    for (index, (&key, entry)) in keys.iter().zip(entries).enumerate() {
        let where_ = format!("{} sequence {} key {} ({})", file, sequence, index + 1, key.name());
        calculator.key_down(key);
        // A display that exists only while the key is down is recorded only where it
        // differs from the released one, so it is checked only there: the mantissa, MEM,
        // a matrix descriptor or element name, and the program line shown by SST, BST,
        // R/S and GSB in Run mode.
        if let Some((display, held_annunciators)) = &entry.held {
            let held = (render(&calculator.lcd().cells), annunciators(&calculator));
            if held.0 != *display {
                problems.push(format!("{where_}: held display\n  recorded {display:?}\n  mine     {:?}", held.0));
                failed = true;
            }
            if held.1 != *held_annunciators {
                problems.push(format!("{where_}: held annunciators\n  recorded {held_annunciators:?}\n  mine     {:?}", held.1));
                failed = true;
            }
        }
        calculator.key_up();
        finish(&mut calculator);
        if render(&calculator.lcd().cells) != entry.display {
            problems.push(format!("{where_}: display\n  recorded {:?}\n  mine     {:?}", entry.display, render(&calculator.lcd().cells)));
            failed = true;
        }
        if annunciators(&calculator) != entry.annunciators {
            problems.push(format!("{where_}: annunciators\n  recorded {:?}\n  mine     {:?}", entry.annunciators, annunciators(&calculator)));
            failed = true;
        }
        // Once a sequence has diverged, the rest of it means nothing; stop there.
        if failed {
            break;
        }
    }
}

fn parse_keys(text: &str) -> Vec<Key> {
    text.split(' ')
        .filter(|token| !token.is_empty())
        .map(|token| Key::from_name(token).unwrap_or_else(|| panic!("unknown key {:?}", token)))
        .collect()
}

#[test]
fn replays_the_recordings() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut files: Vec<_> = fs::read_dir(&dir)
        .expect("no fixtures directory")
        .map(|entry| entry.expect("reading the fixtures directory").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "txt"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no fixture files found");

    let mut sequences = 0;
    let mut problems: Vec<String> = vec![];
    for file in files {
        let name = file.file_name().unwrap().to_string_lossy().to_string();
        let text = fs::read_to_string(&file).expect("reading a fixture file");
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| !line.starts_with('#'))
            .map(|line| line.strip_suffix('\r').unwrap_or(line))
            .filter(|line| !line.trim().is_empty())
            .collect();
        let mut index = 0;
        let mut sequence = 0;
        let mut skip = false;
        while index < lines.len() {
            if lines[index].starts_with('!') {
                // A sequence the SN-15C knowingly differs on.
                skip = true;
                index += 1;
                continue;
            }
            let keys = parse_keys(lines[index]);
            assert!(index + 1 < lines.len(), "{}: keys without entries", name);
            let entries: Vec<Entry> = lines[index + 1].split('\t').map(parse_entry).collect();
            index += 2;
            if skip {
                skip = false;
                continue;
            }
            replay(&name, sequence, &keys, &entries, &mut problems);
            sequence += 1;
            sequences += 1;
        }
    }
    println!("replayed {} sequences", sequences);
    if !problems.is_empty() {
        println!("{} mismatches:", problems.len());
        for problem in problems.iter().take(40) {
            println!("\n{}", problem);
        }
        panic!("{} sequences diverge from the recordings", problems.len());
    }
    assert!(sequences > 1000, "only {} sequences replayed", sequences);
}