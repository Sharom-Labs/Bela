//! TableForm's text layout, independent of the host's mutable view.
fn center(s: &str, width: usize) -> String {
    let len = s.chars().count();
    if len >= width {
        return s.to_string();
    }
    let marg = width - len;
    let left = marg / 2 + (marg & width & 1);
    format!("{}{s}{}", " ".repeat(left), " ".repeat(marg - left))
}
fn pad(s: &str, align: char, width: usize) -> String {
    let n = s.chars().count();
    if n >= width {
        return s.to_string();
    }
    let fill = " ".repeat(width - n);
    if align == 'l' {
        format!("{s}{fill}")
    } else {
        format!("{fill}{s}")
    }
}
pub fn std_align(a: &str) -> String {
    let a = a.trim().to_lowercase();
    match a.as_str() {
        "left" | "<" => "l".into(),
        "right" | ">" => "r".into(),
        "center" | "^" => "c".into(),
        _ => a,
    }
}
pub fn text(
    w: usize,
    mut lines: Vec<Vec<String>>,
    rows_heading: Option<Vec<String>>,
    cols_heading: Option<Vec<String>>,
    head_align: char,
    aligns: &[char],
    wipe: bool,
) -> String {
    let mut widths = vec![0usize; w];
    for row in &mut lines {
        for (i, s) in row.iter_mut().enumerate().take(w) {
            if wipe && s == "0" {
                *s = " ".into();
            }
            widths[i] = widths[i].max(s.chars().count());
        }
    }
    let head_width = rows_heading
        .as_ref()
        .map(|h| h.iter().map(|x| x.chars().count()).max().unwrap_or(0));
    if let Some(c) = &cols_heading {
        for (i, s) in c.iter().enumerate() {
            widths[i] = widths[i].max(s.chars().count());
        }
    }
    let format = |row_head: Option<String>, cells: Vec<String>| {
        let mut parts = Vec::new();
        if let (Some(hw), Some(h)) = (head_width, row_head) {
            parts.push(pad(&h, head_align, hw));
            parts.push("|".into());
        }
        for (j, c) in cells.iter().enumerate() {
            parts.push(pad(c, aligns[j], widths[j]));
        }
        parts.join(" ") + "\n"
    };
    let mut s = String::new();
    if let Some(c) = cols_heading {
        let first = format(head_width.map(|_| String::new()), c);
        s.push_str(&first);
        s.push_str(&"-".repeat(first.chars().count() - 1));
        s.push('\n');
    }
    for (i, line) in lines.into_iter().enumerate() {
        let cells = line
            .into_iter()
            .enumerate()
            .map(|(j, l)| {
                if aligns[j] == 'c' {
                    center(&l, widths[j])
                } else {
                    l
                }
            })
            .collect();
        let head = rows_heading.as_ref().map(|h| {
            if head_align == 'c' {
                center(&h[i], head_width.unwrap_or(0))
            } else {
                h[i].clone()
            }
        });
        s.push_str(&format(head, cells));
    }
    s.pop();
    s
}
