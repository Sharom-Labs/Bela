//! Mathematica source to SymPy's full-form lists (SymPy's
//! `MathematicaParser`): the tokenizer, the operator-precedence parser, the
//! FullForm-string reader and a native conversion of full-form lists to
//! expressions.
mod identifier_data;
mod identifiers;
mod named_character_data;
mod named_characters;
mod native;
mod parse;
mod tokens;

pub use identifiers::IdentifierVersion;
pub use named_characters::named_characters_to_unicode;

pub use native::{
    atom_special, compound_derivative_legacy_form, is_derivative, parse_expr, to_expr,
    to_expr_version,
};
pub use parse::{fullformlist, inv, is_op, is_op_version, neg, parse_after_braces};
pub use tokens::{tokenize, tokenize_version};

/// A token or a full-form node: a string, or a list of them.
#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    S(String),
    L(Vec<Tok>),
}

impl Tok {
    pub fn is(&self, s: &str) -> bool {
        matches!(self, Tok::S(v) if v == s)
    }
}

/// The Python exception SymPy's code raises at the same point, with its
/// message.
#[derive(Debug)]
pub enum Fail {
    Syntax(String),
    Value(String),
    Key(String),
    Type(String),
    Index(String),
    Runtime(String),
    /// A full-form node the native conversion cannot build (only
    /// [`to_expr`] raises it; the Python front end converts every node).
    Unsupported(String),
    /// An error building an expression.
    Core(bela_core::Error),
}

impl From<bela_core::Error> for Fail {
    fn from(e: bela_core::Error) -> Fail {
        Fail::Core(e)
    }
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fail::Syntax(m) => write!(f, "SyntaxError: {m}"),
            Fail::Value(m) => write!(f, "ValueError: {m}"),
            Fail::Key(m) => write!(f, "KeyError: {m}"),
            Fail::Type(m) => write!(f, "TypeError: {m}"),
            Fail::Index(m) => write!(f, "IndexError: {m}"),
            Fail::Runtime(m) => write!(f, "RuntimeError: {m}"),
            Fail::Unsupported(m) => write!(f, "unsupported: {m}"),
            Fail::Core(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Fail {}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Infix,
    Prefix,
    Postfix,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Group {
    None,
    Flat,
    Right,
    Left,
}

/// SymPy's lambda operators.
#[derive(Clone, Copy)]
pub enum Special {
    CompoundNull,
    Derivative,
    PostfixApply,
    PrefixApply,
    Neg,
    UnaryPlus,
    MessageName,
    ApplyLevel1,
    Call,
    Part,
    List,
    AngleBracket,
    Paren,
    Blank(&'static str),
    OptionalBlank,
    PatternOrOptional,
}

#[derive(Clone, Copy)]
pub enum Op {
    Head(&'static str),
    Fn(Special),
}

use Group as G;
use Kind as K;
use Op::{Fn as F, Head as H};

type Level = (Kind, Group, &'static [(&'static str, Op)]);

/// `_mathematica_op_precedence`, loosest binding first.
pub static OPS: &[Level] = &[
    (K::Postfix, G::None, &[(";", F(Special::CompoundNull))]),
    (K::Infix, G::Flat, &[(";", H("CompoundExpression"))]),
    (
        K::Infix,
        G::Right,
        &[("=", H("Set")), (":=", H("SetDelayed"))],
    ),
    (K::Postfix, G::None, &[("=.", H("Unset"))]),
    (
        K::Infix,
        G::Right,
        &[
            ("+=", H("AddTo")),
            ("-=", H("SubtractFrom")),
            ("*=", H("TimesBy")),
            ("/=", H("DivideBy")),
        ],
    ),
    (K::Infix, G::Right, &[("\u{2234}", H("Therefore"))]),
    (K::Infix, G::Left, &[("//", F(Special::PostfixApply))]),
    (K::Postfix, G::None, &[("&", H("Function"))]),
    (K::Infix, G::Left, &[("/.", H("ReplaceAll"))]),
    (
        K::Infix,
        G::Right,
        &[
            ("->", H("Rule")),
            (":>", H("RuleDelayed")),
            ("\u{f522}", H("Rule")),
            ("\u{f51f}", H("RuleDelayed")),
        ],
    ),
    (K::Infix, G::Flat, &[("\u{2194}", H("LeftRightArrow"))]),
    (K::Infix, G::Left, &[("/;", H("Condition"))]),
    (K::Infix, G::Left, &[(":", F(Special::PatternOrOptional))]),
    (K::Infix, G::Flat, &[("|", H("Alternatives"))]),
    (
        K::Postfix,
        G::None,
        &[("..", H("Repeated")), ("...", H("RepeatedNull"))],
    ),
    (K::Infix, G::Flat, &[("||", H("Or"))]),
    (K::Infix, G::Flat, &[("&&", H("And"))]),
    (K::Prefix, G::None, &[("!", H("Not"))]),
    (
        K::Infix,
        G::Flat,
        &[("===", H("SameQ")), ("=!=", H("UnsameQ"))],
    ),
    (
        K::Infix,
        G::Flat,
        &[
            ("==", H("Equal")),
            ("!=", H("Unequal")),
            ("<=", H("LessEqual")),
            ("<", H("Less")),
            (">=", H("GreaterEqual")),
            (">", H("Greater")),
        ],
    ),
    (K::Infix, G::Flat, &[("\u{2248}", H("TildeTilde"))]),
    (K::Infix, G::Flat, &[(";;", H("Span"))]),
    (K::Infix, G::Flat, &[("+", H("Plus")), ("-", H("Plus"))]),
    (K::Infix, G::Flat, &[("\u{2295}", H("CirclePlus"))]),
    (K::Infix, G::Flat, &[("\u{22c6}", H("Star"))]),
    (K::Infix, G::Flat, &[("*", H("Times")), ("/", H("Times"))]),
    (K::Infix, G::Flat, &[("\u{2297}", H("CircleTimes"))]),
    (K::Infix, G::Flat, &[(".", H("Dot"))]),
    (
        K::Prefix,
        G::None,
        &[("-", F(Special::Neg)), ("+", F(Special::UnaryPlus))],
    ),
    (
        K::Prefix,
        G::None,
        &[("\u{2207}", H("Del")), ("\u{25a1}", H("Square"))],
    ),
    (K::Infix, G::Right, &[("^", H("Power"))]),
    (K::Postfix, G::None, &[("'", F(Special::Derivative))]),
    (
        K::Infix,
        G::Right,
        &[
            ("@@", H("Apply")),
            ("/@", H("Map")),
            ("//@", H("MapAll")),
            ("@@@", F(Special::ApplyLevel1)),
        ],
    ),
    (K::Infix, G::Right, &[("@", F(Special::PrefixApply))]),
    (
        K::Postfix,
        G::None,
        &[
            ("!", H("Factorial")),
            ("!!", H("Factorial2")),
            ("--", H("Decrement")),
        ],
    ),
    // Prefix decrement binds tighter than factorial, but postfix decrement
    // binds tighter still. Keep the original postfix sweep above as well:
    // a base ending in a pending factorial must complete before its decrement.
    (K::Prefix, G::None, &[("--", H("PreDecrement"))]),
    (K::Postfix, G::None, &[("--", H("Decrement"))]),
    (
        K::Infix,
        G::None,
        &[("[", F(Special::Call)), ("[[", F(Special::Part))],
    ),
    (
        K::Prefix,
        G::None,
        &[
            ("{", F(Special::List)),
            ("(", F(Special::Paren)),
            ("\u{2329}", F(Special::AngleBracket)),
        ],
    ),
    (K::Infix, G::None, &[("?", H("PatternTest"))]),
    (
        K::Postfix,
        G::None,
        &[
            ("_", F(Special::Blank("Blank"))),
            ("_.", F(Special::OptionalBlank)),
            ("__", F(Special::Blank("BlankSequence"))),
            ("___", F(Special::Blank("BlankNullSequence"))),
        ],
    ),
    (
        K::Infix,
        G::None,
        &[
            ("_", H("Blank")),
            ("__", H("BlankSequence")),
            ("___", H("BlankNullSequence")),
        ],
    ),
    (
        K::Prefix,
        G::None,
        &[("#", H("Slot")), ("##", H("SlotSequence"))],
    ),
    (K::Infix, G::Flat, &[("::", F(Special::MessageName))]),
];

/// `_from_fullform_to_fullformlist`: a FullForm string's nesting. Nodes
/// live in an arena, as SymPy's lists are shared between the stack and
/// their parents (an extra `]` pops the outermost list without error).
pub fn fullform_to_list(wmexpr: &str) -> Result<Tok, Fail> {
    enum Item {
        S(String),
        Node(usize),
    }
    fn build(nodes: &[Vec<Item>], k: usize) -> Tok {
        Tok::L(
            nodes[k]
                .iter()
                .map(|i| match i {
                    Item::S(s) => Tok::S(s.clone()),
                    Item::Node(j) => build(nodes, *j),
                })
                .collect(),
        )
    }
    let chars: Vec<char> = wmexpr.chars().collect();
    let mut nodes: Vec<Vec<Item>> = vec![vec![]];
    let mut stack: Vec<usize> = vec![0];
    let mut last = 0;
    let index_error = || Fail::Index("list index out of range".into());
    for (pos, c) in chars.iter().enumerate() {
        if !matches!(c, '[' | ']' | ',') {
            continue;
        }
        let expr: String = chars[last..pos]
            .iter()
            .filter(|c| !matches!(c, ',' | ']' | '['))
            .collect::<String>()
            .trim()
            .to_string();
        let top = *stack.last().ok_or_else(index_error)?;
        match c {
            ',' => {
                if !expr.is_empty() {
                    nodes[top].push(Item::S(expr));
                }
            }
            ']' => {
                if !expr.is_empty() {
                    nodes[top].push(Item::S(expr));
                }
                stack.pop();
            }
            _ => {
                nodes.push(vec![Item::S(expr)]);
                let k = nodes.len() - 1;
                nodes[top].push(Item::Node(k));
                stack.push(k);
            }
        }
        last = pos + 1;
    }
    let Tok::L(out) = build(&nodes, 0) else {
        unreachable!()
    };
    out.into_iter().next().ok_or_else(index_error)
}

/// `_from_mathematica_to_tokens` then `_from_tokens_to_fullformlist`:
/// Mathematica source to its full-form list.
pub fn fullform(code: &str) -> Result<Tok, Fail> {
    fullform_version(code, IdentifierVersion::default())
}

pub fn fullform_version(code: &str, version: IdentifierVersion) -> Result<Tok, Fail> {
    let source = named_characters_to_unicode(code)?;
    fullformlist(tokenize_version(&source, version)?)
}

pub mod legacy;

/// Validate a frontend's Unicode database version independently of its runtime.
pub fn identifier_version(version: &str) -> Result<IdentifierVersion, Fail> {
    match version {
        "14.0.0" => Ok(IdentifierVersion::Unicode14),
        "15.0.0" => Ok(IdentifierVersion::Unicode15),
        "15.1.0" => Ok(IdentifierVersion::Unicode15_1),
        "16.0.0" => Ok(IdentifierVersion::Unicode16),
        "17.0.0" => Ok(IdentifierVersion::Unicode17),
        _ => Err(Fail::Runtime(format!(
            "unsupported Mathematica identifier Unicode version: {version}"
        ))),
    }
}

pub mod conversions;
