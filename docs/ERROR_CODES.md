<h1 align="center">Error Codes</h1>

<p align="center">
  <a href="../README.md"><img src="https://img.shields.io/badge/README-1e1e2e?style=flat-square&logo=github&logoColor=cdd6f4" alt="README" /></a>
  <a href="ARCHITECTURE.md"><img src="https://img.shields.io/badge/Architecture-1e1e2e?style=flat-square&logo=readthedocs&logoColor=89b4fa" alt="Architecture" /></a>
  <a href="OUTPUT.md"><img src="https://img.shields.io/badge/JSON_Output-1e1e2e?style=flat-square&logo=readthedocs&logoColor=fab387" alt="JSON Output" /></a>
  <a href="ERROR_CODES.md"><img src="https://img.shields.io/badge/Error_Codes-f38ba8?style=flat-square&logo=readthedocs&logoColor=181825" alt="Error Codes" /></a>
  <a href="PARAMETERS.md"><img src="https://img.shields.io/badge/Parameters-1e1e2e?style=flat-square&logo=readthedocs&logoColor=a6e3a1" alt="Parameters" /></a>
  <a href="FONTS.md"><img src="https://img.shields.io/badge/Fonts-1e1e2e?style=flat-square&logo=readthedocs&logoColor=cba6f7" alt="Fonts" /></a>
</p>

---

## Table of Contents

<div align="center">

[![Errors](https://img.shields.io/badge/Errors-1e1e2e?style=for-the-badge&labelColor=89b4fa&color=181825)](#errors)
[![Warnings](https://img.shields.io/badge/Warnings-1e1e2e?style=for-the-badge&labelColor=b4befe&color=181825)](#warnings)

</div>

---

Every failure is a JSON object with `ok: false` and an `error` object that has a `code` and a `message`. The `message` always
starts with the code, followed by details.

```json
{
  "ok": false,
  "error": {
    "code": "ERR_INVALID_INPUT",
    "message": "ERR_INVALID_INPUT: image file is empty"
  }
}
```

In the command line, an error makes the process exit with 1. In the worker, the request receives the same object with its
`id`, and the worker keeps running. See [Worker Protocol](ARCHITECTURE.md#worker-protocol-charify-worker).

## Errors

| Code | Cause | What to check |
| :--- | :--- | :--- |
| `ERR_INVALID_CONFIG` | A flag, variable, parameter, or JSON option has an invalid value or unknown name; the configuration file is missing or is not valid JSON; `--out` has an unknown extension; `--frame` is past the end | The value named in the message and the [configuration table](../README.md#configuration) |
| `ERR_INCOMPATIBLE` | Two valid options do not work together, such as `--frame` and `--frames all`; a letter is not in the fonts of the program | The message says which one to change |
| `ERR_UNSUPPORTED_FEATURE` | The method cannot do what was asked: `animation`, `text`, `ansi`, `cells`, `terminal`, `color_none` (drawing without color), or `color_dots` | `supports` in `charify methods`, which lists what each method does |
| `ERR_NETWORK_MISSING` | A build without the neural networks was asked for `--crop subject`, `teed`, or `deepaa`, and the file is missing, damaged, or from another version | The path in the message and `networks` in `charify doctor` |
| `ERR_INVALID_REQUEST` | Unknown command, flag, or `op`; malformed JSON; unknown request field | The command name, or that each line is valid JSON |
| `ERR_INVALID_INPUT` | The image is missing, empty, unreadable, or larger than `--max-bytes`; invalid Base64; a directory without images; a [saved drawing](../README.md#saved-drawings) without cells, or changed by hand in a wrong way | The path and the size of the file, or what the message says about the drawing |
| `ERR_UNSUPPORTED_FORMAT` | The content is not PNG, JPEG, WebP, BMP, or GIF. The extension does not matter | Convert the file first |
| `ERR_DECODE_FAILED` | The file is incomplete or damaged | Open it in another program |
| `ERR_TOO_LARGE` | The image has more than `--max-pixels`, the drawing would pass `--max-side`, or the output image would pass `--max-pixels` | The limit in the message; fewer `--cols` for a very tall image |
| `ERR_OUTPUT_FAILED` | The file could not be written or already exists, the terminal failed, or `charify font install` does not know the fonts folder of the system | Permissions, free space, or `--overwrite` |
| `ERR_PROCESS_TIMEOUT` | The image took longer than `--timeout-ms` | Fewer columns, a lighter method, a higher limit, or `--no-timeout` |
| `ERR_SHUTTING_DOWN` | The worker got a signal before the request finished | Send it again to a running worker |

## Warnings

A warning does not stop the conversion. It comes in `warnings`, next to `data`; `show` and `preview` write it to stderr.

| Code | When | What to do |
| :--- | :--- | :--- |
| `WARN_UNUSED_OPTION` | A flag, `--set`, or worker option changes nothing with this method and the other options, with a saved drawing, or when nothing plays | See what it uses with `charify methods <name>` |
| `WARN_FRAMES_CUT` | The animation has more than `--max-frames` | Raise the limit to see the rest |
| `WARN_FLAT_IMAGE` | The image has almost no contrast | The drawing may be empty; raise `--contrast` |
| `WARN_FONT_NEEDED` | The method uses symbols that many fonts lack (`needs_font` in `charify methods`) | Check yours with `charify show --test`, and add them with [`charify font install`](FONTS.md) |
| `WARN_PROPORTIONAL_FONT` | Text of `deepaa`, whose letters have different widths | Show it in Saitamaar, MS PGothic, or another font with the same widths, or use HTML or an image |
| `WARN_FONT_RULE` | `charify font remove` found a fontconfig rule with the name of its own, written by someone else, and left it there | Delete it yourself if it is not needed |
| `WARN_METHOD_SKIPPED` | `charify preview --all` left out a method that this terminal cannot show, or whose network is missing | The message tells where to see it |
| `WARN_NEEDS_ANIMATION` | `charify preview` of a method made for animations | See it with `charify show --algo <name>` and a GIF |
