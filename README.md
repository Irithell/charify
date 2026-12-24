<h1 align="center">
  <img src="assets/logo/charify-logo.png" alt="charify" width="360">
</h1>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-1.88+-DEA584?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 1.88+" /></a>
  <a href="#commands"><img src="https://img.shields.io/badge/Interface-CLI_%7C_Worker_JSON-a6e3a1?style=for-the-badge&logo=json&logoColor=181825" alt="CLI and JSON Worker" /></a>
  <a href="#license"><img src="https://img.shields.io/badge/License-MIT-cba6f7?style=for-the-badge" alt="MIT License" /></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Linux-amd64%20%7C%20arm64-1e1e2e?style=flat-square&logo=linux&logoColor=FCC624" alt="Linux" />
  <img src="https://img.shields.io/badge/macOS-arm64%20%7C%20amd64-1e1e2e?style=flat-square&logo=apple&logoColor=white" alt="macOS" />
  <img src="https://img.shields.io/badge/Windows-amd64-1e1e2e?style=flat-square&logo=dotnet&logoColor=0078D6" alt="Windows" />
  <img src="https://img.shields.io/badge/Android-Termux_arm64-1e1e2e?style=flat-square&logo=android&logoColor=3DDC84" alt="Android Termux" />
  <img src="https://img.shields.io/badge/Containers-No_sudo_%7C_Zero_Ports-1e1e2e?style=flat-square&logo=docker&logoColor=2496ED" alt="No sudo containers" />
</p>

<p align="center">
  <b>Image & GIF to Braille, Block, and ASCII Art, as text, HTML, PNG, GIF, or WebP.</b>
</p>

`charify` turns images and GIFs into drawings made of characters. You can see them in the terminal, save them as text, HTML, PNG,
GIF, or WebP, or get them as JSON in your own program.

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

<p align="center">The same image in three styles, each one 60 characters wide.</p>

---

## Table of Contents

<div align="center">

[![Quick Start](https://img.shields.io/badge/Quick_Start-1e1e2e?style=for-the-badge&labelColor=89b4fa&color=181825)](#quick-start)
[![Install](https://img.shields.io/badge/Install-1e1e2e?style=for-the-badge&labelColor=b4befe&color=181825)](#install)
[![Commands](https://img.shields.io/badge/Commands-1e1e2e?style=for-the-badge&labelColor=cba6f7&color=181825)](#commands)
[![Choosing a Method](https://img.shields.io/badge/Choosing_a_Method-1e1e2e?style=for-the-badge&labelColor=a6e3a1&color=181825)](#choosing-a-method)
[![Drawing Options](https://img.shields.io/badge/Drawing_Options-1e1e2e?style=for-the-badge&labelColor=f9e2af&color=181825)](#drawing-options)
[![Configuration](https://img.shields.io/badge/Configuration-1e1e2e?style=for-the-badge&labelColor=fab387&color=181825)](#configuration)
[![Troubleshooting](https://img.shields.io/badge/Troubleshooting-1e1e2e?style=for-the-badge&labelColor=eba0ac&color=181825)](#troubleshooting)
[![Rust Library](https://img.shields.io/badge/Rust_Library-1e1e2e?style=for-the-badge&labelColor=f38ba8&color=181825)](#rust-library)
[![Documentation](https://img.shields.io/badge/Documentation-1e1e2e?style=for-the-badge&labelColor=f5c2e7&color=181825)](#documentation)
[![Contributing](https://img.shields.io/badge/Contributing-1e1e2e?style=for-the-badge&labelColor=89dceb&color=181825)](#contributing)
[![License](https://img.shields.io/badge/License-1e1e2e?style=for-the-badge&labelColor=74c7ec&color=181825)](#license)

</div>

---

## Quick Start

### 1. Install

On Linux, macOS, or Android with [Termux](https://termux.dev/), run:

```bash
curl -fsSL https://github.com/Irithell/charify/releases/latest/download/install.sh | bash
```

On Windows, run in PowerShell:

```powershell
irm https://github.com/Irithell/charify/releases/latest/download/install.ps1 | iex
```

Then check that it works:

```bash
charify version
```

> **Command not found?** If the terminal does not find `charify`, run the `export PATH=...` line that the installer printed. On Windows, open a new terminal.

### 2. Draw an Image

Put the path of your image in the place of `./photo.png`:

```bash
charify show ./photo.png
```

The drawing appears in the terminal. With a GIF, the animation plays until you press `q`:

```bash
charify show ./animation.gif
```

### 3. Try Another Style

`charify` has 64 drawing styles, called **methods**. Compare three of them on a sample image:

```bash
charify preview atkinson xdog quadrants
```

Then write the name of the one you liked after `--algo`:

```bash
charify show --algo xdog ./photo.png
```

`charify preview --all` shows all the methods. It is a long list.

### 4. Save the Drawing

`--out` is the file to create. Its extension chooses the format:

```bash
charify convert --out ./drawing.png ./photo.png
```

### 5. Use It in a Program

Without `--out`, `convert` prints JSON:

```bash
charify convert ./photo.png
```

```json
{"ok":true,"data":{"cols":3,"rows":2,"algo":"atkinson","background":"dark","frames":[{"ms":0,"text":"⢸⣟⣾\n⢸⠉⠜"}]}}
```

The drawing is in `data.frames[0].text`.

---

## Install

### Supported Systems

| System | Processor |
| :--- | :--- |
| ![Linux](https://img.shields.io/badge/Linux-1e1e2e?style=flat-square&logo=linux&logoColor=FCC624) | x86_64 and ARM64, in any distribution |
| ![Container](https://img.shields.io/badge/Container-2496ED?style=flat-square&logo=docker&logoColor=white) | x86_64 and ARM64, without root |
| ![macOS](https://img.shields.io/badge/macOS-000000?style=flat-square&logo=apple&logoColor=white) | Apple Silicon and Intel |
| ![Windows](https://img.shields.io/badge/Windows-0078D6?style=flat-square&logo=dotnet&logoColor=white) | x86_64 |
| ![Android Termux](https://img.shields.io/badge/Android_Termux-3DDC84?style=flat-square&logo=android&logoColor=181825) | ARM64 |

`charify` has no dependencies.

### Full or Lite

| Version | Size | What you get |
| :--- | :--- | :--- |
| Full | 15 MB | Everything |
| Lite | 7 MB | Everything but the three [neural networks](#neural-networks): `--crop subject`, `teed`, and `deepaa` |

#### Linux, macOS, and Android

Full version:

```bash
curl -fsSL https://github.com/Irithell/charify/releases/latest/download/install.sh | bash
```

Lite version:

```bash
curl -fsSL https://github.com/Irithell/charify/releases/latest/download/install.sh | bash -s -- --lite
```

Neural networks, to add to a lite version later:

```bash
curl -fsSL https://github.com/Irithell/charify/releases/latest/download/install.sh | bash -s -- --networks
```

#### Windows

Full version:

```powershell
irm https://github.com/Irithell/charify/releases/latest/download/install.ps1 | iex
```

Lite version:

```powershell
& ([scriptblock]::Create((irm https://github.com/Irithell/charify/releases/latest/download/install.ps1))) -Lite
```

Neural networks, to add to a lite version later:

```powershell
& ([scriptblock]::Create((irm https://github.com/Irithell/charify/releases/latest/download/install.ps1))) -Networks
```

### Where It Is Installed

| System | Folder |
| :--- | :--- |
| ![Linux](https://img.shields.io/badge/Linux-1e1e2e?style=flat-square&logo=linux&logoColor=FCC624) ![macOS](https://img.shields.io/badge/macOS-000000?style=flat-square&logo=apple&logoColor=white) | `/usr/local/bin`, or `~/.local/bin` if you cannot write to the first one |
| ![Android Termux](https://img.shields.io/badge/Android_Termux-3DDC84?style=flat-square&logo=android&logoColor=181825) | `$PREFIX/bin` |
| ![Windows](https://img.shields.io/badge/Windows-0078D6?style=flat-square&logo=dotnet&logoColor=white) | `%LOCALAPPDATA%\Programs\charify`, which is added to your `PATH` |

To choose another folder, set `CHARIFY_INSTALL_DIR` before installing:

```bash
curl -fsSL https://github.com/Irithell/charify/releases/latest/download/install.sh | CHARIFY_INSTALL_DIR="$HOME/bin" bash
```

### Update

Run the same install command again.

### Uninstall

On Linux, macOS, and Android:

```bash
rm "$(command -v charify)"
```

On Windows, delete the folder `%LOCALAPPDATA%\Programs\charify`.

If you installed the neural networks separately, delete their folder too: `~/.local/share/charify`, or `%LOCALAPPDATA%\charify` on
Windows.

### Manual Download

1. Download the file for your system from the [latest release](https://github.com/Irithell/charify/releases/latest):

   | System | Full | Lite |
   | :--- | :--- | :--- |
   | ![Linux x86_64](https://img.shields.io/badge/Linux-x86__64-1e1e2e?style=flat-square&logo=linux&logoColor=FCC624) | `charify-linux-amd64` | `charify-lite-linux-amd64` |
   | ![Linux ARM64](https://img.shields.io/badge/Linux-ARM64-1e1e2e?style=flat-square&logo=linux&logoColor=FCC624) ![Android Termux](https://img.shields.io/badge/Android_Termux-3DDC84?style=flat-square&logo=android&logoColor=181825) | `charify-linux-arm64` | `charify-lite-linux-arm64` |
   | ![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple_Silicon-000000?style=flat-square&logo=apple&logoColor=white) | `charify-darwin-arm64` | `charify-lite-darwin-arm64` |
   | ![macOS Intel](https://img.shields.io/badge/macOS-Intel-000000?style=flat-square&logo=apple&logoColor=white) | `charify-darwin-amd64` | `charify-lite-darwin-amd64` |
   | ![Windows](https://img.shields.io/badge/Windows-0078D6?style=flat-square&logo=dotnet&logoColor=white) | `charify-windows-amd64.exe` | `charify-lite-windows-amd64.exe` |

2. Rename it to `charify`, or `charify.exe` on Windows.
3. Except on Windows, make it executable with `chmod +x charify`.
4. Move it to a folder of your `PATH`.

To confirm that a file was built by this repository, use the [GitHub CLI](https://cli.github.com/). The release also has
`checksums.sha256`.

```bash
gh attestation verify charify-linux-amd64 -R Irithell/charify
```

### Build from Source

You need Rust 1.88 or newer. The program is written to `target/release`.

```bash
cargo build --release
```

For the lite version:

```bash
cargo build --release --no-default-features
```

---

## Commands

| Command | What it does |
| :--- | :--- |
| [`charify show`](#show) | Draws an image in the terminal, or plays a GIF |
| [`charify convert`](#convert) | Saves drawings to files, or prints them as JSON |
| [`charify preview`](#preview) | Shows the methods on a sample image, so you can choose one |
| [`charify methods`](#methods) | Lists the methods and what each one accepts |
| [`charify config`](#config) | Prints or saves the options in use |
| [`charify worker`](#worker) | Stays open and answers JSON requests from another program |
| [`charify font`](#font) | Installs the symbols that some methods need |
| [`charify doctor`](#doctor) | Shows what the program found in your system |
| [`charify completions`](#completions) | Completes commands with Tab in your shell |
| `charify version` | Prints the version |
| `charify help` | Prints the help |

`charify <command> -h` lists every option of a command.

### `show`

Draws an image in the terminal.

```text
charify show [options] <file | ->
```

`-` reads the image from another command, as in `cat photo.png | charify show -`.

| Option | What it does |
| :--- | :--- |
| `--loop <n>` | Plays a GIF `n` times and stops |
| `--timeout-ms <n>` | Plays a GIF for `n` milliseconds and stops |
| `--frame <n>` | Shows only frame `n` of a GIF, without playing it. The first one is 1 |
| `--copy` | Prints plain text, ready to copy and paste |
| `--colors <n>` | Number of colors: `24bit`, `256`, `16`, or `none`. By default, the ones that your terminal accepts |
| `--test` | Prints sample symbols and colors, to check your terminal. It needs no image |

It also accepts the [drawing options](#drawing-options). Without `--cols`, the drawing uses the width of the window, up to 120
characters.

Examples:

```bash
# play a GIF once
charify show --loop 1 ./animation.gif

# play a GIF for 5 seconds
charify show --timeout-ms 5000 ./animation.gif

# text to paste somewhere else, 40 characters wide
charify show --copy --cols 40 ./photo.png
```

### `convert`

Saves a drawing to a file, or prints it as JSON.

```text
charify convert [options] <file | folder | ->...
```

| Option | What it does |
| :--- | :--- |
| `--out <file>` | Creates this file. The extension chooses the [format](#file-formats) |
| `--overwrite` | Replaces the file if it already exists. Without it, that is an error |
| `--frame <n>` | Uses only frame `n` of a GIF. The first one is 1 |
| `--frames <which>` | `first` or `all` frames of a GIF. By default, `all` in files that can hold them, and `first` in text |
| `--format <list>` | What the JSON brings when there is no `--out`: `text`, `ansi`, `cells`, `html`, `png`, `gif`, or `webp`. Separate several with commas. Default: `text` |
| `--colors <n>` | Number of colors in `.ans` files and in `--format ansi`: `24bit`, `256`, `16`, or `none`. Default: `24bit` |
| `--recursive` | Includes the folders inside a folder |
| `--no-timeout` | Never gives up on a slow image. By default, each one has 15 seconds |
| `--pretty` | Breaks the JSON into lines, easier to read |

It also accepts the [drawing options](#drawing-options), the [image options](#image-options), and the [limits](#limits).

#### File Formats

| Extension | What is saved | Animated |
| :--- | :--- | :--- |
| `.png` | Image | No |
| `.gif` | Image with up to 256 colors in each frame | Yes |
| `.webp` | Image with all the colors and soft edges | Yes |
| `.html` | Web page | Yes |
| `.txt` | Text without color | No |
| `.ans` | Text with terminal colors. See it with `cat` | No |
| `.json` | A [saved drawing](#saved-drawings) | Yes |

Examples:

```bash
# image 800 pixels wide, with 60 characters in each row
charify convert --cols 60 --width 800 --out ./large.png ./photo.png

# animated drawing
charify convert --out ./drawing.webp ./animation.gif

# web page
charify convert --out ./drawing.html ./photo.png

# image that comes from another command
cat ./photo.png | charify convert -
```

#### Image Options

For `.png`, `.gif`, and `.webp`:

| Option | Default | What it does |
| :--- | :--- | :--- |
| `--width <n>` | 10 per character | Width in pixels, up to 16383 |
| `--height <n>` | follows the width | Height in pixels, up to 16383 |
| `--background <color>` | `auto` | Color behind the drawing: `transparent`, a color such as `#101820`, or `auto`, which is black, or white with `--light` |
| `--ink <color>` | `auto` | Color of the characters when `--color none` is used: a color such as `#ff8800`, or `auto`, which is white, or black with `--light` |

> **`--cols` or `--width`?** `--cols` is the number of characters, and `--width` is the size of the image. With both
> `--width` and `--height`, the drawing is centered; add `--stretch` to fill the whole image.

```bash
# sticker with a transparent background
charify convert --width 512 --height 512 --background transparent --out ./sticker.webp ./animation.gif

# orange drawing over dark blue
charify convert --color none --ink '#ff8800' --background '#101820' --out ./orange.png ./photo.png
```

#### HTML Options

| Option | What it does |
| :--- | :--- |
| `--fragment` | Writes only the drawing, to put inside a page of yours |
| `--embed-font` | Puts the font inside the page, so it looks the same on every computer |
| `--alt <text>` | Description for screen readers |

#### Several Images

Give several files or a folder. Each image becomes one line of JSON, and one that fails does not stop the others:

```bash
charify convert --recursive ./images ./photo.png
```

```text
{"ok":true,"file":"./images/a.png","data":{...}}
{"ok":false,"file":"./images/broken.png","error":{...}}
```

`--out` works with one image at a time.

#### Saved Drawings

A `.json` file keeps the finished drawing. `show` and `convert` open it like an image, without drawing again:

```bash
charify convert --cols 60 --out ./drawing.json ./animation.gif
charify show ./drawing.json
charify convert --out ./copy.webp ./drawing.json
```

> **Changing it later:** what can still change in a saved drawing is in [JSON Output](docs/OUTPUT.md#saved-drawings).

### `preview`

Shows methods on a sample image, with and without color.

```text
charify preview [options] <method>...
charify preview [options] --all
```

| Option | What it does |
| :--- | :--- |
| `--all` | Shows every method that your terminal can show |
| `--cols <n>` | Width of each drawing. Default: 40. A smaller one puts more of them side by side |

It also accepts the other [drawing options](#drawing-options), except `--algo` and `--color`.

```bash
# one method
charify preview xdog

# compare three
charify preview atkinson xdog quadrants

# all of them, small
charify preview --all --cols 20
```

> **Your own image:** `preview` always uses the sample. Use `charify show --algo <method>` to see a method on an image of yours.

### `methods`

Lists the methods as JSON. With a name, it shows the options and parameters of that method.

```bash
charify methods --pretty
charify methods xdog --pretty
```

Each method has a name, such as `atkinson`, and an ID, such as `DI09`. Every command accepts both.

### `config`

Prints every option with the value in use. With `--out`, it saves them to a file that you can edit and use again with
`--config`:

```bash
# save a style
charify config --algo xdog --cols 60 --out ./my-style.json

# use it
charify show --config ./my-style.json ./photo.png
```

`--overwrite` replaces a file that already exists. See [Configuration](#configuration).

### `worker`

Keeps one process open for another program, such as a bot or a server. It reads one JSON request per line and writes one JSON
response per line:

```bash
echo '{"id":"1","op":"convert","file_path":"./photo.png","options":{"cols":30}}' | charify worker
```

| Field | Meaning |
| :--- | :--- |
| `id` | Any value of yours. It comes back in the response, because responses may arrive out of order |
| `op` | What to do: `convert`, `methods`, `version`, or `ping` |
| `file_path` | Path of the image. Use `image_base64` to send the image itself |
| `options` | The [drawing options](#drawing-options), with `_` in the place of `-` |

All the fields, more examples, and how the worker closes are in
[Worker Protocol](docs/ARCHITECTURE.md#worker-protocol-charify-worker).

### `font`

Most methods use symbols that every terminal has. `sextants`, `octants`, `wedges`, `sextants-separated`, and `blocks-mixed` use
newer ones. If they appear as boxes or `?`, install the font that comes with the program:

| Command | What it does |
| :--- | :--- |
| `charify font install` | Copies the font to your fonts folder, on Linux and macOS. It needs no administrator |
| `charify font remove` | Removes it |
| `charify font path` | Tells where it goes, and if it is installed |
| `charify font export <folder>` | Writes the font to a folder that already exists. On Windows, open the file to install it |

Close the terminal, open it again, and check with `charify show --test`. If the symbols are still wrong, see
[Fonts](docs/FONTS.md).

> **Images never need a font:** PNG, GIF, and WebP files look the same everywhere.

> **Android / Termux:** `charify font install` has no effect there. See [Fonts](docs/FONTS.md#android-and-termux).

### `doctor`

Shows what the program found in your system: terminal size, colors, fonts, and neural networks. Include its output when you
report a problem.

```bash
charify doctor --pretty
```

### `completions`

Makes the Tab key complete commands, options, and methods. Add the line of your shell to its file:

| Shell | File | Line |
| :--- | :--- | :--- |
| bash | `~/.bashrc` | `source <(charify completions bash)` |
| zsh | `~/.zshrc`, after `compinit` | `source <(charify completions zsh)` |
| fish | `~/.config/fish/config.fish` | `charify completions fish \| source` |

---

## Choosing a Method

| Image | Methods to try |
| :--- | :--- |
| Photo | `atkinson`, `floyd-steinberg`, `ssim` |
| Drawing | `xdog`, `atkinson-outline`, `teed` |
| Logo | `otsu`, `quadrants-otsu` |
| GIF | `bayer`, `blue-noise`, `atkinson-memory` |

The first letters of the ID tell what a method draws with:

| ID | Draws with | Example |
| :--- | :--- | :--- |
| `DI` | Braille dots, for tones | `atkinson` |
| `CO` | Braille dots, for outlines | `xdog` |
| `GL` | Letters and punctuation | `ramp` |
| `BL` | Solid blocks. `density` uses braille | `quadrants` |
| `CR` | Colored blocks. They do not exist without color | `half-pixels` |
| `OT` | A slower search, or a neural network | `teed` |
| `TP` | Braille dots, for GIFs | `atkinson-memory` |

---

## Drawing Options

They work in `show`, `convert`, `preview`, `config`, and `worker`.

### Size

| Option | Default | What it does |
| :--- | :--- | :--- |
| `--cols <n>` | 30 | Width in characters. More characters, more detail |
| `--rows <n>` | follows the image | Height in characters |
| `--stretch` | off | Fills `--cols` and `--rows` exactly, even if the image is deformed |
| `--cell-height <n>` | 2 | Height of a character divided by its width, 0.5 to 4. Change it if the drawing looks stretched or flat |

With both `--cols` and `--rows`, the drawing keeps its shape and fits inside them.

### Method and Color

| Option | Default | What it does |
| :--- | :--- | :--- |
| `--algo <method>` | `atkinson` | The drawing method, by name or ID |
| `--light` | off | Draws for a light background |
| `--invert` | off | Swaps what is drawn and what is empty |
| `--color <from>` | `average` | Where the color of a character comes from: `average` uses its whole area, `dots` only the part that is drawn, and `none` removes the color |
| `--raw-color` | off | Keeps the original color, which looks darker. Normally it is made brighter, because part of each character is empty |

### Adjusting the Image

They change the image before it is drawn.

| Option | Default | What it does |
| :--- | :--- | :--- |
| `--contrast <n>` | 1.1 | Contrast, 0 to 10. 1 changes nothing |
| `--bright <n>` | 0 | Brightness, -1 to 1 |
| `--sharp <n>` | 0.8 | Sharpness, 0 to 10 |
| `--threshold <n>` | 0.5 | How bright a point must be to be drawn, 0 to 1. A higher value draws less |
| `--edge <n>` | 1 | Thickness of the lines in the outline methods, 0.3 to 5 |
| `--crop <what>` | `margins` | `margins` cuts plain borders, `subject` keeps only the [main subject](#neural-networks), and `none` keeps everything |
| `--simplify <how>` | `none` | Removes texture: `bilateral`, `guided`, `kuwahara`, or `l0` |
| `--local <n>` | 0.3 | Brings out details in dark and bright areas, 0 to 1 |
| `--local-mode <how>` | `stats` | How `--local` works: `stats` or `clahe` |
| `--levels <bool>` | `true` | Makes the darkest point black and the brightest one white |
| `--gray <how>` | `luma` | How colors become gray. `contrast` separates colors of the same brightness |
| `--resize <how>` | `area` | How the image is reduced: `area`, `lanczos`, `mitchell`, `linear`, or `content` |

```bash
# thicker lines and more contrast
charify show --algo xdog --edge 1.5 --contrast 1.4 ./photo.png
```

### Neural Networks

Three options use small neural networks. They run on your computer, and the image is not sent anywhere. They are slower than the
others.

| Option | What it does |
| :--- | :--- |
| `--crop subject` | Finds the main subject and removes the background. It works with any method |
| `--algo teed` | Draws the outlines as a person would |
| `--algo deepaa` | Draws the outlines with Japanese letters, as in Shift_JIS art. Save it as an image or HTML: a terminal cannot line up these letters |

```bash
charify show --crop subject ./photo.png
charify convert --algo deepaa --out ./letters.png ./photo.png

# a GIF may take more than the 15 seconds of the limit
charify convert --crop subject --no-timeout --out ./subject.webp ./animation.gif
```

### Method Parameters

Some methods have settings of their own, called parameters. `--set` changes one of them, and may be used several times:

```bash
charify show --algo xdog --set xdog.strength=12 --set xdog.ink=0.3 ./photo.png
```

`xdog` is the method, `strength` is the parameter, and `12` is the value. All of them are in
[Parameters](docs/PARAMETERS.md).

---

## Configuration

An option can come from four places. If it is in more than one, the first of this list wins:

1. The command line: `--cols 60`.
2. An environment variable: `CHARIFY_COLS=60`.
3. A configuration file: `--config ./my-style.json`.
4. The default.

### Configuration File

[`charify config`](#config) creates it. The names are the ones of the options, with `_` in the place of `-`, and you can keep only
the ones that you want to change:

```json
{
  "cols": 60,
  "algo": "xdog",
  "background": "transparent",
  "params": {
    "xdog": { "strength": 12 }
  }
}
```

A wrong name or value is an error that tells what is accepted. `--config` also takes the JSON itself, in quotes:

```bash
charify show --config '{"cols":60,"algo":"xdog"}' ./photo.png
```

The file accepts the drawing and image options. File names, `--overwrite`, and limits stay out of it.

### Limits

They stop an image from using too much time or memory. 0 removes a limit, except in `--concurrency`.

| Option | Default | What it limits |
| :--- | :--- | :--- |
| `--timeout-ms <n>` | 15000 | Time for each image in `convert` and `worker`, in milliseconds. `--no-timeout` removes it |
| `--max-bytes <n>` | 26214400 | Size of the input file, in bytes |
| `--max-pixels <n>` | 40000000 | Pixels in each frame, of the input and of the image created |
| `--max-frames <n>` | 1000 | Frames read from a GIF. The rest is cut, with a warning |
| `--max-side <n>` | 400 | Columns or rows of a drawing |
| `--concurrency <n>` | processor cores | Images and frames drawn at the same time, 1 to 256. A lower number uses less memory |
| `--shutdown-timeout-ms <n>` | 10000 | Time that a `worker` waits for its last requests when it is told to close |

### Environment Variables

| Variable | Same as |
| :--- | :--- |
| `CHARIFY_CONFIG` | `--config` |
| `CHARIFY_COLS`, `CHARIFY_ROWS` | `--cols`, `--rows` |
| `CHARIFY_ALGO` | `--algo` |
| `CHARIFY_COLOR` | `--color` |
| `CHARIFY_LIGHT` | `--light` |
| `CHARIFY_PRETTY` | `--pretty` |
| `CHARIFY_PROCESS_TIMEOUT_MS` | `--timeout-ms` of `convert` and `worker` |
| `CHARIFY_MAX_INPUT_BYTES` | `--max-bytes` |
| `CHARIFY_MAX_PIXELS` | `--max-pixels` |
| `CHARIFY_MAX_FRAMES` | `--max-frames` |
| `CHARIFY_MAX_SIDE` | `--max-side` |
| `CHARIFY_MAX_CONCURRENCY` | `--concurrency` |
| `CHARIFY_SHUTDOWN_TIMEOUT_MS` | `--shutdown-timeout-ms` |
| `CHARIFY_NETWORKS_DIR` | Folder of the neural networks in a lite version. Default: `~/.local/share/charify/networks`, or `%LOCALAPPDATA%\charify\networks` on Windows |

---

## Troubleshooting

| Problem | What to do |
| :--- | :--- |
| The drawing looks like a negative | Your background is light: add `--light` |
| I cannot recognize the image | Use more characters, such as `--cols 80`, or [another method](#choosing-a-method) |
| The background is full of dots | Add `--crop subject`, or raise `--contrast` |
| Boxes or `?` in the place of the drawing | Run [`charify font install`](#font), or use a braille method such as `atkinson` |
| Small circles fill the whole drawing | The font of your terminal draws the empty braille dots. See [Fonts](docs/FONTS.md#circles-in-the-place-of-empty-dots) |
| The drawing is stretched or flat | Change `--cell-height`: more than 2 if it is too tall, less if it is too flat |
| `ERR_PROCESS_TIMEOUT` | The image took more than 15 seconds: add `--no-timeout` |
| `ERR_NETWORK_MISSING` | You have the lite version: [add the neural networks](#full-or-lite) |
| `ERR_OUTPUT_FAILED` because the file exists | Choose another name, or add `--overwrite` |

When something fails, the answer has an error code and the reason, and the program exits with 1:

```json
{
  "ok": false,
  "error": {
    "code": "ERR_INVALID_INPUT",
    "message": "ERR_INVALID_INPUT: image file is empty"
  }
}
```

[Error Codes](docs/ERROR_CODES.md) explains each one.

---

## Rust Library

Add it to your project:

```bash
cargo add --git https://github.com/Irithell/charify
```

This draws every frame of a GIF, 30 characters wide:

```rust
use charify::{Converter, Limits, Options};

let options = Options { cols: Some(30), algo: "xdog".into(), ..Options::default() };
let mut converter = Converter::new(options.clone())?;
for frame in charify::open("photo.gif".as_ref(), &Limits::default(), &options)? {
    let grid = converter.convert(&frame?)?;
    println!("{}", charify::text(&grid)?);
}
```

| Item | What it does |
| :--- | :--- |
| `Converter` | Draws the frames of one image. Create another one for another image |
| `Converter::convert_all` | Draws several frames at the same time |
| `Converter::stop_at` | Sets a time limit |
| `Options::params` | Changes a parameter, as in `options.params.set("xdog", "strength", 12)` |
| `charify::picture` | Makes a PNG, GIF, or WebP |
| `charify::read_drawing` | Opens a saved drawing |

To leave the neural networks out, use `default-features = false`.

---

## Documentation

| Document | Scope |
| :--- | :--- |
| [![Architecture and Protocol](https://img.shields.io/badge/Architecture_and_Protocol-1e1e2e?style=flat-square&logo=readthedocs&logoColor=89b4fa)](docs/ARCHITECTURE.md) | How the program works inside, and the worker protocol |
| [![JSON Output](https://img.shields.io/badge/JSON_Output-1e1e2e?style=flat-square&logo=readthedocs&logoColor=fab387)](docs/OUTPUT.md) | Every field of the response, and saved drawings |
| [![Error Codes](https://img.shields.io/badge/Error_Codes-1e1e2e?style=flat-square&logo=readthedocs&logoColor=f38ba8)](docs/ERROR_CODES.md) | Every error and warning, its cause, and what to check |
| [![Parameters](https://img.shields.io/badge/Parameters-1e1e2e?style=flat-square&logo=readthedocs&logoColor=a6e3a1)](docs/PARAMETERS.md) | Every number of the methods and of the preparation, with its default and range |
| [![Fonts](https://img.shields.io/badge/Fonts-1e1e2e?style=flat-square&logo=readthedocs&logoColor=cba6f7)](docs/FONTS.md) | What to do when symbols are missing or wrong |
| [![Changelog](https://img.shields.io/badge/Changelog-1e1e2e?style=flat-square&logo=readthedocs&logoColor=94e2d5)](CHANGELOG.md) | What changed in each version |
| [![Third-Party Licenses](https://img.shields.io/badge/Third--Party_Licenses-1e1e2e?style=flat-square&logo=readthedocs&logoColor=f9e2af)](THIRD_PARTY_LICENSES.txt) | Fonts, networks, and libraries inside the program |

## Contributing

1. Run `cargo fmt` and `cargo clippy --all-targets`.
2. Run the tests: `cargo test --release`.
3. Open an issue or pull request describing the change. For a drawing that came out wrong, include the image, the command,
   and the output of `charify doctor`.

## License

[MIT](LICENSE)
