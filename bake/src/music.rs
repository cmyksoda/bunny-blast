//! Songs and sound effects, as bytes for the console's player (src/sound.s).
//!
//! A pattern is one page: 64 rows (sixteenths) for each of lead, second, bass and drums.
//! Row bytes: 0 hold, 255 off, otherwise a note number (1 = C2) or a drum.

const ROWS: usize = 64;

fn note(name: &str) -> u8 {
    match name {
        "." => return 0,
        "-" => return 255,
        "k" => return 1,
        "s" => return 2,
        "h" => return 3,
        _ => {}
    }
    let b = name.as_bytes();
    let step = [9, 11, 0, 2, 4, 5, 7][(b[0] - b'A') as usize];
    let sharp = (b[1] == b'#') as i32;
    let octave = (b[b.len() - 1] - b'0') as i32;
    ((octave - 2) * 12 + step + sharp + 1) as u8
}

fn rows(text: &str) -> Vec<u8> {
    let r: Vec<u8> = text.split_whitespace().filter(|t| *t != "|").map(note).collect();
    assert_eq!(ROWS % r.len(), 0, "a part must divide a pattern: {} rows", r.len());
    r.iter().cycle().take(ROWS).copied().collect()
}

fn pattern(lead: &str, second: &str, bass: &str, drums: &str) -> Vec<u8> {
    [lead, second, bass, drums].iter().flat_map(|p| rows(p)).collect()
}

/// The gallop: low note, low note, tune note, for a bar.
fn gallop(low: &str, tune: [&str; 6]) -> String {
    let t = tune;
    format!(
        "{low} {low} {} {low} {low} {} {low} {low} {} {low} {low} {} {low} {low} {} {}",
        t[0], t[1], t[2], t[3], t[4], t[5]
    )
}

const BEAT: &str = "k . h . s . h k k . h . s . h h";

fn patterns() -> Vec<Vec<u8>> {
    let c = gallop("C3", ["C4", "B3", "A3", "G3", "A3", "B3"]);
    let f = gallop("F3", ["F4", "E4", "D4", "C4", "D4", "E4"]);
    let g = gallop("G3", ["G4", "F4", "E4", "D4", "E4", "F4"]);
    let a = gallop("A3", ["A4", "G4", "E4", "D4", "E4", "G4"]);
    let e = gallop("E3", ["E4", "D4", "B3", "A3", "B3", "D4"]);
    let root = |n: &str, up: &str| format!("{n} . . {n} . . {n} . {up} . . {n} . . {n} {n}");
    let verse_bass =
        [root("C3", "G3"), root("C3", "G3"), root("F3", "C4"), root("G3", "D4")].join(" ");
    let bridge_bass =
        [root("A3", "E4"), root("E3", "B3"), root("F3", "C4"), root("G3", "D4")].join(" ");
    vec![
        // 0: the gallop alone
        pattern("-", &[&c[..], &c, &f, &g].join(" "), &verse_bass, BEAT),
        // 1: verse
        pattern(
            "E5 . G5 . C6 . G5 . A5 . G5 . E5 . . . | D5 . E5 . G5 . E5 . D5 . . . G5 . . . |
                 F5 . A5 . C6 . A5 . G5 . A5 . F5 . . . | G5 . B5 . D6 . B5 . G5 . A5 . B5 . . .",
            &[&c[..], &c, &f, &g].join(" "),
            &verse_bass,
            BEAT,
        ),
        // 2: bridge
        pattern(
            "C6 . B5 . A5 . E5 . A5 . . . E5 . . . | B5 . A5 . G5 . E5 . G5 . . . E5 . . . |
                 A5 . G5 . F5 . A5 . C6 . . . A5 . . . | B5 . C6 . D6 . . . G5 . A5 . B5 . . .",
            &[&a[..], &e, &f, &g].join(" "),
            &bridge_bass,
            BEAT,
        ),
        // 3: verse, answered
        pattern(
            "C6 . . G5 . . E6 . D6 . C6 . G5 . . . | A5 . . G5 . . E5 . G5 . . . C6 . . . |
                 A5 . C6 . F6 . E6 . D6 . C6 . A5 . . . | B5 . D6 . G6 . F6 . E6 . D6 . B5 . . .",
            &[&c[..], &c, &f, &g].join(" "),
            &verse_bass,
            BEAT,
        ),
        // 4, 5: title, a music box in three
        pattern(
            "E6 . . . G6 . . . E6 . . . D6 . . . | C6 . . . . . . . G5 . . . . . . . |
                 A5 . . . C6 . . . F6 . . . E6 . . . | D6 . . . . . . . . . . . . . . .",
            "C5 . G5 . E5 . G5 . C5 . G5 . E5 . G5 . | A4 . E5 . C5 . E5 . A4 . E5 . C5 . E5 . |
             F4 . C5 . A4 . C5 . F4 . C5 . A4 . C5 . | G4 . D5 . B4 . D5 . G4 . D5 . B4 . D5 .",
            "C3 . . . . . . . G3 . . . . . . . | A3 . . . . . . . E3 . . . . . . . |
             F3 . . . . . . . C4 . . . . . . . | G3 . . . . . . . D4 . . . . . . .",
            "- . . . h . . .",
        ),
        pattern(
            "E6 . . . F6 . . . G6 . . . C7 . . . | B6 . . . A6 . . . G6 . . . E6 . . . |
                 F6 . . . E6 . . . D6 . . . B5 . . . | C6 . . . . . . . . . . . . . . .",
            "C5 . G5 . E5 . G5 . C5 . G5 . E5 . G5 . | E5 . B5 . G5 . B5 . A4 . E5 . C5 . E5 . |
             F4 . C5 . A4 . C5 . G4 . D5 . B4 . D5 . | C5 . G5 . E5 . G5 . C5 . E5 . G5 . C6 .",
            "C3 . . . . . . . G3 . . . . . . . | E3 . . . . . . . A3 . . . . . . . |
             F3 . . . . . . . G3 . . . . . . . | C3 . . . . . . . C4 . . . . . . .",
            "- . . . h . . .",
        ),
    ]
}

/// Rows last this many video frames, then pattern numbers; 255 starts over.
const SONGS: [&[u8]; 2] = [&[8, 4, 5, 255], &[6, 0, 1, 2, 1, 3, 2, 3, 255]];

/// One frame of an effect: pulse volume and duty, note number (fractions slide), noise volume,
/// noise pitch.
type Step = (u8, f64, u8, u8);

fn effect(steps: Vec<Step>) -> Vec<u8> {
    let mut out = Vec::new();
    for (ctl, n, nv, np) in steps {
        let period = period(n).round() as u16;
        out.extend([ctl | 0x30, period as u8, (period >> 8) as u8, nv << 4 | np]);
    }
    out.push(0);
    out
}

fn period(n: f64) -> f64 {
    let hz = 65.406 * 2f64.powf((n - 1.0) / 12.0);
    (1_789_773.0 / (16.0 * hz) - 1.0).clamp(8.0, 2047.0)
}

/// Notes in a row, each `len` frames long and fading.
fn chime(notes: &[&str], len: usize, duty: u8, tail: usize) -> Vec<u8> {
    let mut s = Vec::new();
    for (i, n) in notes.iter().enumerate() {
        let len = if i + 1 == notes.len() { len + tail } else { len };
        for t in 0..len {
            s.push((
                duty | (12u8.saturating_sub((t * 10 / len.max(8)) as u8)),
                note(n) as f64,
                0,
                0,
            ));
        }
    }
    effect(s)
}

fn effects() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "FIRE",
            effect(
                (0..14)
                    .map(|t| {
                        (
                            0x80 | (12 - t as u8 * 6 / 7).max(1),
                            44.0 + t as f64 * 1.9 - if t % 3 == 2 { 7.0 } else { 0.0 },
                            5u8.saturating_sub(t as u8),
                            4,
                        )
                    })
                    .collect(),
            ),
        ),
        ("HAPPY", chime(&["C5", "E5", "G5", "C6", "E6", "G6"], 4, 0x80, 14)),
        ("PICKUP", chime(&["G5", "C6", "E6"], 4, 0x40, 10)),
        (
            "OUCH",
            effect(
                (0..16)
                    .map(|t| {
                        (
                            0x00 | (13 - t as u8 * 3 / 4).max(1),
                            34.0 - t as f64 * 1.1,
                            8u8.saturating_sub(t as u8),
                            9,
                        )
                    })
                    .collect(),
            ),
        ),
        (
            "DOOR",
            effect(
                (0..30)
                    .map(|t| {
                        (
                            0x00 | if t < 24 { 5 } else { 2 },
                            12.0 + t as f64 * 0.5,
                            if t < 24 { 4 } else { 1 },
                            11 - t as u8 / 6,
                        )
                    })
                    .collect(),
            ),
        ),
        (
            "IMP",
            effect(
                (0..18)
                    .map(|t| {
                        (
                            0x40 | (10 - t as u8 / 2).max(1),
                            20.0 + (t as f64 * 1.3).sin() * 3.0 + if t < 6 { 3.0 } else { 0.0 },
                            0,
                            0,
                        )
                    })
                    .collect(),
            ),
        ),
        ("START", chime(&["C5", "G5", "C6", "G6"], 5, 0x80, 16)),
        (
            "WIN",
            chime(&["C5", "C5", "E5", "G5", "E5", "G5", "C6", "C6", "E6", "G6", "C7"], 7, 0x80, 40),
        ),
        ("LOSE", chime(&["G5", "F5", "E5", "D5", "C5", "B4", "A4", "G4"], 9, 0x40, 30)),
    ]
}

/// Assembler source for the sound bank.
pub fn source() -> String {
    let list = |b: &[u8]| {
        b.chunks(32)
            .map(|c| {
                format!(
                    "\t.byte {}\n",
                    c.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
                )
            })
            .collect::<String>()
    };
    let mut s = String::from("; Generated by bake. Do not edit.\n.align 256\npatterns:\n");
    for p in patterns() {
        s += &list(&p);
    }
    let periods: Vec<u16> = (0..=72).map(|n| period(n as f64).round() as u16).collect();
    s += &format!(
        "note_lo:\n{}note_hi:\n{}",
        list(&periods.iter().map(|p| *p as u8).collect::<Vec<_>>()),
        list(&periods.iter().map(|p| (p >> 8) as u8).collect::<Vec<_>>())
    );
    s += "songs:\n\t.word song0, song1\n";
    for (i, song) in SONGS.iter().enumerate() {
        s += &format!("song{i}:\n{}", list(song));
    }
    let fx = effects();
    s += &format!(
        "effects:\n\t.word {}\n",
        fx.iter().map(|e| format!("fx_{}", e.0)).collect::<Vec<_>>().join(",")
    );
    for (n, d) in &fx {
        s += &format!("fx_{n}:\n{}", list(d));
    }
    s
}

/// Numbers the game uses to ask for sounds; 0 asks for nothing.
pub fn constants() -> String {
    let mut s = String::from("SONG_TITLE = 1\nSONG_LEVEL = 2\n");
    for (i, (n, _)) in effects().iter().enumerate() {
        s += &format!("SFX_{n} = {}\n", i + 1);
    }
    s
}
