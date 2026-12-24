<h1 align="center">Fonts</h1>

<p align="center">
  <a href="../README.md"><img src="https://img.shields.io/badge/README-1e1e2e?style=flat-square&logo=github&logoColor=cdd6f4" alt="README" /></a>
  <a href="ARCHITECTURE.md"><img src="https://img.shields.io/badge/Architecture-1e1e2e?style=flat-square&logo=readthedocs&logoColor=89b4fa" alt="Architecture" /></a>
  <a href="OUTPUT.md"><img src="https://img.shields.io/badge/JSON_Output-1e1e2e?style=flat-square&logo=readthedocs&logoColor=fab387" alt="JSON Output" /></a>
  <a href="ERROR_CODES.md"><img src="https://img.shields.io/badge/Error_Codes-1e1e2e?style=flat-square&logo=readthedocs&logoColor=f38ba8" alt="Error Codes" /></a>
  <a href="PARAMETERS.md"><img src="https://img.shields.io/badge/Parameters-1e1e2e?style=flat-square&logo=readthedocs&logoColor=a6e3a1" alt="Parameters" /></a>
  <a href="FONTS.md"><img src="https://img.shields.io/badge/Fonts-cba6f7?style=flat-square&logo=readthedocs&logoColor=181825" alt="Fonts" /></a>
</p>

---

## Table of Contents

<div align="center">

[![How It Works](https://img.shields.io/badge/How_It_Works-1e1e2e?style=for-the-badge&labelColor=89b4fa&color=181825)](#how-it-works)
[![Missing Symbols](https://img.shields.io/badge/Missing_Symbols-1e1e2e?style=for-the-badge&labelColor=b4befe&color=181825)](#missing-symbols)
[![Circles in the Place of Empty Dots](https://img.shields.io/badge/Circles_in_the_Place_of_Empty_Dots-1e1e2e?style=for-the-badge&labelColor=cba6f7&color=181825)](#circles-in-the-place-of-empty-dots)
[![Preferring the Font](https://img.shields.io/badge/Preferring_the_Font-1e1e2e?style=for-the-badge&labelColor=a6e3a1&color=181825)](#preferring-the-font)
[![Android and Termux](https://img.shields.io/badge/Android_and_Termux-1e1e2e?style=for-the-badge&labelColor=94e2d5&color=181825)](#android-and-termux)
[![Containers and Web Consoles](https://img.shields.io/badge/Containers_and_Web_Consoles-1e1e2e?style=for-the-badge&labelColor=f9e2af&color=181825)](#containers-and-web-consoles)
[![HTML](https://img.shields.io/badge/HTML-1e1e2e?style=for-the-badge&labelColor=fab387&color=181825)](#html)

</div>

---

## How It Works

`charify` sends characters, and the terminal draws them with a font. The font that matters is the one of the computer whose screen
you look at, even when `charify` runs on another one.

This prints a sample of each kind of symbol:

```bash
charify show --test
```

Text, terminal colors, and HTML depend on a font. PNG, GIF, and WebP files do not.

## Missing Symbols

If some samples appear as boxes or `?`, no font has them.

1. Install the font that comes with the program, `charify-symbols.ttf`, of 75 kB. It has every block and braille character:

   | System | What to do |
   | :--- | :--- |
   | Linux and macOS | Run `charify font install` |
   | Windows | Run `charify font export .` and open the file |
   | Android | See [Android and Termux](#android-and-termux) |

2. Close every window of the terminal and open it again.
3. Run `charify show --test`. If nothing changed, look for a list of fallback fonts in the settings of the terminal and add
   `Charify Symbols` to it.

On Linux, `charify doctor` lists in `fonts.missing_symbols` what no installed font has. It only knows the fonts of the system where
it runs: a terminal in Flatpak, for example, may have others.

## Circles in the Place of Empty Dots

Some fonts, such as FreeMono, draw the empty braille dots as small circles, which hide the drawing. When the font of your terminal
has no braille, the system may choose one of these.

1. Run `charify font install` on the computer whose screen you look at.
2. In the settings of the terminal, choose a font that has braille, or add `Charify Symbols` as a fallback.
3. If there is no such setting, [make the terminal prefer the font](#preferring-the-font).

On Linux, `fonts.braille` in `charify doctor` tells which font gives the braille, and whether it draws the empty dots.

## Preferring the Font

Many Linux terminals choose fonts with fontconfig, which accepts rules. This writes the font and a rule named
`60-charify-symbols.conf` to the current folder:

```bash
charify font export .
```

1. Copy the rule to `~/.config/fontconfig/conf.d/`. An isolated terminal, such as one from Flatpak, has a configuration folder of
   its own.
2. In the settings of the terminal, choose a font by its name, not the generic `monospace`. The rule covers the monospaced fonts
   that were installed when you exported it.
3. Close every window of the terminal and open it again.

`charify` never puts the rule in place by itself.

## Android and Termux

Termux reads a single font, `~/.termux/font.ttf`, so `charify font install` has no effect there. Most methods work without another
font. For the ones that use newer symbols, such as `octants`:

1. Keep a copy of the font that you have, if there is one:

   ```text
   cp ~/.termux/font.ttf ~/font-backup.ttf
   ```

2. Replace it with the font of `charify`:

   ```text
   mkdir -p ~/.termux
   charify font export ~
   mv ~/charify-symbols.ttf ~/.termux/font.ttf
   termux-reload-settings
   ```

Every symbol appears, but the letters come from the Android fonts and look a little different, and the icons of a Nerd Font
disappear. To go back, copy `~/font-backup.ttf` over `~/.termux/font.ttf`, or delete that file if you had none, and run
`termux-reload-settings`.

## Containers and Web Consoles

A font inside a container changes nothing: the browser or terminal of the person who looks draws the characters. In a console that
shows whole lines only, an animation piles up; use `charify show --frame 1`.

## HTML

A page uses the fonts of whoever opens it. `--embed-font` puts the font inside the page, which adds from 60 to 420 kB:

```bash
charify convert --algo octants --embed-font --out ./octants.html ./photo.png
```
