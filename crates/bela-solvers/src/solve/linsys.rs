//! `solve_linear_system(system, *symbols)` and
//! `minsolve_linear_system(system, *symbols, quick=...)` for an augmented
//! matrix given by rows.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::{Sol, SolveFlags};
use crate::error::{Error, Result};
use crate::expr::Expr;

/// `itertools.combinations(range(n), k)`.
fn combinations(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut out = vec![];
    let mut cur = vec![];
    fn rec(start: usize, n: usize, k: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if cur.len() == k {
            out.push(cur.clone());
            return;
        }
        for i in start..n {
            cur.push(i);
            rec(i + 1, n, k, cur, out);
            cur.pop();
        }
    }
    rec(0, n, k, &mut cur, &mut out);
    out
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolveLinsysContext {
    /// `solve_linear_system(system, *symbols)`: the values of the
    /// determined symbols, or `None` when inconsistent.
    fn solve_linear_system(&self, rows: &[Vec<Expr>], symbols: &[Expr]) -> Result<Option<Sol>>;
    /// `minsolve_linear_system(system, *symbols, quick=quick)`.
    fn minsolve_linear_system(
        &self,
        rows: &[Vec<Expr>],
        symbols: &[Expr],
        quick: bool,
    ) -> Result<Option<Sol>>;
}

impl SolveLinsysContext for crate::Context {
    fn solve_linear_system(&self, rows: &[Vec<Expr>], symbols: &[Expr]) -> Result<Option<Sol>> {
        let eqs = self.augmented_eqs(rows, symbols)?;
        let Some(sol) = self.solve_lin_sys_exprs(&eqs, symbols)? else {
            return Ok(None);
        };
        Ok(Some(sol.into_iter().filter(|(s, v)| s != v).collect()))
    }
    fn minsolve_linear_system(
        &self,
        rows: &[Vec<Expr>],
        symbols: &[Expr],
        quick: bool,
    ) -> Result<Option<Sol>> {
        let s0 = self.solve_linear_system(rows, symbols)?;
        let Some(s0) = s0 else {
            return Ok(None);
        };
        if s0.is_empty() || s0.iter().all(|(_, v)| v.is_zero()) {
            return Ok(Some(s0));
        }
        if quick {
            // The coefficients may have symbols of their own: only the
            // unknowns can be chosen.
            let unknowns_in = |e: &Expr| -> Vec<Expr> {
                let free = self.free_symbols(e);
                symbols
                    .iter()
                    .filter(|s| free.contains(*s))
                    .cloned()
                    .collect()
            };
            let mut s = s0;
            let mut determined: Sol = vec![];
            let update = |determined: &mut Sol, s: &mut Sol| -> Result<()> {
                let mut keep = vec![];
                for (k, v) in s.iter() {
                    let nv = self.subs_dict(v, determined)?;
                    if unknowns_in(&nv).is_empty() {
                        determined.push((k.clone(), nv));
                    } else {
                        keep.push((k.clone(), nv));
                    }
                }
                *s = keep;
                Ok(())
            };
            update(&mut determined, &mut s)?;
            while !s.is_empty() {
                let k = s
                    .iter()
                    .map(|(_, v)| v.clone())
                    .max_by_key(|x| (unknowns_in(x).len(), crate::order::sort_key(x)))
                    .expect("nonempty");
                let mut kfree = unknowns_in(&k);
                crate::order::ordered(&mut kfree);
                let index_error = || Error::Index("list index out of range".into());
                let x = kfree.last().ok_or_else(index_error)?.clone();
                if kfree.len() != 1 {
                    determined.push((x, self.zero()));
                } else {
                    let flags = SolveFlags {
                        check: false,
                        ..SolveFlags::default()
                    };
                    let val = self
                        .vsolve_f(&k, &x, &flags)?
                        .first()
                        .cloned()
                        .ok_or_else(index_error)?;
                    let mut any = false;
                    for (_, v) in &s {
                        if !self.subs(v, &x, &val)?.is_zero() {
                            any = true;
                            break;
                        }
                    }
                    if val.is_zero() && !any {
                        determined.push((x, self.one()));
                    } else {
                        determined.push((x, val));
                    }
                }
                update(&mut determined, &mut s)?;
            }
            return Ok(Some(determined));
        }
        let n = symbols.len();
        let mut bestsol = self
            .minsolve_linear_system(rows, symbols, true)?
            .unwrap_or_default();
        let n0 = bestsol.iter().filter(|(_, v)| !v.is_zero()).count();
        let mut size = n0.saturating_sub(1);
        while size > 1 {
            let mut thissol = None;
            for nonzeros in combinations(n, size) {
                let sub: Vec<Vec<Expr>> = rows
                    .iter()
                    .map(|r| {
                        let mut row: Vec<Expr> = nonzeros.iter().map(|&i| r[i].clone()).collect();
                        row.push(r.last().unwrap().clone());
                        row
                    })
                    .collect();
                let syms: Vec<Expr> = nonzeros.iter().map(|&i| symbols[i].clone()).collect();
                if let Some(mut s) = self.solve_linear_system(&sub, &syms)?
                    && !s.is_empty()
                    && !s.iter().all(|(_, v)| v.is_zero())
                {
                    let subs: Vec<(Expr, Expr)> = nonzeros
                        .iter()
                        .map(|&v| (symbols[v].clone(), self.one()))
                        .collect();
                    for (_, v) in s.iter_mut() {
                        *v = self.subs_dict(v, &subs)?;
                    }
                    for (i, sym) in symbols.iter().enumerate() {
                        if !s.iter().any(|(k, _)| k == sym) {
                            let val = if nonzeros.contains(&i) {
                                self.one()
                            } else {
                                self.zero()
                            };
                            s.push((sym.clone(), val));
                        }
                    }
                    thissol = Some(s);
                    break;
                }
            }
            let Some(t) = thissol else {
                break;
            };
            bestsol = t;
            size -= 1;
        }
        Ok(Some(bestsol))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolveLinsysContextInternal {
    /// The equations `row . (symbols, -1)` of an augmented matrix.
    fn augmented_eqs(&self, rows: &[Vec<Expr>], symbols: &[Expr]) -> Result<Vec<Expr>>;
    /// `solve_lin_sys(*sympy_eqs_to_ring(eqs, symbols), _raw=False)`: the
    /// equations as elements of `sring(eqs, symbols, field=True,
    /// extension=True)` (over `EX` when that raises `NotInvertible`), row
    /// reduced over the coefficient field.
    fn solve_lin_sys_exprs(&self, eqs: &[Expr], symbols: &[Expr]) -> Result<Option<Sol>>;
    /// The same without looking for coefficients that are zero in another
    /// form; `related` tells whether there may be any.
    fn solve_lin_sys_over_field(
        &self,
        eqs: &[Expr],
        symbols: &[Expr],
        related: &std::cell::Cell<bool>,
    ) -> Result<Option<Sol>>;
}

impl SolveLinsysContextInternal for crate::Context {
    fn augmented_eqs(&self, rows: &[Vec<Expr>], symbols: &[Expr]) -> Result<Vec<Expr>> {
        let mut eqs = vec![];
        for r in rows {
            let mut terms = vec![];
            for (c, s) in r.iter().zip(symbols) {
                terms.push(self.mul([c.clone(), s.clone()])?);
            }
            terms.push(self.neg(r.last().expect("augmented"))?);
            eqs.push(self.add(terms)?);
        }
        Ok(eqs)
    }
    fn solve_lin_sys_exprs(&self, eqs: &[Expr], symbols: &[Expr]) -> Result<Option<Sol>> {
        use crate::linsolve::LinsolveContext as _;
        let related = std::cell::Cell::new(false);
        let found = self.solve_lin_sys_over_field(eqs, symbols, &related);
        if !related.get() || matches!(found, Err(crate::Error::Polynomial(_))) {
            return found;
        }
        // The elimination that looks at each pivot. Its solution has the same
        // value where the other one is right, which then keeps its form.
        let checked: Option<Sol> = self.linsolve_eqs(eqs, symbols)?.map(|values| {
            symbols
                .iter()
                .cloned()
                .zip(values)
                .filter(|(x, value)| x != value)
                .collect()
        });
        if let (Ok(Some(out)), Some(checked)) = (&found, &checked)
            && out.len() == checked.len()
            && out.iter().all(|(x, _)| checked.iter().any(|(y, _)| x == y))
        {
            let mut regular = true;
            for (_, value) in out {
                let below = self.as_numer_denom(value).1;
                regular &= below.is_one() || self.vanishes(&below)? == Some(false);
            }
            if regular {
                return found;
            }
        }
        Ok(checked)
    }
    fn solve_lin_sys_over_field(
        &self,
        eqs: &[Expr],
        symbols: &[Expr],
        related: &std::cell::Cell<bool>,
    ) -> Result<Option<Sol>> {
        use bela_polys::rings::{PolyRing, SPoly};
        use bela_polys::solvers::{LinSol, LinSysError};
        use bela_polytools::bridge::expr_gen;
        use bela_polytools::bridge::sring_parts_opts;
        use bela_polytools::poly::dom_coef_to_expr;
        let mut opts = bela_polytools::options::PolyOpts {
            gens: symbols.to_vec(),
            field: true,
            extension: true,
            ..Default::default()
        };
        let (gens, dom, polys) = match sring_parts_opts(self, eqs, &opts) {
            Err(crate::Error::Polynomial(m)) if m.starts_with("NotInvertible") => {
                opts.extension = false;
                opts.domain = Some(self.ex_domain());
                sring_parts_opts(self, eqs, &opts)?
            }
            r => r?,
        };
        // EX can store nonfinite scalars, but that does not make them
        // coefficients of a field. Gaussian elimination can otherwise turn
        // 1/zoo into zero and report spurious finite solutions. Use the
        // existing numeric-domain conversion to validate ground coefficients;
        // symbolic/opaque EX coefficients keep their ordinary path.
        if dom.is_ex() {
            for terms in &polys {
                for (_, coefficient) in terms {
                    let coefficient = dom_coef_to_expr(self, coefficient, &dom);
                    let nonfinite_atom = matches!(
                        coefficient.node(),
                        crate::expr::Node::Special(
                            crate::expr::Special::Infinity
                                | crate::expr::Special::NegativeInfinity
                                | crate::expr::Special::ComplexInfinity
                                | crate::expr::Special::NaN
                        )
                    );
                    if nonfinite_atom || self.pure_complex(&coefficient).is_some() {
                        bela_polytools::poly::expr_to_coef(
                            &coefficient,
                            &bela_polys::domain::Dom::CC(53),
                        )?;
                    }
                }
            }
        }
        let may_hide = bela_polytools::poly::hidden_zeros::may_hide_zeros(&dom);
        let circular = only_circular(eqs);
        related.set(may_hide && !circular);
        let mut polys = polys;
        let paired = (dom.is_ex()
            || matches!(
                dom,
                bela_polys::domain::Dom::Frac(_) | bela_polys::domain::Dom::Poly(_)
            ))
            && drop_identically_zero_coefficients(self, &mut polys, &dom);
        // The elimination below cannot see the identities: it is checked
        // against the exact one, which replaces it when a pivot vanishes.
        let exact = if paired {
            super::pythagorean_linsys::exact_linsys(self, &polys, &dom, &gens)
        } else {
            None
        };
        // It knows the identities, unless it gave up.
        related.set(may_hide && !(circular && (!paired || exact.is_some())));
        let exact = match exact {
            Some(super::pythagorean_linsys::Exact::Inconsistent) => return Ok(None),
            Some(super::pythagorean_linsys::Exact::UnitCore(values)) => {
                return Ok(Some(
                    values
                        .into_iter()
                        .map(|(j, value)| (gens[j].clone(), value))
                        .collect(),
                ));
            }
            other => other,
        };
        let ring = PolyRing::new(gens.iter().map(expr_gen).collect(), dom);
        let ps: Vec<SPoly> = polys
            .into_iter()
            .map(|terms| SPoly::from_terms(&ring, terms))
            .collect();
        let sol = match bela_polys::solvers::solve_lin_sys(&ps, &ring) {
            Ok(Some(s)) => s,
            Ok(None) if exact.is_none() => return Ok(None),
            Ok(None) => vec![],
            Err(LinSysError::Nonlinear) => {
                return Err(crate::Error::Polynomial(
                    "PolyNonlinearError: Nonlinear term encountered in solve_lin_sys".into(),
                ));
            }
            Err(LinSysError::Matrix(e)) => {
                return Err(crate::Error::InvalidArgument(e.to_string()));
            }
        };
        // `PolyElement.as_expr()`; a ground value's `domain.to_sympy`.
        let as_expr = |p: &SPoly| -> Result<Expr> {
            let mut terms = vec![];
            for (m, k) in p.ordered_terms() {
                let mut t = vec![dom_coef_to_expr(self, &k, &ring.dom)];
                for (g, &e) in gens.iter().zip(&m) {
                    if e != 0 {
                        t.push(self.pow(g, &self.int(e as i64))?);
                    }
                }
                terms.push(self.mul(t)?);
            }
            self.add(terms)
        };
        let pivots: Vec<usize> = sol.iter().map(|(i, _)| *i).collect();
        let mut out = vec![];
        for (i, v) in sol {
            let val = match v {
                LinSol::Ground(c) => dom_coef_to_expr(self, &c, &ring.dom),
                LinSol::Poly(p) => as_expr(&p)?,
            };
            // Remove the unit of the field (1.0*x) from the key.
            let key = as_expr(&SPoly::generator(&ring, i))?;
            if matches!(key.node(), crate::expr::Node::Mul(_)) {
                let (c, s) = self.as_coeff_mul_expr(&key);
                out.push((s, self.div(&val, &c)?));
            } else {
                out.push((key, val));
            }
        }
        if paired {
            return checked_against_exact(self, out, pivots, exact, &gens);
        }
        Ok(Some(out))
    }
}

/// Whether nothing in `eqs` can be related to anything else but by
/// `sin(u)**2 + cos(u)**2 = 1` for symbols `u`, which the exact elimination
/// knows.
fn only_circular(eqs: &[Expr]) -> bool {
    use crate::expr::{Compound, Func, Node};
    use crate::number::Number;
    let free = |e: &Expr| {
        matches!(
            e.node(),
            Node::Symbol(_) | Node::Apply(..) | Node::Compound(Compound::Derivative, _)
        )
    };
    let mut stack = eqs.to_vec();
    let mut seen = crate::hash::ExprMap::default();
    while let Some(e) = stack.pop() {
        if free(&e) || seen.insert(e.clone(), ()).is_some() {
            continue;
        }
        match e.node() {
            Node::Number(_) => {}
            Node::Add(_) | Node::Mul(_) => stack.extend(e.args().iter().cloned()),
            Node::Pow(_) if matches!(e.args()[1].as_number(), Some(Number::Integer(_))) => {
                stack.push(e.args()[0].clone());
            }
            Node::Func(Func::Sin | Func::Cos, u) if free(&u[0]) => {}
            _ => return false,
        }
    }
    true
}

/// The EX elimination's solution `out` of a system whose coefficients
/// involve `sin(u)` and `cos(u)` (pivot unknowns `pivots`), when it
/// agrees with the exact elimination: the same pivot unknowns and no
/// denominator that is zero modulo the identities. Otherwise the exact
/// solution, or, without one, an error rather than a division by zero.
fn checked_against_exact(
    c: &crate::Context,
    out: Sol,
    mut pivots: Vec<usize>,
    exact: Option<super::pythagorean_linsys::Exact>,
    gens: &[Expr],
) -> Result<Option<Sol>> {
    use super::pythagorean_linsys::Exact;
    use super::pythagorean_zero::pythagorean_zero;
    pivots.sort_unstable();
    let vanishing = || {
        out.iter()
            .any(|(_, v)| pythagorean_zero(c, &c.as_numer_denom(v).1))
    };
    match exact {
        Some(Exact::UnitCore(_)) => {
            unreachable!("a constant-pivot solution needs no EX elimination")
        }
        Some(Exact::Solved(p, values)) => {
            if !out.is_empty() && p == pivots && !vanishing() {
                return Ok(Some(out));
            }
            Ok(Some(
                values
                    .into_iter()
                    .map(|(i, v)| (gens[i].clone(), v))
                    .collect(),
            ))
        }
        Some(Exact::Inconsistent) => Ok(None),
        None if vanishing() => Err(crate::Error::NotImplemented(
            "solve_lin_sys: a pivot vanishes modulo sin**2 + cos**2 = 1".into(),
        )),
        None => Ok(Some(out)),
    }
}

/// Remove the terms whose EX coefficients are proved identically zero
/// modulo `sin**2 + cos**2 = 1` (see [`super::pythagorean_zero`]), such as
/// the cross terms of an orthogonal mass matrix in Euler-Lagrange
/// equations. Only zero terms go, so the solution set is unchanged: an
/// equation left without unknowns is a constant (inconsistent unless it is
/// zero too), and unknowns that no longer share an equation are solved
/// separately. Returns whether the coefficients involve such a pair.
pub(crate) fn drop_identically_zero_coefficients(
    c: &crate::Context,
    polys: &mut [Vec<(Vec<usize>, bela_polys::domain::Coef)>],
    dom: &bela_polys::domain::Dom,
) -> bool {
    use super::pythagorean_zero::{
        has_pythagorean_pair, has_pythagorean_pair_in, pythagorean_zero,
    };
    use bela_polytools::poly::dom_coef_to_expr;
    let exprs: Vec<Vec<Expr>> = polys
        .iter()
        .map(|terms| {
            terms
                .iter()
                .map(|(_, k)| dom_coef_to_expr(c, k, dom))
                .collect()
        })
        .collect();
    // A pair split over coefficients (`(1 - cos(u)**2)*a + sin(u)**2*b`)
    // can still make a pivot vanish.
    if !has_pythagorean_pair_in(&exprs.concat()) {
        return false;
    }
    for (terms, es) in polys.iter_mut().zip(exprs) {
        let mut es = es.into_iter();
        terms.retain(|_| {
            let e = es.next().expect("one expression per term");
            !(has_pythagorean_pair(&e) && pythagorean_zero(c, &e))
        });
    }
    true
}
