//! Fortran code layout: the leading columns of fixed-form source, the
//! indentation of blocks and the wrapping of long lines.

/// `_lead`: the starts of code, continuation and comment lines.
pub struct Lead {
    pub code: &'static str,
    pub cont: &'static str,
    pub comment: &'static str,
}

pub fn lead(free: bool) -> Lead {
    if free {
        Lead {
            code: "",
            cont: "      ",
            comment: "! ",
        }
    } else {
        Lead {
            code: "      ",
            cont: "     @ ",
            comment: "C     ",
        }
    }
}

/// `_pad_leading_columns(lines)`.
pub fn pad_leading_columns(free: bool, lines: Vec<String>) -> Vec<String> {
    let l = lead(free);
    lines
        .into_iter()
        .map(|line| match line.strip_prefix('!') {
            Some(rest) => format!("{}{}", l.comment, rest.trim_start()),
            None => format!("{}{line}", l.code),
        })
        .collect()
}

fn is_alnum(c: char) -> bool {
    c.is_ascii_alphanumeric() || "_+-.".contains(c)
}

fn is_white(c: char) -> bool {
    " \t()".contains(c)
}

/// `split_pos_code(line, endpos)`: where to break a code line.
fn split_pos_code(line: &[char], endpos: usize) -> usize {
    if line.len() <= endpos {
        return line.len();
    }
    let split = |pos: usize| {
        let (a, b) = (line[pos], line[pos - 1]);
        (is_alnum(a) && !is_alnum(b))
            || (!is_alnum(a) && is_alnum(b))
            || (is_white(a) && !is_white(b))
            || (!is_white(a) && is_white(b))
    };
    let mut pos = endpos;
    while !split(pos) {
        pos -= 1;
        if pos == 0 {
            return endpos;
        }
    }
    pos
}

/// `str.rfind(" ", start, end)` on characters.
fn rfind_space(line: &[char], start: usize, end: usize) -> Option<usize> {
    let end = end.min(line.len());
    (start..end).rev().find(|&i| line[i] == ' ')
}

fn trim_start(s: &[char]) -> Vec<char> {
    let n = s.iter().take_while(|c| c.is_whitespace()).count();
    s[n..].to_vec()
}

fn trim_end(s: &[char]) -> String {
    let n = s.iter().rev().take_while(|c| c.is_whitespace()).count();
    s[..s.len() - n].iter().collect()
}

/// `_wrap_fortran(lines)`: long lines split into continuation lines.
pub fn wrap_fortran(free: bool, lines: Vec<String>) -> Vec<String> {
    let l = lead(free);
    let trailing = if free { " &" } else { "" };
    let mut result = Vec::new();
    for line in lines {
        let chars: Vec<char> = line.chars().collect();
        if line.starts_with(l.comment) {
            if chars.len() > 72 {
                let pos = rfind_space(&chars, 6, 72).unwrap_or(72);
                result.push(chars[..pos].iter().collect());
                let mut rest = trim_start(&chars[pos..]);
                while !rest.is_empty() {
                    let mut pos = rfind_space(&rest, 0, 66).unwrap_or(66);
                    if rest.len() < 66 {
                        pos = 66;
                    }
                    let pos = pos.min(rest.len());
                    let hunk: String = rest[..pos].iter().collect();
                    rest = trim_start(&rest[pos..]);
                    result.push(format!("{}{hunk}", l.comment));
                }
            } else {
                result.push(line);
            }
        } else if line.starts_with(l.code) {
            let pos = split_pos_code(&chars, 72);
            let mut hunk = trim_end(&chars[..pos]);
            let mut rest = trim_start(&chars[pos..]);
            if !rest.is_empty() {
                hunk.push_str(trailing);
            }
            result.push(hunk);
            while !rest.is_empty() {
                let pos = split_pos_code(&rest, 65);
                let mut hunk = trim_end(&rest[..pos]);
                rest = trim_start(&rest[pos..]);
                if !rest.is_empty() {
                    hunk.push_str(trailing);
                }
                result.push(format!("{}{hunk}", l.cont));
            }
        } else {
            result.push(line);
        }
    }
    result
}

/// `indent_code(lines)` (each line with or without its newline).
pub fn indent_code(free: bool, lines: Vec<String>) -> Vec<String> {
    let code: Vec<String> = lines
        .iter()
        .map(|l| l.trim_start_matches([' ', '\t']).to_string())
        .collect();
    let inc = ["do ", "if(", "if ", "do\n", "else", "program", "interface"];
    let dec = [
        "end do",
        "enddo",
        "end if",
        "endif",
        "else",
        "end program",
        "end interface",
    ];
    let tabwidth = 3;
    let mut level: i64 = 0;
    let mut cont_padding = 0;
    let mut out = Vec::with_capacity(code.len());
    for line in code {
        if line.is_empty() || line == "\n" {
            out.push(line);
            continue;
        }
        level -= i64::from(dec.iter().any(|k| line.starts_with(k)));
        let padding = if free {
            " ".repeat((level * tabwidth + cont_padding).max(0) as usize)
        } else {
            " ".repeat((level * tabwidth).max(0) as usize)
        };
        let mut new = format!("{padding}{line}");
        if !free {
            new = pad_leading_columns(false, vec![new]).remove(0);
        }
        out.push(new);
        cont_padding = if line.ends_with('&') || line.ends_with("&\n") {
            2 * tabwidth
        } else {
            0
        };
        level += i64::from(inc.iter().any(|k| line.starts_with(k)));
    }
    if free { out } else { wrap_fortran(false, out) }
}
