//! The 2D pictures the pretty printer builds (SymPy's `stringPict` and
//! `prettyForm`).
//!
//! A [`Pict`] is a list of lines of equal width with a baseline (the line
//! the picture lines up on when put next to another). The layout
//! operations return the joined lines and a baseline, as SymPy's do, and a
//! picture is made from a string by splitting its lines and centering
//! them; going through the string keeps SymPy's results exact (a picture
//! of empty lines loses its last one when joined and split again).
//!
//! - [`form`]: the arithmetic of pictures with a binding power (sums,
//!   products, fractions and powers).
//! - [`render`]: the final string, wrapped to the terminal width.

pub mod form;
pub mod render;

use super::symbology::{XObj, center, hobj, line_width, splitlines, use_unicode, vobj, xobj};

/// The binding powers of a pretty form (SymPy's `prettyForm.ATOM`, ...):
/// how strongly it holds together when combined with another.
pub mod binding {
    /// An atom: never parenthesized.
    pub const ATOM: i64 = 0;
    /// A function application.
    pub const FUNC: i64 = 1;
    /// A fraction: parenthesized when divided.
    pub const DIV: i64 = 2;
    /// A power: parenthesized as an exponent.
    pub const POW: i64 = 3;
    /// A product: parenthesized when raised to a power.
    pub const MUL: i64 = 4;
    /// A sum: parenthesized in products and powers.
    pub const ADD: i64 = 5;
    /// A negative: its sign is used in sums, parenthesized in products.
    pub const NEG: i64 = 6;
    /// An open form (as `Piecewise`): parenthesized in sums, products and
    /// powers.
    pub const OPEN: i64 = 7;
}

/// A picture, made from a string (SymPy's `stringPict`), with a binding
/// power if it is a pretty form (`prettyForm`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pict {
    /// The string the picture was made from.
    pub s: String,
    /// The lines, all of the same width.
    pub picture: Vec<String>,
    /// The line the picture lines up on (possibly outside it).
    pub baseline: i64,
    /// The binding power; None for a plain picture.
    pub binding: Option<i64>,
    /// The function and the bracketed arguments of a function application
    /// (`prettyFunc` and `prettyArgs`), to fold a power in between.
    pub func: Option<Box<(Pict, Pict)>>,
}

/// The result of a layout operation: the joined lines and the baseline.
pub type Laid = (String, i64);

/// One item of a layout: a picture, a string (made into a picture with
/// baseline 0), or for [`stack`] a line as wide as the widest item.
#[derive(Clone, Copy, Debug)]
pub enum Part<'a> {
    Pict(&'a Pict),
    Str(&'a str),
    Line,
}

impl<'a> From<&'a Pict> for Part<'a> {
    fn from(p: &'a Pict) -> Part<'a> {
        Part::Pict(p)
    }
}

impl<'a> From<&'a str> for Part<'a> {
    fn from(s: &'a str) -> Part<'a> {
        Part::Str(s)
    }
}

impl<'a> From<&'a String> for Part<'a> {
    fn from(s: &'a String) -> Part<'a> {
        Part::Str(s)
    }
}

/// `equalLengths(lines)`: the lines centered to the widest (one empty line
/// for none).
pub fn equal_lengths(lines: Vec<String>) -> Vec<String> {
    if lines.is_empty() {
        return vec![String::new()];
    }
    let width = lines.iter().map(|l| line_width(l)).max().unwrap_or(0);
    lines.iter().map(|l| center(l, width)).collect()
}

/// Python's `seq[i]` for a possibly negative index.
pub(crate) fn py_index<T>(seq: &[T], i: i64) -> Option<&T> {
    let n = seq.len() as i64;
    let j = if i < 0 { i + n } else { i };
    (0..n).contains(&j).then(|| &seq[j as usize])
}

impl Pict {
    /// `stringPict(s, baseline)`.
    pub fn new(s: &str, baseline: i64) -> Pict {
        Pict {
            s: s.to_string(),
            picture: equal_lengths(splitlines(s)),
            baseline,
            binding: None,
            func: None,
        }
    }

    /// `prettyForm(s, baseline, binding)`.
    pub fn form(s: &str, baseline: i64, binding: i64) -> Pict {
        Pict {
            binding: Some(binding),
            ..Pict::new(s, baseline)
        }
    }

    /// `prettyForm(s)`: an atom.
    pub fn atom(s: &str) -> Pict {
        Pict::form(s, 0, binding::ATOM)
    }

    /// `stringPict(*laid)`.
    pub fn laid((s, b): Laid) -> Pict {
        Pict::new(&s, b)
    }

    /// `prettyForm(*laid, binding=binding)`.
    pub fn laid_form((s, b): Laid, binding: i64) -> Pict {
        Pict::form(&s, b, binding)
    }

    /// `prettyForm(*laid)`.
    pub fn laid_atom(laid: Laid) -> Pict {
        Pict::laid_form(laid, binding::ATOM)
    }

    /// The height in lines.
    pub fn height(&self) -> i64 {
        self.picture.len() as i64
    }

    /// The width in columns.
    pub fn width(&self) -> i64 {
        line_width(&self.picture[0]) as i64
    }

    /// The binding power, a plain picture's as an atom's.
    pub fn bind(&self) -> i64 {
        self.binding.unwrap_or(binding::ATOM)
    }

    /// Whether the binding power is `b` (never for a plain picture).
    pub fn binds(&self, b: i64) -> bool {
        self.binding == Some(b)
    }

    /// The lines joined (`str(self)`).
    pub fn joined(&self) -> String {
        self.picture.join("\n")
    }

    /// `self == s` for a string: the joined lines are `s`.
    pub fn is(&self, s: &str) -> bool {
        if self.picture.len() == 1 {
            return self.picture[0] == s;
        }
        self.joined() == s
    }

    /// `right(*args)`: the parts after this picture.
    pub fn right<'a>(&'a self, args: &[Part<'a>]) -> Laid {
        let mut all = vec![Part::Pict(self)];
        all.extend_from_slice(args);
        next(&all)
    }

    /// `right(arg)` for one part.
    pub fn right1<'a>(&'a self, arg: impl Into<Part<'a>>) -> Laid {
        next(&[Part::Pict(self), arg.into()])
    }

    /// `left(*args)`: the parts before this picture.
    pub fn left<'a>(&'a self, args: &[Part<'a>]) -> Laid {
        let mut all = args.to_vec();
        all.push(Part::Pict(self));
        next(&all)
    }

    /// `left(arg)` for one part.
    pub fn left1<'a>(&'a self, arg: impl Into<Part<'a>>) -> Laid {
        next(&[arg.into(), Part::Pict(self)])
    }

    /// `below(*args)`: the parts under this picture, which keeps its
    /// baseline.
    pub fn below<'a>(&'a self, args: &[Part<'a>]) -> Laid {
        let mut all = vec![Part::Pict(self)];
        all.extend_from_slice(args);
        (stack(&all).0, self.baseline)
    }

    /// `below(arg)` for one part.
    pub fn below1<'a>(&'a self, arg: impl Into<Part<'a>>) -> Laid {
        self.below(&[arg.into()])
    }

    /// `above(*args)`: the parts over this picture, which keeps its
    /// baseline.
    pub fn above<'a>(&'a self, args: &[Part<'a>]) -> Laid {
        let mut all = args.to_vec();
        all.push(Part::Pict(self));
        let (s, _) = stack(&all);
        let b = self.baseline_below(&s);
        (s, b)
    }

    /// Baseline when an already-stacked picture places this picture last.
    pub fn baseline_below(&self, stacked: &str) -> i64 {
        splitlines(stacked).len() as i64 - self.height() + self.baseline
    }

    /// `above(arg)` for one part.
    pub fn above1<'a>(&'a self, arg: impl Into<Part<'a>>) -> Laid {
        self.above(&[arg.into()])
    }

    /// `parens(left, right, ifascii_nougly)`: the picture between brackets
    /// as tall as it (one line high in ASCII with `ifascii_nougly`); an
    /// empty or missing bracket is left out. None for an unknown bracket.
    pub fn parens_with(
        &self,
        left: Option<&str>,
        right: Option<&str>,
        ifascii_nougly: bool,
    ) -> Option<Laid> {
        let (mut h, mut b) = (self.height(), self.baseline);
        if ifascii_nougly && !use_unicode() {
            h = 1;
            b = 0;
        }
        let mut res = self.clone();
        if let Some(l) = left.filter(|l| !l.is_empty()) {
            let lparen = Pict::new(&vobj(l, h)?, b);
            res = Pict::laid(lparen.right1(self));
        }
        if let Some(r) = right.filter(|r| !r.is_empty()) {
            let rparen = Pict::new(&vobj(r, h)?, b);
            res = Pict::laid(res.right1(&rparen));
        }
        Some((res.joined(), res.baseline))
    }

    /// `parens()`: round brackets.
    pub fn parens(&self) -> Laid {
        self.parens_with(Some("("), Some(")"), false)
            .unwrap_or_else(|| (self.joined(), self.baseline))
    }

    /// `parens(left, right)` with brackets known to exist.
    pub fn parens_of(&self, left: &str, right: &str) -> Laid {
        self.parens_with(Some(left), Some(right), false)
            .unwrap_or_else(|| (self.joined(), self.baseline))
    }

    /// `leftslash()`: a slash as tall as the picture before it.
    pub fn leftslash(&self) -> Laid {
        let height = self.baseline.max(self.height() - 1 - self.baseline) * 2 + 1;
        let slash = match xobj("/", 1) {
            Some(XObj::One(c)) => c,
            _ => "/",
        };
        let lines: Vec<String> = (0..height.max(0))
            .map(|i| {
                format!(
                    "{}{slash}{}",
                    " ".repeat((height - i - 1) as usize),
                    " ".repeat(i as usize)
                )
            })
            .collect();
        let p = Pict::new(&lines.join("\n"), height / 2);
        self.left1(&p)
    }
}

/// `stringPict.next(*args)`: the parts side by side, lined up on their
/// baselines.
pub fn next(parts: &[Part<'_>]) -> Laid {
    let owned: Vec<Pict>;
    let objs: Vec<&Pict> = {
        owned = parts
            .iter()
            .filter_map(|p| match p {
                Part::Str(s) => Some(Pict::new(s, 0)),
                _ => None,
            })
            .collect();
        let mut it = owned.iter();
        parts
            .iter()
            .filter_map(|p| match p {
                Part::Pict(p) => Some(*p),
                Part::Str(_) => it.next(),
                Part::Line => None,
            })
            .collect()
    };
    if objs.is_empty() {
        return (String::new(), 0);
    }
    let base = objs.iter().map(|o| o.baseline).max().unwrap_or(0);
    let below = objs
        .iter()
        .map(|o| o.height() - o.baseline)
        .max()
        .unwrap_or(0);
    let height = base + below;
    let blanks: Vec<String> = objs
        .iter()
        .map(|o| " ".repeat(o.width().max(0) as usize))
        .collect();
    let columns: Vec<Vec<&str>> = objs
        .iter()
        .zip(&blanks)
        .map(|(o, empty)| {
            let pad = base - o.baseline;
            let total = height - o.height();
            let mut col: Vec<&str> = Vec::new();
            col.extend(std::iter::repeat_n(empty.as_str(), pad.max(0) as usize));
            col.extend(o.picture.iter().map(String::as_str));
            col.extend(std::iter::repeat_n(
                empty.as_str(),
                (total - pad).max(0) as usize,
            ));
            col
        })
        .collect();
    let rows = columns.iter().map(Vec::len).min().unwrap_or(0);
    let lines: Vec<String> = (0..rows)
        .map(|i| columns.iter().map(|c| c[i]).collect())
        .collect();
    (lines.join("\n"), base)
}

/// `stringPict.stack(*args)`: the parts on top of each other, centered,
/// with the baseline of the second.
pub fn stack(parts: &[Part<'_>]) -> Laid {
    let mut objs: Vec<Option<Pict>> = parts
        .iter()
        .map(|p| match p {
            Part::Pict(p) => Some((*p).clone()),
            Part::Str(s) => Some(Pict::new(s, 0)),
            Part::Line => None,
        })
        .collect();
    let width = objs.iter().flatten().map(Pict::width).max().unwrap_or(0);
    let line = Pict::new(&hobj("-", width), 0);
    for o in objs.iter_mut() {
        if o.is_none() {
            *o = Some(line.clone());
        }
    }
    let objs: Vec<Pict> = objs.into_iter().flatten().collect();
    let w = width.max(0) as usize;
    let lines: Vec<String> = objs
        .iter()
        .flat_map(|o| o.picture.iter().map(|l| center(l, w)))
        .collect();
    let base = match objs.as_slice() {
        [first, second, ..] => first.height() + second.baseline,
        [first] => first.baseline,
        [] => 0,
    };
    (lines.join("\n"), base)
}
