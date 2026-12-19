//! Internal descriptor boundary for the Python symbolic regression extension.
//! These are not registered in the public SymPy/native operation table.
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Error, Expr};
use bela_eval::regression::{self, NumericHost, Row, Unary};

pub static FAMILY_KEY: Op = Op::function(
    "_regression_family_key",
    "sympy_bela.ext.symbolic_regression._regression_family_key",
    &[
        pos("expression", Ty::Expr),
        pos("variables", Ty::Any),
        pos("linear", Ty::Any),
        pos("nonlinear", Ty::Any),
        pos("canonical", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let key = regression::family(
            c.core,
            &a.expr(c, 0)?,
            &exprs(c, &a.value(1))?,
            &exprs(c, &a.value(2))?,
            &exprs(c, &a.value(3))?,
            &exprs(c, &a.value(4))?,
        )?;
        let row = |r: Row| -> Result<Value> {
            Ok(Value::Tuple(
                r.into_iter()
                    .map(|(term, q)| -> Result<Value> {
                        Ok(Value::Tuple(vec![
                            Value::Expr(term),
                            Value::Expr(c.core.rational(q.numer().clone(), q.denom().clone())?),
                        ]))
                    })
                    .collect::<Result<Vec<_>>>()?,
            ))
        };
        Ok(Value::Tuple(vec![
            Value::Tuple(key.basis.into_iter().map(row).collect::<Result<Vec<_>>>()?),
            row(key.remainder)?,
        ]))
    },
);

pub static SEARCH: Op = Op::function(
    "_regression_search",
    "sympy_bela.ext.symbolic_regression._regression_search",
    &[
        pos("features", Ty::Any),
        pos("target", Ty::Any),
        pos("variables", Ty::Any),
        pos("atom_size", Ty::Int),
        pos("terms", Ty::Int),
        pos("unary", Ty::Any),
        pos("frequency_lo", Ty::Any),
        pos("frequency_hi", Ty::Any),
        pos("beam_width", Ty::Int),
        pos("max_candidates", Ty::Any),
        pos("start", Ty::Any),
        pos("deadline", Ty::Any),
        pos("deduplicate", Ty::Truthy),
        pos("clock", Ty::Callable),
        pos("least_squares", Ty::Callable),
    ],
    Ty::Any,
    search,
);

fn invalid(m: &'static str) -> crate::NativeError {
    Error::InvalidArgument(m.into()).into()
}

fn seq(value: &Value) -> Result<&[Value]> {
    match value {
        Value::List(xs) | Value::Tuple(xs) => Ok(xs),
        _ => Err(invalid("expected an internal regression sequence")),
    }
}
fn exprs(c: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    seq(v)?.iter().map(|e| c.convert(e)).collect()
}
fn float(v: &Value) -> Result<f64> {
    match v {
        Value::Float(x) => Ok(*x),
        Value::Int(x) => Ok(x.to_f64()),
        _ => Err(invalid("expected a real regression scalar")),
    }
}
fn size(c: &Ctx<'_>, v: &Value) -> Result<usize> {
    c.index(v, "regression size")
        .and_then(|i| usize::try_from(i).map_err(|_| invalid("invalid regression size")))
}

fn read_buffer(v: &Value) -> Result<Vec<f64>> {
    let Value::Bytes(bytes) = v else {
        return Err(invalid("expected a packed native float64 buffer"));
    };
    if !bytes.len().is_multiple_of(8) {
        return Err(invalid("invalid regression buffer length"));
    }
    Ok(bytes
        .chunks_exact(8)
        .map(|b| f64::from_ne_bytes(b.try_into().unwrap()))
        .collect())
}
fn buffer(values: &[f64]) -> Value {
    Value::Bytes(
        values
            .iter()
            .flat_map(|v| v.to_ne_bytes())
            .collect::<Vec<_>>()
            .into(),
    )
}

struct Host<'a, 'b> {
    c: &'a Ctx<'b>,
    clock: Value,
    least_squares: Value,
    target: Option<Value>,
}
impl NumericHost for Host<'_, '_> {
    type Error = crate::NativeError;
    fn clock(&mut self) -> Result<f64> {
        float(&self.c.host.call(&self.clock, vec![])?)
    }
    fn least_squares(
        &mut self,
        a: &[f64],
        y: &[f64],
        columns: usize,
    ) -> Result<Option<(Vec<f64>, f64)>> {
        let y = self.target.get_or_insert_with(|| buffer(y)).clone();
        let fit = self.c.host.call(
            &self.least_squares,
            vec![buffer(a), y, Value::int_u64(columns as u64)],
        )?;
        if fit.is_none() {
            return Ok(None);
        }
        let [coeff, loss] = seq(&fit)? else {
            return Err(invalid("expected coefficients and residual mean square"));
        };
        Ok(Some((read_buffer(coeff)?, float(loss)?)))
    }
}

fn search(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = read_buffer(&a.value(0))?;
    let y = read_buffer(&a.value(1))?;
    if y.is_empty()
        || !x.len().is_multiple_of(y.len())
        || x.iter().chain(&y).any(|v| !v.is_finite())
    {
        return Err(invalid("invalid regression input buffer"));
    }
    let variables = exprs(c, &a.value(2))?;
    let unary = seq(&a.value(5))?
        .iter()
        .map(|v| {
            c.string_value(v)
                .and_then(|s| Unary::named(&s))
                .ok_or_else(|| invalid("unknown unary grammar production"))
        })
        .collect::<Result<Vec<_>>>()?;
    let opt = regression::Options {
        atom_size: size(c, &a.value(3))?,
        terms: size(c, &a.value(4))?,
        unary,
        frequency_bounds: (float(&a.value(6))?, float(&a.value(7))?),
        beam_width: size(c, &a.value(8))?,
        max_candidates: (!a.value(9).is_none())
            .then(|| size(c, &a.value(9)))
            .transpose()?,
        start: float(&a.value(10))?,
        deadline: (!a.value(11).is_none())
            .then(|| float(&a.value(11)))
            .transpose()?,
        deduplicate: c.truthy(&a.value(12))?,
    };
    let mut host = Host {
        c,
        clock: a.value(13),
        least_squares: a.value(14),
        target: None,
    };
    let r = regression::search(
        c.core,
        &variables,
        &x.chunks_exact(y.len()).collect::<Vec<_>>(),
        &y,
        &opt,
        &mut host,
    )?;
    let n = |v: usize| Value::int_u64(v as u64);
    Ok(Value::Tuple(vec![
        Value::Expr(r.expression),
        Value::Float(r.nmse),
        Value::Tuple(vec![
            n(r.candidates),
            n(r.skips),
            n(r.attempts),
            n(r.fitted),
            Value::Float(r.elapsed),
            Value::str(r.reason),
        ]),
    ]))
}

/// Registered only by the frontend's private extension-module installer.
pub const INTERNAL_OPS: [(&std::ffi::CStr, &Op); 2] = [
    (c"_regression_family_key", &FAMILY_KEY),
    (c"_regression_search", &SEARCH),
];
