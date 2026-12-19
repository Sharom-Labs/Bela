//! SymPy-syntax strings to expressions without Python: what
//! `sympify("x**2 + sin(x)")` (`parse_expr` with SymPy's standard
//! transformations and `convert_xor`) builds, for the part of Python's
//! expression syntax that maps onto engine constructors.
//!
//! Supported: integer, float and imaginary literals (`auto_number`),
//! names (`auto_symbol`: unknown names are symbols, or undefined functions
//! when called; the namespace's constants and built-in functions),
//! `+ - * / // % ** ^`, unary signs, `x!` and `x!!`, the order relations
//! and tuples. Immutable explicit-matrix constructors additionally accept nested
//! list data without projecting general list literals into expressions.
//! Anything else Python would evaluate (attributes, keyword
//! arguments, `lambda`, equality, logic operators, names of SymPy's
//! namespace that are not built-in functions or constants) is
//! [`Fail::Unsupported`], so a front end can fall back to Python.

mod install;
mod lexer;
mod names;
mod parser;
pub use parser::float_literal;
pub mod unevaluated;

pub use install::install;

use crate::{Context, Expr};

/// Why a string did not parse natively.
#[derive(Debug)]
pub enum Fail {
    /// Python would raise `SyntaxError` (SymPy's `sympify` turns it into
    /// `SympifyError`).
    Syntax(String),
    /// Python's tokenizer would raise `TokenError` (`x!!!`).
    Token(String),
    /// Valid input that the native parser does not build.
    Unsupported(String),
    /// An error building an expression.
    Core(crate::Error),
}

impl From<crate::Error> for Fail {
    fn from(e: crate::Error) -> Fail {
        Fail::Core(e)
    }
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fail::Syntax(m) => write!(f, "SyntaxError: {m}"),
            Fail::Token(m) => write!(f, "TokenError: {m}"),
            Fail::Unsupported(m) => write!(f, "unsupported: {m}"),
            Fail::Core(e) => write!(f, "{e}"),
        }
    }
}

mod runtime_value;
pub use runtime_value::{RuntimeValue, parse_runtime_value};

/// Scalar value returned by native string sympification. Literal Python bools
/// and None are not silently converted to symbolic Boolean atoms or symbols.
#[derive(Debug)]
pub enum ParsedValue {
    Expr(Expr),
    Bool(bool),
    None,
}

/// Parse a scalar string while retaining standalone Python literal types.
/// The expression-only API below intentionally retains its existing contract.
pub fn parse_value(c: &Context, source: &str) -> Result<ParsedValue, Fail> {
    let normalized = source.replace('\n', "");
    let tokens = lexer::tokenize(&normalized)?;
    check_sympy_tokens(&tokens)?;
    let mut literal = tokens.as_slice();
    while let [lexer::Tok::Op("("), inner @ .., lexer::Tok::Op(")")] = literal {
        literal = inner;
    }
    if let [lexer::Tok::Name(name)] = literal {
        match name.as_str() {
            "True" => return Ok(ParsedValue::Bool(true)),
            "False" => return Ok(ParsedValue::Bool(false)),
            "None" => return Ok(ParsedValue::None),
            _ => {}
        }
    }
    parser::Parser::new(c, tokens)
        .parse()
        .map(ParsedValue::Expr)
}

/// `sympify(s)` for a SymPy-syntax string, in `c`.
pub fn parse_expr(c: &Context, s: &str) -> Result<Expr, Fail> {
    // `sympify` drops newlines before parsing.
    let s = s.replace('\n', "");
    let tokens = lexer::tokenize(&s)?;
    check_sympy_tokens(&tokens)?;
    parser::Parser::new(c, tokens).parse()
}

/// `parse_expr(s)` with SymPy's standard transformations only (no
/// `convert_xor`), evaluating, with no local or global names given. There
/// `^` is Python's xor, which the native parser doesn't build, and a line
/// break is a token of Python's, which `sympify` drops first: both are
/// [`Fail::Unsupported`], so the front end runs Python's parser.
pub fn parse_expr_standard(c: &Context, s: &str) -> Result<Expr, Fail> {
    if s.contains(['\n', '\r']) {
        return Err(Fail::Unsupported("a line break".into()));
    }
    let tokens = lexer::tokenize(s)?;
    if tokens.iter().any(|t| matches!(t, lexer::Tok::Op("^"))) {
        return Err(Fail::Unsupported("`^` without convert_xor".into()));
    }
    check_sympy_tokens(&tokens)?;
    parser::Parser::new(c, tokens).parse()
}

/// Inspect Python's lexer output before its transformations rewrite names.
/// Kinds 0, 1, and 2 denote identifiers, operators, and opaque literals.
pub fn check_sympy_lexemes(source: Vec<(u8, String)>) -> Result<(), Fail> {
    let tokens = source
        .into_iter()
        .map(|(kind, text)| {
            use lexer::Tok;
            if kind == 0 {
                Tok::Name(text)
            } else if kind == 1
                && let Some(op) = lexer::operator(&text)
            {
                Tok::Op(op)
            } else {
                Tok::Str(text)
            }
        })
        .collect::<Vec<_>>();
    check_sympy_tokens(&tokens)
}

fn check_sympy_tokens(tokens: &[lexer::Tok]) -> Result<(), Fail> {
    use bela_core::native_names::{native_keyword, native_only};
    use lexer::Tok;
    let mut keywords_by_scope = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        let previous = i.checked_sub(1).and_then(|j| tokens.get(j));
        match token {
            Tok::Op("(") => keywords_by_scope.push(match previous {
                Some(Tok::Name(n)) => native_keyword(n),
                _ => None,
            }),
            Tok::Op("[" | "{") => keywords_by_scope.push(None),
            Tok::Op(")" | "]" | "}") => {
                keywords_by_scope.pop();
            }
            Tok::Name(name) if !matches!(previous, Some(Tok::Op("."))) => {
                if native_only(name)
                    || matches!(
                        bela_core::native_roots::NativeRoot::from_name(name),
                        Some(bela_core::native_roots::NativeRoot::Cube)
                    )
                    || (keywords_by_scope.last() == Some(&Some(name.as_str()))
                        && tokens.get(i + 1) == Some(&Tok::Op("=")))
                {
                    return Err(Fail::Core(crate::Error::InvalidArgument(format!(
                        "Use SymPy syntax, such as asin(x) or oo; {name:?} is not a supported spelling here"
                    ))));
                }
            }
            _ => (),
        }
    }
    Ok(())
}

/// The symbol a name in held math text means: the native API passes its
/// own symbol of that name (one name, one symbol), so parsed text and
/// constructed symbols agree.
pub type SymbolMaker = fn(&Context, &str) -> crate::Result<Expr>;

/// Native construction of an explicit or Unicode-scripted symbol.
pub type ScriptedSymbolMaker =
    fn(&Context, &str, bela_core::symbol_scripts::Scripts, Option<&Expr>) -> crate::Result<Expr>;

#[derive(Clone, Copy)]
struct SymbolMakers {
    plain: SymbolMaker,
    scripted: Option<ScriptedSymbolMaker>,
}

/// Parse native mathematical syntax into ordered, unevaluated engine nodes.
/// This parser accepts no host-language calls or attributes. Built-in calls
/// may have named mathematical parameters. Release with `Context::doit`.
/// Undeclared variables are plain symbols; see [`parse_held_with`].
pub fn parse_held(c: &Context, source: &str) -> Result<Expr, Fail> {
    parse_held_with(c, source, |c, name| Ok(c.symbol(name)))
}

/// [`parse_held`] with names made into symbols by `symbol`.
pub fn parse_held_with(c: &Context, source: &str, symbol: SymbolMaker) -> Result<Expr, Fail> {
    held_with(
        c,
        source,
        SymbolMakers {
            plain: symbol,
            scripted: None,
        },
    )
}

/// Parse native text including the checked scripted-symbol constructor.
pub fn parse_held_with_scripts(
    c: &Context,
    source: &str,
    plain: SymbolMaker,
    scripted: ScriptedSymbolMaker,
) -> Result<Expr, Fail> {
    held_with(
        c,
        source,
        SymbolMakers {
            plain,
            scripted: Some(scripted),
        },
    )
}

fn held_with(c: &Context, source: &str, symbols: SymbolMakers) -> Result<Expr, Fail> {
    if source.len() <= 16_384 && source.trim_start().starts_with('{') {
        return held_set_builder(c, source.trim(), symbols);
    }
    parse_held_terms(c, source, &[], symbols)
}

fn held_set_builder(c: &Context, source: &str, symbols: SymbolMakers) -> Result<Expr, Fail> {
    use bela_core::Compound;
    let invalid = || Fail::Syntax("expected {expression | variable ∈ Set}".into());
    let inner = source
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .ok_or_else(invalid)?;
    let (body, declarations) = inner.split_once('|').ok_or_else(invalid)?;
    if body.contains(['{', '}']) {
        return Err(invalid());
    }
    let mut variables = Vec::new();
    let mut bases = Vec::new();
    for clause in declarations.split(',') {
        let (name, domain) = clause.trim().split_once('∈').ok_or_else(invalid)?;
        let name = name.trim();
        if name.is_empty()
            || !name.chars().next().is_some_and(char::is_alphabetic)
            || !name.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
            || variables.contains(&name)
        {
            return Err(invalid());
        }
        if variables.len() >= 32 {
            return Err(Fail::Unsupported("too many set-builder variables".into()));
        }
        let kind = match domain.trim() {
            "ℤ" | "Integers" => Compound::Integers,
            "ℕ" | "PositiveIntegers" => Compound::Naturals,
            "NonNegativeIntegers" => Compound::Naturals0,
            "ℚ" | "Rationals" => Compound::Rationals,
            "ℝ" | "Reals" => Compound::Reals,
            "ℂ" | "Complexes" => Compound::Complexes,
            name => {
                return Err(Fail::Unsupported(format!(
                    "unsupported set-builder domain {name}"
                )));
            }
        };
        if !matches!(
            parse_held_terms(c, name, &[], symbols)?.node(),
            bela_core::Node::Symbol(_)
        ) {
            return Err(invalid());
        }
        variables.push(name);
        bases.push(c.set_singleton(kind));
    }
    let body = parse_held_terms(c, body, &variables, symbols)?;
    let vars = c.tuple(
        &variables
            .iter()
            .map(|name| (symbols.plain)(c, name))
            .collect::<crate::Result<Vec<_>>>()?,
    )?;
    let lambda = c.lambda_new(&vars, &body)?;
    bases.insert(0, lambda);
    Ok(c.set_raw(Compound::ImageSet, bases))
}

fn parse_held_terms(
    c: &Context,
    source: &str,
    binders: &[&str],
    symbols: SymbolMakers,
) -> Result<Expr, Fail> {
    if source.len() > 16_384 {
        return Err(Fail::Unsupported(
            "held source exceeds the text budget".into(),
        ));
    }
    let tokens = lexer::tokenize_native(source, symbols.scripted.is_some())?;
    if tokens.len() > 256 {
        return Err(Fail::Unsupported(
            "held source exceeds the token budget".into(),
        ));
    }
    // The parser accepts string literals only as named convention choices,
    // not as mathematical atoms or arbitrary function arguments.
    let mut depth = 0;
    for token in &tokens {
        match token {
            lexer::Tok::Op("(") => {
                depth += 1;
                if depth > 32 {
                    return Err(Fail::Unsupported(
                        "held source exceeds the nesting budget".into(),
                    ));
                }
            }
            lexer::Tok::Op(")") => {
                if depth == 0 {
                    return Err(Fail::Syntax("unmatched closing parenthesis".into()));
                }
                depth -= 1;
            }
            _ => (),
        }
    }
    if binders.is_empty() {
        return parser::Parser::held(c, tokens, symbols).parse();
    }
    let mut terms = Vec::with_capacity(tokens.len());
    for token in tokens {
        if matches!(terms.last(), Some(lexer::Tok::Number(_)))
            && matches!(&token, lexer::Tok::Name(name) if binders.contains(&name.as_str()))
        {
            terms.push(lexer::Tok::Op("*"));
        }
        terms.push(token);
    }
    parser::Parser::held(c, terms, symbols).parse()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod typed_tests;

/// Native string sympification with typed engine exception transport.
pub fn sympify_value(c: &Context, source: &str) -> crate::Result<ParsedValue> {
    parse_value(c, source).map_err(|error| match error {
        Fail::Core(error) => error,
        Fail::Syntax(message) => crate::Error::SympifyParse {
            source: source.into(),
            message,
            line: if source.trim().is_empty() { 0 } else { 1 },
        },
        error => crate::Error::Unsupported(format!("native string sympification: {error}")),
    })
}
