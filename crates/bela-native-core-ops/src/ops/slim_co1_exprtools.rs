//! Core arithmetic helpers shared by Python and native callers.
use crate::op::{Lit, Ty, opt, pos, varargs};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Compound, Context, Expr, Node};

pub static MONOTONIC_SIGN: Op = Op::function(
    "_monotonic_sign",
    "sympy.core.exprtools._monotonic_sign",
    &[pos("e", Ty::Any)],
    Ty::Any,
    |c, a| monotonic_sign(c.core, &[c.sympify_expr(&a.value(0))?]),
).fast(crate::Fast::Exprs(monotonic_sign));

fn monotonic_sign(core: &Context, expressions: &[Expr]) -> Result<Value> {
    Ok(core.monotonic_sign(&expressions[0])?
        .map(Value::Expr).unwrap_or(Value::None))
}
pub static MEXPAND: Op = Op::function(
    "_mexpand",
    "sympy.core.function._mexpand",
    &[pos("expr", Ty::Any), opt("recursive", Ty::Any, Lit::Bool(false))],
    Ty::Any,
    |c, a| {
        let recursive = boolean(c, &a.value(1), "recursive")?;
        if a.value(0).is_none() {
            return Ok(Value::None);
        }
        Ok(Value::Expr(c.core.mexpand_pub(&c.sympify_expr(&a.value(0))?, recursive)?))
    },
);
pub static GCD_TERMS: Op = Op::function(
    "_gcd_terms",
    "sympy.core.exprtools._gcd_terms",
    &[
        pos("terms", Ty::Any),
        opt("isprimitive", Ty::Any, Lit::Bool(false)),
        opt("fraction", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    gcd_terms,
).borrow_objects();
pub static UNEVALUATED_MUL: Op = Op::function(
    "_unevaluated_Mul",
    "sympy.core.mul._unevaluated_Mul",
    &[varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let args = a.varargs.iter().map(|v| c.strict_sympify(v)).collect::<Result<_>>()?;
        Ok(Value::Expr(c.core.unevaluated_mul(args)))
    },
);

pub fn expression_terms(e: Expr) -> Option<Vec<Expr>> {
    match e.node() {
        Node::Compound(Compound::Tuple, _) => None,
        Node::Add(_) => Some(bela_core::order::sympy_args(&e)),
        _ => Some(vec![e]),
    }
}

pub fn gcd_terms_parts(
    c: &Context,
    terms: Vec<Expr>,
    primitive: bool,
    fraction: bool,
) -> bela_core::Result<(Expr, Expr, Expr)> {
    let terms: Vec<_> = terms.into_iter().filter(|t| !t.is_zero()).collect();
    c.gcd_terms_parts(&terms, primitive, fraction)
}

pub fn boolean(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    if c.host.same_object(value, &Value::Bool(true)) {
        return Ok(true);
    }
    if c.host.same_object(value, &Value::Bool(false)) {
        return Ok(false);
    }
    Err(bela_core::Error::Type(format!(
        "argument '{name}': '{}' object cannot be converted to 'PyBool'",
        c.host.type_name(value),
    )).into())
}

fn gcd_terms(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let primitive = boolean(c, &a.value(1), "isprimitive")?;
    let fraction = boolean(c, &a.value(2), "fraction")?;
    let value = a.value(0);
    let expression = c.host.basic_expr(&value)?
        .map(|e| c.core.import(&e)).transpose()?;
    let terms = match expression.and_then(expression_terms) {
        Some(terms) => terms,
        None => {
            let iterator = c.host.iterator(&value)?;
            let mut terms = Vec::new();
            while let Some(value) = c.host.next_object(&iterator)? {
                terms.push(c.sympify_expr(&value)?);
            }
            terms
        },
    };
    let (a, b, d) = gcd_terms_parts(c.core, terms, primitive, fraction)?;
    Ok(Value::Tuple(vec![Value::Expr(a), Value::Expr(b), Value::Expr(d)]))
}

crate::register_ops! { MONOTONIC_SIGN, MEXPAND, GCD_TERMS, UNEVALUATED_MUL }
