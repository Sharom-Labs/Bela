//! SV1 solver helper dispatch, independent of foreign-function adapters.
use crate::prelude::*;
use crate::solveset::FuncClass;
use bela_core::{Context, Error, Expr, Result};

pub fn pair(c: &Context, op: &str, a: &Expr, b: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
    match op {
        "_invert_trig_hyp_real" => c.invert_trig_hyp_real(a, b, x),
        "_invert_real" => c.invert_real_pub(a, b, x),
        "_invert_complex" => c.invert_complex_pub(a, b, x),
        _ => Err(Error::InvalidArgument(format!("unknown op {op}"))),
    }
}

pub fn set(c: &Context, op: &str, args: &[Expr]) -> Result<Expr> {
    match (op, args) {
        ("_transolve", [f, s, d]) => c.transolve(f, s, d),
        ("_solve_modular", [f, s, d]) => c.solve_modular(f, s, d),
        ("_solve_exponential", [l, r, s, d]) => c.solve_exponential(l, r, s, d),
        ("_solve_logarithm", [l, r, s, d]) => c.solve_logarithm(l, r, s, d),
        _ => Err(Error::InvalidArgument(format!("unknown op {op}"))),
    }
}

pub fn predicate(c: &Context, op: &str, f: &Expr, s: &Expr) -> Result<bool> {
    Ok(match op {
        "_is_exponential" => c.is_exponential(f, s),
        "_is_logarithmic" => c.is_logarithmic(f, s),
        "_is_lambert" => c.is_lambert(f, s),
        "_is_modular" => c.is_modular(f, s),
        "trig" => crate::solveset::is_function_class_equation(c, FuncClass::Trig, f, s),
        "hyp" => crate::solveset::is_function_class_equation(c, FuncClass::Hyp, f, s),
        _ => return Err(Error::InvalidArgument(format!("unknown predicate {op}"))),
    })
}
