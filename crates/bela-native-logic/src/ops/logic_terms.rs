//! `sympy.logic.boolalg`'s term builders (`bool_minterm`, `bool_maxterm`,
//! `bool_monomial`, `term_to_integer`), `truth_table`, and
//! `sympy.logic.utilities.dimacs.load`.

use std::sync::{Arc, Mutex};

use num_bigint::BigInt;
use bela_core::{Error, Expr, Integer};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

fn value_error(m: impl Into<String>) -> NativeError {
    NativeError::Core(Error::InvalidArgument(m.into()))
}

/// The items of an iterable argument (a host iterable through the host).
fn items(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(xs) | Value::Tuple(xs) | Value::Set(xs) => Ok(xs.clone()),
        Value::Str(s) => Ok(s
            .chars()
            .map(|c| Value::Str(c.to_string().into()))
            .collect()),
        _ => ctx.host.iter_items(v, false)?.ok_or_else(|| {
            NativeError::Core(Error::Type(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            )))
        }),
    }
}

/// `len(v)` of a sized argument.
fn sized(ctx: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(_) | Value::Tuple(_) | Value::Set(_) | Value::Str(_) | Value::Dict(_) => {
            items(ctx, v)
        }
        Value::Foreign(_) if ctx.host.has_attr(v, "__len__") => items(ctx, v),
        _ => Err(NativeError::Core(Error::Type(format!(
            "object of type '{}' has no len()",
            ctx.host.type_name(v)
        )))),
    }
}

/// `ibin(n, bits)` for an `int` `n` and `bits` an int.
fn ibin(n: &Integer, bits: usize) -> Result<Vec<Value>> {
    let n = n.to_big();
    if n < BigInt::from(0) {
        return Err(value_error("negative numbers are not allowed"));
    }
    let digits = if n == BigInt::from(0) {
        String::new()
    } else {
        n.to_str_radix(2)
    };
    if digits.len() > bits {
        return Err(value_error(format!("`bits` must be >= {}", digits.len())));
    }
    let pad = bits - digits.len();
    Ok(std::iter::repeat_n(0, pad)
        .chain(digits.bytes().map(|b| i64::from(b == b'1')))
        .map(|b| Value::Int(Integer::from(b)))
        .collect())
}

/// `k` as a term: `ibin(k, len(variables))` for an `int`, else its items; and the variables sympified.
fn term(ctx: &Ctx<'_>, k: &Value, variables: &Value) -> Result<(Vec<Value>, Vec<Expr>)> {
    let vars = sized(ctx, variables)?;
    let bits = match k {
        Value::Int(n) => ibin(n, vars.len())?,
        // `ibin`'s `as_int` refuses a bool.
        Value::Bool(b) => {
            return Err(value_error(format!(
                "{} is not an integer",
                if *b { "True" } else { "False" }
            )));
        }
        _ => items(ctx, k)?,
    };
    let vars = vars
        .iter()
        .map(|v| ctx.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    Ok((bits, vars))
}

fn eq_int(ctx: &Ctx<'_>, v: &Value, n: i64) -> Result<bool> {
    match v {
        Value::Int(i) => Ok(i.to_i64() == Some(n)),
        Value::Bool(b) => Ok(i64::from(*b) == n),
        _ => ctx.host.eq(v, &Value::Int(Integer::from(n))),
    }
}

fn var(vars: &[Expr], i: usize) -> Result<Expr> {
    vars.get(i)
        .cloned()
        .ok_or_else(|| NativeError::Core(Error::Index("tuple index out of range".into())))
}

/// `_convert_to_varsSOP`/`_convert_to_varsPOS`: the literals of a term
/// (`direct` the bit of the plain variable), joined by `And`/`Or`.
fn convert(ctx: &Ctx<'_>, bits: &[Value], vars: &[Expr], direct: i64, and: bool) -> Result<Value> {
    let mut lits = vec![];
    for (i, b) in bits.iter().enumerate() {
        if eq_int(ctx, b, 3)? {
            continue;
        }
        let v = var(vars, i)?;
        lits.push(if eq_int(ctx, b, direct)? {
            v
        } else {
            ctx.core.not(&v)?
        });
    }
    Ok(Value::Expr(ctx.core.and_or(and, lits)?))
}

pub static BOOL_MINTERM: Op = Op::function(
    "bool_minterm",
    "sympy.logic.boolalg.bool_minterm",
    &[pos("k", Ty::Any), pos("variables", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let (bits, vars) = term(ctx, &a.value(0), &a.value(1))?;
        convert(ctx, &bits, &vars, 1, true)
    },
);

pub static BOOL_MAXTERM: Op = Op::function(
    "bool_maxterm",
    "sympy.logic.boolalg.bool_maxterm",
    &[pos("k", Ty::Any), pos("variables", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let (bits, vars) = term(ctx, &a.value(0), &a.value(1))?;
        convert(ctx, &bits, &vars, 0, false)
    },
);

pub static BOOL_MONOMIAL: Op = Op::function(
    "bool_monomial",
    "sympy.logic.boolalg.bool_monomial",
    &[pos("k", Ty::Any), pos("variables", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let (bits, vars) = term(ctx, &a.value(0), &a.value(1))?;
        let mut lits = vec![];
        for (i, b) in bits.iter().enumerate() {
            if eq_int(ctx, b, 1)? {
                lits.push(var(&vars, i)?);
            }
        }
        if lits.is_empty() {
            return Ok(Value::Expr(ctx.core.boolean(true)));
        }
        Ok(Value::Expr(ctx.core.and_or(true, lits)?))
    },
);

pub static TERM_TO_INTEGER: Op = Op::function(
    "term_to_integer",
    "sympy.logic.boolalg.term_to_integer",
    &[pos("term", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        // `int(''.join(map(str, list(term))), 2)`.
        let mut text = String::new();
        for v in items(ctx, &a.value(0))? {
            match &v {
                Value::Int(n) => text.push_str(&n.to_string()),
                Value::Bool(b) => text.push_str(if *b { "True" } else { "False" }),
                Value::Str(t) => text.push_str(t),
                _ => text.push_str(&ctx.host.to_str(&v)?),
            }
        }
        if !text.is_empty() && text.len() <= 63 && text.bytes().all(|b| b == b'0' || b == b'1') {
            let n = i64::from_str_radix(&text, 2).expect("binary digits");
            return Ok(Value::Int(Integer::from(n)));
        }
        let digits: String = text.chars().filter(|&c| c != '_').collect();
        let shown = Value::Str(text.clone().into()).py_repr()?;
        let bad = || value_error(format!("invalid literal for int() with base 2: {shown}"));
        let t = digits.trim();
        let (neg, body) = match t.strip_prefix('-') {
            Some(b) => (true, b),
            None => (false, t.strip_prefix('+').unwrap_or(t)),
        };
        let body = body
            .strip_prefix("0b")
            .or_else(|| body.strip_prefix("0B"))
            .unwrap_or(body);
        if body.is_empty() || text.starts_with('_') || text.contains("__") || text.ends_with('_') {
            return Err(bad());
        }
        let n = BigInt::parse_bytes(body.as_bytes(), 2).ok_or_else(bad)?;
        Ok(Value::Int(Integer::from_big(if neg { -n } else { n })))
    },
);

pub static TRUTH_TABLE: Op = Op::function(
    "truth_table",
    "sympy.logic.boolalg.truth_table",
    &[
        pos("expr", Ty::Any),
        pos("variables", Ty::Any),
        opt("input", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |ctx, a: &Args| {
        // A generator function: its errors surface at the first `next()`.
        let rows = (|| -> Result<Option<(Vec<Expr>, Expr)>> {
            let vars = items(ctx, &a.value(1))?
                .iter()
                .map(|v| ctx.sympify_expr(v))
                .collect::<Result<Vec<_>>>()?;
            let e = ctx.sympify_expr(&a.value(0))?;
            let boolean = super::logic::is_boolean_function(ctx, &e)?;
            if !boolean && !bela_core::boolean_support::is_literal(&e) {
                return Ok(None);
            }
            Ok(Some((vars, e)))
        })();
        let input = ctx.truthy(&a.value(2))?;
        let state = Arc::new(Mutex::new((rows.map_err(Some), 0u64)));
        Ok(Value::iter(move || {
            let mut st = state.lock().expect("truth table lock");
            let (rows, i) = &mut *st;
            let (vars, e) = match rows {
                Err(err) => {
                    return match err.take() {
                        Some(err) => Err(err),
                        None => Ok(None),
                    };
                }
                Ok(None) => return Ok(None),
                Ok(Some(r)) => r,
            };
            let n = vars.len();
            if n < 64 && *i >= 1u64 << n {
                return Ok(None);
            }
            let core = bela_core::Context::global();
            let term: Vec<i64> = (0..n).map(|j| ((*i >> (n - 1 - j)) & 1) as i64).collect();
            let mut map = bela_core::hash::ExprMap::default();
            for (v, b) in vars.iter().zip(&term) {
                map.insert(v.clone(), core.integer(*b));
            }
            let value = bela_core::subs::xreplace_user(std::slice::from_ref(e), &map)?
                .pop()
                .expect("one root");
            *i += 1;
            let value = Value::Expr(value);
            Ok(Some(if input {
                Value::Tuple(vec![
                    Value::List(
                        term.into_iter()
                            .map(|b| Value::Int(Integer::from(b)))
                            .collect(),
                    ),
                    value,
                ])
            } else {
                value
            }))
        }))
    },
);

/// Python's `\s` (a `str` pattern).
fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

pub static DIMACS_LOAD: Op = Op::function(
    "load",
    "sympy.logic.utilities.dimacs.load",
    &[pos("s", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let s = a.value(0);
        let text = match &s {
            Value::Str(t) => t.to_string(),
            _ => ctx.host.str_arg(&s).ok_or_else(|| {
                NativeError::Core(Error::Attribute(format!(
                    "'{}' object has no attribute 'split'",
                    ctx.host.type_name(&s)
                )))
            })?,
        };
        let core = ctx.core;
        let mut clauses = vec![];
        for line in text.split('\n') {
            // `c.*` and `p\s*cnf\s*(\d*)\s*(\d*)`, matched at the start.
            if line.starts_with('c') {
                continue;
            }
            if let Some(rest) = line.strip_prefix('p') {
                if rest.trim_start_matches(is_space).starts_with("cnf") {
                    continue;
                }
            }
            let mut lits = vec![];
            for tok in line.split(' ') {
                if tok.is_empty() {
                    continue;
                }
                let n = ctx.host.int(&Value::Str(tok.into()))?.to_big();
                if n == BigInt::from(0) {
                    continue;
                }
                let sym = core.symbol(&format!("cnf_{}", n.magnitude()));
                lits.push(if n < BigInt::from(0) {
                    core.not(&sym)?
                } else {
                    sym
                });
            }
            if !lits.is_empty() {
                clauses.push(core.and_or(false, lits)?);
            }
        }
        Ok(Value::Expr(core.and_or(true, clauses)?))
    },
);

/// `coeff == 1` of an `anf_coeffs` item (an int, a bool, or a SymPy one).
fn is_one(v: &Value) -> bool {
    match v {
        Value::Int(i) => i.to_i64() == Some(1),
        Value::Bool(b) => *b,
        Value::Expr(e) => e.is_one(),
        _ => false,
    }
}

/// `ANFform(variables, truthvalues)`.
pub static ANFFORM: Op = Op::function(
    "ANFform",
    "sympy.logic.boolalg.ANFform",
    &[pos("variables", Ty::Any), pos("truthvalues", Ty::Any)],
    Ty::Any,
    |ctx, a: &Args| {
        let vars = sized(ctx, &a.value(0))?;
        let tv = a.value(1);
        let nvalues = sized(ctx, &tv)?.len();
        let n = vars.len();
        if Some(nvalues) != 1usize.checked_shl(n as u32) {
            return Err(value_error(format!(
                "The number of truth values must be equal to 2^{n}, got {nvalues}"
            )));
        }
        let vars = vars
            .iter()
            .map(|v| ctx.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        let coeffs = super::logic_inference::anf_coeffs(ctx, &tv)?;
        let core = ctx.core;
        let mut terms = vec![];
        for (i, c) in coeffs.iter().enumerate() {
            if !is_one(c) {
                continue;
            }
            // The i-th tuple of `product((0, 1), repeat=n)`: the bits of i.
            let vs: Vec<Expr> = (0..n)
                .filter(|j| (i >> (n - 1 - j)) & 1 == 1)
                .map(|j| vars[j].clone())
                .collect();
            terms.push(if vs.is_empty() {
                core.boolean(true)
            } else {
                core.and_or(true, vs)?
            });
        }
        Ok(Value::Expr(core.xor_opt(terms, false)?))
    },
);
