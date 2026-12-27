//! `meijerint_definite` and the steps under it: `_meijerint_definite_2`
//! (the guessed expansions of the integrand), `_meijerint_definite_3`
//! (linearity) and `_meijerint_definite_4` (one G function:
//! `_rewrite_saxena_1`, `_check_antecedents_1`, `_int0oo_1`; two G
//! functions: see `mellin::double`).
//!
//! Ported from SymPy 1.14 (`meijerint.py`, Luke §5.6), Copyright (c) SymPy
//! Development Team, BSD-3-Clause.
use super::conditions::{and, finish, one};
use super::rewrite::get_coeff_exp;
use super::*;
use crate::assume::{Fact, facts};
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

/// `e` with the comparisons of a symbol in `sizes` turned around, so that
/// `size < 1` is `s > -1` and not `-s < 1` once `size` is replaced by `-s`.
pub(crate) fn turn_comparisons(c: &crate::Context, e: &Expr, sizes: &[Expr]) -> Result<Expr> {
    use crate::Compound::{GreaterThan, LessThan, StrictGreaterThan, StrictLessThan};
    c.replace_bottom_up(e, &mut |n| {
        let Node::Compound(kind, sides) = n.node() else {
            return Ok(None);
        };
        let turned = match kind {
            LessThan => GreaterThan,
            GreaterThan => LessThan,
            StrictLessThan => StrictGreaterThan,
            StrictGreaterThan => StrictLessThan,
            _ => return Ok(None),
        };
        if !sizes.contains(&sides[0]) {
            return Ok(None);
        }
        c.relational(turned, &c.neg_(&sides[0]), &c.neg_(&sides[1]))
            .map(Some)
    })
}

/// `isinstance(e, HyperbolicFunction)`.
fn is_hyperbolic(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Func(
            Func::Sinh | Func::Cosh | Func::Tanh | Func::Coth | Func::Sech | Func::Csch,
            _
        )
    )
}

/// `isinstance(e, TrigonometricFunction)`.
fn is_trigonometric(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Func(
            Func::Sin | Func::Cos | Func::Tan | Func::Cot | Func::Sec | Func::Csc,
            _
        )
    )
}

/// `_my_principal_branch(expr, period, full_pb)`.
fn my_principal_branch(c: &Context, e: &Expr, period: &Expr, full_pb: bool) -> Result<Expr> {
    let res = c.func(Func::PrincipalBranch, &[e.clone(), period.clone()])?;
    if full_pb {
        return Ok(res);
    }
    c.replace_bottom_up(&res, &mut |n| {
        Ok(match n.node() {
            Node::Func(Func::PrincipalBranch, a) => Some(a[0].clone()),
            _ => None,
        })
    })
}

/// `_rewrite_saxena_1(fac, po, g, x)`: `C, G` with `G` of argument `a*x`.
fn rewrite_saxena_1(c: &Context, fac: &Expr, po: &Expr, g: &G, x: &Expr) -> Result<(Expr, G)> {
    let (_, s) = get_coeff_exp(c, po, x)?;
    let (a, b) = get_coeff_exp(c, &g.argument, x)?;
    let period = c.meijerg_get_period(&g.expr(c)?)?;
    let a = my_principal_branch(c, &a, &period, false)?;
    // We substitute t = x**b.
    let e = c.sub_(&c.div_(&c.add_(vec![s, c.one()]), &b), &c.one());
    let cc = c.div_(fac, &c.mul_(vec![c.func(Func::Abs, &[b])?, c.pow_(&a, &e)]));
    // Absorb a factor of (at)**((1 + s)/b - 1).
    let g = g.map(
        |v| c.add_(vec![v.clone(), e.clone()]),
        c.mul_(vec![a, x.clone()]),
    );
    g.expr(c)?;
    Ok((cc, g))
}

/// `_int0oo_1(g, x)`.
fn int0oo_1(c: &Context, g: &G, x: &Expr) -> Result<Expr> {
    let (eta, _) = get_coeff_exp(c, &g.argument, x)?;
    let gamma = |v: Expr| c.func(Func::Gamma, &[v]);
    let mut res = c.div_(&c.one(), &eta);
    for b in &g.bm {
        res = c.mul_(vec![res, gamma(c.add_(vec![b.clone(), c.one()]))?]);
    }
    for a in &g.an {
        res = c.mul_(vec![res, gamma(c.sub_(&c.sub_(&c.one(), a), &c.one()))?]);
    }
    for b in &g.bq {
        res = c.div_(&res, &gamma(c.sub_(&c.sub_(&c.one(), b), &c.one()))?);
    }
    for a in &g.ap {
        res = c.div_(&res, &gamma(c.add_(vec![a.clone(), c.one()]))?);
    }
    c.gammasimp(&c.unpolarify(&res, false)?)
}

/// `_meijerint_definite_4(f, x)` (`only_double=False`).
fn definite4(c: &Context, f: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>> {
    // Try single G function.
    if let Some(r) = c.meijer_rewrite1_mode(f, x, false)? {
        let mut cond = r.rewrite.condition.clone();
        let mut res = c.zero();
        for t in &r.rewrite.terms {
            if t.coefficient.is_zero() {
                continue;
            }
            let (cc, g) = rewrite_saxena_1(
                c,
                &c.mul_(vec![r.coefficient.clone(), t.coefficient.clone()]),
                &c.mul_(vec![r.power.clone(), c.pow_(x, &t.exponent)]),
                &t.g,
                x,
            )?;
            res = c.add_(vec![res, c.mul_(vec![cc, int0oo_1(c, &g, x)?])]);
            let (eta, _) = get_coeff_exp(c, &g.argument, x)?;
            cond = and(c, vec![cond, one(c, &g, &eta, false)?])?;
            // The substitution `t = x**b` keeps the half line, and has the
            // factor `1/Abs(b)`, only for a real `b`.
            let (_, b) = get_coeff_exp(c, &t.g.argument, x)?;
            if crate::assume::facts(&b).real() != Some(true) {
                let im = c.im_(&b);
                let real = c.relational(crate::expr::Compound::Equality, &im, &c.zero())?;
                cond = and(c, vec![cond, real])?;
            }
            if is_false(&cond) {
                break;
            }
        }
        let cond = finish(c, &cond)?;
        if !is_false(&cond) {
            return Ok(Some((finish(c, &c.hyperexpand(&res)?)?, cond)));
        }
    }
    // Try two G functions.
    if let Some((res, cond)) = c.mellin_definite4_double(f, x)? {
        return Ok(Some((finish(c, &c.hyperexpand(&res)?)?, cond)));
    }
    Ok(None)
}

/// `_meijerint_definite_3(f, x)`: `_meijerint_definite_4`, else the sum of
/// the terms' integrals.
fn definite3(c: &Context, f: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>> {
    let res = definite4(c, f, x)?;
    if let Some((_, q)) = &res
        && !is_false(q)
    {
        return Ok(res);
    }
    if let Node::Add(args) = f.node() {
        let mut ress = vec![];
        for g in args.iter() {
            ress.push(definite4(c, g, x)?);
        }
        if ress.iter().all(Option::is_some) {
            let mut res = c.zero();
            let mut conds = vec![];
            for (r, q) in ress.into_iter().flatten() {
                res = c.add_(vec![res, r]);
                conds.push(q);
            }
            let cond = and(c, conds)?;
            if !is_false(&cond) {
                return Ok(Some((res, cond)));
            }
        }
    }
    Ok(None)
}

/// `_guess_expansion(f, x)`: the integrand, then its distinct rewritings.
fn guess_expansion(c: &Context, f: &Expr) -> Result<Vec<Expr>> {
    let mut res = vec![f.clone()];
    let push = |e: Expr, res: &mut Vec<Expr>| {
        if !res.contains(&e) {
            res.push(e);
        }
    };
    push(c.expand_mul_(f), &mut res);
    push(c.expand(f)?, &mut res);
    if super::super::has_node(f, |e| is_trigonometric(e) || is_hyperbolic(e)) {
        let trig = c.expand_hints(
            f,
            &crate::build::expand::Hints {
                deep: true,
                power_base: false,
                power_exp: false,
                mul: false,
                log: false,
                multinomial: false,
                basic: false,
                trig: true,
                ..Default::default()
            },
        )?;
        push(c.expand_mul_(&trig), &mut res);
    }
    if super::super::has_node(f, |e| {
        matches!(e.node(), Node::Func(Func::Sin | Func::Cos, _))
    }) {
        push(c.sincos_to_sum(f)?, &mut res);
    }
    Ok(res)
}

/// `_dummy('x', 'meijerint-definite2', f, positive=True)`: one positive
/// dummy for every call (so `_rewrite_single`'s memo sees the same
/// arguments again), or a new one when `f` already has it.
fn definite2_dummy(c: &Context, f: &Expr) -> Result<Expr> {
    thread_local! {
        static DUMMY: std::cell::RefCell<Option<Expr>> = const { std::cell::RefCell::new(None) };
    }
    let fresh = || c.dummy(Some("x"), &[(Fact::Positive, true)], None);
    let d = match DUMMY.with_borrow(|d| d.clone()).filter(|d| c.owns(d)) {
        Some(d) => d,
        None => {
            let d = fresh()?;
            DUMMY.with_borrow_mut(|slot| *slot = Some(d.clone()));
            d
        }
    };
    if c.free_symbols(f).contains(&d) {
        return fresh();
    }
    Ok(d)
}

/// `_meijerint_definite_2(f, x)`: the integral from 0 to oo.
fn definite2(c: &Context, f: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>> {
    let d = definite2_dummy(c, f)?;
    let f = c.subs(f, x, &d)?;
    if f.is_zero() {
        return Ok(Some((c.zero(), truth(c))));
    }
    for g in guess_expansion(c, &f)? {
        if let Some(r) = definite3(c, &g, &d)? {
            return Ok(Some(r));
        }
    }
    Ok(None)
}

/// `_has(res, meijerg)`: for a Piecewise, whether *all* pieces have it.
fn has_meijerg(c: &Context, e: &Expr) -> Result<bool> {
    let res = c.piecewise_fold(e, None)?;
    if matches!(res.node(), Node::Func(Func::Piecewise, _)) {
        for a in crate::order::sympy_args(&res).iter() {
            if !has_meijerg(c, a)? {
                return Ok(false);
            }
        }
        return Ok(true);
    }
    Ok(super::super::has_node(&res, |e| {
        matches!(e.node(), Node::Func(Func::Meijerg, _))
    }))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MeijerDefiniteContext {
    /// `meijerint_definite(f, x, a, b)`: `(result, condition)`.
    fn meijerint_definite(
        &self,
        f: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<(Expr, Expr)>>;
}

impl MeijerDefiniteContext for crate::Context {
    fn meijerint_definite(
        &self,
        f: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<(Expr, Expr)>> {
        for v in [f, x, a, b] {
            self.check(v)?;
        }
        if super::super::has_node(f, |e| {
            matches!(
                e.node(),
                Node::Func(Func::DiracDelta | Func::SingularityFunction, _)
            )
        }) {
            return Ok(None);
        }
        // The polar arithmetic of the rewrites, of their conditions, and of
        // hyperexpand gives a symbol the argument 0, so a negative one is
        // minus a positive one.
        let (mut signs, mut undo) = (vec![], vec![]);
        for s in self.free_symbols_sorted(&self.tuple(&[f.clone(), a.clone(), b.clone()])?) {
            if s != *x && facts(&s).negative() == Some(true) {
                let size = self.dummy(None, &[(Fact::Positive, true)], None)?;
                signs.push((s.clone(), self.neg_(&size)));
                undo.push((size, self.neg_(&s)));
            }
        }
        if !signs.is_empty() {
            let [f, a, b] = [f, a, b].map(|e| self.subs_dict(e, &signs));
            let Some((value, condition)) = self.meijerint_definite(&f?, x, &a?, &b?)? else {
                return Ok(None);
            };
            let sizes: Vec<Expr> = undo.iter().map(|(size, _)| size.clone()).collect();
            let condition = turn_comparisons(self, &condition, &sizes)?;
            return Ok(Some((
                self.subs_dict(&value, &undo)?,
                self.subs_dict(&condition, &undo)?,
            )));
        }
        let (f_, x_, a_, b_) = (f, x, a, b);
        // Let's use a dummy in case any of the boundaries has x.
        let d = self.dummy(Some("x"), &[], None)?;
        let f = self.subs(f, x, &d)?;
        let x = &d;
        if a == b {
            return Ok(Some((self.zero(), truth(self))));
        }
        let oo = self.special(Special::Infinity);
        let noo = self.special(Special::NegativeInfinity);
        let mut results: Vec<Expr> = vec![];
        if *a == noo && *b != oo {
            return self.meijerint_definite(
                &self.subs(&f, x, &self.neg_(x))?,
                x,
                &self.neg_(b),
                &self.neg_(a),
            );
        } else if *a == noo {
            // Integrating -oo to oo. We need to find a place to split the
            // integral.
            let mut points = super::rewrite::splitting_points(self, &f, x)?;
            points.sort_by_cached_key(crate::order::sort_key);
            points.reverse();
            points.push(self.zero());
            for point in points {
                if facts(&point).extended_real() != Some(true) {
                    continue;
                }
                let Some((res1, cond1)) = definite2(
                    self,
                    &self.subs(&f, x, &self.add_(vec![x.clone(), point.clone()]))?,
                    x,
                )?
                else {
                    continue;
                };
                let Some((res2, cond2)) =
                    definite2(self, &self.subs(&f, x, &self.sub_(&point, x))?, x)?
                else {
                    continue;
                };
                let cond = super::conditions::condsimp(self, &and(self, vec![cond1, cond2])?)?;
                if is_false(&cond) {
                    continue;
                }
                return Ok(Some((self.add_(vec![res1, res2]), cond)));
            }
        } else if *a == oo {
            // `res = meijerint_definite(f, x, b, oo); return -res[0], res[1]`
            let Some((r, q)) = self.meijerint_definite(&f, x, b, &oo)? else {
                return Err(crate::error::Error::Type(
                    "'NoneType' object is not subscriptable".into(),
                ));
            };
            return Ok(Some((self.neg_(&r), q)));
        } else if a.is_zero() && *b == oo {
            // This is a common case - try it directly first.
            if let Some((r, q)) = definite2(self, &f, x)? {
                if !has_meijerg(self, &r)? {
                    return Ok(Some((r, q)));
                }
                results.push(self.tuple_(vec![r, q]));
            }
        } else {
            if *b == oo {
                for split in super::rewrite::splitting_points(self, &f, x)? {
                    // This split is on the real integration axis. An affine
                    // argument can vanish off that axis; its complex zero
                    // cannot be ordered with the lower endpoint.
                    if facts(&split).extended_real() == Some(false) {
                        continue;
                    }
                    let ge = self.relational(
                        crate::expr::Compound::GreaterThan,
                        &self.sub_(a, &split),
                        &self.zero(),
                    )?;
                    if !matches!(ge.node(), Node::Special(Special::True)) {
                        continue;
                    }
                    let shifted = self.subs(&f, x, &self.add_(vec![x.clone(), split.clone()]))?;
                    let cutoff = self.func(
                        Func::Heaviside,
                        &[
                            self.sub_(&self.add_(vec![x.clone(), split]), a),
                            self.mj_rat(1, 2),
                        ],
                    )?;
                    if let Some((r, q)) = definite2(self, &self.mul_(vec![shifted, cutoff]), x)? {
                        if !has_meijerg(self, &r)? {
                            return Ok(Some((r, q)));
                        }
                        results.push(self.tuple_(vec![r, q]));
                    }
                }
            }
            let mut f = self.subs(&f, x, &self.add_(vec![x.clone(), a.clone()]))?;
            let b = self.sub_(b, a);
            if b != oo {
                let phi = self.func(
                    Func::Exp,
                    &[self.mul_(vec![
                        self.imaginary_unit(),
                        self.func(Func::Arg, std::slice::from_ref(&b))?,
                    ])],
                )?;
                let b = self.func(Func::Abs, &[b])?;
                f = self.subs(&f, x, &self.mul_(vec![phi.clone(), x.clone()]))?;
                f = self.mul_(vec![
                    f,
                    self.func(Func::Heaviside, &[self.sub_(&b, x), self.mj_rat(1, 2)])?,
                    phi,
                ]);
            }
            if let Some((r, q)) = definite2(self, &f, x)? {
                if !has_meijerg(self, &r)? {
                    return Ok(Some((r, q)));
                }
                results.push(self.tuple_(vec![r, q]));
            }
        }
        if super::super::has_node(f_, is_hyperbolic) {
            let exponential = self.rewrite_hyperbolics_as_exp(f_)?;
            if let Some((rv, q)) = self.meijerint_definite(&exponential, x_, a_, b_)? {
                // collect(factor_terms(rv[0]), rv[0].atoms(exp))
                let mut atoms: Vec<Expr> = crate::traverse::post_order(std::slice::from_ref(&rv))
                    .into_iter()
                    .filter(|a| matches!(a.node(), Node::Func(Func::Exp, _)))
                    .collect();
                atoms.sort_by_cached_key(crate::order::sort_key);
                atoms.dedup();
                let factored = self.factor_terms(&rv, false, false, true);
                let rv = self
                    .collect(&factored, &atoms, true, Some(false))?
                    .expect("evaluated collect");
                return Ok(Some((rv, q)));
            }
        }
        crate::order::ordered(&mut results);
        Ok(results
            .first()
            .map(|e| (e.args()[0].clone(), e.args()[1].clone())))
    }
}
