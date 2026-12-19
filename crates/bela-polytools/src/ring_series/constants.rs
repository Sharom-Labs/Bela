//! The values of functions at a series' constant term: `R(exp(c))` in
//! SymPy's ring series, with the ring extended by the value as a new
//! generator when it isn't an element (SymPy's `R.add_gens`).
#[allow(unused_imports)]
use crate::prelude::*;

use bela_polys::domain::{PResult, PolyError};

use super::series::Series;
use crate::Func;
use crate::bridge::expr_gen;
use crate::expr::Expr;
use crate::number::Number;

/// A function of the constant term.
#[derive(Clone, Copy, Debug)]
pub enum GroundFn {
    /// `c**(1/n)`.
    Root(i64),
    Func(Func),
}

fn apply(e: &Expr, f: GroundFn) -> Expr {
    let c = e.context();
    match f {
        GroundFn::Root(n) => {
            let q = c.number(Number::from_big_rational(num_rational::BigRational::new(
                1.into(),
                n.into(),
            )));
            c.pow_(e, &q)
        }
        GroundFn::Func(f) => c.func_(f, vec![e.clone()]),
    }
}

/// `R(f(c.as_expr()))`, `Err` (SymPy's `ValueError`) when the value isn't
/// an element of `c`'s ring.
pub fn const_of<S: Series>(c: &S, f: &GroundFn) -> PResult<S> {
    c.from_expr(&apply(&c.as_expr(), *f))
}

/// The values of `fs` at the constant term `c` of `p`, in `p`'s ring, or
/// in the ring extended by the values as generators: `(p, c, values)` in
/// that ring.
pub fn consts<S: Series>(p: &S, c: &S, fs: &[GroundFn]) -> PResult<(S, S, Vec<S>)> {
    let direct: PResult<Vec<S>> = fs.iter().map(|f| const_of(c, f)).collect();
    if let Ok(v) = direct {
        return Ok((p.clone(), c.clone(), v));
    }
    let ce = c.as_expr();
    let gens: Vec<_> = fs.iter().map(|f| expr_gen(&apply(&ce, *f))).collect();
    let (p, c) = (p.add_gens(&gens)?, c.add_gens(&gens)?);
    let v = fs
        .iter()
        .map(|f| const_of(&c, f))
        .collect::<PResult<Vec<_>>>()?;
    Ok((p, c, v))
}

/// `R(f(c))`, or SymPy's `DomainError` when it isn't an element (`rs_atanh`
/// and `rs_asinh` don't extend the ring).
pub fn const_or_domain_error<S: Series>(c: &S, f: GroundFn) -> PResult<S> {
    const_of(c, &f).map_err(|_| {
        PolyError::Domain("The given series cannot be expanded in this domain.".into())
    })
}
