//! A web page, or a part of one, that plays by itself.

use crate::{Cell, Grid, base64, font};
use std::{collections::BTreeSet, fmt::Write};

/// Height of a cell divided by its width in the page: a line of 1.1 over a letter of 0.6, both set by its style.
pub const HTML_CELL_HEIGHT: f64 = 1.1 / 0.6;

const STYLE: &str = ".charify{display:inline-block;margin:0;padding:.5em;font:14px/1.1 \"Charify Symbols\",Hack,\"Charify Katakana\",Menlo,Consolas,\
\"DejaVu Sans Mono\",\"Liberation Mono\",monospace;white-space:pre;letter-spacing:0;text-align:left}\
.charify.dark{background:#000;color:#fff}.charify.light{background:#fff;color:#000}\
.charify.fixed span{display:inline-block;width:1ch;height:1.1em;vertical-align:top;overflow:hidden}";

/// Each letter has the width that its method gave it, so the drawing lines up even in another font.
const LETTERS: &str = ".charify.letters{font:16px/18px Saitamaar,Monapo,IPAMonaPGothic,\"MS PGothic\",sans-serif}\
.charify.letters span{display:inline-block;height:18px;vertical-align:top}";

/// Plays the frames in turn. For people who asked the system for less movement, it shows the first one and a button.
const SCRIPT: &str = "{const s=document.currentScript,p=s.previousElementSibling.previousElementSibling,\
f=JSON.parse(s.previousElementSibling.textContent);let i=0;\
const next=()=>{i=(i+1)%f.length;p.innerHTML=f[i][1];setTimeout(next,f[i][0])},play=()=>setTimeout(next,f[0][0]);\
if(matchMedia('(prefers-reduced-motion: reduce)').matches){const b=document.createElement('button');\
b.textContent='Play animation';b.onclick=()=>{b.remove();play()};s.after(b)}else play()}";

/// Returns a page in one file, with its own background; with `fragment`, only the part to paste in another page.
///
/// `embed_font` puts inside it the fonts of its characters, and then it looks the same on every computer. `alt` is the
/// description for screen readers. The grids should be drawn with [`HTML_CELL_HEIGHT`].
pub fn html(frames: &[Grid], fragment: bool, alt: Option<&str>, embed_font: bool) -> String {
    let Some(first) = frames.first() else {
        return String::new();
    };
    let theme = if first.light { "light" } else { "dark" };
    let (kind, more) = match first.method {
        m if m.is_proportional() => (" letters", LETTERS),
        m if m.mixes_widths() => (" fixed", ""),
        _ => ("", ""),
    };
    let alt = escape(alt.unwrap_or("Image drawn with characters"));
    let mut body = format!(
        "<style>{}{STYLE}{more}</style>\n<pre class=\"charify {theme}{kind}\" role=\"img\" aria-label=\"{alt}\">{}</pre>",
        match embed_font {
            true => faces(frames),
            false => String::new(),
        },
        drawing(first)
    );
    if frames.len() > 1 {
        let list: Vec<_> = frames.iter().map(|g| (g.ms, drawing(g))).collect();
        // "<" never appears inside the data, so nothing in it can close the script
        let data = serde_json::json!(list).to_string().replace('<', "\\u003c");
        let _ = write!(
            body,
            "<script type=\"application/json\">{data}</script><script>{SCRIPT}</script>"
        );
    }
    if fragment {
        return body;
    }
    let back = if first.light { "#fff" } else { "#000" };
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width\">\n<title>{alt}</title>\n\
         <style>body{{margin:0;background:{back}}}button{{display:block;margin:1em}}</style>\n</head>\n<body>\n{body}\n</body>\n</html>"
    )
}

/// Returns the fonts that the characters of the drawing need, for the style of the page.
fn faces(frames: &[Grid]) -> String {
    let letters = frames.iter().flat_map(|g| g.lines.iter().flatten());
    let cells = frames.iter().flat_map(|g| &g.cells);
    let used: BTreeSet<char> = cells
        .map(|c| c.char)
        .chain(letters.map(|l| l.cell.char))
        .collect();
    let proportional = frames[0].method.is_proportional();
    // whole pixels, or thin lines appear between the blocks; the glyphs are a little wider
    let column = ".charify.fixed span{width:8px!important}";
    let face = |(name, file): (&str, &[u8])| {
        let data = base64::encode(file);
        format!("@font-face{{font-family:\"{name}\";src:url(data:font/ttf;base64,{data})}}")
    };
    let faces: String = (font::files_for(&used, proportional).into_iter())
        .map(face)
        .collect();
    faces + column
}

fn drawing(grid: &Grid) -> String {
    let mut out = String::new();
    for (y, row) in grid.lines.iter().enumerate() {
        if y > 0 {
            out.push('\n');
        }
        for l in row {
            let color = l.cell.fg.filter(|_| !l.cell.char.is_whitespace());
            let color = color.map(|[r, g, b]| format!(";color:#{r:02x}{g:02x}{b:02x}"));
            let (width, char) = (l.end - l.start, escape(&l.cell.char.to_string()));
            let color = color.unwrap_or_default();
            let _ = write!(out, "<span style=\"width:{width}px{color}\">{char}</span>");
        }
    }
    let fixed = grid.method.mixes_widths();
    for (y, row) in grid.cells.chunks(grid.cols).enumerate() {
        if y > 0 {
            out.push('\n');
        }
        if fixed {
            row.iter()
                .for_each(|c| span(&mut out, std::slice::from_ref(c)));
        } else {
            // a blank cell takes the color of the one before it, so equal neighbors stay in one piece
            row.chunk_by(|a, b| b.is_blank() || (a.fg, a.bg) == (b.fg, b.bg))
                .for_each(|run| span(&mut out, run));
        }
    }
    out
}

fn span(out: &mut String, run: &[Cell]) {
    let text = escape(&run.iter().map(|c| c.char).collect::<String>());
    let mut style = String::new();
    if let Some([r, g, b]) = run[0].fg.filter(|_| !run.iter().all(Cell::is_blank)) {
        let _ = write!(style, "color:#{r:02x}{g:02x}{b:02x}");
    }
    // painted by the page, full blocks leave no thin lines between them
    let solid = run[0].fg.filter(|_| run.iter().all(|c| c.char == '█'));
    if let Some([r, g, b]) = run[0].bg.or(solid) {
        let _ = write!(style, ";background:#{r:02x}{g:02x}{b:02x}");
    }
    let _ = if style.is_empty() {
        write!(out, "<span>{text}</span>")
    } else {
        write!(out, "<span style=\"{style}\">{text}</span>")
    };
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
