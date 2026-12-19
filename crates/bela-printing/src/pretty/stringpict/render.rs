//! A picture as the final string (SymPy's `stringPict.render`): wider
//! pictures are cut into screens of `num_columns` columns, one after the
//! other, with arrows marking where a line continues.

use super::Pict;
use crate::pretty::symbology::line_width;

/// How a picture is rendered.
#[derive(Clone, Copy, Debug)]
pub struct Render {
    /// `wrap_line`: cut wide pictures.
    pub wrap: bool,
    /// The width to cut at (0 or less for 80).
    pub columns: i64,
    /// Draw the continuation arrows in Unicode.
    pub unicode: bool,
}

/// The pieces of `line` that fit in `ncols` columns with the continuation
/// marks.
fn chunks(line: &str, ncols: i64, start_mark: &str, end_mark: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut prefix = "";
    let mut width = line_width(end_mark) as i64;
    let mut start = 0;
    for (i, &c) in chars.iter().enumerate() {
        let wx = line_width(c.encode_utf8(&mut [0; 4])) as i64;
        if width + wx > ncols {
            let piece: String = chars[start..i].iter().collect();
            out.push(format!("{prefix}{piece}{end_mark}"));
            prefix = start_mark;
            width = line_width(&format!("{prefix}{end_mark}")) as i64;
            start = i;
        }
        width += wx;
    }
    let piece: String = chars[start..].iter().collect();
    out.push(format!("{prefix}{piece}"));
    out
}

impl Pict {
    /// The picture as a string, wrapped as `r` says.
    pub fn render(&self, r: Render) -> String {
        if !r.wrap {
            return self.joined();
        }
        let ncols = if r.columns <= 0 { 80 } else { r.columns };
        if self.width() <= ncols {
            return self.joined();
        }
        let (start, end) = if r.unicode {
            ("\u{21aa} ", " \u{21aa}")
        } else {
            ("> ", " >")
        };
        let lines: Vec<Vec<String>> = self
            .picture
            .iter()
            .map(|l| chunks(l, ncols, start, end))
            .collect();
        let screens = lines.iter().map(Vec::len).min().unwrap_or(0);
        (0..screens)
            .map(|k| {
                lines
                    .iter()
                    .map(|l| l[k].as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}
