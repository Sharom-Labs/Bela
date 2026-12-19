//! Every `thread_local!` static in the workspace must be classified in
//! `tests/thread_locals.txt` as `memo`, `setting` or `host`, so that a new
//! per-thread setting can't silently miss parallel regions' workers (see
//! `crates/bela-core/src/par/state.rs`). Stale entries fail too.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `src` without comments, and with string and character literals emptied,
/// so that neither a `static` nor a bracket inside them counts.
fn code_only(src: &str) -> String {
    let s: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < s.len() {
        let after_ident = i > 0 && is_ident(s[i - 1]);
        match s[i] {
            '/' if s.get(i + 1) == Some(&'/') => {
                while i < s.len() && s[i] != '\n' {
                    i += 1;
                }
            }
            '/' if s.get(i + 1) == Some(&'*') => {
                let mut depth = 0;
                while i < s.len() {
                    if s[i] == '/' && s.get(i + 1) == Some(&'*') {
                        depth += 1;
                        i += 2;
                    } else if s[i] == '*' && s.get(i + 1) == Some(&'/') {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
                out.push(' ');
            }
            // A raw string, `r"..."` or `r#"..."#` (also after `b` or `c`).
            'r' if (!after_ident || (i == 1 || !is_ident(s[i - 2])) && "bc".contains(s[i - 1]))
                && s[i + 1..].iter().find(|&&c| c != '#') == Some(&'"') =>
            {
                let hashes = s[i + 1..].iter().take_while(|&&c| c == '#').count();
                i += 2 + hashes;
                while i < s.len()
                    && !(s[i] == '"'
                        && s[i + 1..]
                            .iter()
                            .take(hashes)
                            .filter(|&&c| c == '#')
                            .count()
                            == hashes)
                {
                    i += 1;
                }
                i += 1 + hashes;
                out.push_str("\"\"");
                continue;
            }
            '"' => {
                i += 1;
                while i < s.len() && s[i] != '"' {
                    i += if s[i] == '\\' { 2 } else { 1 };
                }
                i += 1;
                out.push_str("\"\"");
                continue;
            }
            // A character literal (`'{'`, `'\''`); otherwise a lifetime.
            '\'' if s.get(i + 1) == Some(&'\\') || s.get(i + 2) == Some(&'\'') => {
                i += 2;
                while i < s.len() && s[i] != '\'' {
                    i += if s[i] == '\\' { 2 } else { 1 };
                }
                i += 1;
                out.push_str("' '");
                continue;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// The names of the statics declared in `thread_local!` blocks of `src`,
/// however they are laid out: several on a line, `{}`, `()` or `[]`.
fn statics(src: &str) -> Vec<String> {
    let code = code_only(src);
    let needle = concat!("thread", "_local!");
    let mut out = vec![];
    let mut rest = code.as_str();
    while let Some(i) = rest.find(needle) {
        rest = rest[i + needle.len()..].trim_start();
        let Some(open) = rest.chars().next().filter(|c| "{([".contains(*c)) else {
            continue;
        };
        let close = match open {
            '{' => '}',
            '(' => ')',
            _ => ']',
        };
        let mut depth = 0usize;
        let mut end = rest.len();
        for (k, ch) in rest.char_indices() {
            if ch == open {
                depth += 1;
            } else if ch == close {
                depth -= 1;
                if depth == 0 {
                    end = k;
                    break;
                }
            }
        }
        // The words of the body, each with whether a `'` precedes it (the
        // lifetime `'static` declares nothing).
        let body: Vec<char> = rest[1..end].chars().collect();
        let mut words = vec![];
        let mut k = 0;
        while k < body.len() {
            if is_ident(body[k]) {
                let start = k;
                while k < body.len() && is_ident(body[k]) {
                    k += 1;
                }
                let word: String = body[start..k].iter().collect();
                words.push((word, start > 0 && body[start - 1] == '\''));
            } else {
                k += 1;
            }
        }
        for pair in words.windows(2) {
            if pair[0] == ("static".to_string(), false) {
                out.push(pair[1].0.clone());
            }
        }
        rest = &rest[end..];
    }
    out
}

#[test]
fn every_thread_local_is_classified() {
    let root = root();
    let mut files = vec![];
    rust_files(&root.join("crates"), &mut files);
    let mut found = BTreeSet::new();
    for f in files {
        let src = std::fs::read_to_string(&f).unwrap();
        let rel = f
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        for name in statics(&src) {
            found.insert((rel.clone(), name));
        }
    }
    let list = std::fs::read_to_string(root.join("tests/thread_locals.txt")).unwrap();
    let mut listed = BTreeSet::new();
    for line in list.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        assert!(cols.len() >= 3, "malformed line: {line}");
        assert!(
            matches!(cols[2], "memo" | "setting" | "host"),
            "unknown class in: {line}"
        );
        listed.insert((cols[0].to_string(), cols[1].to_string()));
    }
    let missing: Vec<_> = found.difference(&listed).collect();
    let stale: Vec<_> = listed.difference(&found).collect();
    assert!(
        missing.is_empty(),
        "unclassified thread_local statics (add them to tests/thread_locals.txt as \
         memo, setting or host, and capture settings in bela-core's par::state): {missing:?}"
    );
    assert!(
        stale.is_empty(),
        "stale entries in tests/thread_locals.txt: {stale:?}"
    );
}

#[test]
fn parser_finds_statics() {
    let src = concat!(
        "thread",
        "_local! {\n    /// doc { braces }\n    static A: Cell<u32> = const { Cell::new(0) };\n",
        "    pub(crate) static B_2: RefCell<Vec<u8>> = RefCell::new(Vec::new());\n}\n"
    );
    assert_eq!(statics(src), ["A", "B_2"]);
}

#[test]
fn parser_finds_statics_however_they_are_laid_out() {
    let tl = concat!("thread", "_local!");
    let src = [
        // Several on one line (T0719), one of them `pub`.
        &format!("{tl} {{ static A: Cell<u8> = const {{ Cell::new(0) }}; pub static B: u8 = 0; }}"),
        // A lifetime, and a `static` and brackets in comments and literals.
        &format!(
            "{tl} {{\n    // static NOT_1: u8\n    /* static NOT_2 {{ */ static C: \
             RefCell<&'static str> = RefCell::new(\"static NOT_3 }}\");\n    \
             static D: char = '}}'; static E: &str = r#\"static NOT_4\"#;\n}}"
        ),
        // Parentheses and square brackets.
        &format!("{tl}(static F: u8 = 0; static G: u8 = 0);"),
        &format!("{tl}[static H: u8 = 0];"),
        // Not in a thread_local! block.
        "static NOT_5: u8 = 0;",
    ]
    .join("\n");
    assert_eq!(statics(&src), ["A", "B", "C", "D", "E", "F", "G", "H"]);
}
