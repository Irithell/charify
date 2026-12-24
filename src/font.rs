//! The fonts inside the program: letters look the same on every computer.

use crate::filters::Map;
use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont, point};
use std::{collections::BTreeSet, sync::LazyLock};

const HACK_FILE: &[u8] = include_bytes!("../assets/Hack-Regular.ttf");
const KATAKANA_FILE: &[u8] = include_bytes!("../assets/MPLUS1p-katakana.ttf");
const LETTERS_FILE: &[u8] = include_bytes!("../assets/Saitamaar-letters.ttf");

static HACK: LazyLock<FontRef> =
    LazyLock::new(|| FontRef::try_from_slice(HACK_FILE).expect("the font is valid"));

/// M PLUS 1p with only the narrow katakana, which Hack lacks.
static KATAKANA: LazyLock<FontRef> =
    LazyLock::new(|| FontRef::try_from_slice(KATAKANA_FILE).expect("the font is valid"));

/// How a letter sits in its cell, as shares of the cell: size of the em in x and y, and height of the baseline.
struct Place {
    em: (f32, f32),
    baseline: f32,
}

fn find(char: char) -> Option<(&'static FontRef<'static>, GlyphId, Place)> {
    let hack = HACK.glyph_id(char);
    let katakana = KATAKANA.glyph_id(char);
    Some(if hack.0 != 0 {
        let place = match char {
            // lines reach the four sides: 0.602 em is the width of a letter, 1.164 em the height of a line, and
            // 0.928 em the part above the baseline
            '\u{2500}'..='\u{257F}' => Place {
                em: (1.0 / 0.602, 1.0 / 1.164),
                baseline: 0.928 / 1.164,
            },
            // 26 pixels in a cell of 16×32, with the baseline at 24
            _ => Place {
                em: (26.0 / 16.0, 26.0 / 32.0),
                baseline: 24.0 / 32.0,
            },
        };
        (&*HACK, hack, place)
    } else if katakana.0 != 0 {
        // half an em wide and one em tall, with 0.12 em below the baseline
        let place = Place {
            em: (2.0, 1.0),
            baseline: 0.88,
        };
        (&*KATAKANA, katakana, place)
    } else {
        return None;
    })
}

/// Returns whether one of the fonts has the character.
pub fn has(char: char) -> bool {
    find(char).is_some()
}

/// Returns how much of each pixel of a `w` by `h` cell the letter covers. Without the letter, all of them are 0.
pub fn mask(char: char, w: usize, h: usize) -> Map {
    match find(char) {
        Some((font, id, place)) => draw(font, id, place, w, h),
        None => vec![0.0; w * h],
    }
}

/// Saitamaar with only the letters of DeepAA. Each one has the width that the network learned with.
static LETTERS: LazyLock<FontRef> =
    LazyLock::new(|| FontRef::try_from_slice(LETTERS_FILE).expect("the font is valid"));

/// Returns how much of each pixel a letter of DeepAA covers, in a space of its own width and a row of 18.
pub fn letter(char: char, w: usize, h: usize) -> Map {
    let id = LETTERS.glyph_id(char);
    let em = LETTERS.units_per_em().unwrap_or(1000.0);
    let place = Place {
        em: (em / LETTERS.h_advance_unscaled(id), 16.0 / 18.0),
        baseline: 15.0 / 18.0,
    };
    draw(&LETTERS, id, place, w, h)
}

fn draw(font: &FontRef, id: GlyphId, place: Place, w: usize, h: usize) -> Map {
    let mut out = vec![0.0; w * h];
    // the library measures a font by its line height, not by its em
    let line = font.height_unscaled() / font.units_per_em().unwrap_or(1000.0);
    let scale = PxScale {
        x: place.em.0 * w as f32 * line,
        y: place.em.1 * h as f32 * line,
    };
    let left = (w as f32 - font.as_scaled(scale).h_advance(id)) / 2.0;
    let glyph = id.with_scale_and_position(scale, point(left, place.baseline * h as f32));
    if let Some(outline) = font.outline_glyph(glyph) {
        let corner = outline.px_bounds().min;
        outline.draw(|x, y, cover| {
            let (x, y) = (x as i64 + corner.x as i64, y as i64 + corner.y as i64);
            if (0..w as i64).contains(&x) && (0..h as i64).contains(&y) {
                out[y as usize * w + x as usize] = cover.min(1.0);
            }
        });
    }
    out
}

/// Blocks and braille, with the shapes of `blocks::mask`.
pub const SYMBOLS: &[u8] = include_bytes!("../assets/charify-symbols.ttf");

/// Returns the font files, with the name that a page gives them, that the characters need.
pub fn files_for(used: &BTreeSet<char>, proportional: bool) -> Vec<(&'static str, &'static [u8])> {
    if proportional {
        return vec![("Saitamaar", LETTERS_FILE)];
    }
    let needs = |from: &dyn Fn(char) -> bool| used.iter().any(|&c| c != ' ' && from(c));
    let symbol = |c: char| SYMBOL_FONT.glyph_id(c).0 != 0;
    let hack = |c: char| !symbol(c) && HACK.glyph_id(c).0 != 0;
    let katakana = |c: char| KATAKANA.glyph_id(c).0 != 0 && HACK.glyph_id(c).0 == 0;
    let mut out = Vec::new();
    if needs(&symbol) {
        out.push(("Charify Symbols", SYMBOLS));
    }
    if needs(&hack) {
        out.push(("Hack", HACK_FILE));
    }
    if needs(&katakana) {
        out.push(("Charify Katakana", KATAKANA_FILE));
    }
    out
}

static SYMBOL_FONT: LazyLock<FontRef> =
    LazyLock::new(|| FontRef::try_from_slice(SYMBOLS).expect("the font is valid"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_default_letter_is_drawn() {
        for char in crate::params::WIDE.chars().skip(1) {
            let ink: f32 = mask(char, 16, 32).iter().sum();
            assert!(ink > 5.0, "{char}: {ink}");
        }
        assert!(!has('漢'));
        // a vertical line has no gap between two cells
        let line = mask('│', 12, 24);
        assert!(line[6] > 0.4 || line[5] > 0.4);
        assert!(line[23 * 12 + 6] > 0.4 || line[23 * 12 + 5] > 0.4);
    }

    #[test]
    fn the_symbol_font_has_the_shapes_of_the_program() {
        use crate::methods::blocks;
        let codes = (0x2580..=0x259F)
            .chain(0x1CD00..=0x1CEAF)
            .chain(0x1FB00..=0x1FBFF);
        let blocks = codes
            .filter_map(char::from_u32)
            .filter(|c| blocks::is_block(*c));
        let (w, h) = (60, 120);
        let place = || Place {
            em: (1.0 / 0.6, 1.0 / 1.164),
            baseline: 0.928 / 1.164,
        };
        let mut count = 0;
        for char in blocks {
            count += 1;
            let id = SYMBOL_FONT.glyph_id(char);
            assert!(id.0 != 0, "U+{:X} is missing", char as u32);
            let ours = blocks::mask(char, w, h).unwrap();
            let font = draw(&SYMBOL_FONT, id, place(), w, h);
            // shades are a pattern in the font, so only their light is the same
            let far = match char {
                '░'..='▓' => ours.iter().sum::<f32>() - font.iter().sum::<f32>(),
                _ => ours.iter().zip(&font).map(|(a, b)| (a - b).abs()).sum(),
            };
            let share = far.abs() / (w * h) as f32;
            assert!(share < 0.01, "U+{:X}: {share}", char as u32);
        }
        assert_eq!(count, 435);
        assert!(('\u{2800}'..='\u{28FF}').all(|c| SYMBOL_FONT.glyph_id(c).0 != 0));
    }
}
