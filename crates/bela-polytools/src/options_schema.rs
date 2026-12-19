//! The options of `sympy.polys.polyoptions`: their names, flags and the
//! constraints between them.

/// How an option's value is preprocessed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Boolean,
    Gens,
    Wrt,
    Sort,
    Order,
    Domain,
    Extension,
    Modulus,
    Gen,
    Symbols,
    Method,
}

/// An option's default.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Init {
    None,
    True,
    False,
    EmptyTuple,
    EmptyList,
    Lex,
    Zero,
    NumberedSymbols,
}

/// One option class.
pub struct Spec {
    /// The class name (`Expand`).
    pub class: &'static str,
    /// The option name (`expand`).
    pub name: &'static str,
    pub kind: Kind,
    pub flag: bool,
    pub default: Init,
    pub requires: &'static [&'static str],
    pub excludes: &'static [&'static str],
    pub after: &'static [&'static str],
}

const fn spec(
    class: &'static str,
    name: &'static str,
    kind: Kind,
    flag: bool,
    default: Init,
    requires: &'static [&'static str],
    excludes: &'static [&'static str],
    after: &'static [&'static str],
) -> Spec {
    Spec {
        class,
        name,
        kind,
        flag,
        default,
        requires,
        excludes,
        after,
    }
}

use Init as D;
use Kind as K;

/// The options in SymPy's definition order.
pub const OPTIONS: &[Spec] = &[
    spec(
        "Expand",
        "expand",
        K::Boolean,
        false,
        D::True,
        &[],
        &[],
        &[],
    ),
    spec("Gens", "gens", K::Gens, false, D::EmptyTuple, &[], &[], &[]),
    spec("Wrt", "wrt", K::Wrt, false, D::None, &[], &[], &[]),
    spec("Sort", "sort", K::Sort, false, D::EmptyList, &[], &[], &[]),
    spec("Order", "order", K::Order, false, D::Lex, &[], &[], &[]),
    spec(
        "Field",
        "field",
        K::Boolean,
        false,
        D::None,
        &[],
        &["domain", "split", "gaussian"],
        &[],
    ),
    spec(
        "Greedy",
        "greedy",
        K::Boolean,
        false,
        D::None,
        &[],
        &[
            "domain",
            "split",
            "gaussian",
            "extension",
            "modulus",
            "symmetric",
        ],
        &[],
    ),
    spec(
        "Composite",
        "composite",
        K::Boolean,
        false,
        D::None,
        &[],
        &[
            "domain",
            "split",
            "gaussian",
            "extension",
            "modulus",
            "symmetric",
        ],
        &[],
    ),
    spec(
        "Domain",
        "domain",
        K::Domain,
        false,
        D::None,
        &[],
        &["field", "greedy", "split", "gaussian", "extension"],
        &["gens"],
    ),
    spec(
        "Split",
        "split",
        K::Boolean,
        false,
        D::None,
        &[],
        &[
            "field",
            "greedy",
            "domain",
            "gaussian",
            "extension",
            "modulus",
            "symmetric",
        ],
        &[],
    ),
    spec(
        "Gaussian",
        "gaussian",
        K::Boolean,
        false,
        D::None,
        &[],
        &[
            "field",
            "greedy",
            "domain",
            "split",
            "extension",
            "modulus",
            "symmetric",
        ],
        &[],
    ),
    spec(
        "Extension",
        "extension",
        K::Extension,
        false,
        D::None,
        &[],
        &[
            "greedy",
            "domain",
            "split",
            "gaussian",
            "modulus",
            "symmetric",
        ],
        &[],
    ),
    spec(
        "Modulus",
        "modulus",
        K::Modulus,
        false,
        D::None,
        &[],
        &["greedy", "split", "domain", "gaussian", "extension"],
        &[],
    ),
    spec(
        "Symmetric",
        "symmetric",
        K::Boolean,
        false,
        D::None,
        &["modulus"],
        &["greedy", "domain", "split", "gaussian", "extension"],
        &[],
    ),
    spec(
        "Strict",
        "strict",
        K::Boolean,
        false,
        D::True,
        &[],
        &[],
        &[],
    ),
    spec(
        "Auto",
        "auto",
        K::Boolean,
        true,
        D::True,
        &[],
        &[],
        &["field", "domain", "extension", "gaussian"],
    ),
    spec("Frac", "frac", K::Boolean, true, D::False, &[], &[], &[]),
    spec(
        "Formal",
        "formal",
        K::Boolean,
        true,
        D::False,
        &[],
        &[],
        &[],
    ),
    spec("Polys", "polys", K::Boolean, true, D::None, &[], &[], &[]),
    spec(
        "Include",
        "include",
        K::Boolean,
        true,
        D::False,
        &[],
        &[],
        &[],
    ),
    spec("All", "all", K::Boolean, true, D::False, &[], &[], &[]),
    spec("Gen", "gen", K::Gen, true, D::Zero, &[], &[], &[]),
    spec(
        "Series",
        "series",
        K::Boolean,
        true,
        D::False,
        &[],
        &[],
        &[],
    ),
    spec(
        "Symbols",
        "symbols",
        K::Symbols,
        true,
        D::NumberedSymbols,
        &[],
        &[],
        &[],
    ),
    spec("Method", "method", K::Method, true, D::None, &[], &[], &[]),
];

/// The option named `name`.
pub fn find(name: &str) -> Option<&'static Spec> {
    OPTIONS.iter().find(|s| s.name == name)
}

/// The order postprocessing runs in: SymPy's `topological_sort` of the
/// `after` edges (Kahn's algorithm taking the smallest name first),
/// computed once.
pub fn order() -> &'static [&'static str] {
    static ORDER: std::sync::LazyLock<Vec<&'static str>> = std::sync::LazyLock::new(sort_order);
    &ORDER
}

fn sort_order() -> Vec<&'static str> {
    let mut edges: Vec<(&str, &str)> = vec![];
    for s in OPTIONS {
        for a in s.after {
            if !edges.contains(&(a, s.name)) {
                edges.push((a, s.name));
            }
        }
    }
    let mut ready: Vec<&str> = OPTIONS
        .iter()
        .map(|s| s.name)
        .filter(|n| !edges.iter().any(|(_, v)| v == n))
        .collect();
    ready.sort_by(|a, b| b.cmp(a));
    let mut out = vec![];
    while let Some(node) = ready.pop() {
        out.push(node);
        let targets: Vec<&str> = edges
            .iter()
            .filter(|(u, _)| *u == node)
            .map(|(_, v)| *v)
            .collect();
        edges.retain(|(u, _)| *u != node);
        for v in targets {
            if !edges.iter().any(|(_, w)| *w == v) {
                ready.push(v);
                ready.sort_by(|a, b| b.cmp(a));
            }
        }
    }
    out
}

pub fn wrt_split(s: &str) -> Vec<String> {
    let cs: Vec<char> = s.chars().collect();
    let mut out = vec![];
    let mut cur = String::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() || c == ',' {
            let mut j = i;
            while j < cs.len() && cs[j].is_whitespace() {
                j += 1;
            }
            if j < cs.len() && cs[j] == ',' {
                j += 1;
                while j < cs.len() && cs[j].is_whitespace() {
                    j += 1;
                }
            }
            out.push(std::mem::take(&mut cur));
            i = j;
        } else {
            cur.push(c);
            i += 1;
        }
    }
    out.push(cur);
    out
}

pub fn float_name<'a>(d: &'a str, names: [&str; 2]) -> Option<Option<&'a str>> {
    for n in names {
        if d == n {
            return Some(None);
        }
        if let Some(p) = d.strip_prefix(n).and_then(|r| r.strip_prefix('_')) {
            if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) {
                return Some(Some(p));
            }
        }
    }
    None
}

pub fn composite_name<'a>(
    d: &'a str,
    grounds: &[&str],
    open: char,
    close: char,
) -> Option<(&'a str, &'a str)> {
    let inner = d.strip_suffix(close)?;
    let i = inner.find(open)?;
    let (g, rest) = (&inner[..i], &inner[i + 1..]);
    (grounds.contains(&g) && !rest.is_empty()).then_some((g, rest))
}

pub fn order_key(s: &str, wrt: &[String], sort: &[String]) -> (i64, String, num_bigint::BigInt) {
    if let Some(i) = wrt.iter().position(|w| w == s) {
        return (i as i64 - wrt.len() as i64, s.to_string(), 0.into());
    }
    let line = s.split('\n').next().unwrap_or("");
    let digits = line.chars().rev().take_while(char::is_ascii_digit).count();
    let (name, index) = line.split_at(line.len() - digits);
    let index = index.parse().unwrap_or_else(|_| 0.into());
    let rank = match sort.iter().position(|g| g == name) {
        Some(i) => i as i64 + 1,
        None => crate::bridge::gens_rank(name).unwrap_or(1000),
    };
    (rank, name.to_string(), index)
}

pub fn ground_domain(c: &bela_core::Context, name: &str) -> Option<bela_polys::domain::Dom> {
    use bela_polys::domain::Dom;
    Some(match name {
        "ZZ" | "Z" => Dom::ZZ,
        "QQ" | "Q" => Dom::QQ,
        "ZZ_I" => Dom::ZZ_I,
        "QQ_I" => Dom::QQ_I,
        "RR" | "R" => Dom::RR(53),
        "CC" | "C" => Dom::CC(53),
        "EX" | "EXRAW" => crate::bridge::ex_domain(c),
        _ => {
            let (k, p) = name.split_once('_')?;
            let p: i64 = p.parse().ok()?;
            match k {
                "RR" | "R" => Dom::RR(p),
                "CC" | "C" => Dom::CC(p),
                _ => return None,
            }
        }
    })
}

/// Decode the nested composite-domain delimiters and split only top-level generators.
pub fn composite_parts(name: &str) -> Option<(&str, Vec<String>, bool)> {
    let close = name.chars().last()?;
    let open = match close {
        ']' => '[',
        ')' => '(',
        _ => return None,
    };
    let mut depth = 0;
    let mut start = None;
    for (i, c) in name.char_indices().rev() {
        if c == close {
            depth += 1;
        } else if c == open {
            depth -= 1;
            if depth == 0 {
                start = Some(i);
                break;
            }
        }
    }
    let start = start?;
    let (ground, inner) = (&name[..start], &name[start + 1..name.len() - 1]);
    if ground.is_empty() {
        return None;
    }
    let mut gens = vec![];
    let mut level = 0;
    let mut cur = String::new();
    for c in inner.chars().chain([',']) {
        match c {
            '(' | '[' => level += 1,
            ')' | ']' => level -= 1,
            _ => {}
        }
        if c == ',' && level == 0 {
            gens.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    Some((ground, gens, close == ')'))
}
