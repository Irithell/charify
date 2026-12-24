<h1 align="center">Architecture and Protocol</h1>

<p align="center">
  <a href="../README.md"><img src="https://img.shields.io/badge/README-1e1e2e?style=flat-square&logo=github&logoColor=cdd6f4" alt="README" /></a>
  <a href="ARCHITECTURE.md"><img src="https://img.shields.io/badge/Architecture-89b4fa?style=flat-square&logo=readthedocs&logoColor=181825" alt="Architecture" /></a>
  <a href="OUTPUT.md"><img src="https://img.shields.io/badge/JSON_Output-1e1e2e?style=flat-square&logo=readthedocs&logoColor=fab387" alt="JSON Output" /></a>
  <a href="ERROR_CODES.md"><img src="https://img.shields.io/badge/Error_Codes-1e1e2e?style=flat-square&logo=readthedocs&logoColor=f38ba8" alt="Error Codes" /></a>
  <a href="PARAMETERS.md"><img src="https://img.shields.io/badge/Parameters-1e1e2e?style=flat-square&logo=readthedocs&logoColor=a6e3a1" alt="Parameters" /></a>
  <a href="FONTS.md"><img src="https://img.shields.io/badge/Fonts-1e1e2e?style=flat-square&logo=readthedocs&logoColor=cba6f7" alt="Fonts" /></a>
</p>

---

## Table of Contents

<div align="center">

[![Terms](https://img.shields.io/badge/Terms-1e1e2e?style=for-the-badge&labelColor=cdd6f4&color=181825)](#terms)
[![Module Layout](https://img.shields.io/badge/Module_Layout-1e1e2e?style=for-the-badge&labelColor=89b4fa&color=181825)](#module-layout)
[![Conversion Pipeline](https://img.shields.io/badge/Conversion_Pipeline-1e1e2e?style=for-the-badge&labelColor=b4befe&color=181825)](#conversion-pipeline)
[![Animations](https://img.shields.io/badge/Animations-1e1e2e?style=for-the-badge&labelColor=cba6f7&color=181825)](#animations)
[![Images](https://img.shields.io/badge/Images-1e1e2e?style=for-the-badge&labelColor=a6e3a1&color=181825)](#images)
[![Neural Networks](https://img.shields.io/badge/Neural_Networks-1e1e2e?style=for-the-badge&labelColor=f9e2af&color=181825)](#neural-networks)
[![Worker Protocol](https://img.shields.io/badge/Worker_Protocol-1e1e2e?style=for-the-badge&labelColor=fab387&color=181825)](#worker-protocol-charify-worker)
[![Limits](https://img.shields.io/badge/Limits-1e1e2e?style=for-the-badge&labelColor=f38ba8&color=181825)](#limits)

</div>

---

## Terms

| Term | Meaning |
| :--- | :--- |
| Cell | One character of the drawing. A braille cell has 2×4 dots. |
| Grid | The cells of one frame, with their colors. Every output is written from it. |
| Method | The rule that chooses the characters, such as `atkinson`. Each one also has an ID, such as `DI09`, that is accepted in its place. |
| Parameter | A number or text inside a method, such as `xdog.strength`. All of them have a default. |
| Mosaic | A method that keeps the image in the colors of the cells. It has no text version. |
| Frame | One image of an animation. A still image has a single frame. |
| Background | What the drawing will appear on. Dark by default; the wrong choice gives a negative. |

## Module Layout

```text
src/main.rs            Command line: flags, subcommand dispatch, and error output
src/answer.rs          The JSON response shared by every command and the worker
src/config.rs          Configuration: JSON, environment variables, flags, and warnings about unused ones
src/convert.rs         charify convert, batches, and the conversion shared with the worker
src/show.rs            charify show
src/preview.rs         charify preview
src/worker.rs          charify worker: reading, concurrency, and shutdown
src/fonts.rs           charify font, the fontconfig rule to export, and what doctor tells about fonts
src/info.rs            Help, version, methods, and doctor
src/completions.rs     Shell completion scripts

src/lib.rs             Grid, Converter, and warnings
src/base64.rs          Base64 of the worker, of images in JSON, and of fonts in HTML
src/error.rs           Error and warning types
src/options.rs         Drawing options, their ranges, and which method uses each one
src/params.rs          The table of parameters: name, default, range, and description
src/font.rs            Letters of the fonts in assets/, as pixels
src/source.rs          Reading: formats, frames, rotation, margins, and limits
src/prep.rs            Reduction, gray, levels, contrast, sharpness, and simplification (PR)
src/filters.rs         Math shared by preparation and methods
src/color.rs           Color of each cell and reduction to 256 and 16 colors
src/methods/mod.rs     The list of methods
src/methods/*.rs       dither (DI, TP), contour (CO), glyphs (GL), blocks (BL), mosaic (CR), optimize (OT)
src/networks/*.rs      The three neural networks: steps (the operations), u2net, teed, and deepaa
src/output/*.rs        text, ansi, html, json, picture (PNG, GIF, WebP), webp (its encoder), replay (reads a saved drawing), and the
                       terminal player
assets/                Hack, the narrow katakana of M PLUS 1p, and the letters of deepaa from Saitamaar, with their licenses;
                       charify-symbols.ttf; and preview.webp, the sample of charify preview
assets/networks/       The neural networks, with their licenses
```

The command and the worker never look at the image: both call the library through `convert.rs`, so the same image with
the same options gives the same grid.

## Conversion Pipeline

```text
file, stdin, or base64
  -> source    type by content, limits, rotation, transparency over the background
  -> crop      the plain border is left out, or a network makes everything but the subject transparent
  -> prep      reduction, gray, levels, local contrast, sharpness, contrast
  -> method    dots or characters for each cell
  -> color     mean of the cell, corrected for how much of it is lit
  -> grid      -> text | ansi | cells | html | png | gif | webp
```

- Sums use 64 bits and maps store 32.
- On a dark background, a cell that is only partly lit looks darker than its color. The light is divided by the lit
  share, up to the strongest channel, so the hue stays. `--raw-color` turns this off.
- The image is reduced to `work.size` pixels on its longest side, 1600 by default, before any work.
- Numbers inside a method come from `src/params.rs`. The validation, `charify config`, `charify methods`, and
  [Parameters](PARAMETERS.md) read the same table.

## Animations

- The file is read twice: first for the margins and the number of frames, then to draw.
- Black, white, and automatic cuts come from the first frame, so the brightness does not flicker.
- A frame that is nearly equal to the last one keeps its drawing.
- The terminal player writes only the cells that changed, skips late frames, and starts again when the window changes
  size.
- Frames shorter than 20 ms are shown for 100 ms, as browsers do.
- `Converter::convert_all` draws several frames at the same time. The first one comes alone, because it decides the levels
  of the others. Then each group of frames is prepared together, compared in order, and drawn together. The methods that
  look at the previous frame (`hysteresis`, `atkinson-memory`, and `motion`) draw in order. The
  number of frames at once does not change a drawing.
- Conversions that run at the same time divide `--concurrency` between their frames, and a group holds up to 40 million
  pixels.
- A [saved drawing](../README.md#saved-drawings) skips the whole pipeline: `replay.rs` turns the JSON back into grids.
- A truncated GIF shows the frames before the cut.

## Images

- The grid is painted pixel by pixel: dots as circles, blocks as shapes with borders on whole pixels, and letters from
  the fonts in `assets/`. Frames are painted and compressed one at a time.
- `src/output/webp.rs` writes WebP without loss, because the library that reads it only shortens equal neighbors.
  Repeated dots and colors are what a drawing is made of. In an animation, only the area that changed is stored.
- The middle of a dot moves up to an eighth of a pixel, and its border has 16 levels, so that equal dots compress well.

## Neural Networks

- A `.net` file has one step per line, such as `conv 0 16 3 2 1 1 1`, an empty line, and the weights. `steps.rs` runs
  the ten kinds of step, so no library is needed.
- The unit tests in `src/networks/mod.rs` compare the answers with the ones of ONNX Runtime, in `testdata.json`. The number
  of cores does not change a result.
- Conversions that run a network at the same time divide the cores. The time limit is checked at each step.
- A frame equal to the previous one keeps its subject. `deepaa` remembers the answers for up to 65,536 pieces of the
  drawing in each conversion: nine in ten pieces of a line animation repeat.
- `subject.size` is the side of the image that U²-Net looks at. Frames are looked at together only while their memory is
  no more than the one of a single image of 320.
- `deepaa` is the only method without cells of the same width: `Grid::lines` has its letters, each with its start and end. A column has 9
  units and a row has 18. Its shape is fixed, so `--cell-height` does not apply.
- The code of the networks is always in the program. The Cargo feature `networks`, on by default, puts the weights in
  too. Without it, `stored.rs` reads them from a folder on the first use, and refuses any file that is not the one of
  this version. A worker finds a file that arrives while it runs.

## Worker Protocol (`charify worker`)

Line-delimited JSON over `stdin` and `stdout`. Requests run at the same time, up to `--concurrency`.

Each thread takes one line at a time, so at most `--concurrency` requests are in memory. A line longer than `--max-bytes * 4/3 + 4096` bytes gets `ERR_INVALID_INPUT` and the worker keeps reading.

### Operations

| `op` | Required fields | Optional fields |
| :--- | :--- | :--- |
| `convert` | `file_path` or `image_base64` | `id`, `formats`, `frames`, `options` |
| `methods` | — | `id` |
| `version` | — | `id` |
| `ping` | — | `id` |

- `id` may be any JSON value and is copied unchanged. Responses may come out of order.
- `formats` is a list of `text`, `ansi`, `cells`, `html`, and one of `png`, `gif`, and `webp`. The default is
  `["text"]`.
- `frames` is `first` or `all`. Without it, all the frames come when every format is `gif`, `webp`, or `html`.
- `options` has the names of the [JSON configuration](../README.md#configuration), including `params`, plus `colors`,
  `copy`, `fragment`, `embed_font`, and `alt`. An unknown name is an error.
- `file_path` and `image_base64` also take a [saved drawing](../README.md#saved-drawings).
- `image_base64` is standard Base64, with or without padding.
- A malformed line or an unknown `op` gets `ERR_INVALID_REQUEST`. See [Error Codes](ERROR_CODES.md).

### Shutdown

- **End of the input:** finishes every request already read, without a time limit, and exits 0.
- **First `SIGINT` or `SIGTERM`:** stops reading and lets running requests finish for up to `--shutdown-timeout-ms`.
  Requests that were read but not finished get `ERR_SHUTTING_DOWN`. Exits 1 if any request got it, or 0 otherwise.
- **Second signal:** refuses what is left and exits 1 at once.

Lines that are still in the pipe when the signal arrives were not read and get no response. On Windows, signals are not
handled: Ctrl+C ends the process.

### Examples

```json
{"id":"1","op":"convert","file_path":"./photo.png","options":{"cols":3}}
{"id":"1","ok":true,"data":{"cols":3,"rows":1,"algo":"atkinson","background":"dark","frames":[{"ms":0,"text":"⣏⣭⣹"}]}}
```

```json
{"id":"4","op":"convert","file_path":"./photo.png","options":{"rows":2,"algo":"xdog","params":{"xdog":{"strength":80}}}}
{"id":"4","ok":false,"error":{"code":"ERR_INVALID_CONFIG","message":"ERR_INVALID_CONFIG: params.xdog.strength must be from 0 to 50; got 80"}}
```

```json
{"id":"2","op":"convert","file_path":"./lost.png"}
{"id":"2","ok":false,"error":{"code":"ERR_INVALID_INPUT","message":"ERR_INVALID_INPUT: could not read ./lost.png: No such file or directory (os error 2)"}}
```

```json
{"id":"3","op":"ping"}
{"id":"3","ok":true,"data":{"pong":true}}
```

## Limits

Flags, variables, and defaults are in [Configuration](../README.md#configuration). The time limit is checked between
frames and inside the networks; any other slow step is not interrupted. An output image must also fit in `--max-pixels`, frame by frame.

### Memory of the Linux Programs

The Linux programs of the release keep memory for the next image. To make a worker return it, at the cost of speed, set these
variables before starting it. A lower `--concurrency` also saves memory.

| Variable | Value |
| :--- | :--- |
| `MIMALLOC_ARENA_EAGER_COMMIT` | `0` |
| `MIMALLOC_PURGE_DELAY` | `0` |
| `MIMALLOC_ALLOW_THP` | `0` |
