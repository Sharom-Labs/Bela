//! Names in LaTeX: Greek letters and other symbols, the modifiers a name
//! may end in (`xhat`, `alphadot`, `Abold`), and the split of a name into
//! its base, superscripts and subscripts.

use crate::conventions::split_super_sub;

/// SymPy's `accepted_latex_functions`: the functions printed as their
/// LaTeX command (`\sin`).
pub const ACCEPTED_LATEX_FUNCTIONS: &[&str] = &[
    "arcsin", "arccos", "arctan", "sin", "cos", "tan", "sinh", "cosh", "tanh", "sqrt", "ln", "log",
    "sec", "csc", "cot", "coth", "re", "im", "frac", "root", "arg",
];

/// Whether `f` is in [`ACCEPTED_LATEX_FUNCTIONS`].
pub fn is_accepted_function(f: &str) -> bool {
    ACCEPTED_LATEX_FUNCTIONS.contains(&f)
}

/// The Greek letters, lower case (SymPy's `greeks`, `greek_letters_set`).
pub const GREEK_LETTERS: &[&str] = &[
    "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa",
    "lambda", "mu", "nu", "xi", "omicron", "pi", "rho", "sigma", "tau", "upsilon", "phi", "chi",
    "psi", "omega",
];

/// SymPy's `tex_greek_dictionary`, in its order.
pub const TEX_GREEK_DICTIONARY: &[(&str, &str)] = &[
    ("Alpha", r"\mathrm{A}"),
    ("Beta", r"\mathrm{B}"),
    ("Gamma", r"\Gamma"),
    ("Delta", r"\Delta"),
    ("Epsilon", r"\mathrm{E}"),
    ("Zeta", r"\mathrm{Z}"),
    ("Eta", r"\mathrm{H}"),
    ("Theta", r"\Theta"),
    ("Iota", r"\mathrm{I}"),
    ("Kappa", r"\mathrm{K}"),
    ("Lambda", r"\Lambda"),
    ("Mu", r"\mathrm{M}"),
    ("Nu", r"\mathrm{N}"),
    ("Xi", r"\Xi"),
    ("omicron", "o"),
    ("Omicron", r"\mathrm{O}"),
    ("Pi", r"\Pi"),
    ("Rho", r"\mathrm{P}"),
    ("Sigma", r"\Sigma"),
    ("Tau", r"\mathrm{T}"),
    ("Upsilon", r"\Upsilon"),
    ("Phi", r"\Phi"),
    ("Chi", r"\mathrm{X}"),
    ("Psi", r"\Psi"),
    ("Omega", r"\Omega"),
    ("lamda", r"\lambda"),
    ("Lamda", r"\Lambda"),
    ("khi", r"\chi"),
    ("Khi", r"\mathrm{X}"),
    ("varepsilon", r"\varepsilon"),
    ("varkappa", r"\varkappa"),
    ("varphi", r"\varphi"),
    ("varpi", r"\varpi"),
    ("varrho", r"\varrho"),
    ("varsigma", r"\varsigma"),
    ("vartheta", r"\vartheta"),
];

/// SymPy's `other_symbols`: names printed as their LaTeX command.
pub const OTHER_SYMBOLS: &[&str] = &[
    "aleph", "beth", "daleth", "gimel", "ell", "eth", "hbar", "hslash", "mho", "wp",
];

/// The modifiers of SymPy's `modifier_dict`, by name, with the LaTeX
/// before and after the modified name.
pub const MODIFIERS: &[(&str, &str, &str)] = &[
    // Accents
    ("mathring", r"\mathring{", "}"),
    ("ddddot", r"\ddddot{", "}"),
    ("dddot", r"\dddot{", "}"),
    ("ddot", r"\ddot{", "}"),
    ("dot", r"\dot{", "}"),
    ("check", r"\check{", "}"),
    ("breve", r"\breve{", "}"),
    ("acute", r"\acute{", "}"),
    ("grave", r"\grave{", "}"),
    ("tilde", r"\tilde{", "}"),
    ("hat", r"\hat{", "}"),
    ("bar", r"\bar{", "}"),
    ("vec", r"\vec{", "}"),
    ("prime", "{", "}'"),
    ("prm", "{", "}'"),
    // Faces
    ("bold", r"\boldsymbol{", "}"),
    ("bm", r"\boldsymbol{", "}"),
    ("cal", r"\mathcal{", "}"),
    ("scr", r"\mathscr{", "}"),
    ("frak", r"\mathfrak{", "}"),
    // Brackets
    ("norm", r"\left\|{", r"}\right\|"),
    ("avg", r"\left\langle{", r"}\right\rangle"),
    ("abs", r"\left|{", r"}\right|"),
    ("mag", r"\left|{", r"}\right|"),
];

/// Python's `str.lower()`.
fn lower(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).collect()
}

/// A modifier with its length in characters.
type Modifier = (&'static str, &'static str, &'static str, usize);

/// The modifiers longest first, as `translate` tries them (a stable sort
/// by length, keeping the table order among equal lengths), sorted once.
fn modifiers_by_length() -> &'static [Modifier] {
    static SORTED: std::sync::LazyLock<Vec<Modifier>> = std::sync::LazyLock::new(|| {
        let mut m: Vec<_> = MODIFIERS
            .iter()
            .map(|&(k, pre, post)| (k, pre, post, k.chars().count()))
            .collect();
        m.sort_by_key(|m| std::cmp::Reverse(m.3));
        m
    });
    &SORTED
}

/// SymPy's `translate(s)`: the LaTeX of a Greek letter or other special
/// name, with any modifiers ending it applied (`alphahatdotprime` is
/// `{\dot{\hat{\alpha}}}'`); anything else as given.
pub fn translate(s: &str) -> String {
    if let Some((_, tex)) = TEX_GREEK_DICTIONARY.iter().find(|(k, _)| *k == s)
        && !tex.is_empty()
    {
        return tex.to_string();
    }
    let low = lower(s);
    if GREEK_LETTERS.contains(&low.as_str()) {
        return format!("\\{low}");
    }
    if OTHER_SYMBOLS.contains(&s) {
        return format!("\\{s}");
    }
    let n = s.chars().count();
    for &(key, pre, post, k) in modifiers_by_length() {
        if low.ends_with(key) && n > k {
            let rest: String = s.chars().take(n - k).collect();
            return format!("{pre}{}{post}", translate(&rest));
        }
    }
    s.to_string()
}

/// Keep scripts as labels, not interpolated TeX commands.
pub(super) fn scripted_name(name: &bela_core::symbol_scripts::ScriptedName) -> String {
    use std::fmt::Write;
    let label = |text: &str| {
        let key = bela_core::native_names::canonical_name(text);
        if GREEK_LETTERS.contains(&key) {
            format!("\\{key}")
        } else {
            latex_escape(text)
        }
    };
    let mut tex = String::new();
    for (i, value) in name.scripts.iter().enumerate() {
        if i == 0 && name.scripts[..2].iter().any(Option::is_some) {
            tex.push_str("{}");
        }
        if i == 2 {
            if name.base.starts_with(|ch: char| ch.is_ascii_uppercase()) {
                write!(tex, "\\mathrm{{{}}}", label(&name.base)).unwrap();
            } else {
                tex.push_str(&label(&name.base));
            }
        }
        if let Some(value) = value {
            let sigil = if i % 2 == 0 { '^' } else { '_' };
            write!(tex, "{sigil}{{{}}}", label(value)).unwrap();
        }
    }
    tex
}

/// SymPy's `latex_escape(s)`: `s` as LaTeX plain text.
pub fn latex_escape(s: &str) -> String {
    // All replacements contain no characters processed by a later rule, so
    // copy unchanged UTF-8 spans once instead of allocating ten intermediates.
    let mut out = String::with_capacity(s.len());
    let mut start = 0;
    for (i, byte) in s.bytes().enumerate() {
        let replacement = match byte {
            b'\\' => r"\textbackslash",
            b'&' => r"\&",
            b'%' => r"\%",
            b'$' => r"\$",
            b'#' => r"\#",
            b'_' => r"\_",
            b'{' => r"\{",
            b'}' => r"\}",
            b'~' => r"\textasciitilde",
            b'^' => r"\textasciicircum",
            _ => continue,
        };
        out.push_str(&s[start..i]);
        out.push_str(replacement);
        start = i + 1;
    }
    out.push_str(&s[start..]);
    out
}

/// `LatexPrinter._split_super_sub(name)`: the translated base name,
/// superscripts and subscripts. A name with a brace is kept whole; with
/// `disable_split_super_sub`, `_` and `^` are escaped instead.
pub fn split_name(name: &str, disable_split: bool) -> (String, Vec<String>, Vec<String>) {
    if name.contains('{') {
        return (name.to_string(), Vec::new(), Vec::new());
    }
    let (n, supers, subs) = if disable_split {
        (
            name.replace('_', "\\_").replace('^', "\\^"),
            Vec::new(),
            Vec::new(),
        )
    } else {
        split_super_sub(name)
    };
    (
        translate(&n),
        supers.iter().map(|s| translate(s)).collect(),
        subs.iter().map(|s| translate(s)).collect(),
    )
}

/// The parts of [`split_name`] glued together: `name^{supers}_{subs}`.
pub fn glue(name: String, supers: &[String], subs: &[String]) -> String {
    let mut name = name;
    if !supers.is_empty() {
        name += &format!("^{{{}}}", supers.join(" "));
    }
    if !subs.is_empty() {
        name += &format!("_{{{}}}", subs.join(" "));
    }
    name
}

/// `LatexPrinter._deal_with_super_sub(name, style)`: a name in LaTeX,
/// with the base in bold for the `bold` style.
pub fn deal_with_super_sub(name: &str, bold: bool, disable_split: bool) -> String {
    let (mut n, supers, subs) = split_name(name, disable_split);
    if bold {
        n = format!("\\mathbf{{{n}}}");
    }
    glue(n, &supers, &subs)
}

/// `LatexPrinter._hprint_Function(func)`: how a function's name prints:
/// as its LaTeX command, as a single letter, or in `\operatorname`.
pub fn function_name(func: &str, disable_split: bool) -> String {
    let func = deal_with_super_sub(func, false, disable_split);
    // Python's str.find: an index in characters, or -1.
    let find = |c: char| func.chars().position(|x| x == c);
    let (sup, sub) = (find('^'), find('_'));
    if is_accepted_function(&func) {
        return format!("\\{func}");
    }
    if func.chars().count() == 1 || func.starts_with('\\') || sub == Some(1) || sup == Some(1) {
        return func;
    }
    let split = |i: usize| {
        let head: String = func.chars().take(i).collect();
        let tail: String = func.chars().skip(i).collect();
        format!("\\operatorname{{{head}}}{tail}")
    };
    match (sup.filter(|&i| i > 0), sub.filter(|&i| i > 0)) {
        (Some(p), Some(b)) => split(p.min(b)),
        (Some(p), None) => split(p),
        (None, Some(b)) => split(b),
        (None, None) => format!("\\operatorname{{{func}}}"),
    }
}
