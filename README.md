<h1 align="center">
  <img src="assets/logo/charify-logo.png" alt="charify" width="360">
</h1>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-1.88+-DEA584?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 1.88+" /></a>
  <a href="#usage"><img src="https://img.shields.io/badge/Interface-CLI_%7C_Worker_JSON-a6e3a1?style=for-the-badge&logo=json&logoColor=181825" alt="CLI and JSON Worker" /></a>
  <a href="#license"><img src="https://img.shields.io/badge/License-MIT-cba6f7?style=for-the-badge" alt="MIT License" /></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Linux-amd64%20%7C%20arm64-1e1e2e?style=flat-square&logo=linux&logoColor=FCC624" alt="Linux" />
  <img src="https://img.shields.io/badge/macOS-Intel-1e1e2e?style=flat-square&logo=apple&logoColor=white" alt="macOS" />
  <img src="https://img.shields.io/badge/Containers-No_sudo_%7C_Zero_Ports-1e1e2e?style=flat-square&logo=docker&logoColor=2496ED" alt="No sudo containers" />
</p>

<p align="center">
  <b>Image & GIF to Braille, Block, and ASCII Art, as text, HTML, PNG, GIF, or WebP.</b>
</p>

`charify` draws images and animations with characters, as a command, a stdio worker, or a Rust library. The drawings stay readable in about 30 columns.

<table align="center">
  <tr>
    <th><code>atkinson</code>, without color</th>
    <th><code>atkinson</code></th>
    <th><code>half-pixels</code></th>
  </tr>
  <tr>
    <td><img src="assets/examples/atkinson-no-color.webp" alt="A drawing made of white braille dots" width="260"></td>
    <td><img src="assets/examples/atkinson.webp" alt="The same drawing with colored dots" width="260"></td>
    <td><img src="assets/examples/half-pixels.webp" alt="The same drawing with two colors in each character" width="260"></td>
  </tr>
</table>

<p align="center">All have 60 columns. See every method in your terminal with <code>charify preview --all</code>.</p>

---

## Table of Contents

<div align="center">

[![Overview](https://img.shields.io/badge/Overview-1e1e2e?style=for-the-badge&labelColor=89b4fa&color=181825)](#overview)
[![Concepts](https://img.shields.io/badge/Concepts-1e1e2e?style=for-the-badge&labelColor=b4befe&color=181825)](#concepts)
[![Quick Start](https://img.shields.io/badge/Quick_Start-1e1e2e?style=for-the-badge&labelColor=cba6f7&color=181825)](#quick-start)
[![Install](https://img.shields.io/badge/Install-1e1e2e?style=for-the-badge&labelColor=a6e3a1&color=181825)](#install)
[![Usage](https://img.shields.io/badge/Usage-1e1e2e?style=for-the-badge&labelColor=f9e2af&color=181825)](#usage)
[![Drawing Options](https://img.shields.io/badge/Drawing_Options-1e1e2e?style=for-the-badge&labelColor=fab387&color=181825)](#drawing-options)
[![Reading the Results](https://img.shields.io/badge/Reading_the_Results-1e1e2e?style=for-the-badge&labelColor=eba0ac&color=181825)](#reading-the-results)
[![Output Reference](https://img.shields.io/badge/Output_Reference-1e1e2e?style=for-the-badge&labelColor=f38ba8&color=181825)](#output-reference)
[![Error Codes](https://img.shields.io/badge/Error_Codes-1e1e2e?style=for-the-badge&labelColor=f5c2e7&color=181825)](#error-codes)
[![Library](https://img.shields.io/badge/Library-1e1e2e?style=for-the-badge&labelColor=89dceb&color=181825)](#library)
[![Documentation](https://img.shields.io/badge/Documentation-1e1e2e?style=for-the-badge&labelColor=74c7ec&color=181825)](#documentation)
[![Contributing](https://img.shields.io/badge/Contributing-1e1e2e?style=for-the-badge&labelColor=94e2d5&color=181825)](#contributing)
[![License](https://img.shields.io/badge/License-1e1e2e?style=for-the-badge&labelColor=cdd6f4&color=181825)](#license)

</div>

---

## Overview

`charify` reads PNG, JPEG, WebP, BMP, and GIF, prepares the image, and draws it with one of 64 methods. Every command
except `show` prints JSON, so it can be called from scripts or kept running as a stdio worker.

Typical uses:

- Showing an image or playing a GIF in a terminal, with `charify show`.
- Answering with a drawing in a chat, from a bot that keeps `charify worker` open.
- Placing a drawing in a web page, with `charify convert --out drawing.html`.
- Keeping a drawing as JSON, to show it again or write it in another format later, without the image.
- Turning an image or GIF into another one made of dots or letters, with `charify convert --out drawing.webp`.

## Concepts

| Term | Meaning |
| :--- | :--- |
| Cell | One character of the drawing. A braille cell has 2×4 dots. |
| Grid | The cells of one frame, with their colors. Every output is written from it. |
| Method | The rule that chooses the characters, such as `atkinson`. Each one also has an ID, such as `DI09`, that is accepted in its place. |
| Parameter | A number or text inside a method, such as `xdog.strength`. All of them have a default. |
| Mosaic | A method that keeps the image in the colors of the cells. It has no text version. |
| Frame | One image of an animation. A still image has a single frame. |
| Background | What the drawing will appear on. Dark by default; the wrong choice gives a negative. |

## Quick Start

Linux, and macOS on Intel:

```bash
curl -fsSL https://github.com/Irithell/charify/releases/latest/download/install.sh | bash
charify show ./photo.png
charify convert ./photo.png
```

`show` draws in the terminal. `convert` prints JSON; read `data.frames[0].text`.

---

## Install

### Installer Script

The installer detects your system and architecture, verifies the SHA-256 checksum, and installs `charify` into
`$PREFIX/bin`, `/usr/local/bin`, or `~/.local/bin`, the first one that you can write to. `CHARIFY_INSTALL_DIR` chooses
another folder. Run it again to update.

```bash
curl -fsSL https://github.com/Irithell/charify/releases/latest/download/install.sh | bash -s -- --lite
curl -fsSL https://github.com/Irithell/charify/releases/latest/download/install.sh | bash -s -- --networks
```

- Without options, the program comes with the three [neural networks](#neural-networks).
- `--lite` installs a program of less than half the size, without them. Everything else is the same.
- `--networks` installs only the networks, for a `lite` program of the same release that is already there.

### Release Files

The Linux programs need nothing from the system, so the same file works in Debian, Alpine, and minimal containers.

| Platform | With the networks | Without them |
| :--- | :--- | :--- |
| ![Linux amd64](https://img.shields.io/badge/Linux-amd64-1e1e2e?style=flat-square&logo=linux&logoColor=FCC624) | `charify-linux-amd64` | `charify-lite-linux-amd64` |
| ![Linux arm64](https://img.shields.io/badge/Linux-arm64-1e1e2e?style=flat-square&logo=linux&logoColor=FCC624) | `charify-linux-arm64` | `charify-lite-linux-arm64` |
| ![macOS Intel](https://img.shields.io/badge/macOS-Intel-000000?style=flat-square&logo=apple&logoColor=white) | `charify-darwin-amd64` | `charify-lite-darwin-amd64` |

> **Windows and macOS on Apple Silicon:** there are no release files for them.

Without the installer, download a file from the
[releases](https://github.com/Irithell/charify/releases), name it `charify`, run `chmod +x` on it, and put it in a folder
of your `PATH`. For the networks, extract `charify-networks.tar.gz` in the `networks.dir` that `charify doctor` shows.

### Verify a Download

Each file carries a build provenance attestation: a signed record that it was built by the release workflow of this
repository. Check it with the [GitHub CLI](https://cli.github.com/), or compare it with `checksums.sha256`:

```bash
gh attestation verify charify-linux-amd64 -R Irithell/charify
```

### Build

It needs Rust 1.88 or newer.

```bash
cargo build --release
cargo build --release --no-default-features
```

The second one leaves the networks out. A local build has `dev` as its version.

### Small Containers

The Linux programs keep memory for the next image. To make a worker return it, at the cost of speed, set these variables
before starting it. A lower `--concurrency` also saves memory.

| Variable | Value |
| :--- | :--- |
| `MIMALLOC_ARENA_EAGER_COMMIT` | `0` |
| `MIMALLOC_PURGE_DELAY` | `0` |
| `MIMALLOC_ALLOW_THP` | `0` |

---

## Usage

### Synopsis

```text
charify convert  [flags] <file | dir | ->...
charify show     [flags] <file | ->
charify show     --test
charify preview  [flags] <method... | --all>
charify font     install|path|remove
charify font     export <dir>
charify methods  [name]
charify config   [flags]
charify worker   [flags]
charify doctor
charify completions bash|zsh|fish
charify version
charify help
```

`charify <command> -h` lists the flags of a command. Common flags can also go before the command:
`charify --pretty convert ./photo.png` is the same as `charify convert --pretty ./photo.png`.

### Shell Completions

`charify completions` prints a completion script for commands, flags, methods, and file paths. Flags are read from
`charify <command> -h` while you type, so they always match the installed version.

```bash
# bash (~/.bashrc)
source <(charify completions bash)
# zsh (~/.zshrc, after compinit)
source <(charify completions zsh)
# fish
charify completions fish > ~/.config/fish/completions/charify.fish
```

### Configuration

Every option of the drawing can be given in four places. The first one that has it wins:

1. a flag, such as `--cols 60`, or `--set` for a parameter;
2. an environment variable, such as `CHARIFY_COLS=60`;
3. `--config`, with a JSON file or the JSON itself;
4. the default.

In the worker, the `options` of a request win over all of them. A new width drops a height that came from a lower place,
and the other way around, so `--cols 60` is never squeezed by the `rows` of a file.

```bash
charify convert --config '{"cols":60,"algo":"xdog","width":800,"params":{"xdog":{"strength":12}}}' --out inline.png ./photo.png
charify config
charify config --algo xdog --cols 60 --set xdog.strength=12 --out ./charify.json
charify convert --config ./charify.json --rows 20 --out from-file.webp ./photo.png
```

The keys are the names of the [drawing options](#drawing-options) and of the [image options](#png-gif-and-webp), with
`_` instead of `-`, plus `params`. All are optional:

```json
{
  "cols": 60,
  "algo": "xdog",
  "color": "dots",
  "edge": 1.4,
  "background": "transparent",
  "params": {
    "xdog": { "strength": 12, "ink": 0.4 },
    "levels": { "low": 0.02 }
  }
}
```

- `charify config` prints every option and parameter with the value in use. With `--out` it writes them to a file, and
  `--overwrite` replaces it.
- A file is only read when you name it, in `--config` or `CHARIFY_CONFIG`.
- Output paths, `--overwrite`, and limits are not accepted in the JSON: a configuration that you reuse must not replace
  a file or remove a limit.
- An unknown name, a wrong type, or a value out of range is an error that tells the field and what it accepts.
- A flag, `--set`, or worker option that the method does not use gives `WARN_UNUSED_OPTION`. A configuration file does
  not, because it may serve several methods.

An empty variable counts as not set; an invalid one is an error.

| Flag | Environment variable | Default | Description |
| :--- | :--- | :--- | :--- |
| `--config` | `CHARIFY_CONFIG` | — | JSON file, or the JSON itself when it begins with `{` |
| `--set <name.param=value>` | — | — | Change one [parameter](#parameters); may repeat |
| `--cols` | `CHARIFY_COLS` | 30; 40 in `preview` | See [Size](#size) |
| `--rows` | `CHARIFY_ROWS` | — | See [Size](#size) |
| `--algo` | `CHARIFY_ALGO` | `atkinson` | See [Method and color](#method-and-color) |
| `--color` | `CHARIFY_COLOR` | `average` | See [Method and color](#method-and-color) |
| `--light` | `CHARIFY_LIGHT` | `false` | See [Method and color](#method-and-color) |
| `--max-side` | `CHARIFY_MAX_SIDE` | 400 | Most columns or rows of a drawing |
| `--concurrency` | `CHARIFY_MAX_CONCURRENCY` | CPU count | Images, and frames of an animation, converted at the same time, 1 to 256. The result does not depend on it |
| `--max-bytes` | `CHARIFY_MAX_INPUT_BYTES` | 26214400 | Size of the input |
| `--max-pixels` | `CHARIFY_MAX_PIXELS` | 40000000 | Pixels in each frame, both read and written |
| `--max-frames` | `CHARIFY_MAX_FRAMES` | 1000 | Frames read from an animation; the rest is cut with a warning |
| `--timeout-ms` | `CHARIFY_PROCESS_TIMEOUT_MS` | 15000 | Time for each image in `convert` and `worker`, checked between frames and inside the neural networks. In [`show`](#draw-in-the-terminal) the flag is another one: how long an animation plays, without the variable |
| `--no-timeout` | — | `false` | Never stop an image for taking too long, whatever `--timeout-ms` says |
| `--shutdown-timeout-ms` | `CHARIFY_SHUTDOWN_TIMEOUT_MS` | 10000 | Wait for running requests when the worker closes |
| `--pretty` | `CHARIFY_PRETTY` | `false` | Indent the JSON; ignored in the worker and in batches |

Zero disables the limits of side, bytes, pixels, frames, and time. Without `--max-pixels`, a small file can open a huge
image and use all the memory. A 40-megapixel photo takes about 400 MB, and `--concurrency` multiplies that.

### Convert Images

```bash
charify convert ./photo.png
charify convert --cols 40 --algo xdog ./photo.png
charify convert --format text,cells ./photo.png
cat ./photo.png | charify convert -
```

```json
{
  "ok": true,
  "data": {
    "cols": 3,
    "rows": 1,
    "algo": "atkinson",
    "background": "dark",
    "frames": [
      {
        "ms": 0,
        "text": "⣏⣭⣹"
      }
    ]
  }
}
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `--format` | `text` | `text`, `ansi`, `cells`, `html`, `png`, `gif`, `webp`, or several separated by commas; one image format at a time |
| `--frames` | see below | `first` or `all` frames of an animation |
| `--frame <n>` | — | Only this frame, counting from 1 |
| `--colors` | `24bit` | Colors in `ansi`: `24bit`, `256`, `16`, or `none` |
| `--out <file>` | — | Write a `.txt`, `.ans`, `.html`, `.json`, `.png`, `.gif`, or `.webp` file |
| `--overwrite` | off | Replace the `--out` file if it exists |
| `--fragment`, `--alt <text>` | — | HTML: only the part to place in another page; description for screen readers |
| `--embed-font` | off | HTML: put the [font](#fonts) inside the page |
| `--recursive` | off | Include subdirectories |

GIF, WebP, HTML, and `--out` with `.json` bring all the frames of an animation unless you say otherwise; the other
formats bring the first one. With `--out`, the response tells what was written:

```bash
charify convert --out ./drawing.html ./animation.gif
charify convert --cols 60 --width 800 --out ./drawing.webp ./animation.gif
```

```json
{
  "ok": true,
  "data": {
    "path": "./drawing.webp",
    "format": "webp",
    "bytes": 933412,
    "cols": 60,
    "rows": 50,
    "frames": 6,
    "width": 800,
    "height": 1333
  }
}
```

### Saved Drawings

A `.json` file made with `--out` holds the characters, colors, and times of every frame. `show`, `convert`, and the
worker take it in the place of an image, recognize it by its content, and draw nothing again.

```bash
charify convert --cols 60 --out ./drawing.json ./animation.gif
charify show ./drawing.json
charify convert --width 600 --out ./replayed.webp ./drawing.json
charify convert --format cells --frames all ./animation.gif > ./response.json
charify show --frame 1 ./response.json
```

- A whole response with `--format cells` works too. Text, HTML, and images do not: they no longer have the cells.
- `--frame`, `--frames`, `--colors`, `--stretch`, and the [image options](#png-gif-and-webp) still apply. An option that
  would change the drawing, such as `--cols` or `--algo`, gives `WARN_UNUSED_OPTION`.
- The colors were chosen for the background of the drawing, so another `--background` does not make it for light.
- HTML has lines of another height, so there the drawing is a little flatter. Save it with `--cell-height 1.83` to avoid
  that.
- An animation larger than the window is cut at its right and bottom.
- The file may come from someone else: sizes and colors are checked, and characters that could control a terminal are
  refused.

### PNG, GIF, and WebP

The image has the size you ask for, whatever the size of the input. The number of characters is still `--cols` and
`--rows`.

```bash
charify convert --width 800 --out ./drawing.png ./photo.png
charify convert --width 512 --height 512 --background transparent --out ./sticker.webp ./animation.gif
charify convert --color none --ink '#ff8800' --background '#101820' --out ./two-colors.gif ./animation.gif
charify convert --format png --cols 20 ./photo.png
```

| Flag | JSON | Default | Description |
| :--- | :--- | :--- | :--- |
| `--width <n>` | `width` | 10 per column | Width in pixels, 1 to 16383 |
| `--height <n>` | `height` | from the width | Height in pixels, 1 to 16383. With both, the drawing fits in the middle; with `--stretch`, it fills the image |
| `--background <color>` | `background` | `auto` | `auto` (black, or white with `--light`), `transparent`, or `#RRGGBB` |
| `--ink <color>` | `ink` | `auto` | Color of a drawing made with `--color none`: `auto` (white, or black with `--light`) or `#RRGGBB` |

- A `#RRGGBB` background also decides between a drawing for dark and for light. With `transparent`, `--light` decides.
- Braille and blocks are drawn as shapes, sharp in any size. Letters come from fonts inside the program, so they are the
  same on every computer.
- Animations repeat forever with the original times. GIF rounds them to hundredths of a second, has up to 256 colors in
  each frame, and its pixels are either opaque or fully transparent.
- WebP has no loss, keeps soft edges over a transparent background, and stores only the area that changed. Over a solid
  background it is usually smaller than GIF; over a transparent one it is usually larger, because of those edges.
- With `--format`, the file comes in `data.image.base64`, for programs that do not want a file on disk.

### Convert in Batch

With more than one target, or a directory, `convert` writes JSON Lines: one line per file, in input order. Directories
are scanned in alphabetical order for the supported extensions.

```bash
charify convert --recursive ./images ./photo.png
```

```text
{"ok":true,"file":"./images/a.png","data":{...}}
{"ok":false,"file":"./images/broken.png","error":{"code":"ERR_DECODE_FAILED","message":"ERR_DECODE_FAILED: ..."}}
```

A failed file gets an `error` line and the batch continues; the exit code is 1 if any file failed. `-` cannot be mixed
with other targets, and `--out` takes a single image.

### Draw in the Terminal

```bash
charify show ./photo.png
charify show --copy ./photo.png
charify show --rows 12 ./photo.png
charify show --frame 2 ./animation.gif
charify show --loop 1 ./animation.gif
charify show --timeout-ms 5000 ./animation.gif
charify show --test
```

In a terminal, `show` uses the width of the window and the colors it announces, and plays animations until Ctrl+C, `q`,
or Esc. Redirected, it writes plain text. `--colors` forces the colors in both cases.

- `--loop <n>` ends the animation after it plays that many times, and `--timeout-ms <n>` after that time on the screen.
  With both, the first one to come. The last drawing stays in the terminal. By default, or with 0, there is no end.
- `--copy` writes text ready to paste. It drops the blanks at the end of the lines, and adds a code block when the
  letters need a fixed width.
- `--test` prints a color ramp and a sample of each kind of symbol, to see which ones your terminal has.

Its errors are JSON on stdout, like in the other commands. Its warnings go to stderr.

### Preview Methods

```bash
charify preview BL02
charify preview quadrants-otsu
charify preview xdog --set xdog.strength=12
charify preview atkinson --cols 60 --light
charify preview BL02 DI09 xdog
charify preview --all --cols 20
```

`preview` shows a method, by name or ID, on a sample image that comes with the program, with color and without it, to
choose by looking. Each drawing has 40 columns, or the ones in `--cols`. They sit side by side when the window has room
for both, 82 columns by default, and one below the other when it does not.

- The [drawing options](#drawing-options), `--set`, and `--config` work, to see a change before using it. `--algo` and
  `--color` do not: the command sets them.
- Redirected, or in a terminal without colors, only the drawing without color comes out. `half-pixels`, `two-colors`, and
  `palette` do not exist without color, so there they fail with `ERR_UNSUPPORTED_FEATURE`.
- `deepaa` does not line up in a terminal; the error has the command to see it in HTML.
- The methods with ID `TP` are made for animations. A still image does not show what they do, and a warning says so.
- With several methods, separated by spaces, the titles have the ID: `BL02 - color` and `BL02 - no color`. The two
  drawings of a method stay together, and as many methods as the window has room for go side by side: one from 82
  columns, two from 166, three from 250. The options are the same for all. If one method is wrong or cannot be shown
  there, nothing is drawn, and the error tells which.
- `--all` shows every method that the terminal can show, in the order of `charify methods`, and a warning at the end
  tells the ones it skipped. That is long: about 1400 lines in 82 columns. With `--cols 20` there are more side by side,
  and 250 lines in a window of 166 columns.
- For another image, use `charify show --algo <name>`.

### Persistent Worker Mode

```bash
echo '{"id":"1","op":"convert","file_path":"./photo.png","options":{"cols":30}}' | charify worker
```

`options` takes the same names as the [JSON configuration](#configuration), including `params`.

One JSON request per line in, one JSON response per line out. Supported operations are `convert`, `methods`, `version`,
and `ping`. Requests run at the same time and may finish out of order, so send a unique `id` with each one.

Each thread takes one line at a time, so at most `--concurrency` requests are in memory. A line longer than `--max-bytes * 4/3 + 4096` bytes gets `ERR_INVALID_INPUT` and the worker keeps reading.

#### Operations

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
- `options` has the names of the [JSON configuration](#configuration), including `params`, plus `colors`,
  `copy`, `fragment`, `embed_font`, and `alt`. An unknown name is an error.
- `file_path` and `image_base64` also take a [saved drawing](#saved-drawings).
- `image_base64` is standard Base64, with or without padding.
- A malformed line or an unknown `op` gets `ERR_INVALID_REQUEST`.

#### Shutdown

- **End of the input:** finishes every request already read, without a time limit, and exits 0.
- **First `SIGINT` or `SIGTERM`:** stops reading and lets running requests finish for up to `--shutdown-timeout-ms`.
  Requests that were read but not finished get `ERR_SHUTTING_DOWN`. Exits 1 if any request got it, or 0 otherwise.
- **Second signal:** refuses what is left and exits 1 at once.

Lines that are still in the pipe when the signal arrives were not read and get no response. On Windows, signals are not
handled: Ctrl+C ends the process.

#### Examples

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

### Fonts

A program cannot give a font to the terminal: it sends characters, and the terminal chooses how to draw them. The
braille methods work almost everywhere. `sextants`, `octants`, `wedges`, `sextants-separated`, and `blocks-mixed` use
newer symbols, which many fonts lack, and answer with `WARN_FONT_NEEDED`.

```bash
charify show --test
charify font path
charify font export .
```

- `charify font install` writes `charify-symbols.ttf`, a font of 75 kB with every block and braille character, to your
  own fonts folder: `~/.local/share/fonts`, or `~/Library/Fonts` on macOS. It needs no administrator, and nothing is
  installed without this command. `charify font remove` takes it out.
- `charify font export <dir>` writes the same font to a folder, for you to install where you need it. In systems with
  fontconfig, it also writes `60-charify-symbols.conf`, a rule that makes a terminal prefer this font for the symbols
  that its own font lacks. The program never puts the rule in place: you choose which terminal gets it.
- On Windows, run `charify font export <dir>` and open the file to install it.
- On Linux, `charify doctor` lists in `fonts.missing_symbols` what no installed font has, and tells in `fonts.braille`
  the font that gives the braille to the name `monospace`, and whether it draws the unlit dots. It only knows the fonts
  of the system, as `fonts.scope` says: a terminal that is isolated, or in another computer, has others.
- PNG, GIF, and WebP never need a font. An HTML page takes the ones of the reader, unless it is made with
  `--embed-font`: it adds from 60 to 420 kB, and the page looks the same everywhere.

```bash
charify convert --algo octants --embed-font --out ./octants.html ./photo.png
```

#### When the Symbols Are Missing or Wrong

If a font has no braille, the terminal takes it from another one, and some of them also draw the unlit dots, as small
circles that hide the drawing. `charify show --test` shows it. The font that matters is the one of the terminal that you
look at, wherever `charify` runs.

1. Install the font in the system of that screen, with `charify font install`, or from the file of `charify font export`.
2. In the settings of the terminal, choose a font that has braille of its own, or add Charify Symbols as a fallback, if
   there is such an option. This is enough for most terminals.
3. If the terminal uses fontconfig, copy the exported rule to the folder of rules that it reads. An isolated application
   has a configuration folder of its own, and does not read the one of the system. The rule goes by the names of the
   monospaced fonts installed when you exported it, so the terminal must use one of them, and not the generic name
   `monospace`.
4. Close every window of the terminal, open it again, and repeat `charify show --test`.

In a container, or in the console of a hosting panel, the letters are drawn by the browser or terminal of whoever looks,
so a font inside the container changes nothing. `convert`, `worker`, and the images do not depend on any font. Such a
console may receive line by line, and then a playing animation piles up: use `charify show --frame 1`.

### List Methods

```bash
charify methods
charify methods xdog
```

`methods` lists `name`, `id`, `about`, `braille`, `mosaic`, `needs_font` (uses symbols that many fonts lack), and
`supports`. With a name or ID, it adds `options`, the drawing options that change this method, and `params`, each one
with its default and what it accepts. It also takes a preparation step, such as `bilateral`.

`supports` has `animation`, `text`, `ansi`, `cells`, `terminal` (`charify show` in a window), `color_none` (drawing
without color), and `color_dots` (`--color dots`). Asking a method for something out of its list gives
`ERR_UNSUPPORTED_FEATURE`. Every method supports `animation`; mosaic methods have no `text` nor `color_none`; only
braille methods have `color_dots`; and `deepaa` has no `ansi` nor `terminal`.

### Environment Check (`doctor`)

```bash
charify doctor
```

`doctor` reports what the program found where it runs. What is not known is `null`.

| Field | Meaning |
| :--- | :--- |
| `version`, `os`, `arch` | The program |
| `is_terminal`, `cols`, `rows` | If the output is a terminal, and its size |
| `colors` | Colors that `show` uses there |
| `colorterm`, `term`, `no_color` | The environment variables behind that choice |
| `fonts` | See [Fonts](#fonts) |
| `networks` | If they are `built_in`, the `dir` used when they are not, the ones `missing`, and how to `install` them |

### Version

```bash
charify version
```

It reports `version`, `commit`, `built_at`, `rust_version`, `os`, and `arch`. A local build has `dev` as its
version, and `unknown` in `commit` and `built_at`.

### Error Output

```json
{
  "ok": false,
  "error": {
    "code": "ERR_INVALID_INPUT",
    "message": "ERR_INVALID_INPUT: image file is empty"
  }
}
```

The `message` always starts with the error code. In the command line, an error makes the process exit with 1. In the
worker, the request receives the same object with its `id`, and the worker keeps running. See [Error Codes](#error-codes).

---

## Drawing Options

They work in `convert`, `show`, `worker`, and `config`. The name in JSON is the same, with `_` instead of `-`. `charify
methods <name>` tells which ones a method uses. A yes-or-no option is on when it is alone; `--light=false` turns it off.

### Size

| Flag | Default | Description |
| :--- | :--- | :--- |
| `--cols <n>` | 30 | Width in characters; the rows follow the image. `show` uses the window, up to 120 |
| `--rows <n>` | — | Height in characters; the columns follow the image. With `--cols`, the drawing fits inside both |
| `--stretch` | `false` | With both, fill them exactly, even if the image is deformed |
| `--cell-height <n>` | 2 | Height of a letter divided by its width, 0.5 to 4. HTML sets its own |

```bash
charify convert --rows 12 ./photo.png
charify convert --cols 40 --rows 10 --stretch ./photo.png
```

### Method and Color

| Flag | Default | Description |
| :--- | :--- | :--- |
| `--algo <name>` | `atkinson` | One of the methods of `charify methods`, by name or ID |
| `--color <from>` | `average` | Color of each letter: `average` of its cell, only of the lit `dots`, or `none` |
| `--raw-color` | `false` | Keep the mean color. Without it, the color is made brighter to make up for the unlit part of the cell |
| `--light` | `false` | Draw for a light background |
| `--invert` | `false` | Swap lit and unlit |

### Preparation

What happens to the image before the method. The order is the one of the table, except for `--simplify`, which comes
before the gray.

| Flag | Default | Description |
| :--- | :--- | :--- |
| `--crop <how>` | `margins` | `margins` removes the plain border, `subject` removes everything around the [subject](#neural-networks), and `none` keeps the whole image |
| `--resize <how>` | `area` | How the image is reduced: `area`, `lanczos`, `mitchell`, `linear`, or `content` |
| `--gray <how>` | `luma` | How color becomes gray: `luma`, or `contrast` to separate colors of equal brightness |
| `--levels <bool>` | `true` | Stretch the brightness from black to white |
| `--local <n>` | 0.3 | Local contrast, 0 to 1 |
| `--local-mode <how>` | `stats` | Kind of local contrast: `stats` or `clahe` |
| `--sharp <n>` | 0.8 | Sharpness, 0 to 10 |
| `--contrast <n>` | 1.1 | Contrast, 0 to 10; 1 changes nothing |
| `--bright <n>` | 0 | Brightness, -1 to 1 |
| `--threshold <n>` | 0.5 | Cut between lit and unlit, 0 to 1; a higher one lights less |
| `--edge <n>` | 1 | Outline thickness, 0.3 to 5, in the outline methods |
| `--simplify <how>` | `none` | Remove texture: `bilateral`, `guided`, `kuwahara`, or `l0` |

```bash
charify convert --algo xdog --edge 1.5 --contrast 1.4 ./photo.png
charify convert --simplify bilateral --set bilateral.radius=8 --sharp 1.5 ./photo.png
charify convert --algo ramp --set 'ramp.letters= .oO@' ./photo.png
```

### Neural Networks

Three small networks run inside the program, on the processor, without sending the image anywhere.

| Use | Network | What it does |
| :--- | :--- | :--- |
| `--crop subject` | U²-Net | Finds the subject and makes the rest transparent, for any method. A still image is also cropped around the subject; an animation is not, so that it does not jump |
| `--algo teed` | TEED | Outlines the shapes in braille, as a person would, and ignores most of the texture |
| `--algo deepaa` | DeepAA | Draws the outlines with Japanese letters, as in Shift_JIS art |

```bash
charify convert --crop subject ./photo.png
charify show --algo teed ./photo.png
charify convert --algo deepaa --out ./letters.png ./photo.png
charify convert --algo deepaa --out ./letters.html ./photo.png
charify convert --algo teed --no-timeout --out ./outline.webp ./animation.gif
```

- The letters of `deepaa` have different widths. Its text only lines up in Saitamaar, MS PGothic, or another font with
  the same widths, and comes with `WARN_PROPORTIONAL_FONT`. HTML and images line up everywhere.
- They are slower than the other methods, and use every free core. `--crop subject` takes the longest, on each frame: a
  long animation needs `--no-timeout`.
- `--set subject.size=<n>` is the side of the image that the network of `--crop subject` looks at. By default it is 320
  in a still image and 160 in an animation, which takes a quarter of the time. A larger one is
  not always better: if an animation loses parts of the subject, compare 224 and 320.
- A `lite` program, or one compiled with `--no-default-features`, looks for them in `CHARIFY_NETWORKS_DIR`, or else in
  `~/.local/share/charify/networks` (`%LOCALAPPDATA%\charify\networks` on Windows). Without the files, it answers
  `ERR_NETWORK_MISSING` and everything else works. See [Install](#install); `charify doctor` shows the folder and what is
  missing.

### Parameters

Each method and preparation step has its own numbers, such as the strength of the lines in `xdog`. `charify
methods <name>` lists them, with the default, what each one accepts, and what it does.

---

## Reading the Results

Check in this order:

1. **Is it a negative?** The background is light: use `--light`.
2. **Can you recognize it from afar?** Step back or squint. If not, raise `--cols` before changing the method.
3. **Is the background full of dots?** Try `--crop subject`, more `--contrast`, or an outline method such as `xdog`.
4. **Boxes or `?` instead of the drawing?** No font has the symbols. Run `charify show --test`, then
   [`charify font install`](#fonts), or use a braille method.
5. **Braille with every dot drawn?** The terminal took the braille from a font that also draws the unlit dots, as small
   circles. FreeMono does that. Run `charify show --test`, and see
   [When the symbols are missing or wrong](#when-the-symbols-are-missing-or-wrong).
6. **Stretched or flattened?** The font has letters that are not twice as tall as wide. This happens in chats. Set
   `--cell-height` to the height of a letter divided by its width.

| Image | Methods to try |
| :--- | :--- |
| Photo | `atkinson`, `floyd-steinberg`, `ssim` |
| Drawing | `xdog`, `atkinson-outline`, `teed` |
| Logo | `otsu`, `quadrants-otsu` |
| GIF | `bayer`, `blue-noise`, `atkinson-memory` |

This table is a starting point taken from what each method was made for; it was not measured. The same text looks
inverted to people who use the other theme in a chat; outline methods suffer less.

---

## Output Reference

| Field | Type | Meaning |
| :--- | :--- | :--- |
| `ok` | boolean | Whether it worked |
| `id` | any | Worker only: copied from the request |
| `file` | string | Batch only: path of the image |
| `data.cols`, `data.rows` | integer | Size of the drawing in characters |
| `data.algo` | string | Name of the method |
| `data.background` | string | `dark` or `light` |
| `data.cell_height` | number | Height of a cell divided by its width. Only with `cells` |
| `data.frames[].ms` | integer | Milliseconds on screen; 0 for a still image |
| `data.frames[].text` | string | Rows separated by `\n` |
| `data.frames[].ansi` | string | The same with color codes |
| `data.frames[].cells.chars` | array of strings | One string per row |
| `data.frames[].cells.fg`, `.bg` | array of strings or `null` | One string per row, 6 hexadecimal digits per cell. `null` without color |
| `data.frames[].cells.widths` | array of arrays | Only in `deepaa`: width of each letter, in ninths of a column |
| `data.html` | string | Page or fragment with all the frames that were asked for |
| `data.image` | object | `format`, `width`, `height`, `frames`, and `base64` of the PNG, GIF, or WebP |
| `warnings` | array | `code` and `message`; absent when there are none |
| `error` | object | `code` and `message`; only when `ok` is `false` |

Only the formats that were asked for are present. HTML has lines of another height, so its drawing has a different
number of rows from `data.rows` when another format is asked for together.

---

## Error Codes

### Errors

| Code | Cause | What to check |
| :--- | :--- | :--- |
| `ERR_INVALID_CONFIG` | A flag, variable, parameter, or JSON option has an invalid value or unknown name; the configuration file is missing or is not valid JSON; `--out` has an unknown extension; `--frame` is past the end | The value named in the message and the [configuration table](#configuration) |
| `ERR_INCOMPATIBLE` | Two valid options do not work together, such as `--frame` and `--frames all`; a letter is not in the fonts of the program | The message says which one to change |
| `ERR_UNSUPPORTED_FEATURE` | The method cannot do what was asked: `animation`, `text`, `ansi`, `cells`, `terminal`, `color_none` (drawing without color), or `color_dots` | `supports` in `charify methods`, which lists what each method does |
| `ERR_NETWORK_MISSING` | A build without the neural networks was asked for `--crop subject`, `teed`, or `deepaa`, and the file is missing, damaged, or from another version | The path in the message and `networks` in `charify doctor` |
| `ERR_INVALID_REQUEST` | Unknown command, flag, or `op`; malformed JSON; unknown request field | The command name, or that each line is valid JSON |
| `ERR_INVALID_INPUT` | The image is missing, empty, unreadable, or larger than `--max-bytes`; invalid Base64; a directory without images; a [saved drawing](#saved-drawings) without cells, or changed by hand in a wrong way | The path and the size of the file, or what the message says about the drawing |
| `ERR_UNSUPPORTED_FORMAT` | The content is not PNG, JPEG, WebP, BMP, or GIF. The extension does not matter | Convert the file first |
| `ERR_DECODE_FAILED` | The file is incomplete or damaged | Open it in another program |
| `ERR_TOO_LARGE` | The image has more than `--max-pixels`, the drawing would pass `--max-side`, or the output image would pass `--max-pixels` | The limit in the message; fewer `--cols` for a very tall image |
| `ERR_OUTPUT_FAILED` | The file could not be written or already exists, the terminal failed, or `charify font install` does not know the fonts folder of the system | Permissions, free space, or `--overwrite` |
| `ERR_PROCESS_TIMEOUT` | The image took longer than `--timeout-ms` | Fewer columns, a lighter method, a higher limit, or `--no-timeout` |
| `ERR_SHUTTING_DOWN` | The worker got a signal before the request finished | Send it again to a running worker |

### Warnings

A warning does not stop the conversion. It comes in `warnings`, next to `data`; `show` and `preview` write it to stderr.

| Code | When | What to do |
| :--- | :--- | :--- |
| `WARN_UNUSED_OPTION` | A flag, `--set`, or worker option changes nothing with this method and the other options, with a saved drawing, or when nothing plays | See what it uses with `charify methods <name>` |
| `WARN_FRAMES_CUT` | The animation has more than `--max-frames` | Raise the limit to see the rest |
| `WARN_FLAT_IMAGE` | The image has almost no contrast | The drawing may be empty; raise `--contrast` |
| `WARN_FONT_NEEDED` | The method uses symbols that many fonts lack (`needs_font` in `charify methods`) | Check yours with `charify show --test`, and add them with [`charify font install`](#fonts) |
| `WARN_PROPORTIONAL_FONT` | Text of `deepaa`, whose letters have different widths | Show it in Saitamaar, MS PGothic, or another font with the same widths, or use HTML or an image |
| `WARN_FONT_RULE` | `charify font remove` found a fontconfig rule with the name of its own, written by someone else, and left it there | Delete it yourself if it is not needed |
| `WARN_METHOD_SKIPPED` | `charify preview --all` left out a method that this terminal cannot show, or whose network is missing | The message tells where to see it |
| `WARN_NEEDS_ANIMATION` | `charify preview` of a method made for animations | See it with `charify show --algo <name>` and a GIF |

---

## Library

```rust
use charify::{Converter, Limits, Options};

let mut options = Options { cols: Some(30), algo: "xdog".into(), ..Options::default() };
options.params.set("xdog", "strength", 12);
let mut conv = Converter::new(options.clone())?;
for frame in charify::open("photo.gif".as_ref(), &Limits::default(), &options)? {
    let grid = conv.convert(&frame?)?;
    println!("{}", charify::text(&grid)?);
}
```

`charify::picture` turns the grids into PNG, GIF, or WebP. A `Converter` remembers what a whole animation shares. Create
another one for another image. `Converter::convert_all` draws several frames at the same time, `Converter::stop_at` sets
a time limit, and `charify::read_drawing` reads a saved drawing.

It is not on crates.io; add it with `cargo add --git https://github.com/Irithell/charify`. `default-features = false`
leaves the networks out.

---

## Documentation

| Document | Scope |
| :--- | :--- |
| [![Changelog](https://img.shields.io/badge/Changelog-1e1e2e?style=flat-square&logo=readthedocs&logoColor=94e2d5)](CHANGELOG.md) | What changed in each version |
| [![Third-Party Licenses](https://img.shields.io/badge/Third--Party_Licenses-1e1e2e?style=flat-square&logo=readthedocs&logoColor=f9e2af)](THIRD_PARTY_LICENSES.txt) | Fonts, networks, and libraries inside the program |

## Contributing

1. Run `cargo fmt` and `cargo clippy --all-targets`.
2. Run the tests: `cargo test --release`.
3. Open an issue or pull request describing the change. For a drawing that came out wrong, include the image, the command,
   and the output of `charify doctor`.

## License

[MIT](LICENSE)
