//! `smtlib_code(expr, ...)`: the system `exprs` as SMT-LIB, after the
//! prefix expressions and the declarations of its symbols and undefined
//! functions, its Boolean parts asserted.

use crate::display::settings::StrHook;
use crate::display::to_str;
use crate::expr::{Expr, Func, Node};

use super::infer::{atoms, infer_types, is_symbol};
use super::printer::Arg;
use super::{
    Key, SmtError, SmtResult, SmtlibPrinter, SmtlibSettings, SymKind, SymVal, SymbolTable, TypeKey,
    class_key, classes, is_a, is_function, is_legal_name, undefined_head,
};

/// A prefix or suffix expression (or an expression not asserted): a
/// string as it is, or something to print.
#[derive(Clone, Debug)]
pub enum Item {
    Str(String),
    Expr(Expr),
    /// A lazily iterated prefix/suffix sequence owned by the caller.
    HostSequence(usize),
}

/// `smtlib_code`'s arguments other than the expressions.
#[derive(Clone, Debug)]
pub struct SmtOptions {
    pub auto_assert: bool,
    pub auto_declare: bool,
    pub settings: SmtlibSettings,
    pub symbol_table: SymbolTable,
    pub prefix: Vec<Item>,
    pub suffix: Vec<Item>,
}

/// What `smtlib_code` asks of its caller.
pub trait SmtHost {
    /// `log_warn(msg)`.
    fn warn(&mut self, msg: &str);

    /// `isinstance(e, Boolean)`.
    fn is_boolean(&mut self, e: &Expr) -> bool {
        classes(e).contains(&"Boolean")
    }

    /// The symbol table is complete: printing starts.
    fn ready(&mut self, _table: &SymbolTable) {}

    /// Preserve callback failures at the point they occur.
    fn check(&self) -> SmtResult<()> {
        Ok(())
    }

    fn auto_declare(&mut self, default: bool) -> SmtResult<bool> {
        Ok(default)
    }
    fn auto_assert(&mut self, default: bool) -> SmtResult<bool> {
        Ok(default)
    }
    fn signature_callable(&mut self, signature: &SymVal) -> SmtResult<bool> {
        Ok(matches!(
            signature.kind,
            SymKind::Type(_) | SymKind::Callable(_)
        ))
    }
    /// Iterate and print a prefix/suffix at its source evaluation point.
    fn print_sequence(
        &mut self,
        _index: usize,
        _printer: &mut SmtlibPrinter<'_>,
    ) -> SmtResult<Vec<String>> {
        Err(SmtError::Host)
    }
}

fn is_piecewise(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Piecewise, _))
}

/// The SMT type names of `sig`'s `__args__`.
fn type_names(p: &SmtlibPrinter<'_>, args: &[TypeKey]) -> SmtResult<Vec<String>> {
    args.iter()
        .map(|t| match p.settings.known_types.get(t) {
            Some(n) => Ok(n.clone()),
            None => Err(SmtError::KeyType(t.clone())),
        })
        .collect()
}

/// `_auto_declare_smtlib(sym, p, log_warn)`.
fn declare(
    sym: &Expr,
    p: &mut SmtlibPrinter<'_>,
    host: &mut dyn SmtHost,
) -> SmtResult<Option<String>> {
    if is_symbol(sym) {
        let key = Key::Expr(sym.clone());
        let Some(sig) = p.symbol_table.get(&key).cloned() else {
            return Err(SmtError::Key(key));
        };
        let SymKind::Type(t) = &sig.kind else {
            return Err(SmtError::AssertionError);
        };
        let name = type_names(p, std::slice::from_ref(t))?.remove(0);
        return p
            .s_expr("declare-const", &[Arg::Expr(sym), Arg::Str(name)])
            .map(Some);
    }
    if is_function(sym) {
        let key = class_key(sym);
        let Some(sig) = p.symbol_table.get(&key).cloned() else {
            return Err(SmtError::Key(key));
        };
        if !host.signature_callable(&sig)? {
            return Err(SmtError::AssertionError);
        }
        let args = match &sig.kind {
            SymKind::Callable(a) => a.clone(),
            SymKind::Type(_) | SymKind::Other => return Err(SmtError::NoArgs(sig)),
        };
        let names = type_names(p, &args)?;
        let Some((ret, params)) = names.split_last() else {
            return Err(SmtError::AssertionError);
        };
        let name = match undefined_head(sym) {
            Some(h) if is_legal_name(h.name()) => h.name().to_string(),
            Some(_) => return Err(SmtError::AssertionError),
            None => return Err(SmtError::NotImplemented(sym.clone())),
        };
        let params = format!("({})", params.join(" "));
        return p
            .s_expr(
                "declare-fun",
                &[Arg::Str(name), Arg::Str(params), Arg::Str(ret.clone())],
            )
            .map(Some);
    }
    host.warn(&format!(
        "Non-Symbol/Function `{}` will not be declared.",
        to_str(sym)
    ));
    host.check()?;
    Ok(None)
}

/// `_auto_assert_smtlib(e, p, log_warn)`.
fn auto_assert(e: &Expr, p: &mut SmtlibPrinter<'_>, host: &mut dyn SmtHost) -> SmtResult<Item> {
    host.check()?;
    let is_bool = |v: Option<&SymVal>| v.is_some_and(|v| v.is(&TypeKey::Bool));
    let mut assert = host.is_boolean(e) || is_bool(p.symbol_table.get(&Key::Expr(e.clone())));
    host.check()?;
    if !assert
        && is_function(e)
        && let Some(sig) = p.symbol_table.get(&class_key(e))
    {
        let Some(args) = sig.args() else {
            return Err(SmtError::NoArgs(sig.clone()));
        };
        assert = args.last().ok_or(SmtError::IndexError)? == &TypeKey::Bool;
    }
    if assert {
        let result = p.s_expr("assert", &[Arg::Expr(e)])?;
        host.check()?;
        return Ok(Item::Str(result));
    }
    host.warn(&format!(
        "Non-Boolean expression `{}` will not be asserted. Converting to SMTLib verbatim.",
        format_expr(e)
    ));
    host.check()?;
    Ok(Item::Expr(e.clone()))
}

/// The fallback rules: a symbol of unknown type is `float`; an undefined
/// function must have a known name or a type.
fn fallback(exprs: &[Expr], p: &mut SmtlibPrinter<'_>, host: &mut dyn SmtHost) -> SmtResult<()> {
    for e in exprs {
        for sym in atoms(std::slice::from_ref(e), |a| {
            is_symbol(a) || is_a(a, "Function")
        }) {
            let key = Key::Expr(sym.clone());
            if is_symbol(&sym)
                && !p.settings.known_constants.contains(&sym)
                && !p.symbol_table.contains(&key)
            {
                host.warn(&format!(
                    "Could not infer type of `{}`. Defaulting to float.",
                    to_str(&sym)
                ));
                host.check()?;
                p.symbol_table.insert(key, SymVal::of(TypeKey::Float));
            }
            let class = class_key(&sym);
            if is_function(&sym)
                && !p.settings.known_functions.contains(&class)
                && !p.symbol_table.contains(&class)
                && !is_piecewise(&sym)
            {
                return Err(SmtError::TypeError(format!(
                    "Unknown type of undefined function `{}`. Must be mapped to ``str`` in \
                     known_functions or mapped to ``Callable[..]`` in symbol_table.",
                    to_str(&sym)
                )));
            }
        }
    }
    Ok(())
}

/// The declarations of the symbols and functions of `exprs`, sorted.
fn declarations(
    exprs: &[Expr],
    p: &mut SmtlibPrinter<'_>,
    host: &mut dyn SmtHost,
) -> SmtResult<Vec<String>> {
    // `{name: obj}`: the last object of a name, at the first's place.
    fn put(v: &mut Vec<(String, Expr)>, name: String, e: Expr) {
        match v.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = e,
            None => v.push((name, e)),
        }
    }
    let mut constants: Vec<(String, Expr)> = Vec::new();
    for e in exprs {
        let mut free: Vec<Expr> = e.context().free_symbols(e).into_iter().collect();
        free.sort();
        for s in free {
            if !p.settings.known_constants.contains(&s) {
                put(&mut constants, symbol_name(&s), s);
            }
        }
    }
    let mut functions: Vec<(String, Expr)> = Vec::new();
    for e in exprs {
        for f in atoms(std::slice::from_ref(e), |a| is_a(a, "Function")) {
            if !p.settings.known_functions.contains(&class_key(&f)) && !is_piecewise(&f) {
                let name = match f.node() {
                    Node::Apply(h, _) => h.name().to_string(),
                    _ => classes(&f)[0].to_string(),
                };
                put(&mut functions, name, f);
            }
        }
    }
    let mut out = Vec::new();
    for (_, s) in constants.iter().chain(&functions) {
        if let Some(d) = declare(s, p, host)? {
            out.push(d);
        }
    }
    out.sort();
    Ok(out)
}

/// `f"{e}"`: `str(e)`, but a Float formats as the `Decimal` of its
/// string (`Float.__format__`).
fn format_expr(e: &Expr) -> String {
    let s = to_str(e);
    match e.node() {
        Node::Number(crate::number::Number::Float(_)) => decimal_str(&s),
        _ => s,
    }
}

/// `str(Decimal(s))` for a number string `s` as mpmath writes it.
pub(crate) fn decimal_str(s: &str) -> String {
    let (sign, body) = match s.strip_prefix('-') {
        Some(b) => ("-", b),
        None => ("", s.strip_prefix('+').unwrap_or(s)),
    };
    match body {
        "inf" => return format!("{sign}Infinity"),
        "nan" => return "NaN".into(),
        _ => {}
    }
    let (mant, exp) = match body.split_once(['e', 'E']) {
        Some((m, x)) => (m, x.parse::<i64>().unwrap_or(0)),
        None => (body, 0),
    };
    let (int, frac) = mant.split_once('.').unwrap_or((mant, ""));
    let digits = format!("{int}{frac}");
    let digits = match digits.trim_start_matches('0') {
        "" => "0".to_string(),
        d => d.to_string(),
    };
    let exp = exp - frac.len() as i64;
    let n = digits.len() as i64;
    let left = exp + n;
    let dot = if exp <= 0 && left > -6 { left } else { 1 };
    let (ip, fp) = if dot <= 0 {
        (
            "0".to_string(),
            format!(".{}{digits}", "0".repeat((-dot) as usize)),
        )
    } else if dot >= n {
        (
            format!("{digits}{}", "0".repeat((dot - n) as usize)),
            String::new(),
        )
    } else {
        (
            digits[..dot as usize].to_string(),
            format!(".{}", &digits[dot as usize..]),
        )
    };
    let x = if left == dot {
        String::new()
    } else {
        format!("E{:+}", left - dot)
    };
    format!("{sign}{ip}{fp}{x}")
}

fn symbol_name(e: &Expr) -> String {
    match e.node() {
        Node::Symbol(s) => s.name().to_string(),
        _ => to_str(e),
    }
}

/// `smtlib_code(exprs, ...)`, Python nodes printed by `hook`.
pub fn smtlib_code<'a>(
    exprs: &[Expr],
    opts: SmtOptions,
    hook: Option<StrHook<'a>>,
    host: &mut dyn SmtHost,
) -> SmtResult<String> {
    let table = infer_types(exprs, &opts.symbol_table)?;
    smtlib_code_inferred(
        exprs,
        SmtOptions {
            symbol_table: table,
            ..opts
        },
        hook,
        host,
    )
}

/// Continue after the source's inference/constructor boundary. Constructor
/// changes to its table must not be overwritten by a second inference pass.
pub fn smtlib_code_inferred<'a>(
    exprs: &[Expr],
    opts: SmtOptions,
    hook: Option<StrHook<'a>>,
    host: &mut dyn SmtHost,
) -> SmtResult<String> {
    let mut p = SmtlibPrinter::new(opts.settings, opts.symbol_table);
    p.check_names()?;
    if let Some(h) = hook {
        p.set_hook(h);
    }
    fallback(exprs, &mut p, host)?;
    host.ready(&p.symbol_table);
    host.check()?;
    let decls = if host.auto_declare(opts.auto_declare)? {
        declarations(exprs, &mut p, host)?
    } else {
        Vec::new()
    };
    host.check()?;
    let items: Vec<Item> = if host.auto_assert(opts.auto_assert)? {
        exprs
            .iter()
            .map(|e| auto_assert(e, &mut p, host))
            .collect::<SmtResult<_>>()?
    } else {
        exprs.iter().cloned().map(Item::Expr).collect()
    };
    let mut lines = Vec::new();
    let mut print = |p: &mut SmtlibPrinter<'_>, item: &Item| -> SmtResult<Vec<String>> {
        match item {
            Item::Str(s) => Ok(vec![s.clone()]),
            Item::Expr(e) => {
                let text = p.doprint(e)?;
                host.check()?;
                Ok(vec![text])
            }
            Item::HostSequence(index) => host.print_sequence(*index, p),
        }
    };
    for item in &opts.prefix {
        lines.extend(print(&mut p, item)?);
    }
    lines.extend(decls);
    for item in items.iter().chain(&opts.suffix) {
        lines.extend(print(&mut p, item)?);
    }
    Ok(lines.join("\n"))
}
