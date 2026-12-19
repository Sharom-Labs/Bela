//! `_fast_inverse_laplace`: the inverse Laplace transform of a rational
//! function in partial fractions, including `RootSum`s (used by the
//! control plots).
//!
//! Ported from SymPy 1.14 (`sympy/integrals/laplace.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::RootsumContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::expr::{Compound, Expr, Func, Node};
use crate::{Error, Result};
use bela_solvers::ode_helpers as u;

fn not_implemented<T>() -> Result<T> {
    Err(Error::NotImplemented(String::new()))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TransformsLaplaceInverseFastContext {
    /// `_fast_inverse_laplace(e, s, t)`.
    fn fast_inverse_laplace(&self, e: &Expr, s: &Expr, t: &Expr) -> Result<Expr>;
}

impl TransformsLaplaceInverseFastContext for crate::Context {
    fn fast_inverse_laplace(&self, e: &Expr, s: &Expr, t: &Expr) -> Result<Expr> {
        self.check_all([e, s, t])?;
        let w = |n: &str| u::wild(self, n, std::slice::from_ref(s));
        let (a, b, n) = (w("a")?, w("b")?, w("n")?);
        self.fast_ilt(e, s, t, &a, &b, &n)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsLaplaceInverseFastContextInternal {
    fn fast_ilt(&self, e: &Expr, s: &Expr, t: &Expr, a: &Expr, b: &Expr, n: &Expr) -> Result<Expr>;
}

impl TransformsLaplaceInverseFastContextInternal for crate::Context {
    fn fast_ilt(&self, e: &Expr, s: &Expr, t: &Expr, a: &Expr, b: &Expr, n: &Expr) -> Result<Expr> {
        if !u::has(e, s) {
            return Ok(e.clone());
        }
        match e.node() {
            Node::Add(_) => {
                let args = u::args(e)
                    .iter()
                    .map(|x| self.fast_ilt(x, s, t, a, b, n))
                    .collect::<Result<Vec<_>>>()?;
                Ok(self.add_(args))
            }
            Node::Mul(_) => {
                let (coeff, expr) = self.as_independent(e, std::slice::from_ref(s), None);
                if matches!(expr.node(), Node::Mul(_)) {
                    return not_implemented();
                }
                Ok(self.mul_(vec![coeff, self.fast_ilt(&expr, s, t, a, b, n)?]))
            }
            Node::Pow(_) => {
                let pat = self.pow_(
                    &self.add_(vec![self.mul_(vec![a.clone(), s.clone()]), b.clone()]),
                    n,
                );
                if let Some(m) = u::mtch(self, e, &pat)? {
                    let (nm, am, bm) = (
                        u::get0(self, &m, n),
                        u::get0(self, &m, a),
                        u::get0(self, &m, b),
                    );
                    let shift = u::exp(
                        self,
                        &self.neg_(&self.mul_(vec![self.div_(&bm, &am), t.clone()])),
                    )?;
                    if u::is_integer_lit(&nm) && nm.as_number().is_some_and(|x| x.is_negative()) {
                        let mn = self.neg_(&nm);
                        return Ok(self.div_(
                            &self.mul_(vec![self.pow_(t, &self.sub_(&mn, &self.one())), shift]),
                            &self.mul_(vec![self.pow_(&am, &mn), self.func(Func::Gamma, &[mn])?]),
                        ));
                    }
                    if nm.is_one() {
                        return Ok(self.div_(&shift, &am));
                    }
                }
                not_implemented()
            }
            Node::Compound(Compound::RootSum, args) => {
                let fun = &args[1];
                let (vars, expr) = (fun.args()[0].clone(), fun.args()[1].clone());
                let [variable] = vars.args() else {
                    return Err(Error::Unpack {
                        expected: 1,
                        got: vars.args().len(),
                    });
                };
                let body = self.together(&self.fast_ilt(&expr, s, t, a, b, n)?)?;
                let lam = self.lambda_new(variable, &body)?;
                self.rootsum_new(&args[0], Some(&lam), None, true, false, false)
            }
            _ => not_implemented(),
        }
    }
}
