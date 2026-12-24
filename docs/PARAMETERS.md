<h1 align="center">Parameters</h1>

<p align="center">
  <a href="../README.md"><img src="https://img.shields.io/badge/README-1e1e2e?style=flat-square&logo=github&logoColor=cdd6f4" alt="README" /></a>
  <a href="ARCHITECTURE.md"><img src="https://img.shields.io/badge/Architecture-1e1e2e?style=flat-square&logo=readthedocs&logoColor=89b4fa" alt="Architecture" /></a>
  <a href="OUTPUT.md"><img src="https://img.shields.io/badge/JSON_Output-1e1e2e?style=flat-square&logo=readthedocs&logoColor=fab387" alt="JSON Output" /></a>
  <a href="ERROR_CODES.md"><img src="https://img.shields.io/badge/Error_Codes-1e1e2e?style=flat-square&logo=readthedocs&logoColor=f38ba8" alt="Error Codes" /></a>
  <a href="PARAMETERS.md"><img src="https://img.shields.io/badge/Parameters-a6e3a1?style=flat-square&logo=readthedocs&logoColor=181825" alt="Parameters" /></a>
  <a href="FONTS.md"><img src="https://img.shields.io/badge/Fonts-1e1e2e?style=flat-square&logo=readthedocs&logoColor=cba6f7" alt="Fonts" /></a>
</p>

---

## Table of Contents

<div align="center">

[![Methods](https://img.shields.io/badge/Methods-1e1e2e?style=for-the-badge&labelColor=89b4fa&color=181825)](#methods)
[![Preparation](https://img.shields.io/badge/Preparation-1e1e2e?style=for-the-badge&labelColor=b4befe&color=181825)](#preparation)

</div>

---

What each method and preparation step lets you change, besides the [drawing options](../README.md#drawing-options). The
defaults are the drawing you get without configuration. `charify methods <name>` prints the same in JSON.

```bash
charify convert --algo xdog --set xdog.strength=12 --set xdog.ink=0.3 ./photo.png
charify convert --config '{"algo":"xdog","params":{"xdog":{"strength":12,"ink":0.3}}}' ./photo.png
```

## Methods

| Parameter | Default | Accepts | Effect |
| :--- | :--- | :--- | :--- |
| `otsu.offset` | 0 | -0.2 to 0.2 | Added to the automatic cut |
| `sauvola.regions` | 9 | whole, 2 to 50 | Windows that fit in the width |
| `sauvola.k` | 0.25 | 0 to 1 | Weight of the local deviation |
| `sauvola.bias` | 0.08 | -0.3 to 0.3 | Added to every cut |
| `niblack.regions` | 9 | whole, 2 to 50 | Windows that fit in the width |
| `niblack.k` | 0.2 | 0 to 1 | Weight of the local deviation |
| `wolf.regions` | 9 | whole, 2 to 50 | Windows that fit in the width |
| `wolf.k` | 0.3 | 0 to 1 | Weight of the local deviation |
| `bradley.regions` | 12 | whole, 2 to 50 | Windows that fit in the width |
| `bradley.ratio` | 0.92 | 0.5 to 1.2 | Share of the local mean needed to light a dot |
| `otsu-levels.offset` | 0 | -0.2 to 0.2 | Added to the automatic cut |
| `kittler.offset` | 0 | -0.2 to 0.2 | Added to the automatic cut |
| `floyd-steinberg.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `floyd-steinberg.serpentine` | true | `true`, `false` | Go back and forth instead of always left to right |
| `atkinson.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `atkinson.serpentine` | false | `true`, `false` | Go back and forth instead of always left to right |
| `jarvis.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `jarvis.serpentine` | true | `true`, `false` | Go back and forth instead of always left to right |
| `stucki.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `stucki.serpentine` | true | `true`, `false` | Go back and forth instead of always left to right |
| `burkes.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `burkes.serpentine` | true | `true`, `false` | Go back and forth instead of always left to right |
| `sierra.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `sierra.serpentine` | true | `true`, `false` | Go back and forth instead of always left to right |
| `sierra-two.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `sierra-two.serpentine` | true | `true`, `false` | Go back and forth instead of always left to right |
| `sierra-lite.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `sierra-lite.serpentine` | true | `true`, `false` | Go back and forth instead of always left to right |
| `ostromoukhov.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `ostromoukhov.serpentine` | true | `true`, `false` | Go back and forth instead of always left to right |
| `zhou-fang.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `zhou-fang.serpentine` | true | `true`, `false` | Go back and forth instead of always left to right |
| `zhou-fang.noise` | 1 | 0 to 2 | Randomness, to break patterns |
| `zhou-fang.seed` | 3 | whole, 0 to 1000000 | Start of the random numbers |
| `bayer.spread` | 1 | 0 to 1 | Strength of the pattern |
| `bayer.size` | 4 | 2, 4, 8 | Side of the pattern, in dots |
| `gradient-noise.spread` | 1 | 0 to 1 | Strength of the pattern |
| `blue-noise.spread` | 1 | 0 to 1 | Strength of the pattern |
| `blue-noise.size` | 32 | 16, 32, 64 | Side of the pattern, in dots |
| `clustered.spread` | 1 | 0 to 1 | Strength of the pattern |
| `riemersma.memory` | 16 | whole, 2 to 64 | Dots that share an error |
| `riemersma.decay` | 16 | 1 to 256 | How much the newest error weighs over the oldest |
| `dot-diffusion.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `contrast-aware.radius` | 3 | whole, 1 to 6 | Reach of the error, in dots |
| `contrast-aware.noise` | 0.12 | 0 to 1 | Randomness in the order of the dots |
| `structure-aware.detail` | 1.2 | 0 to 4 | Sharpness of small details |
| `structure-aware.pull` | 1.5 | 0 to 5 | How much the error follows the edges |
| `edge-modulated.amount` | 2 | 0 to 5 | How much the cut follows the image |
| `atkinson-outline.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `atkinson-outline.serpentine` | false | `true`, `false` | Go back and forth instead of always left to right |
| `atkinson-outline.darkness` | 0.75 | 0 to 1 | Strength of the outline |
| `atkinson-outline.start` | 0.35 | 0 to 1 | Edge size where the outline begins |
| `xdog.strength` | 9 | 0 to 50 | Weight of the edges over the tones |
| `xdog.hardness` | 7 | 1 to 50 | How abrupt the line is |
| `xdog.ratio` | 1.6 | 1.1 to 5 | Outer blur divided by the inner one |
| `xdog.ink` | 0.45 | 0.05 to 0.95 | Ink needed to light a dot; lower gives thicker lines |
| `dog.ratio` | 1.6 | 1.1 to 5 | Outer blur divided by the inner one |
| `dog.sensitivity` | 0.8 | 0.1 to 3 | Cut of the line; lower gives more lines |
| `morphological.smooth` | 0.6 | 0.3 to 5 | Blur before looking for the outline |
| `regions.colors` | 6 | whole, 2 to 32 | Groups of colors |
| `regions.gap` | 0.02 | 0 to 0.2 | Difference needed to draw a border |
| `hatching.strength` | 9 | 0 to 50 | Weight of the edges over the tones |
| `hatching.hardness` | 7 | 1 to 50 | How abrupt the line is |
| `hatching.ratio` | 1.6 | 1.1 to 5 | Outer blur divided by the inner one |
| `hatching.ink` | 0.45 | 0.05 to 0.95 | Ink needed to light a dot; lower gives thicker lines |
| `hatching.light` | 0.42 | 0 to 1 | Darkness where the first lines begin |
| `hatching.dark` | 0.62 | 0 to 1 | Darkness where the crossed lines begin |
| `hatching.spacing` | 4 | whole, 2 to 12 | Dots between lines |
| `ramp.letters` | ` .:-=+*#%@` | 2 to 256 different characters, one column wide | Characters to draw with; ramps go from the emptiest to the fullest |
| `ramp-long.letters` | ``  .'`^",:;Il!i><~+_-?][}{1)(\|\/tfjrxnuvczXYUJCLQ0OZmwqpdbkhao*#MW&8%B@$ `` | 2 to 256 different characters, one column wide | Characters to draw with; ramps go from the emptiest to the fullest |
| `shape.letters` | ``  !"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\]^_`abcdefghijklmnopqrstuvwxyz{\|}~ `` | 2 to 256 different characters, one column wide | Characters to draw with; ramps go from the emptiest to the fullest |
| `shape.tone` | 60 | 0 to 500 | Weight of the brightness over the shape |
| `shape.room` | 1.7 | 1 to 3 | How much darker than the fullest letter the drawing may ask for |
| `ramp-edges.letters` | ` .:-=+*#%@` | 2 to 256 different characters, one column wide | Characters to draw with; ramps go from the emptiest to the fullest |
| `ramp-edges.votes` | 7 | whole, 1 to 32 | Edge points needed to draw a line, out of 32 |
| `ramp-measured.letters` | ``  !"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\]^_`abcdefghijklmnopqrstuvwxyz{\|}~ `` | 2 to 256 different characters, one column wide | Characters to draw with; ramps go from the emptiest to the fullest |
| `vectors.letters` | ``  !"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\]^_`abcdefghijklmnopqrstuvwxyz{\|}~ `` | 2 to 256 different characters, one column wide | Characters to draw with; ramps go from the emptiest to the fullest |
| `vectors.contrast` | 1.6 | 1 to 4 | Contrast inside the cell |
| `vectors.edge` | 1.8 | 1 to 4 | Contrast with the neighbor cells |
| `ssim.letters` | ``  !"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\]^_`abcdefghijklmnopqrstuvwxyz{\|}~ `` | 2 to 256 different characters, one column wide | Characters to draw with; ramps go from the emptiest to the fullest |
| `ssim.tone` | 3 | 0 to 6 | Weight of the brightness over the structure |
| `ssim.room` | 1.3 | 1 to 3 | How much darker than the fullest letter the drawing may ask for |
| `aiss.letters` | ``  !"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\]^_`abcdefghijklmnopqrstuvwxyz{\|}~ `` | 2 to 256 different characters, one column wide | Characters to draw with; ramps go from the emptiest to the fullest |
| `aiss.high` | 1.1 | 0.1 to 3 | Cut of a strong line |
| `aiss.low` | 0.45 | 0 to 1 | Cut of a weak line, as a share of the strong one |
| `ramp-diffused.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `ramp-diffused.serpentine` | false | `true`, `false` | Go back and forth instead of always left to right |
| `ramp-diffused.letters` | ` .:-=+*#%@` | 2 to 256 different characters, one column wide | Characters to draw with; ramps go from the emptiest to the fullest |
| `shape-wide.letters` | ``  !"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\]^_`abcdefghijklmnopqrstuvwxyz{\|}~─│┌┐└┘├┤┬┴┼═║╱╲╳ｦｧｨｩｪｫｬｭｮｯｰｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾛﾜﾝ `` | 2 to 256 different characters, one column wide | Characters to draw with; ramps go from the emptiest to the fullest |
| `shape-wide.tone` | 60 | 0 to 500 | Weight of the brightness over the shape |
| `shape-wide.room` | 1.7 | 1 to 3 | How much darker than the fullest letter the drawing may ask for |
| `quadrants.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `quadrants.serpentine` | false | `true`, `false` | Go back and forth instead of always left to right |
| `quadrants-otsu.offset` | 0 | -0.2 to 0.2 | Added to the automatic cut |
| `half-block.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `half-block.serpentine` | false | `true`, `false` | Go back and forth instead of always left to right |
| `shades.letters` | ` ░▒▓█` | 2 to 256 different characters, one column wide | Characters to draw with; ramps go from the emptiest to the fullest |
| `sextants.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `sextants.serpentine` | false | `true`, `false` | Go back and forth instead of always left to right |
| `octants.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `octants.serpentine` | false | `true`, `false` | Go back and forth instead of always left to right |
| `sextants-separated.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `sextants-separated.serpentine` | false | `true`, `false` | Go back and forth instead of always left to right |
| `palette.colors` | 8 | whole, 2 to 64 | Colors in the drawing |
| `direct-search.rounds` | 12 | whole, 1 to 100 | Passes over the drawing |
| `structure-search.tries` | 12 | whole, 1 to 50 | Trades tried per dot |
| `structure-search.weight` | 0.12 | 0 to 1 | Weight of the structure over the tone |
| `structure-search.heat` | 0.02 | 0 to 1 | Chance of accepting a worse trade at the start |
| `structure-search.seed` | 5 | whole, 0 to 1000000 | Start of the random numbers |
| `deepaa.line` | 1.8 | 0.3 to 5 | Thickness of the lines that the network sees |
| `deepaa.ratio` | 1.6 | 1.1 to 5 | Outer blur divided by the inner one |
| `deepaa.cut` | 0.9 | 0.1 to 3 | Cut of those lines; lower gives more lines |
| `teed.size` | 352 | whole, 64 to 1024 | Longest side of the image that the network sees, in pixels |
| `teed.floor` | 0.3 | 0 to 0.9 | Share of the points that counts as no outline |
| `teed.high` | 0.97 | 0.5 to 1 | Share of the points below a full outline |
| `hysteresis.margin` | 0.07 | 0 to 0.5 | Change needed to switch a dot |
| `blue-noise-time.spread` | 1 | 0 to 1 | Strength of the pattern |
| `blue-noise-time.layers` | 8 | whole, 2 to 16 | Frames before the pattern repeats |
| `atkinson-memory.strength` | 1 | 0 to 1 | Share of the error that is spread |
| `atkinson-memory.weight` | 0.3 | 0 to 1 | Pull towards the previous frame |
| `atkinson-memory.sensitivity` | 12 | 0 to 50 | How fast a change frees the dot |
| `motion.spread` | 1 | 0 to 1 | Strength of the pattern |
| `motion.block` | 8 | 4, 8, 16 | Side of each moving block, in dots |
| `motion.search` | 4 | whole, 0 to 16 | Farthest move looked for, in dots |
| `motion.hold` | 0.3 | 0 to 5 | Gain needed to move a block |

Without parameters: `threshold`, `wedges`, `blocks-mixed`, `density`, `half-pixels`, `two-colors`.

## Preparation

| Parameter | Default | Accepts | Effect |
| :--- | :--- | :--- | :--- |
| `crop.tolerance` | 60 | whole, 0 to 1020 | Difference from the corners, added over the channels |
| `crop.dirt` | 0.005 | 0 to 0.2 | Share of loose points ignored in a row or column |
| `crop.gap` | 0.015 | 0 to 0.5 | Border kept, as a share of the longest side |
| `subject.size` | 0 | whole, 0 to 1024 | Side in pixels of the image that the network looks at, slower and finer as it grows; 0 is 320 in a still image and 160 in an animation, and the smallest is 32 |
| `subject.low` | 0.2 | 0 to 1 | Certainty below which a point is background |
| `subject.high` | 0.8 | 0 to 1 | Certainty above which a point is subject |
| `levels.low` | 0.01 | 0 to 1 | Share of the points that turns black |
| `levels.high` | 0.99 | 0 to 1 | Share of the points below white |
| `stats.regions` | 7 | whole, 1 to 50 | Windows that fit in the width |
| `stats.target` | 0.22 | 0 to 1 | Contrast that every region gets |
| `clahe.tiles` | 4 | whole, 1 to 16 | Tiles on each side |
| `clahe.limit` | 2.5 | 1 to 20 | Largest gain of a tile |
| `sharpen.radius` | 0.28 | 0.05 to 2 | Reach, as a share of the cell height |
| `bilateral.radius` | 5 | whole, 1 to 15 | Reach, in pixels |
| `bilateral.space` | 18 | 1 to 200 | How slowly the weight falls with distance |
| `bilateral.tone` | 0.03 | 0.001 to 1 | Color difference that still mixes |
| `bilateral.size` | 320 | whole, 50 to 1600 | Longest side while the filter works, in pixels |
| `guided.radius` | 6 | whole, 1 to 30 | Reach, in pixels |
| `guided.epsilon` | 0.012 | 0.0001 to 1 | Texture that is removed |
| `guided.size` | 320 | whole, 50 to 1600 | Longest side while the filter works, in pixels |
| `kuwahara.radius` | 2 | whole, 1 to 10 | Side of each patch, in pixels |
| `kuwahara.size` | 320 | whole, 50 to 1600 | Longest side while the filter works, in pixels |
| `l0.lambda` | 0.015 | 0.0001 to 0.5 | Edges that are removed |
| `l0.size` | 200 | whole, 50 to 1600 | Longest side while the filter works, in pixels |
| `work.size` | 1600 | whole, 200 to 8000 | Longest side of the image while it is drawn, in pixels |
