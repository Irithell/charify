//! Drawing options, with the same names in the library, the command, and the worker.

use crate::{Code, Error, Feature, MAX_SIDE, Method, Params, Result, find, font};
use clap::{ArgAction, Args, ValueEnum, builder::BoolishValueParser};
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

macro_rules! choices {
    ($($(#[$doc:meta])* $name:ident { $($(#[$about:meta])* $item:ident),+ })+) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum $name { #[default] $($(#[$about])* $item),+ }
    )+};
}
choices! {
    /// Selects where the letter color comes from.
    ColorFrom {
        /// Mean of the whole cell.
        Average,
        /// Mean of the points under lit dots; only for braille methods.
        Dots,
        /// No color.
        None
    }
    /// Selects whether the plain border is removed.
    Crop {
        /// Removes the area that matches the corners.
        Margins,
        /// Keeps the whole image.
        None,
        /// Finds the subject with a neural network and removes everything else.
        Subject
    }
    /// Selects how the image is reduced.
    Resize {
        /// Mean of the area under each point.
        Area,
        /// Lanczos, sharper.
        Lanczos,
        /// Mitchell, softer.
        Mitchell,
        /// Mean of the area in linear light.
        Linear,
        /// Follows the shapes of the image; slow.
        Content
    }
    /// Selects how color becomes gray.
    Gray {
        /// Rec. 709 luma.
        Luma,
        /// Weights that best keep neighboring colors apart.
        Contrast
    }
    /// Selects the kind of local contrast.
    LocalMode {
        /// Mean and deviation around each point.
        Stats,
        /// Limited histogram equalization by tiles.
        Clahe
    }
    /// Selects the filter that removes texture before drawing.
    Simplify {
        /// No filter.
        None,
        /// Bilateral filter.
        Bilateral,
        /// Guided filter.
        Guided,
        /// Kuwahara filter.
        Kuwahara,
        /// L0 gradient smoothing.
        L0
    }
}

/// Holds how to draw an image. The comments of the fields are the text of `charify convert -h`.
#[derive(Clone, Debug, Args, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[command(next_help_heading = "Drawing")]
pub struct Options {
    /// Width in characters; with --rows, the drawing fits in both [default: 30; in preview, 40; in show, the window up to 120]
    #[arg(long, value_name = "N")]
    pub cols: Option<usize>,
    /// Height in characters; without --cols, the width follows the image
    #[arg(long, value_name = "N")]
    pub rows: Option<usize>,
    /// Fill the whole size that was asked for, even if the image is deformed
    #[arg(long, value_name = "BOOL", num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "true", hide_default_value = true, hide_possible_values = true, action = ArgAction::Set)]
    pub stretch: bool,
    /// Height of a letter divided by its width, 0.5 to 4; html measures its own
    #[arg(long, value_name = "N", default_value_t = 2.0)]
    pub cell_height: f64,
    /// Drawing method, by name or ID; see charify methods
    #[arg(long, value_name = "NAME", default_value = "atkinson")]
    pub algo: String,
    /// Where the letter color comes from: the whole cell or only its lit dots
    #[arg(long, value_enum, default_value_t)]
    pub color: ColorFrom,
    /// Keep the mean color, without correcting its brightness on a dark background
    #[arg(long, value_name = "BOOL", num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "true", hide_default_value = true, hide_possible_values = true, action = ArgAction::Set)]
    pub raw_color: bool,
    /// Draw for a light background
    #[arg(long, value_name = "BOOL", num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "true", hide_default_value = true, hide_possible_values = true, action = ArgAction::Set, value_parser = BoolishValueParser::new())]
    pub light: bool,
    /// Swap lit and unlit
    #[arg(long, value_name = "BOOL", num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "true", hide_default_value = true, hide_possible_values = true, action = ArgAction::Set)]
    pub invert: bool,

    /// Remove the plain border, or everything around the subject
    #[arg(long, value_enum, default_value_t, help_heading = "Preparation")]
    pub crop: Crop,
    /// How the image is reduced
    #[arg(long, value_enum, default_value_t, help_heading = "Preparation")]
    pub resize: Resize,
    /// How color becomes gray
    #[arg(long, value_enum, default_value_t, help_heading = "Preparation")]
    pub gray: Gray,
    /// Stretch the brightness from black to white
    #[arg(long, value_name = "BOOL", default_value_t = true, action = ArgAction::Set, help_heading = "Preparation")]
    pub levels: bool,
    /// Local contrast, 0 to 1
    #[arg(
        long,
        value_name = "N",
        default_value_t = 0.3,
        help_heading = "Preparation"
    )]
    pub local: f64,
    /// Kind of local contrast
    #[arg(long, value_enum, default_value_t, help_heading = "Preparation")]
    pub local_mode: LocalMode,
    /// Sharpness, 0 to 10
    #[arg(
        long,
        value_name = "N",
        default_value_t = 0.8,
        help_heading = "Preparation"
    )]
    pub sharp: f64,
    /// Remove texture before drawing
    #[arg(long, value_enum, default_value_t, help_heading = "Preparation")]
    pub simplify: Simplify,
    /// Contrast, 0 to 10
    #[arg(
        long,
        value_name = "N",
        default_value_t = 1.1,
        help_heading = "Preparation"
    )]
    pub contrast: f64,
    /// Brightness, -1 to 1
    #[arg(
        long,
        value_name = "N",
        default_value_t = 0.0,
        allow_negative_numbers = true,
        help_heading = "Preparation"
    )]
    pub bright: f64,
    /// Cut between lit and unlit, 0 to 1
    #[arg(
        long,
        value_name = "N",
        default_value_t = 0.5,
        help_heading = "Preparation"
    )]
    pub threshold: f64,
    /// Outline thickness, 0.3 to 5
    #[arg(
        long,
        value_name = "N",
        default_value_t = 1.0,
        help_heading = "Preparation"
    )]
    pub edge: f64,

    /// Most columns or rows of a drawing; 0 disables
    #[arg(long, value_name = "N", default_value_t = MAX_SIDE, help_heading = "Limits")]
    #[serde(skip, default = "default_max_side")]
    pub max_side: usize,
    /// Parameters of the methods and of the preparation steps, besides the options above.
    #[arg(skip)]
    pub params: Params,
}

fn default_max_side() -> usize {
    MAX_SIDE
}

impl Default for Options {
    fn default() -> Self {
        Self {
            cols: None,
            rows: None,
            stretch: false,
            cell_height: 2.0,
            algo: "atkinson".into(),
            color: ColorFrom::default(),
            raw_color: false,
            light: false,
            invert: false,
            crop: Crop::default(),
            resize: Resize::default(),
            gray: Gray::default(),
            levels: true,
            local: 0.3,
            local_mode: LocalMode::default(),
            sharp: 0.8,
            simplify: Simplify::default(),
            contrast: 1.1,
            bright: 0.0,
            threshold: 0.5,
            edge: 1.0,
            max_side: MAX_SIDE,
            params: Params::default(),
        }
    }
}

impl Options {
    /// Returns the largest number of columns or rows.
    pub(crate) fn side_limit(&self) -> usize {
        if self.max_side == 0 {
            usize::MAX
        } else {
            self.max_side
        }
    }

    /// Returns whether the drawing depends on an option with the current method, by its name in JSON.
    ///
    /// A method or step in `params` is an option too. Names that are always used, such as `cols`, give `true`.
    pub fn uses(&self, name: &str) -> bool {
        let Ok(method) = find(&self.algo) else {
            return true;
        };
        let reads = method.reads();
        // filters that work on the brightness; the other methods only see the colors
        let brightness = reads.tone || reads.lines;
        match name {
            "threshold" => reads.cut,
            "edge" => reads.edge,
            // the edges of a negative are in the same places
            "invert" => {
                (brightness || reads.edge || method.is_braille())
                    && !matches!(method.name, "aiss" | "deepaa")
            }
            "color" => !method.is_mosaic(),
            "raw_color" => !method.is_mosaic() && self.color != ColorFrom::None && !self.light,
            "contrast" | "bright" | "levels" | "gray" | "resize" => brightness,
            "local" | "sharp" => reads.tone,
            "local_mode" => reads.tone && self.local > 0.0,
            "cell_height" => !method.is_proportional(),
            "subject" => self.crop == Crop::Subject,
            "stats" => self.uses("local_mode") && self.local_mode == LocalMode::Stats,
            "clahe" => self.uses("local_mode") && self.local_mode == LocalMode::Clahe,
            "sharpen" => reads.tone && self.sharp > 0.0,
            "bilateral" => self.simplify == Simplify::Bilateral,
            "guided" => self.simplify == Simplify::Guided,
            "kuwahara" => self.simplify == Simplify::Kuwahara,
            "l0" => self.simplify == Simplify::L0,
            "work" => self.simplify == Simplify::None,
            _ => find(name).is_err() || name == method.name,
        }
    }

    pub(crate) fn check(&self) -> Result<&'static Method> {
        let method = find(&self.algo)?;
        for (name, value) in [("cols", self.cols), ("rows", self.rows)] {
            let most = self.side_limit();
            if let Some(value) = value.filter(|v| !(1..=most).contains(v)) {
                let range = match self.max_side {
                    0 => "at least 1".into(),
                    _ => format!("from 1 to {most}"),
                };
                let message = format!("{name} must be {range}; got {value}");
                return Err(Error::new(Code::InvalidConfig, message));
            }
        }
        self.params.check()?;
        let ranges: [(&str, f64, RangeInclusive<f64>); 7] = [
            ("local", self.local, 0.0..=1.0),
            ("sharp", self.sharp, 0.0..=10.0),
            ("contrast", self.contrast, 0.0..=10.0),
            ("bright", self.bright, -1.0..=1.0),
            ("threshold", self.threshold, 0.0..=1.0),
            ("edge", self.edge, 0.3..=5.0),
            ("cell_height", self.cell_height, 0.5..=4.0),
        ];
        for (name, value, range) in ranges {
            if !range.contains(&value) {
                let message = format!(
                    "{name} must be from {} to {}; got {value}",
                    range.start(),
                    range.end()
                );
                return Err(Error::new(Code::InvalidConfig, message));
            }
        }
        match self.color {
            ColorFrom::None => method.require(Feature::ColorNone)?,
            ColorFrom::Dots => method.require(Feature::ColorDots)?,
            ColorFrom::Average => {}
        }
        let id = method.name;
        let letters = match method.reads().shapes {
            true => self.params.letters(id),
            false => Vec::new(),
        };
        let Some(c) = letters.into_iter().find(|c| !font::has(*c)) else {
            return Ok(method);
        };
        let clash = format!(
            "{id} compares shapes, and the fonts of the program lack \"{c}\"; choose other letters"
        );
        Err(Error::new(Code::Incompatible, clash))
    }
}
