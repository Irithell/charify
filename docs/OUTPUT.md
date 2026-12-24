<h1 align="center">JSON Output</h1>

<p align="center">
  <a href="../README.md"><img src="https://img.shields.io/badge/README-1e1e2e?style=flat-square&logo=github&logoColor=cdd6f4" alt="README" /></a>
  <a href="ARCHITECTURE.md"><img src="https://img.shields.io/badge/Architecture-1e1e2e?style=flat-square&logo=readthedocs&logoColor=89b4fa" alt="Architecture" /></a>
  <a href="OUTPUT.md"><img src="https://img.shields.io/badge/JSON_Output-fab387?style=flat-square&logo=readthedocs&logoColor=181825" alt="JSON Output" /></a>
  <a href="ERROR_CODES.md"><img src="https://img.shields.io/badge/Error_Codes-1e1e2e?style=flat-square&logo=readthedocs&logoColor=f38ba8" alt="Error Codes" /></a>
  <a href="PARAMETERS.md"><img src="https://img.shields.io/badge/Parameters-1e1e2e?style=flat-square&logo=readthedocs&logoColor=a6e3a1" alt="Parameters" /></a>
  <a href="FONTS.md"><img src="https://img.shields.io/badge/Fonts-1e1e2e?style=flat-square&logo=readthedocs&logoColor=cba6f7" alt="Fonts" /></a>
</p>

---

## Table of Contents

<div align="center">

[![Response](https://img.shields.io/badge/Response-1e1e2e?style=for-the-badge&labelColor=89b4fa&color=181825)](#response)
[![Fields](https://img.shields.io/badge/Fields-1e1e2e?style=for-the-badge&labelColor=b4befe&color=181825)](#fields)
[![Files](https://img.shields.io/badge/Files-1e1e2e?style=for-the-badge&labelColor=cba6f7&color=181825)](#files)
[![Saved Drawings](https://img.shields.io/badge/Saved_Drawings-1e1e2e?style=for-the-badge&labelColor=a6e3a1&color=181825)](#saved-drawings)

</div>

---

Every command except `show`, `preview`, `completions`, and `help` answers with JSON. `ok` tells whether it worked: then the result
is in `data`, or else the reason is in `error`.

## Response

`charify convert --pretty ./photo.png` prints:

```json
{
  "ok": true,
  "data": {
    "cols": 3,
    "rows": 2,
    "algo": "atkinson",
    "background": "dark",
    "frames": [
      {
        "ms": 0,
        "text": "⢸⣟⣾\n⢸⠉⠜"
      }
    ]
  }
}
```

`--format` chooses what each frame brings: `text`, `ansi` (text with terminal colors), and `cells` (characters and colors apart).
`html`, `png`, `gif`, and `webp` come once for the whole drawing. Only one of the three image formats can be asked for at a time.

## Fields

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

## Files

With `--out`, the response tells what was written, and does not bring the drawing:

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

## Saved Drawings

A `.json` file made with `--out`, or a whole response of `--format cells`, can be opened again by `show`, `convert`, and the worker.
Text, HTML, and images cannot: they no longer have the cells.

- `--frame`, `--frames`, `--colors`, `--stretch`, and the [image options](../README.md#image-options) still work.
- An option that would change the drawing, such as `--cols` or `--algo`, only gives `WARN_UNUSED_OPTION`.
- The colors were chosen for a dark or a light background, and another `--background` does not change them.
- In HTML the drawing gets a little flatter, because the lines have another height. Save it with `--cell-height 1.83` to avoid that.
- `show` cuts the right and the bottom of an animation that is larger than the window.
- The file may come from someone else: sizes and colors are checked, and characters that could control a terminal are refused.
