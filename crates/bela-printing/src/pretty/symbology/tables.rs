//! The character tables of the pretty printer: Greek and bold letters,
//! sub- and superscripts, the named atoms, operator symbols, radicals and
//! vulgar fractions.

/// The Greek letters by name (`lamda` and `lambda` both), lower case
/// first, then capitalized; `varsigma` is the final sigma.
pub const GREEK: &[(&str, &str)] = &[
    ("alpha", "\u{3b1}"),
    ("beta", "\u{3b2}"),
    ("gamma", "\u{3b3}"),
    ("delta", "\u{3b4}"),
    ("epsilon", "\u{3b5}"),
    ("zeta", "\u{3b6}"),
    ("eta", "\u{3b7}"),
    ("theta", "\u{3b8}"),
    ("iota", "\u{3b9}"),
    ("kappa", "\u{3ba}"),
    ("lamda", "\u{3bb}"),
    ("mu", "\u{3bc}"),
    ("nu", "\u{3bd}"),
    ("xi", "\u{3be}"),
    ("omicron", "\u{3bf}"),
    ("pi", "\u{3c0}"),
    ("rho", "\u{3c1}"),
    ("sigma", "\u{3c3}"),
    ("tau", "\u{3c4}"),
    ("upsilon", "\u{3c5}"),
    ("phi", "\u{3c6}"),
    ("chi", "\u{3c7}"),
    ("psi", "\u{3c8}"),
    ("omega", "\u{3c9}"),
    ("Alpha", "\u{391}"),
    ("Beta", "\u{392}"),
    ("Gamma", "\u{393}"),
    ("Delta", "\u{394}"),
    ("Epsilon", "\u{395}"),
    ("Zeta", "\u{396}"),
    ("Eta", "\u{397}"),
    ("Theta", "\u{398}"),
    ("Iota", "\u{399}"),
    ("Kappa", "\u{39a}"),
    ("Lamda", "\u{39b}"),
    ("Mu", "\u{39c}"),
    ("Nu", "\u{39d}"),
    ("Xi", "\u{39e}"),
    ("Omicron", "\u{39f}"),
    ("Pi", "\u{3a0}"),
    ("Rho", "\u{3a1}"),
    ("Sigma", "\u{3a3}"),
    ("Tau", "\u{3a4}"),
    ("Upsilon", "\u{3a5}"),
    ("Phi", "\u{3a6}"),
    ("Chi", "\u{3a7}"),
    ("Psi", "\u{3a8}"),
    ("Omega", "\u{3a9}"),
    ("lambda", "\u{3bb}"),
    ("Lambda", "\u{39b}"),
    ("varsigma", "\u{3c2}"),
];

/// The Greek letter named `name`.
pub fn greek(name: &str) -> Option<&'static str> {
    GREEK.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
}

/// The bold Greek letter named `name`: the Greek letter itself, except
/// for the bold final sigma.
pub fn greek_bold(name: &str) -> Option<&'static str> {
    if name == "varsigma" {
        return Some("\u{1d6d3}");
    }
    greek(name)
}

/// The mathematical bold form of an ASCII letter.
pub fn bold(c: char) -> Option<char> {
    let base = match c {
        'a'..='z' => 0x1d41a + (c as u32 - 'a' as u32),
        'A'..='Z' => 0x1d400 + (c as u32 - 'A' as u32),
        _ => return None,
    };
    char::from_u32(base)
}

/// The Unicode subscripts, by the text they stand for.
pub const SUB: &[(&str, &str)] = &[
    ("a", "\u{2090}"),
    ("e", "\u{2091}"),
    ("i", "\u{1d62}"),
    ("o", "\u{2092}"),
    ("r", "\u{1d63}"),
    ("u", "\u{1d64}"),
    ("v", "\u{1d65}"),
    ("x", "\u{2093}"),
    ("h", "\u{2095}"),
    ("k", "\u{2096}"),
    ("l", "\u{2097}"),
    ("m", "\u{2098}"),
    ("n", "\u{2099}"),
    ("p", "\u{209a}"),
    ("s", "\u{209b}"),
    ("t", "\u{209c}"),
    ("beta", "\u{1d66}"),
    ("gamma", "\u{1d67}"),
    ("rho", "\u{1d68}"),
    ("phi", "\u{1d69}"),
    ("chi", "\u{1d6a}"),
    ("0", "\u{2080}"),
    ("1", "\u{2081}"),
    ("2", "\u{2082}"),
    ("3", "\u{2083}"),
    ("4", "\u{2084}"),
    ("5", "\u{2085}"),
    ("6", "\u{2086}"),
    ("7", "\u{2087}"),
    ("8", "\u{2088}"),
    ("9", "\u{2089}"),
    ("+", "\u{208a}"),
    ("-", "\u{208b}"),
    ("=", "\u{208c}"),
    ("(", "\u{208d}"),
    (")", "\u{208e}"),
];

/// The Unicode superscripts, by the text they stand for.
pub const SUP: &[(&str, &str)] = &[
    ("i", "\u{2071}"),
    ("n", "\u{207f}"),
    ("0", "\u{2070}"),
    ("1", "\u{b9}"),
    ("2", "\u{b2}"),
    ("3", "\u{b3}"),
    ("4", "\u{2074}"),
    ("5", "\u{2075}"),
    ("6", "\u{2076}"),
    ("7", "\u{2077}"),
    ("8", "\u{2078}"),
    ("9", "\u{2079}"),
    ("+", "\u{207a}"),
    ("-", "\u{207b}"),
    ("=", "\u{207c}"),
    ("(", "\u{207d}"),
    (")", "\u{207e}"),
];

/// Looks `key` up in a table of pairs.
pub fn lookup(table: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// The atoms shown as one Unicode symbol, by name (SymPy's
/// `atoms_table`).
pub const ATOMS: &[(&str, &str)] = &[
    ("Exp1", "\u{212f}"),
    ("Pi", "\u{3c0}"),
    ("Infinity", "\u{221e}"),
    ("NegativeInfinity", "-\u{221e}"),
    ("ImaginaryUnit", "\u{2148}"),
    ("EmptySet", "\u{2205}"),
    ("Naturals", "\u{2115}"),
    ("Naturals0", "\u{2115}\u{2080}"),
    ("Integers", "\u{2124}"),
    ("Rationals", "\u{211a}"),
    ("Reals", "\u{211d}"),
    ("Complexes", "\u{2102}"),
    ("Universe", "\u{1d54c}"),
    ("IdentityMatrix", "\u{1d540}"),
    ("ZeroMatrix", "\u{1d7d8}"),
    ("OneMatrix", "\u{1d7d9}"),
    ("Differential", "\u{2146}"),
    ("Union", "\u{222a}"),
    ("ElementOf", "\u{2208}"),
    ("SmallElementOf", "\u{220a}"),
    ("SymmetricDifference", "\u{2206}"),
    ("Intersection", "\u{2229}"),
    ("Ring", "\u{2218}"),
    ("Multiplication", "\u{d7}"),
    ("TensorProduct", "\u{2a02}"),
    ("Dots", "\u{2026}"),
    ("Modifier Letter Low Ring", "\u{2f3}"),
    ("EmptySequence", "EmptySequence"),
    ("SuperscriptPlus", "\u{207a}"),
    ("SuperscriptMinus", "\u{207b}"),
    ("Dagger", "\u{2020}"),
    ("Degree", "\u{b0}"),
    ("And", "\u{2227}"),
    ("Or", "\u{2228}"),
    ("Not", "\u{ac}"),
    ("Nor", "\u{22bd}"),
    ("Nand", "\u{22bc}"),
    ("Xor", "\u{22bb}"),
    ("Equiv", "\u{21d4}"),
    ("NotEquiv", "\u{21ce}"),
    ("Implies", "\u{21d4}"),
    ("NotImplies", "\u{21ce}"),
    ("Arrow", "\u{2192}"),
    ("ArrowFromBar", "\u{21a6}"),
    ("NotArrow", "\u{219b}"),
    ("Tautology", "\u{2534}"),
    ("Contradiction", "\u{252c}"),
];

/// The operator symbols, by their ASCII form: (ASCII, Unicode).
pub const XSYM: &[(&str, (&str, &str))] = &[
    ("==", ("=", "=")),
    ("<", ("<", "<")),
    (">", (">", ">")),
    ("<=", ("<=", "\u{2264}")),
    (">=", (">=", "\u{2265}")),
    ("!=", ("!=", "\u{2260}")),
    (":=", (":=", ":=")),
    ("+=", ("+=", "+=")),
    ("-=", ("-=", "-=")),
    ("*=", ("*=", "*=")),
    ("/=", ("/=", "/=")),
    ("%=", ("%=", "%=")),
    ("*", ("*", "\u{22c5}")),
    ("-->", ("-->", "\u{2014}\u{2014}\u{25b6}")),
    ("==>", ("==>", "\u{2550}\u{2550}\u{25b6}")),
    (".", ("*", "\u{2218}")),
];

/// The radical signs, by root.
pub const ROOT: &[(u32, &str)] = &[(2, "\u{221a}"), (3, "\u{221b}"), (4, "\u{221c}")];

/// The vulgar fractions, by numerator and denominator.
pub const FRAC: &[((u32, u32), &str)] = &[
    ((1, 2), "\u{bd}"),
    ((1, 3), "\u{2153}"),
    ((2, 3), "\u{2154}"),
    ((1, 4), "\u{bc}"),
    ((3, 4), "\u{be}"),
    ((1, 5), "\u{2155}"),
    ((2, 5), "\u{2156}"),
    ((3, 5), "\u{2157}"),
    ((4, 5), "\u{2158}"),
    ((1, 6), "\u{2159}"),
    ((5, 6), "\u{215a}"),
    ((1, 8), "\u{215b}"),
    ((3, 8), "\u{215c}"),
    ((5, 8), "\u{215d}"),
    ((7, 8), "\u{215e}"),
];

/// How a stretchable object is drawn: its extension piece, the top and
/// bottom pieces, an optional middle piece, and the single character
/// used at height one.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub ext: &'static str,
    pub top: &'static str,
    pub bot: &'static str,
    pub mid: Option<&'static str>,
    pub one: &'static str,
}

const fn shape(
    ext: &'static str,
    top: &'static str,
    bot: &'static str,
    one: &'static str,
) -> Shape {
    Shape {
        ext,
        top,
        bot,
        mid: None,
        one,
    }
}

const fn single(c: &'static str) -> Shape {
    shape(c, c, c, c)
}

const fn braced(
    ext: &'static str,
    top: &'static str,
    bot: &'static str,
    mid: &'static str,
    one: &'static str,
) -> Shape {
    Shape {
        ext,
        top,
        bot,
        mid: Some(mid),
        one,
    }
}

/// The stretchable objects in Unicode (SymPy's `_xobj_unicode`; the
/// `corner_up_centre(_ext` key is SymPy's, from two names run together).
pub const XOBJ_UNICODE: &[(&str, Shape)] = &[
    ("(", shape("\u{239c}", "\u{239b}", "\u{239d}", "(")),
    (")", shape("\u{239f}", "\u{239e}", "\u{23a0}", ")")),
    ("[", shape("\u{23a2}", "\u{23a1}", "\u{23a3}", "[")),
    ("]", shape("\u{23a5}", "\u{23a4}", "\u{23a6}", "]")),
    (
        "{",
        braced("\u{23aa}", "\u{23a7}", "\u{23a9}", "\u{23a8}", "{"),
    ),
    (
        "}",
        braced("\u{23aa}", "\u{23ab}", "\u{23ad}", "\u{23ac}", "}"),
    ),
    ("|", single("\u{2502}")),
    ("Tee", single("\u{2534}")),
    ("UpTack", single("\u{252c}")),
    ("corner_up_centre(_ext", single("\u{239c}")),
    (")_ext", single("\u{239f}")),
    ("(_lower_hook", single("\u{239d}")),
    (")_lower_hook", single("\u{23a0}")),
    ("(_upper_hook", single("\u{239b}")),
    (")_upper_hook", single("\u{239e}")),
    ("<", shape("\u{2502}", "\u{2571}", "\u{2572}", "<")),
    (">", shape("\u{2502}", "\u{2572}", "\u{2571}", ">")),
    (
        "lfloor",
        shape("\u{23a2}", "\u{23a2}", "\u{23a3}", "\u{230a}"),
    ),
    (
        "rfloor",
        shape("\u{23a5}", "\u{23a5}", "\u{23a6}", "\u{230b}"),
    ),
    (
        "lceil",
        shape("\u{23a2}", "\u{23a1}", "\u{23a2}", "\u{2308}"),
    ),
    (
        "rceil",
        shape("\u{23a5}", "\u{23a4}", "\u{23a5}", "\u{2309}"),
    ),
    ("int", shape("\u{23ae}", "\u{2320}", "\u{2321}", "\u{222b}")),
    (
        "sum",
        braced("\u{2572}", "_", "\u{203e}", "\u{2571}", "\u{2211}"),
    ),
    ("-", single("\u{2500}")),
    ("_", single("_")),
    ("/", single("\u{2571}")),
    ("\\", single("\u{2572}")),
];

/// The stretchable objects in ASCII (SymPy's `_xobj_ascii`).
pub const XOBJ_ASCII: &[(&str, Shape)] = &[
    ("(", shape("|", "/", "\\", "(")),
    (")", shape("|", "\\", "/", ")")),
    ("[", shape("[", "[", "[", "[")),
    ("]", shape("]", "]", "]", "]")),
    ("{", braced("|", "/", "\\", "<", "{")),
    ("}", braced("|", "\\", "/", ">", "}")),
    ("|", single("|")),
    ("<", shape("|", "/", "\\", "<")),
    (">", shape("|", "\\", "/", ">")),
    // A plain tuple in SymPy: no single character of its own.
    ("int", shape(" | ", "  /", "/  ", " | ")),
    ("-", single("-")),
    ("_", single("_")),
    ("/", single("/")),
    ("\\", single("\\")),
];
