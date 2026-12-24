# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-24

### Added

- Programs for macOS, on Apple Silicon and Intel, and for Windows x86_64, with and without the neural networks.
- `install.sh` installs on macOS and on Android, in Termux.
- `install.ps1`, the installer for Windows: `irm https://github.com/Irithell/charify/releases/latest/download/install.ps1 | iex`.
- Documents about the JSON output, the fonts, the architecture, the error codes, and the parameters.

### Changed

- The README was rewritten: a guide in five steps, one section for each command, and a table of common problems.

## [0.1.0] - 2026-12-23

### Added

- 64 drawing methods, 16 preparation steps, and color corrected for dark backgrounds.
- Neural networks: `--crop subject`, `teed`, and `deepaa`, whose weights can stay out of the program and be installed later.
- Saved drawings: `--out drawing.json` keeps every frame, and `show`, `convert`, and the worker read it back.
- Frames of an animation converted at the same time, with the same result.
- `charify font`, a font with every symbol of the program, with a rule to make a terminal prefer it, and `--embed-font` for HTML.
- `--no-timeout`, for long animations.
- `charify convert`: JSON with text, terminal colors, cells, or HTML; batches of files and directories; `--out` files.
- PNG, GIF, and WebP output, in any size, animated and with transparency.
- Configuration in JSON, from a file or in the command; `charify config`; and every number of the methods as a parameter.
- Size by columns, rows, or both, and warnings about options that change nothing.
- `charify show`: draws in the terminal and plays animations, forever or until `--loop` or `--timeout-ms`.
- `charify preview`: one or more methods, or all of them, on a sample image, with color and without it.
- `charify worker`: one JSON request per line, with limits and an orderly shutdown.
- `charify methods`, `config`, `doctor`, `version`, `completions`, and `help`.
- `install.sh`, and Linux programs that need nothing from the system, with and without the networks.
- `CHARIFY_*` environment variables.
- `supports` in `charify methods`, and `ERR_UNSUPPORTED_FEATURE` when a method cannot do what was asked.
- Library with `Converter`, `Grid`, and the same outputs.
