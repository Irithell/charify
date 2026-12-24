//! The single table of parameters. Validation, `charify config`, `charify methods`, and the manual all come from it.

use crate::{Code, Error, Result, find};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Describes the value that a parameter takes.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(untagged)]
pub enum Kind {
    /// A number in a range.
    Number {
        /// Value when nothing is set.
        default: f64,
        /// Smallest value.
        min: f64,
        /// Largest value.
        max: f64,
    },
    /// A whole number in a range.
    Whole {
        /// Value when nothing is set.
        default: u32,
        /// Smallest value.
        min: u32,
        /// Largest value.
        max: u32,
    },
    /// One of a few whole numbers.
    OneOf {
        /// Value when nothing is set.
        default: u32,
        /// Every accepted value.
        values: &'static [u32],
    },
    /// Yes or no.
    Switch {
        /// Value when nothing is set.
        default: bool,
    },
    /// From 2 to 256 different characters, each one column wide.
    Letters {
        /// Value when nothing is set.
        default: &'static str,
    },
}

/// Describes a parameter of a method or of a preparation step.
#[derive(Debug, Serialize)]
pub struct Param {
    /// Name used in `params` and `--set`.
    pub name: &'static str,
    /// Short description, for people.
    pub about: &'static str,
    /// What it accepts.
    #[serde(flatten)]
    pub kind: Kind,
}

const fn num(name: &'static str, default: f64, min: f64, max: f64, about: &'static str) -> Param {
    let kind = Kind::Number { default, min, max };
    Param { name, about, kind }
}

const fn whole(name: &'static str, default: u32, min: u32, max: u32, about: &'static str) -> Param {
    let kind = Kind::Whole { default, min, max };
    Param { name, about, kind }
}

const fn one_of(
    name: &'static str,
    default: u32,
    values: &'static [u32],
    about: &'static str,
) -> Param {
    let kind = Kind::OneOf { default, values };
    Param { name, about, kind }
}

const fn letters(default: &'static str) -> Param {
    Param {
        name: "letters",
        about: "Characters to draw with; ramps go from the emptiest to the fullest",
        kind: Kind::Letters { default },
    }
}

const STRENGTH: Param = num(
    "strength",
    1.0,
    0.0,
    1.0,
    "Share of the error that is spread",
);
const fn serpentine(default: bool) -> Param {
    Param {
        name: "serpentine",
        about: "Go back and forth instead of always left to right",
        kind: Kind::Switch { default },
    }
}
const OFFSET: Param = num("offset", 0.0, -0.2, 0.2, "Added to the automatic cut");
const REGIONS: Param = whole("regions", 9, 2, 50, "Windows that fit in the width");
const SPREAD: Param = num("spread", 1.0, 0.0, 1.0, "Strength of the pattern");
const RATIO: Param = num(
    "ratio",
    1.6,
    1.1,
    5.0,
    "Outer blur divided by the inner one",
);
const ROOM: &str = "How much darker than the fullest letter the drawing may ask for";

macro_rules! ascii {
    () => {
        " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~"
    };
}
macro_rules! boxes {
    () => {
        "─│┌┐└┘├┤┬┴┼═║╱╲╳"
    };
}
macro_rules! katakana {
    () => {
        "ｦｧｨｩｪｫｬｭｮｯｰｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾛﾜﾝ"
    };
}
pub const ASCII: &str = ascii!();
/// Everything that `glyphs.bin` measures at 4×8, in its order.
pub const WIDE: &str = concat!(ascii!(), boxes!(), katakana!());
const SHORT_RAMP: &str = " .:-=+*#%@";
const LONG_RAMP: &str = " .'`^\",:;Il!i><~+_-?][}{1)(|\\/tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$";

/// Parameters by name of method or preparation step. A name may be in more than one line.
static TABLE: &[(&[&str], &[Param])] = &[
    (
        &[
            "atkinson",
            "atkinson-outline",
            "quadrants",
            "half-block",
            "sextants",
            "octants",
            "sextants-separated",
            "ramp-diffused",
        ],
        &[STRENGTH, serpentine(false)],
    ),
    (
        &[
            "floyd-steinberg",
            "jarvis",
            "stucki",
            "burkes",
            "sierra",
            "sierra-two",
            "sierra-lite",
            "ostromoukhov",
            "zhou-fang",
        ],
        &[STRENGTH, serpentine(true)],
    ),
    (
        &["zhou-fang"],
        &[
            num("noise", 1.0, 0.0, 2.0, "Randomness, to break patterns"),
            whole("seed", 3, 0, 1_000_000, "Start of the random numbers"),
        ],
    ),
    (
        &["otsu", "otsu-levels", "kittler", "quadrants-otsu"],
        &[OFFSET],
    ),
    (
        &["sauvola"],
        &[
            REGIONS,
            num("k", 0.25, 0.0, 1.0, "Weight of the local deviation"),
            num("bias", 0.08, -0.3, 0.3, "Added to every cut"),
        ],
    ),
    (
        &["niblack"],
        &[
            REGIONS,
            num("k", 0.2, 0.0, 1.0, "Weight of the local deviation"),
        ],
    ),
    (
        &["wolf"],
        &[
            REGIONS,
            num("k", 0.3, 0.0, 1.0, "Weight of the local deviation"),
        ],
    ),
    (
        &["bradley"],
        &[
            whole("regions", 12, 2, 50, "Windows that fit in the width"),
            num(
                "ratio",
                0.92,
                0.5,
                1.2,
                "Share of the local mean needed to light a dot",
            ),
        ],
    ),
    (
        &[
            "bayer",
            "clustered",
            "gradient-noise",
            "blue-noise",
            "blue-noise-time",
            "motion",
        ],
        &[SPREAD],
    ),
    (
        &["bayer"],
        &[one_of(
            "size",
            4,
            &[2, 4, 8],
            "Side of the pattern, in dots",
        )],
    ),
    (
        &["blue-noise"],
        &[one_of(
            "size",
            32,
            &[16, 32, 64],
            "Side of the pattern, in dots",
        )],
    ),
    (
        &["blue-noise-time"],
        &[whole(
            "layers",
            8,
            2,
            16,
            "Frames before the pattern repeats",
        )],
    ),
    (
        &["riemersma"],
        &[
            whole("memory", 16, 2, 64, "Dots that share an error"),
            num(
                "decay",
                16.0,
                1.0,
                256.0,
                "How much the newest error weighs over the oldest",
            ),
        ],
    ),
    (&["dot-diffusion"], &[STRENGTH]),
    (
        &["contrast-aware"],
        &[
            whole("radius", 3, 1, 6, "Reach of the error, in dots"),
            num(
                "noise",
                0.12,
                0.0,
                1.0,
                "Randomness in the order of the dots",
            ),
        ],
    ),
    (
        &["structure-aware"],
        &[
            num("detail", 1.2, 0.0, 4.0, "Sharpness of small details"),
            num(
                "pull",
                1.5,
                0.0,
                5.0,
                "How much the error follows the edges",
            ),
        ],
    ),
    (
        &["edge-modulated"],
        &[num(
            "amount",
            2.0,
            0.0,
            5.0,
            "How much the cut follows the image",
        )],
    ),
    (
        &["atkinson-outline"],
        &[
            num("darkness", 0.75, 0.0, 1.0, "Strength of the outline"),
            num(
                "start",
                0.35,
                0.0,
                1.0,
                "Edge size where the outline begins",
            ),
        ],
    ),
    (
        &["hysteresis"],
        &[num(
            "margin",
            0.07,
            0.0,
            0.5,
            "Change needed to switch a dot",
        )],
    ),
    (
        &["atkinson-memory"],
        &[
            STRENGTH,
            num("weight", 0.3, 0.0, 1.0, "Pull towards the previous frame"),
            num(
                "sensitivity",
                12.0,
                0.0,
                50.0,
                "How fast a change frees the dot",
            ),
        ],
    ),
    (
        &["motion"],
        &[
            one_of(
                "block",
                8,
                &[4, 8, 16],
                "Side of each moving block, in dots",
            ),
            whole("search", 4, 0, 16, "Farthest move looked for, in dots"),
            num("hold", 0.3, 0.0, 5.0, "Gain needed to move a block"),
        ],
    ),
    (
        &["xdog", "hatching"],
        &[
            num(
                "strength",
                9.0,
                0.0,
                50.0,
                "Weight of the edges over the tones",
            ),
            num("hardness", 7.0, 1.0, 50.0, "How abrupt the line is"),
            RATIO,
            num(
                "ink",
                0.45,
                0.05,
                0.95,
                "Ink needed to light a dot; lower gives thicker lines",
            ),
        ],
    ),
    (
        &["dog"],
        &[
            RATIO,
            num(
                "sensitivity",
                0.8,
                0.1,
                3.0,
                "Cut of the line; lower gives more lines",
            ),
        ],
    ),
    (
        &["morphological"],
        &[num(
            "smooth",
            0.6,
            0.3,
            5.0,
            "Blur before looking for the outline",
        )],
    ),
    (
        &["regions"],
        &[
            whole("colors", 6, 2, 32, "Groups of colors"),
            num("gap", 0.02, 0.0, 0.2, "Difference needed to draw a border"),
        ],
    ),
    (
        &["hatching"],
        &[
            num(
                "light",
                0.42,
                0.0,
                1.0,
                "Darkness where the first lines begin",
            ),
            num(
                "dark",
                0.62,
                0.0,
                1.0,
                "Darkness where the crossed lines begin",
            ),
            whole("spacing", 4, 2, 12, "Dots between lines"),
        ],
    ),
    (
        &["ramp", "ramp-edges", "ramp-diffused"],
        &[letters(SHORT_RAMP)],
    ),
    (
        &["ramp-edges"],
        &[whole(
            "votes",
            7,
            1,
            32,
            "Edge points needed to draw a line, out of 32",
        )],
    ),
    (&["ramp-long"], &[letters(LONG_RAMP)]),
    (&["shades"], &[letters(" ░▒▓█")]),
    (
        &["ramp-measured", "shape", "vectors", "ssim", "aiss"],
        &[letters(ASCII)],
    ),
    (&["shape-wide"], &[letters(WIDE)]),
    (
        &["shape", "shape-wide"],
        &[
            num(
                "tone",
                60.0,
                0.0,
                500.0,
                "Weight of the brightness over the shape",
            ),
            num("room", 1.7, 1.0, 3.0, ROOM),
        ],
    ),
    (
        &["vectors"],
        &[
            num("contrast", 1.6, 1.0, 4.0, "Contrast inside the cell"),
            num("edge", 1.8, 1.0, 4.0, "Contrast with the neighbor cells"),
        ],
    ),
    (
        &["ssim"],
        &[
            // cubed because plain areas have no structure and would turn into bars
            num(
                "tone",
                3.0,
                0.0,
                6.0,
                "Weight of the brightness over the structure",
            ),
            num("room", 1.3, 1.0, 3.0, ROOM),
        ],
    ),
    (
        &["aiss"],
        &[
            num("high", 1.1, 0.1, 3.0, "Cut of a strong line"),
            num(
                "low",
                0.45,
                0.0,
                1.0,
                "Cut of a weak line, as a share of the strong one",
            ),
        ],
    ),
    (
        &["deepaa"],
        &[
            num(
                "line",
                1.8,
                0.3,
                5.0,
                "Thickness of the lines that the network sees",
            ),
            RATIO,
            num(
                "cut",
                0.9,
                0.1,
                3.0,
                "Cut of those lines; lower gives more lines",
            ),
        ],
    ),
    (
        &["teed"],
        &[
            whole(
                "size",
                352,
                64,
                1024,
                "Longest side of the image that the network sees, in pixels",
            ),
            num(
                "floor",
                0.3,
                0.0,
                0.9,
                "Share of the points that counts as no outline",
            ),
            num(
                "high",
                0.97,
                0.5,
                1.0,
                "Share of the points below a full outline",
            ),
        ],
    ),
    (
        &["subject"],
        &[
            whole(
                "size",
                0,
                0,
                1024,
                "Side in pixels of the image that the network looks at, slower and finer as it grows; 0 is 320 in a still image and 160 in an animation, and the smallest is 32",
            ),
            num(
                "low",
                0.2,
                0.0,
                1.0,
                "Certainty below which a point is background",
            ),
            num(
                "high",
                0.8,
                0.0,
                1.0,
                "Certainty above which a point is subject",
            ),
        ],
    ),
    (
        &["palette"],
        &[whole("colors", 8, 2, 64, "Colors in the drawing")],
    ),
    (
        &["direct-search"],
        &[whole("rounds", 12, 1, 100, "Passes over the drawing")],
    ),
    (
        &["structure-search"],
        &[
            whole("tries", 12, 1, 50, "Trades tried per dot"),
            num(
                "weight",
                0.12,
                0.0,
                1.0,
                "Weight of the structure over the tone",
            ),
            num(
                "heat",
                0.02,
                0.0,
                1.0,
                "Chance of accepting a worse trade at the start",
            ),
            whole("seed", 5, 0, 1_000_000, "Start of the random numbers"),
        ],
    ),
    (
        &["crop"],
        &[
            // measured: 60 keeps light pictures whole and still finds the border of a compressed one
            whole(
                "tolerance",
                60,
                0,
                1020,
                "Difference from the corners, added over the channels",
            ),
            num(
                "dirt",
                0.005,
                0.0,
                0.2,
                "Share of loose points ignored in a row or column",
            ),
            num(
                "gap",
                0.015,
                0.0,
                0.5,
                "Border kept, as a share of the longest side",
            ),
        ],
    ),
    (
        &["levels"],
        &[
            num(
                "low",
                0.01,
                0.0,
                1.0,
                "Share of the points that turns black",
            ),
            num("high", 0.99, 0.0, 1.0, "Share of the points below white"),
        ],
    ),
    (
        &["stats"],
        &[
            whole("regions", 7, 1, 50, "Windows that fit in the width"),
            num("target", 0.22, 0.0, 1.0, "Contrast that every region gets"),
        ],
    ),
    (
        &["clahe"],
        &[
            whole("tiles", 4, 1, 16, "Tiles on each side"),
            num("limit", 2.5, 1.0, 20.0, "Largest gain of a tile"),
        ],
    ),
    (
        &["sharpen"],
        &[num(
            "radius",
            0.28,
            0.05,
            2.0,
            "Reach, as a share of the cell height",
        )],
    ),
    (
        &["bilateral"],
        &[
            whole("radius", 5, 1, 15, "Reach, in pixels"),
            num(
                "space",
                18.0,
                1.0,
                200.0,
                "How slowly the weight falls with distance",
            ),
            num(
                "tone",
                0.03,
                0.001,
                1.0,
                "Color difference that still mixes",
            ),
        ],
    ),
    (
        &["guided"],
        &[
            whole("radius", 6, 1, 30, "Reach, in pixels"),
            num("epsilon", 0.012, 0.0001, 1.0, "Texture that is removed"),
        ],
    ),
    (
        &["kuwahara"],
        &[whole("radius", 2, 1, 10, "Side of each patch, in pixels")],
    ),
    (
        &["l0"],
        &[num("lambda", 0.015, 0.0001, 0.5, "Edges that are removed")],
    ),
    (
        &["bilateral", "guided", "kuwahara"],
        &[whole(
            "size",
            320,
            50,
            1600,
            "Longest side while the filter works, in pixels",
        )],
    ),
    (
        &["l0"],
        &[whole(
            "size",
            200,
            50,
            1600,
            "Longest side while the filter works, in pixels",
        )],
    ),
    (
        &["work"],
        // 400 columns get 4 pixels each, and a 40 megapixel photo needs less memory
        &[whole(
            "size",
            1600,
            200,
            8000,
            "Longest side of the image while it is drawn, in pixels",
        )],
    ),
];

/// Names of the preparation steps that have parameters, with what they do.
pub const STEPS: &[(&str, &str)] = &[
    ("crop", "Removal of the plain border (--crop margins)"),
    (
        "subject",
        "Removal of what is around the subject (--crop subject)",
    ),
    ("levels", "Stretch from black to white (--levels true)"),
    ("stats", "Local contrast by deviation (--local-mode stats)"),
    ("clahe", "Local contrast by histogram (--local-mode clahe)"),
    ("sharpen", "Sharpness (--sharp)"),
    ("bilateral", "Bilateral filter (--simplify bilateral)"),
    ("guided", "Guided filter (--simplify guided)"),
    ("kuwahara", "Kuwahara filter (--simplify kuwahara)"),
    ("l0", "L0 smoothing (--simplify l0)"),
    ("work", "Size of the image while it is drawn"),
];

/// Returns the parameters of a method or preparation step, by its name.
pub fn params_of(name: &str) -> Vec<&'static Param> {
    let lines = TABLE.iter().filter(|line| line.0.contains(&name));
    lines.flat_map(|line| line.1).collect()
}

/// Returns the names that accept parameters: methods in catalog order, then preparation steps.
pub fn configurable() -> Vec<&'static str> {
    let methods = crate::methods().iter().map(|m| m.name);
    let all = methods.chain(STEPS.iter().map(|s| s.0));
    all.filter(|name| !params_of(name).is_empty()).collect()
}

/// Holds the parameters that were changed, by method or step and by name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Params(BTreeMap<String, Map<String, Value>>);

fn invalid(message: String) -> Error {
    Error::new(Code::InvalidConfig, message)
}

impl Params {
    /// Returns every parameter with its default.
    pub fn defaults() -> Self {
        let group = |name: &&str| {
            let values = params_of(name).into_iter().map(|p| {
                let default = match p.kind {
                    Kind::Number { default, .. } => default.into(),
                    Kind::Whole { default, .. } | Kind::OneOf { default, .. } => default.into(),
                    Kind::Switch { default } => default.into(),
                    Kind::Letters { default } => default.into(),
                };
                (p.name.to_string(), default)
            });
            (name.to_string(), values.collect())
        };
        Self(configurable().iter().map(group).collect())
    }

    /// Changes a parameter. The value is checked when a [`Converter`](crate::Converter) is created.
    pub fn set(&mut self, group: &str, name: &str, value: impl Into<Value>) {
        let group = self.0.entry(group.into()).or_default();
        group.insert(name.into(), value.into());
    }

    /// Reads `name.parameter=value`, as in `--set`, and changes that parameter.
    pub fn set_text(&mut self, text: &str) -> Result<()> {
        let parts = text
            .split_once('=')
            .and_then(|(path, value)| Some((path.split_once('.')?, value)));
        let Some(((group, name), value)) = parts else {
            let message =
                format!("--set needs name.parameter=value, as in xdog.strength=12; got \"{text}\"");
            return Err(invalid(message));
        };
        let kind = lookup(group, name)?.kind;
        let value: Value = match kind {
            Kind::Letters { .. } => value.into(),
            _ => serde_json::from_str(value).unwrap_or_else(|_| value.into()),
        };
        self.set(group, name, value);
        Ok(())
    }

    /// Puts the parameters of `other` over these.
    pub fn extend(&mut self, other: Self) {
        for (group, values) in other.0 {
            self.0.entry(group).or_default().extend(values);
        }
    }

    /// Returns the names of the methods and steps that were changed.
    pub fn groups(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    pub(crate) fn check(&self) -> Result<()> {
        for (group, values) in &self.0 {
            if values.is_empty() {
                known_group(group)?;
            }
            for (name, value) in values {
                let kind = lookup(group, name)?.kind;
                if let Some(want) = problem(kind, value) {
                    let got = value.to_string();
                    return Err(invalid(format!(
                        "params.{group}.{name} must be {want}; got {got}"
                    )));
                }
            }
        }
        if let size @ 1..32 = self.whole("subject", "size") {
            let message = "params.subject.size must be 0 or from 32 to 1024";
            return Err(invalid(format!("{message}; got {size}")));
        }
        for group in ["levels", "subject"] {
            if self.num(group, "low") >= self.num(group, "high") {
                return Err(invalid(format!(
                    "params.{group}.low must be less than params.{group}.high"
                )));
            }
        }
        Ok(())
    }

    fn get(&self, group: &str, name: &str) -> (Kind, Option<&Value>) {
        let given = self.0.get(group).and_then(|g| g.get(name));
        let param = params_of(group).into_iter().find(|p| p.name == name);
        (
            param
                .expect("the code only reads parameters of the table")
                .kind,
            given,
        )
    }

    pub(crate) fn num(&self, group: &str, name: &str) -> f64 {
        match self.get(group, name) {
            (_, Some(v)) if v.is_number() => v.as_f64().unwrap_or_default(),
            (Kind::Number { default, .. }, _) => default,
            (Kind::Whole { default, .. } | Kind::OneOf { default, .. }, _) => default.into(),
            _ => unreachable!("{group}.{name} is not a number"),
        }
    }

    pub(crate) fn whole(&self, group: &str, name: &str) -> usize {
        self.num(group, name) as usize
    }

    pub(crate) fn switch(&self, group: &str, name: &str) -> bool {
        match self.get(group, name) {
            (_, Some(Value::Bool(v))) => *v,
            (Kind::Switch { default }, _) => default,
            _ => unreachable!("{group}.{name} is not a switch"),
        }
    }

    pub(crate) fn letters(&self, group: &str) -> Vec<char> {
        match self.get(group, "letters") {
            (_, Some(Value::String(v))) => v.chars().collect(),
            (Kind::Letters { default }, _) => default.chars().collect(),
            _ => unreachable!("{group}.letters is not a text"),
        }
    }
}

/// Returns what is accepted, when `value` is not.
fn problem(kind: Kind, value: &Value) -> Option<String> {
    match kind {
        Kind::Number { min, max, .. } => {
            let good = value.as_f64().is_some_and(|v| (min..=max).contains(&v));
            (!good).then(|| format!("from {min} to {max}"))
        }
        Kind::Whole { min, max, .. } => {
            let good = value
                .as_u64()
                .is_some_and(|v| (min.into()..=max.into()).contains(&v));
            (!good).then(|| format!("a whole number from {min} to {max}"))
        }
        Kind::OneOf { values, .. } => {
            let good = value
                .as_u64()
                .is_some_and(|v| values.iter().any(|&w| u64::from(w) == v));
            let list: Vec<_> = values.iter().map(u32::to_string).collect();
            (!good).then(|| format!("one of {}", list.join(", ")))
        }
        Kind::Switch { .. } => (!value.is_boolean()).then(|| "true or false".into()),
        Kind::Letters { .. } => {
            let good = value.as_str().is_some_and(|s| {
                let mut seen: Vec<char> = s.chars().collect();
                let n = seen.len();
                seen.sort_unstable();
                seen.dedup();
                (2..=256).contains(&n) && seen.len() == n && seen.iter().all(|&c| is_narrow(c))
            });
            (!good).then(|| "a text of 2 to 256 different characters, each one column wide".into())
        }
    }
}

/// Returns whether a character takes one column. The ranges are the wide and the invisible ones of Unicode.
pub(crate) fn is_narrow(c: char) -> bool {
    let wide = matches!(c as u32, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF
        | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1FAFF | 0x20000..=0x3FFFD);
    let hidden = matches!(c as u32, 0x300..=0x36F | 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x206F
        | 0xFE00..=0xFE0F | 0xFEFF | 0xE0000..=0xE01EF);
    !c.is_control() && !wide && !hidden
}

fn known_group(group: &str) -> Result<()> {
    if !params_of(group).is_empty() {
        return Ok(());
    }
    if let Ok(method) = find(group) {
        return Err(invalid(match method.name == group {
            true => format!("{group} has no parameters"),
            false => format!(
                "params uses names; write \"{}\" instead of \"{group}\"",
                method.name
            ),
        }));
    }
    let hint = hint(group, configurable());
    Err(invalid(format!("params has no \"{group}\"{hint}")))
}

fn lookup(group: &str, name: &str) -> Result<&'static Param> {
    known_group(group)?;
    let all = params_of(group);
    let names = all.iter().map(|p| p.name).collect();
    let found = all.into_iter().find(|p| p.name == name);
    found.ok_or_else(|| {
        invalid(format!(
            "params.{group} has no \"{name}\"{}",
            hint(name, names)
        ))
    })
}

/// Returns `; did you mean "…"?` with the closest name, or nothing when none is close.
pub fn hint(name: &str, names: Vec<&str>) -> String {
    let name = name.to_lowercase();
    let near = names.into_iter().map(|n| (distance(&name, n), n)).min();
    match near {
        Some((d, near)) if d <= 1 + near.len() / 4 => format!("; did you mean \"{near}\"?"),
        _ => String::new(),
    }
}

/// Returns how many letters must change to turn one word into the other.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let best = (corner + (x != *y) as usize)
                .min(row[j] + 1)
                .min(row[j + 1] + 1);
            corner = std::mem::replace(&mut row[j + 1], best);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_consistent() {
        for (names, _) in TABLE {
            for name in *names {
                let known =
                    STEPS.iter().any(|s| s.0 == *name) || find(name).is_ok_and(|m| m.name == *name);
                assert!(known, "{name}");
            }
        }
        for group in configurable() {
            let mut names: Vec<_> = params_of(group).iter().map(|p| p.name).collect();
            let n = names.len();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), n, "{group}");
        }
        Params::defaults().check().unwrap();
    }

    #[test]
    fn errors_tell_the_field_and_what_it_accepts() {
        let said = |text: &str| {
            let mut p = Params::default();
            p.set_text(text)
                .and_then(|()| p.check())
                .unwrap_err()
                .message
        };
        assert_eq!(
            said("xdog.strength=80"),
            "params.xdog.strength must be from 0 to 50; got 80"
        );
        assert_eq!(
            said("xdog.strenght=8"),
            "params.xdog has no \"strenght\"; did you mean \"strength\"?"
        );
        assert_eq!(
            said("xdgo.ink=1"),
            "params has no \"xdgo\"; did you mean \"xdog\"?"
        );
        assert_eq!(
            said("CO01.ink=1"),
            "params uses names; write \"xdog\" instead of \"CO01\""
        );
        assert_eq!(
            said("bayer.size=5"),
            "params.bayer.size must be one of 2, 4, 8; got 5"
        );
        assert_eq!(said("threshold.a=5"), "threshold has no parameters");
        assert!(said("ramp.letters=aa").contains("different characters"));
        assert!(said("ramp.letters=a漢").contains("one column"));
        assert!(said("levels.low=0.995").contains("less than"));
        assert!(said("atkinson.serpentine=2").ends_with("must be true or false; got 2"));
    }
}
