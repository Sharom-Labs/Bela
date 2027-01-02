//! `solve_linear(lhs, rhs, symbols, exclude)` and `_simple_dens`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::checksol::CheckOpts;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::util::is_symbol;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolveLinearContext {
    /// `solve_linear(lhs, rhs, symbols, exclude)`: `(x, value)` for a
    /// symbol `x` the equation is linear in, else `(0, 1)` when it has no
    /// symbols of interest, or `(numer, denom)`.
    fn solve_linear(
        &self,
        lhs: &Expr,
        rhs: &Expr,
        symbols: &[Expr],
        exclude: &[Expr],
    ) -> Result<(Expr, Expr)>;
}

impl SolveLinearContext for crate::Context {
    fn solve_linear(
        &self,
        lhs: &Expr,
        rhs: &Expr,
        symbols: &[Expr],
        exclude: &[Expr],
    ) -> Result<(Expr, Expr)> {
        let (lhs, rhs) = match lhs.node() {
            Node::Compound(Compound::Equality, a) => {
                if !rhs.is_zero() {
                    return Err(Error::InvalidArgument(format!(
                        "\nIf lhs is an Equality, rhs must be 0 but was {}",
                        crate::display::to_str(rhs)
                    )));
                }
                (a[0].clone(), a[1].clone())
            }
            _ => (lhs.clone(), rhs.clone()),
        };
        let eq = self.sub(&lhs, &rhs)?;
        let (n, d) = self.as_numer_denom(&eq);
        if n.is_zero() {
            return Ok((self.zero(), self.one()));
        }
        let free = self.free_symbols(&n);
        let mut syms: Vec<Expr> = if symbols.is_empty() {
            free.iter().cloned().collect()
        } else {
            if let Some(bad) = symbols.iter().find(|s| !is_symbol(s)) {
                return Err(Error::InvalidArgument(format!(
                    "solve_linear only handles symbols, not {}.",
                    crate::display::to_str(bad)
                )));
            }
            symbols
                .iter()
                .filter(|s| free.contains(s))
                .cloned()
                .collect()
        };
        syms.retain(|s| !exclude.contains(s));
        if syms.is_empty() {
            return Ok((self.zero(), self.one()));
        }
        syms.sort_by_cached_key(crate::order::sort_key);
        let mut dens: Option<Vec<Expr>> = None;
        let mut all_zero = true;
        for xi in &syms {
            let newn = self.doit_derivatives_in(&n, xi)?;
            let dd = self.diff1(&newn, xi)?;
            let dfree = self.free_symbols(&dd);
            let nonzero = !dd.is_zero();
            let survives = dfree.is_empty()
                || {
                    let mut any = false;
                    for s in dfree.iter() {
                        if !self.diff1(&dd, s)?.is_zero() {
                            any = true;
                            break;
                        }
                    }
                    any
                }
                || {
                    let set: crate::hash::ExprSet = syms.iter().cloned().collect();
                    dfree == set
                };
            if nonzero && survives {
                all_zero = false;
                if matches!(dd.node(), Node::Special(crate::expr::Special::NaN)) {
                    break;
                }
                if !dfree.contains(xi) {
                    // `n - dd*xi` is constant in `xi`; SymPy reads it off at
                    // xi = 0, which gives NaN when `n` is singular there
                    // (`log(2*x) - log(x) + x - 1`: zoo - zoo), and the NaN
                    // "solution" was then dropped, so `solve` answered [].
                    // Read it off at the first point where `n` is finite.
                    // With an infinite coefficient or constant (`oo*x - oo`)
                    // there is no finite value and no solution: keep the NaN
                    // read at xi = 0, which the caller drops.
                    let nonfinite = crate::ode_helpers::has_infinity(&newn)
                        || crate::ode_helpers::has_infinity(&dd);
                    let mut vi = None;
                    for p in 0..if nonfinite { 1 } else { 4 } {
                        let p = self.int(p);
                        let at = self.subs(&newn, xi, &p)?;
                        if !nonfinite && crate::ode_helpers::has_infinity(&at) {
                            continue;
                        }
                        // xi = p - n(p)/dd
                        let shift = self.mul([self.neg(&self.pow(&dd, &self.int(-1))?)?, at])?;
                        vi = Some(self.add([p, shift])?);
                        break;
                    }
                    let Some(vi) = vi else {
                        continue;
                    };
                    if dens.is_none() {
                        dens = Some(self.simple_dens(&eq, &syms));
                    }
                    let mut bad = false;
                    for di in dens.as_ref().unwrap() {
                        let sol = [(xi.clone(), vi.clone())];
                        let opts = CheckOpts {
                            minimal: true,
                            ..CheckOpts::default()
                        };
                        if self.check_candidate(di, &mut sol.to_vec(), opts, false, &mut None)?
                            == Some(true)
                        {
                            bad = true;
                            break;
                        }
                    }
                    if !bad {
                        // simplify any trivial integral (of a number)
                        let mut irep = crate::hash::ExprMap::default();
                        for i in crate::traverse::post_order(std::slice::from_ref(&vi)) {
                            if let Node::Compound(
                                Compound::Integral | Compound::NonElementaryIntegral,
                                a,
                            ) = i.node()
                            {
                                if crate::assume::is_number(&a[0]) {
                                    let done = self.doit(&i)?;
                                    irep.insert(i.clone(), done);
                                }
                            }
                        }
                        let vi = if irep.is_empty() {
                            vi
                        } else {
                            let pairs: Vec<(Expr, Expr)> = irep.into_iter().collect();
                            self.subs_dict(&vi, &pairs)?
                        };
                        return Ok((xi.clone(), self.expand_mul_deep(&vi)));
                    }
                }
            }
        }
        if all_zero {
            return Ok((self.zero(), self.one()));
        }
        if is_symbol(&n) {
            return Ok((self.zero(), self.zero()));
        }
        Ok((n, d))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolveLinearContextInternal {
    /// `n.subs(derivs[xi])`: the derivatives with `xi` evaluated.
    fn doit_derivatives_in(&self, n: &Expr, xi: &Expr) -> Result<Expr>;
    /// `_simple_dens(f, symbols)`: the denominators, powers with a numeric
    /// exponent replaced by their bases.
    fn simple_dens(&self, f: &Expr, symbols: &[Expr]) -> Vec<Expr>;
}

impl SolveLinearContextInternal for crate::Context {
    fn doit_derivatives_in(&self, n: &Expr, xi: &Expr) -> Result<Expr> {
        let ders = crate::util::atoms_where(n, |e| {
            matches!(e.node(), Node::Compound(Compound::Derivative, _))
                && self.free_symbols(e).contains(xi)
        });
        if ders.is_empty() {
            return Ok(n.clone());
        }
        let mut pairs = vec![];
        for d in ders {
            let v = self.doit(&d)?;
            pairs.push((d, v));
        }
        self.subs_dict(n, &pairs)
    }
    fn simple_dens(&self, f: &Expr, symbols: &[Expr]) -> Vec<Expr> {
        let mut out: Vec<Expr> = vec![];
        for d in self.denoms_of(f, symbols) {
            let d = match d.node() {
                Node::Pow([b, e]) if e.as_number().is_some() => {
                    if e.is_zero() {
                        continue;
                    }
                    b.clone()
                }
                _ => d,
            };
            if !out.contains(&d) {
                out.push(d);
            }
        }
        out
    }
}
