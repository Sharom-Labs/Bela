//! `sympy/solvers/bivariate.py`: `_filtered_gens`, `_mostfunc`, `_linab`,
//! the recognition of Lambert equations (`_solve_lambert`, `_lambert`)
//! and `bivariate_type`.
//!
//! An equation that is not of Lambert type raises `NotImplementedError` as
//! in SymPy, so `_tsolve` goes on to its other methods.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

pub mod api;
pub mod lambert;

use crate::Context;
use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node, Special};
use crate::util::{atoms_where, exp_arg, has, is_func};

fn not_lambert(f: &Expr) -> Error {
    Error::NotImplemented(format!(
        "{} does not appear to have a solution in terms of LambertW",
        crate::display::to_str(f)
    ))
}

/// The kinds `_mostfunc` looks for.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum FuncKind {
    Log,
    Exp,
    Pow,
}

impl FuncKind {
    fn is(self, e: &Expr) -> bool {
        match self {
            FuncKind::Log => is_func(e, Func::Log),
            FuncKind::Exp => is_func(e, Func::Exp),
            FuncKind::Pow => matches!(e.node(), Node::Pow(_)),
        }
    }
}

fn count_kind(e: &Expr, k: FuncKind) -> usize {
    crate::per_node::count_occurrences(e, &|n| k.is(n))
}

/// A logarithm of a term with one factor `b**g`, namely `g*log(b)` plus the
/// logarithm of the rest. It is not always the principal one, but two terms
/// are equal when any of their logarithms are, so every solution found with
/// it is one of the original equation.
fn log_of_power(c: &Context, term: &Expr) -> Result<Expr> {
    let (mut powers, mut rest) = (vec![], vec![]);
    for factor in c.make_mul_args(term) {
        match (exp_arg(&factor), factor.node()) {
            (Some(g), _) => powers.push(g),
            (None, Node::Pow([b, g])) if g.as_number().is_none() => {
                powers.push(c.mul([g.clone(), c.func(Func::Log, std::slice::from_ref(b))?])?);
            }
            _ => rest.push(factor),
        }
    }
    powers.push(c.func(Func::Log, &[c.mul(rest)?])?);
    c.add(powers)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait BivariateContextInternal {
    /// `_filtered_gens(poly, symbol)` for the generators of `e`.
    fn filtered_gens(&self, gens: &[Expr], symbol: &Expr) -> Result<Vec<Expr>>;
    /// `_mostfunc(lhs, func, X)`.
    fn mostfunc(&self, lhs: &Expr, k: FuncKind, x: Option<&Expr>) -> Option<Expr>;
    /// `_linab(arg, symbol)`: `(a, b, x)` with `arg = a*x + b`.
    fn linab(&self, arg: &Expr, symbol: &Expr) -> Result<(Expr, Expr, Expr)>;
    /// `_solve_lambert(f, symbol, gens)`.
    fn solve_lambert(&self, f: &Expr, symbol: &Expr, gens: &[Expr]) -> Result<Vec<Expr>>;
    fn solve_even_degree_expr(
        &self,
        expr: &Expr,
        t: &Expr,
        symbol: &Expr,
        gens: &[Expr],
    ) -> Result<Vec<Expr>>;
    /// `bivariate_type(f, x, y)`: `(g, p, u)` with `f = p(u)` for
    /// `u = g(x, y)`, or `None`.
    fn bivariate_type(&self, f: &Expr, x: &Expr, y: &Expr) -> Result<Option<(Expr, Expr, Expr)>>;
    fn bivariate_type_inner(
        &self,
        f: &Expr,
        x: &Expr,
        y: &Expr,
        u: &Expr,
    ) -> Result<Option<(Expr, Expr, Expr)>>;
}

impl BivariateContextInternal for crate::Context {
    fn filtered_gens(&self, gens: &[Expr], symbol: &Expr) -> Result<Vec<Expr>> {
        let out: Vec<Expr> = gens
            .iter()
            .filter(|g| self.free_symbols(g).contains(symbol))
            .cloned()
            .collect();
        // A set comprehension: removals below keep the table's order.
        let mut out = crate::python_hash::expr_set_order(out);
        for g in out.clone() {
            let ag = self.div(&self.one(), &g)?;
            if out.contains(&g) && out.contains(&ag) {
                let rm = if !self.as_numer_denom(&ag).1.is_one() {
                    ag
                } else {
                    g
                };
                out.retain(|x| *x != rm);
            }
        }
        Ok(out)
    }
    fn mostfunc(&self, lhs: &Expr, k: FuncKind, x: Option<&Expr>) -> Option<Expr> {
        let mut fterms: Vec<Expr> = atoms_where(lhs, |e| k.is(e))
            .into_iter()
            .filter(|t| match x {
                None => true,
                Some(x) if matches!(x.node(), Node::Symbol(_)) => self.free_symbols(t).contains(x),
                Some(x) => has(t, x),
            })
            .collect();
        if fterms.len() == 1 {
            return fterms.pop();
        }
        if fterms.is_empty() {
            return None;
        }
        crate::order::ordered(&mut fterms);
        let mut best = fterms[0].clone();
        let mut bc = count_kind(&best, k);
        for t in &fterms[1..] {
            let c = count_kind(t, k);
            if c > bc {
                best = t.clone();
                bc = c;
            }
        }
        Some(best)
    }
    fn linab(&self, arg: &Expr, symbol: &Expr) -> Result<(Expr, Expr, Expr)> {
        let arg = self.factor_terms(&self.expand_(arg), false, false, true);
        let (ind, dep) = match arg.node() {
            Node::Add(_) => self.indep_add(&arg, symbol),
            _ => self.indep_mul(&arg, symbol),
        };
        if matches!(arg.node(), Node::Mul(_)) && matches!(dep.node(), Node::Add(_)) {
            let (a, b, x) = self.linab(&dep, symbol)?;
            return Ok((self.mul([ind.clone(), a])?, self.mul([ind, b])?, x));
        }
        let (mut a, b, mut x) = if !matches!(arg.node(), Node::Add(_)) {
            (ind, self.zero(), dep)
        } else {
            let s = self.separatevars(&dep, false)?;
            let (a, x) = self.indep_mul(&s, symbol);
            (a, ind, x)
        };
        if self.could_extract_minus_sign(&x) {
            a = self.neg(&a)?;
            x = self.neg(&x)?;
        }
        Ok((a, b, x))
    }
    fn solve_lambert(&self, f: &Expr, symbol: &Expr, gens: &[Expr]) -> Result<Vec<Expr>> {
        let (nrhs, lhs) = self.indep_add(f, symbol);
        let mut rhs = self.neg(&nrhs)?;
        let lamcheck = gens.iter().any(|t| {
            is_func(t, Func::Exp)
                || is_func(t, Func::Log)
                || matches!(t.node(), Node::Pow([_, e]) if self.free_symbols(e).contains(symbol))
        });
        if !lamcheck {
            return Err(Error::NotImplemented(String::new()));
        }
        let mut lhs = lhs;
        if matches!(lhs.node(), Node::Add(_) | Node::Mul(_)) {
            let given: Vec<(crate::assume::Fact, bool)> = match symbol.node() {
                Node::Symbol(s) => s.assumptions().to_vec(),
                _ => vec![],
            };
            let t = self.dummy(Some("t"), &given, None)?;
            lhs = self.replace_bottom_up(&lhs, &mut |n| {
                if let Node::Pow([b, e]) = n.node()
                    && b == symbol
                    && crate::assume::facts(e).even() == Some(true)
                {
                    return self.pow(&t, e).map(Some);
                }
                Ok(None)
            })?;
            if matches!(lhs.node(), Node::Add(_)) && has(&lhs, &t) {
                let t_indep = self.subs(&lhs, &t, &self.zero())?;
                let t_term = self.sub(&lhs, &t_indep)?;
                let rhs2 = self.sub(&rhs, &t_indep)?;
                let bad = crate::util::has_where(&t_term, |e| {
                    matches!(
                        e.node(),
                        Node::Special(Special::ComplexInfinity | Special::NaN)
                    )
                });
                if !matches!(t_term.node(), Node::Add(_)) && !rhs2.is_zero() && !bad {
                    let l1 = self.func(Func::Log, &[t_term])?;
                    let l2 = self.func(Func::Log, &[rhs2])?;
                    let eq = self.expand_log_full(&self.sub(&l1, &l2)?, true, false, false)?;
                    return self.solve_even_degree_expr(&eq, &t, symbol, gens);
                }
            } else if matches!(lhs.node(), Node::Mul(_)) && !rhs.is_zero() {
                let l = self.expand_log_full(
                    &self.func(Func::Log, &[lhs.clone()])?,
                    true,
                    true,
                    false,
                )?;
                rhs = self.func(Func::Log, &[rhs])?;
                lhs = l;
                if has(&lhs, &t) && matches!(lhs.node(), Node::Add(_)) {
                    let eq = self.sub(&lhs, &rhs)?;
                    return self.solve_even_degree_expr(&eq, &t, symbol, gens);
                }
            }
            lhs = self.xreplace1(&lhs, &t, symbol);
        }
        let lhs = self.powsimp(
            &self.factor_deep(&lhs, &Default::default())?,
            false,
            crate::build::power_options::Combine::All,
            false,
        );
        let r = self.dummy(None, &[], None)?;
        let (i, lhs) = self.solve_invert(&self.sub(&lhs, &r)?, std::slice::from_ref(symbol))?;
        let rhs = self.xreplace1(&i, &r, &rhs);
        let mut soln: Vec<Expr> = vec![];
        if let Some(mainlog) = self.mostfunc(&lhs, FuncKind::Log, Some(symbol)) {
            if matches!(lhs.node(), Node::Mul(_)) && !rhs.is_zero() {
                let d = self.sub(
                    &self.func(Func::Log, std::slice::from_ref(&lhs))?,
                    &self.func(Func::Log, std::slice::from_ref(&rhs))?,
                )?;
                soln = self.lambert(&d, symbol)?;
            } else if matches!(lhs.node(), Node::Add(_)) {
                let other = self.subs(&lhs, &mainlog, &self.zero())?;
                let pows = atoms_where(&other, |e| {
                    matches!(e.node(), Node::Pow(_)) && self.free_symbols(e).contains(symbol)
                });
                if !other.is_zero() && !matches!(other.node(), Node::Add(_)) && !pows.is_empty() {
                    let diff = if rhs.is_zero() {
                        self.sub(
                            &self.func(Func::Log, std::slice::from_ref(&other))?,
                            &self.func(Func::Log, &[self.sub(&other, &lhs)?])?,
                        )?
                    } else {
                        self.sub(
                            &self.func(Func::Log, &[self.sub(&lhs, &other)?])?,
                            &self.func(Func::Log, &[self.sub(&rhs, &other)?])?,
                        )?
                    };
                    soln =
                        self.lambert(&self.expand_log_full(&diff, true, false, false)?, symbol)?;
                } else {
                    soln = self.lambert(&self.sub(&lhs, &rhs)?, symbol)?;
                }
            }
        }
        if soln.is_empty()
            && let Some(mainexp) = self.mostfunc(&lhs, FuncKind::Exp, Some(symbol))
        {
            let lhs2 = match self.collect(&lhs, std::slice::from_ref(&mainexp), true, None)? {
                Ok(e) => e,
                Err(_) => lhs.clone(),
            };
            if matches!(lhs2.node(), Node::Mul(_)) && !rhs.is_zero() {
                let d = self.sub(
                    &self.func(Func::Log, std::slice::from_ref(&lhs2))?,
                    &self.func(Func::Log, std::slice::from_ref(&rhs))?,
                )?;
                soln = self.lambert(&self.expand_log_full(&d, true, false, false)?, symbol)?;
            } else if matches!(lhs2.node(), Node::Add(_)) {
                let other = self.subs(&lhs2, &mainexp, &self.zero())?;
                let mut mainterm = self.sub(&lhs2, &other)?;
                let mut rhs2 = self.sub(&rhs, &other)?;
                if self.could_extract_minus_sign(&mainterm) && self.could_extract_minus_sign(&rhs2)
                {
                    mainterm = self.neg(&mainterm)?;
                    rhs2 = self.neg(&rhs2)?;
                }
                let d = self.sub(
                    &log_of_power(self, &mainterm)?,
                    &self.func(Func::Log, &[rhs2])?,
                )?;
                soln = self.lambert(&self.expand_log_full(&d, true, false, false)?, symbol)?;
            }
        }
        if soln.is_empty()
            && let Some(mainpow) = self.mostfunc(&lhs, FuncKind::Pow, Some(symbol))
            && self.free_symbols(&mainpow.args()[1]).contains(symbol)
        {
            let lhs2 = match self.collect(&lhs, std::slice::from_ref(&mainpow), true, None)? {
                Ok(e) => e,
                Err(_) => lhs.clone(),
            };
            if matches!(lhs2.node(), Node::Mul(_)) && !rhs.is_zero() {
                let d = self.sub(
                    &self.func(Func::Log, std::slice::from_ref(&lhs2))?,
                    &self.func(Func::Log, std::slice::from_ref(&rhs))?,
                )?;
                soln = self.lambert(&self.expand_log_full(&d, true, false, false)?, symbol)?;
            } else if matches!(lhs2.node(), Node::Add(_)) {
                let other = self.subs(&lhs2, &mainpow, &self.zero())?;
                let mainterm = self.sub(&lhs2, &other)?;
                let rhs2 = self.sub(&rhs, &other)?;
                let d = self.sub(
                    &log_of_power(self, &mainterm)?,
                    &self.func(Func::Log, &[rhs2])?,
                )?;
                soln = self.lambert(&self.expand_log_full(&d, true, false, false)?, symbol)?;
            }
        }
        if soln.is_empty() {
            return Err(not_lambert(f));
        }
        crate::order::ordered(&mut soln);
        Ok(soln)
    }
    fn solve_even_degree_expr(
        &self,
        expr: &Expr,
        t: &Expr,
        symbol: &Expr,
        gens: &[Expr],
    ) -> Result<Vec<Expr>> {
        let nlhs = self.xreplace1(expr, t, &self.neg(symbol)?);
        let plhs = self.xreplace1(expr, t, symbol);
        let mut sols = self.solve_lambert(&nlhs, symbol, gens)?;
        if plhs != nlhs {
            sols.extend(self.solve_lambert(&plhs, symbol, gens)?);
        }
        let mut out = vec![];
        for s in sols {
            if !out.contains(&s) {
                out.push(s);
            }
        }
        Ok(out)
    }
    fn bivariate_type(&self, f: &Expr, x: &Expr, y: &Expr) -> Result<Option<(Expr, Expr, Expr)>> {
        let u = self.dummy(Some("u"), &[(crate::assume::Fact::Positive, true)], None)?;
        let p = self.poly_new(f, &[x.clone(), y.clone()], None)?;
        let fe = self.poly_as_expr(&p);
        let (dx, dy) = (self.dummy(None, &[], None)?, self.dummy(None, &[], None)?);
        let fs = self.subs_dict(&fe, &[(x.clone(), dx.clone()), (y.clone(), dy.clone())])?;
        let r = self.bivariate_type_inner(&fs, &dx, &dy, &u)?;
        Ok(r.map(|(g, p, u)| {
            let back = [(dx.clone(), x.clone()), (dy.clone(), y.clone())];
            (
                self.xreplace_pairs_pub(&g, &back),
                self.xreplace_pairs_pub(&p, &back),
                u,
            )
        }))
    }
    fn bivariate_type_inner(
        &self,
        f: &Expr,
        x: &Expr,
        y: &Expr,
        u: &Expr,
    ) -> Result<Option<(Expr, Expr, Expr)>> {
        let p = self.poly_new(f, &[x.clone(), y.clone()], None)?;
        let fe = self.poly_as_expr(&p);
        // f(x*y)
        let mut new = vec![];
        let mut all = true;
        for a in self.make_add_args(&fe) {
            let a = self.mexpand_rec(&self.subs(&a, x, &self.div(u, y)?)?);
            let fs = self.free_symbols(&a);
            if fs.contains(x) || fs.contains(y) {
                all = false;
                break;
            }
            new.push(a);
        }
        if all {
            return Ok(Some((
                self.mul([x.clone(), y.clone()])?,
                self.add(new)?,
                u.clone(),
            )));
        }
        let ok = |v: &Expr, c: &Expr| -> Result<Option<Expr>> {
            let n = self.mexpand_rec(&self.subs(&fe, v, c)?);
            let fs = self.free_symbols(&n);
            // A coefficient of the pattern that is 0 leaves a division by it.
            Ok(
                if crate::util::not_finite(&n) || fs.contains(x) || fs.contains(y) {
                    None
                } else {
                    Some(n)
                },
            )
        };
        let d = self.poly_degree(&p, 0).unwrap_or(0);
        if self.poly_degree(&p, 1).unwrap_or(0) == d {
            let coeff = |m: [usize; 2]| -> Expr {
                self.poly_terms(&p)
                    .into_iter()
                    .find(|(mm, _)| mm[0] == m[0] && mm[1] == m[1])
                    .map_or_else(|| self.zero(), |(_, c)| c)
            };
            let du = d as usize;
            let root = |e: Expr| {
                self.pow(
                    &e,
                    &self.rat(
                        crate::number::Integer::from(1),
                        crate::number::Integer::from(d),
                    ),
                )
            };
            let a = root(coeff([du, 0]))?;
            let b = root(coeff([0, du]))?;
            let c = self.div(&self.sub(u, &self.mul([b.clone(), y.clone()])?)?, &a)?;
            if let Some(n) = ok(x, &c)? {
                let g = self.add([self.mul([a, x.clone()])?, self.mul([b, y.clone()])?])?;
                return Ok(Some((g, n, u.clone())));
            }
            let (mut x, mut y) = (x.clone(), y.clone());
            let mut swapped = false;
            for _ in 0..2 {
                let a = root(coeff([du, du]))?;
                let b = root(coeff(if swapped { [du, 0] } else { [0, du] }))?;
                let c = self.div(
                    &self.div(&self.sub(u, &self.mul([b.clone(), y.clone()])?)?, &a)?,
                    &y,
                )?;
                if let Some(n) = ok(&x, &c)? {
                    let g = self.add([
                        self.mul([a, x.clone(), y.clone()])?,
                        self.mul([b, y.clone()])?,
                    ])?;
                    return Ok(Some((g, n, u.clone())));
                }
                std::mem::swap(&mut x, &mut y);
                swapped = !swapped;
            }
        }
        Ok(None)
    }
}
