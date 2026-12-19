//! `heurisch_wrapper`: `heurisch`, then the values of the parameters that
//! make a denominator of the result vanish (from `solve([d], dict=True,
//! exclude=(x,))`), each integrated again, as a `Piecewise`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/heurisch.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Expr, Node, Special};
use crate::order::ordered;
use bela_solvers::solve::Sol;
use bela_solvers::solve::SolveFlags;
use bela_solvers::solve::SolveOutput;

use super::{HeurischContext, HeurischOpts};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HeurischWrapperContext {
    /// `heurisch_wrapper(f, x, hints=hints)`.
    fn heurisch_wrapper(&self, f: &Expr, x: &Expr, opts: &HeurischOpts) -> Result<Option<Expr>>;
}

impl HeurischWrapperContext for crate::Context {
    fn heurisch_wrapper(&self, f: &Expr, x: &Expr, opts: &HeurischOpts) -> Result<Option<Expr>> {
        self.check_all([f, x])?;
        if !self.mfree(f, x) {
            return Ok(Some(self.mul_(vec![f.clone(), x.clone()])));
        }
        let Some(res) = self.heurisch(f, x, opts)? else {
            return Ok(None);
        };
        // We consider each denominator in the expression, and try to find
        // cases where one or more symbolic denominator might be zero.
        let mut dens = self.denoms_of(&res, &[]);
        ordered(&mut dens);
        let mut slns: Vec<Sol> = vec![];
        for s in self.heurisch_denom_solutions(&dens, x)? {
            if !slns.contains(&s) {
                slns.push(s);
            }
        }
        if slns.is_empty() {
            return Ok(Some(res));
        }
        // Remove the solutions corresponding to poles in the original
        // expression.
        let slns0 = self.heurisch_denom_solutions(&self.denoms_of(f, &[]), x)?;
        slns.retain(|s| !slns0.contains(s));
        // Remaining exceptions must specialize constant parameters. An
        // x-dependent solution changes the function before differentiation
        // and can manufacture false zero branches. Once original poles have
        // been removed, decline an ansatz whose exceptional set we cannot
        // certify; silently dropping those exceptions is not safe either.
        if slns.iter().any(|solution| {
            solution
                .iter()
                .any(|(_, value)| self.free_symbols(value).contains(x))
        }) {
            return Ok(None);
        }
        if slns.is_empty() {
            return Ok(Some(res));
        }
        if slns.len() > 1 {
            let mut eqs = vec![];
            for d in &slns {
                for (k, v) in d {
                    eqs.push(self.meq(k, v)?);
                }
            }
            let mut all = self.heurisch_solve_dict(eqs, x)?;
            all.extend(slns);
            slns = all;
        }
        // bela: a case where the integrand itself is not finite (`a = b =
        // 0` for `1/(a + b*sin(x))`, where it is `zoo` for every x) has no
        // antiderivative; SymPy integrates `zoo` there and returns
        // `zoo*log(tan(x/2))`. Leave such a case out.
        let mut finite = vec![];
        for d in slns {
            let fs = self.subs_dict(f, &d)?;
            let undefined = crate::has_node(&fs, |n| {
                matches!(
                    n.node(),
                    Node::Special(Special::ComplexInfinity | Special::NaN)
                )
            });
            if !undefined {
                finite.push(d);
            }
        }
        let slns = finite;
        if slns.is_empty() {
            return Ok(Some(res));
        }
        // For each case listed in the list slns, we reevaluate the integral.
        let mut pairs = vec![];
        for d in &slns {
            let fs = self.subs_dict(f, d)?;
            let expr = match self.heurisch(&fs, x, opts)? {
                Some(e) => e,
                None => self.integrate_kw(
                    &fs,
                    x,
                    &crate::integral::EvalKw::default_kw(crate::Conds::Piecewise),
                )?,
            };
            let mut conds = vec![];
            for (k, v) in d {
                conds.push(self.meq(k, v)?);
            }
            pairs.push((expr, self.mand(conds)?));
        }
        let generic = |d: &Sol| -> Result<Expr> {
            let mut nes = vec![];
            for (k, v) in d {
                nes.push(self.mne(k, v)?);
            }
            self.and_or(false, nes)
        };
        let again = self
            .heurisch(f, x, opts)?
            .ok_or_else(|| Error::Unsupported("heurisch failed the second time".into()))?;
        let pairs = if pairs.len() == 1 {
            vec![
                (again, generic(&slns[0])?),
                (pairs.pop().unwrap().0, self.strue()),
            ]
        } else {
            pairs.push((again, self.strue()));
            pairs
        };
        self.mpiecewise(pairs).map(Some)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HeurischWrapperContextInternal {
    /// `solve(eqs, dict=True, exclude=(x,))`.
    fn heurisch_solve_dict(&self, eqs: Vec<Expr>, x: &Expr) -> Result<Vec<Sol>>;
    /// The solutions of `solve([d], ...)` for each denominator of `e`;
    /// SymPy passes over a `NotImplementedError`.
    fn heurisch_denom_solutions(&self, dens: &[Expr], x: &Expr) -> Result<Vec<Sol>>;
}

impl HeurischWrapperContextInternal for crate::Context {
    fn heurisch_solve_dict(&self, eqs: Vec<Expr>, x: &Expr) -> Result<Vec<Sol>> {
        let flags = SolveFlags {
            dict: true,
            exclude: vec![x.clone()],
            ..Default::default()
        };
        match self.solve(eqs, false, vec![], false, flags)? {
            SolveOutput::Dicts(d) => Ok(d),
            SolveOutput::Dict(d) => Ok(vec![d]),
            SolveOutput::Exprs(v) if v.is_empty() => Ok(vec![]),
            _ => Err(Error::Unsupported(
                "heurisch_wrapper: solve gave no dicts".into(),
            )),
        }
    }
    fn heurisch_denom_solutions(&self, dens: &[Expr], x: &Expr) -> Result<Vec<Sol>> {
        let mut out = vec![];
        for d in dens {
            match self.heurisch_solve_dict(vec![d.clone()], x) {
                Ok(s) => out.extend(s),
                Err(Error::NotImplemented(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }
}
