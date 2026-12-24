//! The single list of methods. The command, the help and the refusals all come from it.

pub(crate) mod blocks;
pub(crate) mod contour;
mod dither;
mod glyphs;
mod mosaic;
mod optimize;

use crate::networks::{deepaa, teed};
use crate::{
    Cell, Code, Error, Result, Warning,
    params::{STEPS, hint},
    prep::{Memory, Scene},
};
use Draw::{Chars, Dots, Mosaic};
use Draw::{Letters, Slow};
use serde::Serialize;
use std::{collections::HashMap, sync::LazyLock};

/// Function of a method, by what it returns. Dots become braille.
#[derive(Clone, Copy)]
pub(crate) enum Draw {
    Dots(fn(&Scene, &mut Memory) -> Vec<bool>),
    Chars(fn(&Scene, &mut Memory) -> Vec<char>),
    Mosaic(fn(&Scene, &mut Memory) -> Vec<Cell>),
    /// Dots from a network, which stops at the time limit.
    Slow(fn(&Scene, &mut Memory) -> Result<Vec<bool>>),
    /// Letters of different widths, by row.
    Letters(fn(&Scene, &mut Memory) -> Result<Vec<Vec<deepaa::Placed>>>),
}

/// Describes a drawing method.
pub struct Method {
    /// ID in the project catalog.
    pub id: &'static str,
    /// Name used in `--algo`.
    pub name: &'static str,
    /// Short description, for people.
    pub about: &'static str,
    pub(crate) draw: Draw,
}

/// Something that not every method can do. The text form is the one in `charify methods`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    /// Draws every frame of an animation.
    Animation,
    /// Has a version in plain text, without colors.
    Text,
    /// Has a version with terminal color codes.
    Ansi,
    /// Can be written as data, and read back.
    Cells,
    /// Lines up in a terminal, where every letter has the same width.
    Terminal,
    /// Draws without color, with `--color none` or in a terminal without colors.
    ColorNone,
    /// Takes the color only from the lit dots, with `--color dots`.
    ColorDots,
}

impl Feature {
    /// Every feature, in the order of the list of methods.
    pub const ALL: [Feature; 7] = [
        Feature::Animation,
        Feature::Text,
        Feature::Ansi,
        Feature::Cells,
        Feature::Terminal,
        Feature::ColorNone,
        Feature::ColorDots,
    ];
}

/// What a method looks at.
pub(crate) struct Reads {
    /// Brightness after the whole preparation.
    pub tone: bool,
    /// Brightness before local contrast and sharpness.
    pub lines: bool,
    /// Outline thickness.
    pub edge: bool,
    /// Cut between lit and unlit.
    pub cut: bool,
    /// Shapes of the letters.
    pub shapes: bool,
}

impl std::fmt::Debug for Method {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.name)
    }
}

impl Method {
    /// Returns whether the image is in the colors, and then there is no text version.
    pub fn is_mosaic(&self) -> bool {
        matches!(self.draw, Mosaic(_))
    }

    /// Returns whether it draws braille dots.
    pub fn is_braille(&self) -> bool {
        matches!(self.draw, Dots(_) | Slow(_))
    }

    /// Returns whether its letters have different widths, and then it only lines up in a font like MS PGothic.
    pub fn is_proportional(&self) -> bool {
        self.id == "OT05"
    }

    /// Returns whether it can do something.
    pub fn supports(&self, feature: Feature) -> bool {
        match feature {
            Feature::Animation => true,
            Feature::Text | Feature::ColorNone => !self.is_mosaic(),
            Feature::Cells => true,
            Feature::Ansi | Feature::Terminal => !self.is_proportional(),
            Feature::ColorDots => self.is_braille(),
        }
    }

    /// Fails with `ERR_UNSUPPORTED_FEATURE` when it cannot do something.
    pub fn require(&self, feature: Feature) -> Result<()> {
        if self.supports(feature) {
            return Ok(());
        }
        const WIDTHS: &str = "because its letters have different widths; use text, html, cells, an image, or another method";
        let why = match feature {
            Feature::Ansi => &format!("ansi, {WIDTHS}"),
            Feature::Cells => "cells; use another method",
            Feature::Terminal => &format!("the terminal, {WIDTHS}"),
            Feature::Animation => "animation; use a still image or another method",
            Feature::Text => {
                "text, because the image is in its colors; use another format or another method"
            }
            Feature::ColorNone => "drawing without color; use --colors or another method",
            Feature::ColorDots => "color dots, which needs braille; use color average",
        };
        let message = format!("{} does not support {why}", self.name);
        Err(Error::new(Code::UnsupportedFeature, message))
    }

    /// Returns whether it uses symbols that many fonts lack.
    pub fn needs_font(&self) -> bool {
        matches!(self.id, "BL05" | "BL06" | "BL07" | "BL08" | "BL09")
    }

    /// Returns whether it is made for animations, and in a still image draws like a simpler one.
    pub fn needs_animation(&self) -> bool {
        self.id.starts_with("TP")
    }

    /// Returns a warning when it uses symbols that many fonts lack.
    pub fn font_warning(&self) -> Option<Warning> {
        self.needs_font().then(|| {
            let message = format!(
                "{} uses symbols that many fonts lack; check yours with charify show --test, and add them with charify font {}",
                self.name,
                if cfg!(windows) { "export" } else { "install" }
            );
            Warning::new("WARN_FONT_NEEDED", message)
        })
    }

    /// Returns which options change its drawing.
    pub(crate) fn reads(&self) -> Reads {
        let id = self.id;
        let family = &id[..2];
        let lines = matches!(
            id,
            "CO01" | "CO02" | "CO11" | "CO15" | "GL04" | "GL08" | "OT05"
        );
        Reads {
            tone: !self.is_mosaic() && (!lines || id == "GL04") && !matches!(id, "CO12" | "OT07"),
            lines,
            edge: lines || matches!(id, "CO12" | "DI25"),
            cut: match family {
                "GL" => lines,
                "CR" => false,
                "BL" => matches!(id, "BL01" | "BL03" | "BL05" | "BL06" | "BL08"),
                _ => !matches!(id, "DI02" | "DI06" | "DI07"),
            },
            shapes: matches!(id, "GL03" | "GL05" | "GL06" | "GL07" | "GL08" | "GL12"),
        }
    }

    /// Returns whether its symbols come from more than one font, and then their widths may differ.
    pub(crate) fn mixes_widths(&self) -> bool {
        self.is_mosaic() || self.id == "GL12" || self.id.starts_with("BL") && !self.is_braille()
    }
}

const fn m(id: &'static str, name: &'static str, draw: Draw, about: &'static str) -> Method {
    Method {
        id,
        name,
        about,
        draw,
    }
}

static METHODS: &[Method] = &[
    m("DI01", "threshold", Dots(dither::fixed), "Fixed threshold"),
    m(
        "DI02",
        "otsu",
        Dots(dither::otsu),
        "Automatic cut; good for logos",
    ),
    m("DI03", "sauvola", Dots(dither::sauvola), "Cut by region"),
    m(
        "DI04a",
        "niblack",
        Dots(dither::niblack),
        "Cut by region, with much detail",
    ),
    m(
        "DI04b",
        "wolf",
        Dots(dither::wolf),
        "Sauvola for washed-out photos",
    ),
    m(
        "DI05",
        "bradley",
        Dots(dither::bradley),
        "Cut by the mean around; good for text",
    ),
    m(
        "DI06",
        "otsu-levels",
        Dots(dither::otsu_levels),
        "Four tones, one pattern for each",
    ),
    m(
        "DI07",
        "kittler",
        Dots(dither::kittler),
        "Another automatic cut",
    ),
    m(
        "DI08",
        "floyd-steinberg",
        Dots(dither::floyd),
        "Full error diffusion",
    ),
    m(
        "DI09",
        "atkinson",
        Dots(dither::atkinson),
        "Partial diffusion, cleaner; the default",
    ),
    m(
        "DI10",
        "jarvis",
        Dots(dither::jarvis),
        "Diffusion over 12 neighbors",
    ),
    m(
        "DI11",
        "stucki",
        Dots(dither::stucki),
        "Jarvis, slightly sharper",
    ),
    m(
        "DI12",
        "burkes",
        Dots(dither::burkes),
        "Stucki with one row less",
    ),
    m("DI13a", "sierra", Dots(dither::sierra), "Lighter Jarvis"),
    m(
        "DI13b",
        "sierra-two",
        Dots(dither::sierra_two),
        "Sierra with two rows",
    ),
    m(
        "DI13c",
        "sierra-lite",
        Dots(dither::sierra_lite),
        "Sierra with three neighbors",
    ),
    m(
        "DI14",
        "ostromoukhov",
        Dots(dither::ostromoukhov),
        "Weights that change with the tone",
    ),
    m(
        "DI15",
        "zhou-fang",
        Dots(dither::zhou_fang),
        "Ostromoukhov with noise by tone",
    ),
    m(
        "DI16",
        "bayer",
        Dots(dither::bayer),
        "Fixed pattern; stable in GIFs",
    ),
    m(
        "DI17",
        "gradient-noise",
        Dots(dither::gradient_noise),
        "Fixed noise; stable in GIFs",
    ),
    m(
        "DI18",
        "blue-noise",
        Dots(dither::blue),
        "Scattered dots; stable in GIFs",
    ),
    m(
        "DI19",
        "clustered",
        Dots(dither::clustered),
        "Newspaper halftone",
    ),
    m(
        "DI20",
        "riemersma",
        Dots(dither::riemersma),
        "Diffusion along a curve",
    ),
    m(
        "DI21",
        "dot-diffusion",
        Dots(dither::dot_diffusion),
        "Diffusion in 8×8 blocks",
    ),
    m(
        "DI22",
        "contrast-aware",
        Dots(dither::contrast_aware),
        "Decides the surest dots first",
    ),
    m(
        "DI23",
        "structure-aware",
        Dots(dither::structure_aware),
        "The error runs along the edges",
    ),
    m(
        "DI24",
        "edge-modulated",
        Dots(dither::edge_modulated),
        "Brightness moves the cut and reinforces edges",
    ),
    m(
        "DI25",
        "atkinson-outline",
        Dots(dither::atkinson_outline),
        "Atkinson with a gap at the edges",
    ),
    m(
        "CO01",
        "xdog",
        Dots(contour::xdog),
        "Ink lines; good for drawings",
    ),
    m("CO02", "dog", Dots(contour::dog), "Only the dark lines"),
    m(
        "CO11",
        "morphological",
        Dots(contour::morphological),
        "Outline with controlled thickness",
    ),
    m(
        "CO12",
        "regions",
        Dots(contour::regions),
        "Borders between color areas",
    ),
    m(
        "CO15",
        "hatching",
        Dots(contour::hatching),
        "Outline with hatching in the shadows",
    ),
    m(
        "GL01",
        "ramp",
        Chars(glyphs::ramp_letters),
        "Ten levels: .:-=+*#%@",
    ),
    m(
        "GL02",
        "ramp-long",
        Chars(glyphs::ramp_letters),
        "About 70 levels",
    ),
    m(
        "GL03",
        "shape",
        Chars(glyphs::shape),
        "The letter with the closest shape",
    ),
    m(
        "GL04",
        "ramp-edges",
        Chars(glyphs::ramp_edges),
        "Levels, with | / - \\ at the edges",
    ),
    m(
        "GL05",
        "ramp-measured",
        Chars(glyphs::ramp_measured),
        "Levels by the ink of each letter",
    ),
    m(
        "GL06",
        "vectors",
        Chars(glyphs::six_vectors),
        "Shape in six numbers, with stronger edges",
    ),
    m(
        "GL07",
        "ssim",
        Chars(glyphs::ssim),
        "The closest letter by SSIM",
    ),
    m(
        "GL08",
        "aiss",
        Chars(glyphs::structure),
        "Shape of the line, accepting small shifts",
    ),
    m(
        "GL11",
        "ramp-diffused",
        Chars(glyphs::ramp_diffused),
        "Ten levels with diffusion",
    ),
    m(
        "GL12",
        "shape-wide",
        Chars(glyphs::shape_wide),
        "Shape, with box lines and katakana",
    ),
    m(
        "BL01",
        "quadrants",
        Chars(blocks::quadrants),
        "2×2 solid dots, with Atkinson",
    ),
    m(
        "BL02",
        "quadrants-otsu",
        Chars(blocks::quadrants_otsu),
        "2×2 without texture; silhouettes",
    ),
    m(
        "BL03",
        "half-block",
        Chars(blocks::half_block),
        "Two square dots per letter",
    ),
    m(
        "BL04",
        "shades",
        Chars(glyphs::ramp_letters),
        "Five levels: empty ░ ▒ ▓ █",
    ),
    m(
        "BL05",
        "sextants",
        Chars(blocks::sextants),
        "2×3 dots; needs a font with Unicode 13",
    ),
    m(
        "BL06",
        "octants",
        Chars(blocks::octants),
        "2×4 solid dots; needs a font with Unicode 16",
    ),
    m(
        "BL07",
        "wedges",
        Chars(blocks::diagonal),
        "Angled blocks; needs a font with Unicode 13",
    ),
    m(
        "BL08",
        "sextants-separated",
        Chars(blocks::separated_sextants),
        "2×3 with gaps; needs a font with Unicode 16",
    ),
    m(
        "BL09",
        "blocks-mixed",
        Chars(blocks::mixed),
        "The closest block among all",
    ),
    m(
        "BL10",
        "density",
        Dots(dither::density),
        "Each tone with the same dots",
    ),
    m(
        "CR01",
        "half-pixels",
        Mosaic(mosaic::pixels),
        "Two color pixels per letter",
    ),
    m(
        "CR03",
        "two-colors",
        Mosaic(mosaic::two_colors),
        "The block that best separates two colors",
    ),
    m(
        "CR07",
        "palette",
        Mosaic(mosaic::palette),
        "Only the main colors of the image",
    ),
    m(
        "OT01",
        "direct-search",
        Dots(optimize::direct_search),
        "Swaps dots until nothing improves",
    ),
    m(
        "OT02",
        "structure-search",
        Dots(optimize::structure_search),
        "Searches for tone and structure",
    ),
    m(
        "OT05",
        "deepaa",
        Letters(deepaa::letters),
        "Network that draws with Japanese letters; needs a font like MS PGothic",
    ),
    m(
        "OT07",
        "teed",
        Slow(teed::outline),
        "Network that outlines like a person",
    ),
    m(
        "TP02",
        "hysteresis",
        Dots(dither::hysteresis),
        "GIF: a dot only changes past a margin",
    ),
    m(
        "TP03",
        "blue-noise-time",
        Dots(dither::blue_in_time),
        "GIF: noise that changes at each frame",
    ),
    m(
        "TP04",
        "atkinson-memory",
        Dots(dither::atkinson_memory),
        "GIF: Atkinson that remembers the last frame",
    ),
    m(
        "TP05",
        "motion",
        Dots(dither::motion),
        "GIF: the texture follows the movement",
    ),
];

/// Returns every method, in catalog order.
pub fn methods() -> &'static [Method] {
    METHODS
}

/// Finds a method by name or ID, in any case. Fails if there is none.
pub fn find(name: &str) -> Result<&'static Method> {
    METHODS
        .iter()
        .find(|m| m.name.eq_ignore_ascii_case(name) || m.id.eq_ignore_ascii_case(name))
        .ok_or_else(|| {
            let mut names: Vec<_> = METHODS.iter().map(|m| m.name).collect();
            names.extend(STEPS.iter().map(|s| s.0));
            let hint = hint(name, names);
            let end = if hint.is_empty() { "." } else { "" };
            let message = format!("unknown method \"{name}\"{hint}{end} See charify methods");
            Error::new(Code::InvalidConfig, message)
        })
}

/// Turns dots, 2×4 per cell, into braille.
pub(crate) fn braille(dots: &[bool], cols: usize) -> Vec<char> {
    // the fourth row came later to Unicode, so it breaks the sequence
    const BITS: [u32; 8] = [0x01, 0x08, 0x02, 0x10, 0x04, 0x20, 0x40, 0x80];
    let w = cols * 2;
    (0..dots.len() / 8)
        .map(|k| {
            let from = k / cols * 4 * w + k % cols * 2;
            let lit = (0..8).filter(|i| dots[from + i / 2 * w + i % 2]);
            char::from_u32(0x2800 + lit.map(|i| BITS[i]).sum::<u32>())
                .expect("U+2800 to U+28FF are valid")
        })
        .collect()
}

/// Returns how much of the cell a character lights, from 0 to 1.
pub(crate) fn share(char: char) -> f64 {
    static SHARES: LazyLock<HashMap<char, f64>> = LazyLock::new(|| blocks::shares().collect());
    match char {
        '\u{2800}'..='\u{28FF}' => (char as u32 & 0xFF).count_ones() as f64 / 8.0,
        _ => (SHARES.get(&char).copied()).unwrap_or_else(|| glyphs::share(char)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_and_ids_are_unique() {
        let names: HashSet<_> = METHODS.iter().flat_map(|m| [m.id, m.name]).collect();
        assert_eq!(names.len(), METHODS.len() * 2);
    }

    #[test]
    fn each_dot_has_its_unicode_position() {
        for (i, c) in ['⠁', '⠈', '⠂', '⠐', '⠄', '⠠', '⡀', '⢀'].iter().enumerate() {
            let mut dots = [false; 8];
            dots[i] = true;
            assert_eq!(braille(&dots, 1), [*c]);
        }
    }

    #[test]
    fn share_follows_the_ink() {
        for (c, want) in [
            ('⣿', 1.0),
            ('⠁', 0.125),
            ('█', 1.0),
            ('▀', 0.5),
            (' ', 0.0),
            ('░', 0.25),
        ] {
            assert!((share(c) - want).abs() < 1e-6, "{c}: {}", share(c));
        }
        assert!(share('@') > share('.'));
    }
}
