//! Luke §5.2 antiderivative augmentation / SymPy _meijerint_indefinite_1.
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
use super::super::{has, has_node};
use super::rewrite::get_coeff_exp;
use super::*;
use crate::assume::{Fact, facts};
#[allow(unused_imports)]
use crate::prelude::*;

/// `isinstance(e, HyperbolicFunction)`: sinh, cosh, tanh, coth, sech, csch.
fn is_hyperbolic(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Func(
            Func::Sinh | Func::Cosh | Func::Tanh | Func::Coth | Func::Sech | Func::Csch,
            _
        )
    )
}

/// For an `x` known to be negative, the antiderivative through `t = -x > 0`,
/// where the tables' powers of `t` are on their principal branch; `None`
/// when it is not right either.
fn reflected(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    if facts(x).extended_negative() != Some(true) {
        return Ok(None);
    }
    let t = c.dummy(Some("t"), &[(Fact::Positive, true)], None)?;
    let saved = super::branch_check::counters();
    let mirrored = c.subs(f, x, &c.neg_(&t))?;
    let found = c.meijerint_indefinite(&mirrored, &t);
    let sound = super::branch_check::counters() == saved;
    super::branch_check::restore_counters(saved);
    Ok(match found? {
        Some(anti) if sound && !has_node(&anti, super::super::is_integral) => {
            Some(c.neg_(&c.subs(&anti, &t, &c.neg_(x))?))
        }
        _ => None,
    })
}

/// For an even or odd `f`, its antiderivative `anti` for positive `x` as one on
/// the whole plane, written with `r = sqrt(x**2)`: `anti(r)` for an odd `f`,
/// `anti(r)*r/x` for an even one. The derivative of `r` is `x/r`, and `r/x` is
/// constant on each side of the imaginary axis.
fn by_absolute_value(c: &Context, f: &Expr, x: &Expr, anti: &Expr) -> Result<Option<Expr>> {
    let mirrored = c.subs(f, x, &c.neg_(x))?;
    let odd = mirrored == c.neg_(f);
    if !odd && mirrored != *f {
        return Ok(None);
    }
    let r = c.pow_(&c.pow_(x, &c.int(2)), &c.half());
    let there = c.xreplace1(anti, x, &r);
    let e = if odd {
        there
    } else {
        c.div_(&c.mul_(vec![there, r]), x)
    };
    Ok(crate::rule_based::choose::right(c, f, x, &e).then_some(e))
}

/// For a real `x` of either sign, the antiderivative in a variable without
/// assumptions: `(x**4)**(1/4)` is not taken for `x` or its absolute value there.
fn by_plain_variable(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
    let sign_unknown = facts(x).positive().is_none() && facts(x).negative().is_none();
    if facts(x).real() != Some(true) || !sign_unknown {
        return Ok(None);
    }
    let t = c.dummy(Some("t"), &[], None)?;
    let saved = super::branch_check::counters();
    let found = c.meijerint_indefinite(&c.subs(f, x, &t)?, &t);
    let sound = super::branch_check::counters() == saved;
    super::branch_check::restore_counters(saved);
    let Some(anti) = found?.filter(|e| sound && !has_node(e, super::super::is_integral)) else {
        return Ok(None);
    };
    let e = c.subs(&anti, &t, x)?;
    Ok(crate::rule_based::choose::right(c, f, x, &e).then_some(e))
}

#[cfg(test)]
#[path = "indefinite/clean_tests.rs"]
mod clean_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MeijerIndefiniteContext {
    fn meijerint_indefinite(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>>;
}

/// Whether `f` has a non-integer power of a sum with a negative power of `x`.
fn root_of_reciprocal(f: &Expr, x: &Expr) -> bool {
    super::super::has_node(f, |n| {
        matches!(n.node(), Node::Pow([base, exponent])
        if matches!(exponent.as_number(), Some(crate::number::Number::Rational(_)))
            && matches!(base.node(), Node::Add(terms)
                if terms.iter().any(|t| super::super::has_node(t, |p| {
                    matches!(p.node(), Node::Pow([b, k])
                        if b == x && facts(k).negative() == Some(true))
                }))))
    })
}

impl MeijerIndefiniteContext for crate::Context {
    fn meijerint_indefinite(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
        if let Node::Func(Func::Expint, args) = f.node()
            && args[1] == *x
            && facts(x).extended_negative() != Some(true)
            && let Some(n @ 1..=16) = args[0].as_number().and_then(|v| v.as_integer()?.to_i64())
        {
            // d E_(n+1)(x)/dx = -E_n(x). Retain the same expanded Ei
            // representation as the Meijer route for positive integer order.
            // Leave negative-axis and nonintegral orders to its branch logic.
            let anti = self.neg_(&self.sf2(Func::Expint, &self.int(n + 1), x));
            let ei = self.rewrite(&anti, bela_core::rewrite::Target::Fn(Func::Ei))?;
            return Ok(Some(self.expand_(&ei)));
        }
        // Each splitting point (and 0), in default_sort_key order; a
        // result with hyper or meijerg is kept only in case no other
        // works, and a zero result (the shift made the integrand vanish)
        // is no answer (`if not res: continue`).
        let mut points = super::rewrite::splitting_points(self, f, x)?;
        if !points.iter().any(|p| p.is_zero()) {
            points.push(self.zero());
        }
        // This is sorted(..., key=default_sort_key), not ordered(): node
        // count must not make the zero shift precede a negative shift.
        points.sort_by_cached_key(crate::order::sort_key);
        let mut results = vec![];
        for a in points {
            // `x - a` need not have the sign that `x` is known to have.
            let known = facts(x);
            let signed = [known.extended_positive(), known.extended_negative()]
                .iter()
                .any(Option::is_some);
            let t = if signed && !a.is_zero() {
                let real: &[(Fact, bool)] = if facts(&a).real() == Some(true) {
                    &[(Fact::Real, true)]
                } else {
                    &[]
                };
                self.dummy(Some("t"), real, None)?
            } else {
                x.clone()
            };
            let shifted = if a.is_zero() {
                f.clone()
            } else {
                self.subs(f, x, &self.add_(vec![t.clone(), a.clone()]))?
            };
            let conditional = super::branch_check::conditional_count();
            let Some(r) = self
                .meijer_indefinite1(&shifted, &t)?
                .filter(|r| !r.is_zero())
            else {
                continue;
            };
            let r = if a.is_zero() {
                r
            } else {
                let r = self.subs(&r, &t, &self.sub_(x, &a))?;
                // bela: a result kept only for positive parameters carries
                // its unevaluated fallback; that is the original integral,
                // not the shifted one with substituted limits.
                match r.node() {
                    Node::Func(Func::Piecewise, pairs)
                        if super::branch_check::conditional_count() != conditional
                            && pairs.len() == 2 =>
                    {
                        self.piecewise(
                            vec![
                                (pairs[0].args()[0].clone(), pairs[0].args()[1].clone()),
                                (self.integral_indef(f, x)?, truth(self)),
                            ],
                            true,
                        )
                    }
                    _ => r,
                }
            };
            if has_node(&r, |e| {
                matches!(e.node(), Node::Func(Func::Hyper | Func::Meijerg, _))
            }) {
                results.push(r);
            } else {
                return Ok(Some(r));
            }
        }
        // `if f.has(HyperbolicFunction)`: the integral of the integrand
        // with its hyperbolic functions rewritten as exponentials.
        if has_node(f, is_hyperbolic) {
            let exponential = self.rewrite_hyperbolics_as_exp(f)?;
            if let Some(rv) = self
                .meijerint_indefinite(&exponential, x)?
                .filter(|r| !r.is_zero())
            {
                // collect(factor_terms(rv), rv.atoms(exp))
                let mut atoms: Vec<Expr> = crate::traverse::post_order(std::slice::from_ref(&rv))
                    .into_iter()
                    .filter(|a| matches!(a.node(), Node::Func(Func::Exp, _)))
                    .collect();
                atoms.sort_by_cached_key(crate::order::sort_key);
                atoms.dedup();
                let factored = self.factor_terms(&rv, false, false, true);
                return Ok(Some(
                    self.collect(&factored, &atoms, true, Some(false))?
                        .expect("evaluated collect"),
                ));
            }
        }
        if !results.is_empty() {
            crate::order::ordered(&mut results);
            return Ok(Some(results.swap_remove(0)));
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MeijerIndefiniteContextInternal {
    /// `_rewrite_hyperbolics_as_exp(expr)`: `expr.xreplace({h:
    /// h.rewrite(exp) for h in expr.atoms(HyperbolicFunction)})`.
    fn rewrite_hyperbolics_as_exp(&self, f: &Expr) -> Result<Expr>;
    /// `_meijerint_indefinite_1(f, x)`.
    fn meijer_indefinite1(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// The Meijer-G antiderivative of `f` from its rewrite `r`, cleaned and
    /// unpolarified. With `gamma_polar`, each `lowergamma(s, W)` keeps the
    /// polar factor `W**s` apart from its entire part (repair.rs).
    fn meijer_indefinite_assemble(
        &self,
        f: &Expr,
        x: &Expr,
        r: &Rewrite1,
        gamma_polar: bool,
    ) -> Result<Expr>;
    /// `_my_unpolarify(_clean(res))` of `_meijerint_indefinite_1`: the
    /// superfluous powers of x multiplied out and the constants dropped.
    fn meijer_clean(&self, res: &Expr, x: &Expr) -> Result<Expr>;
    /// `Shi(z) + Chi(z)` in an antiderivative written as `Ei(z)`, which
    /// differs by a constant on each side of 0.
    fn meijer_join_ei(&self, res: Expr) -> Result<Expr>;
}

impl MeijerIndefiniteContextInternal for crate::Context {
    fn rewrite_hyperbolics_as_exp(&self, f: &Expr) -> Result<Expr> {
        let mut map = crate::hash::ExprMap::default();
        for h in crate::traverse::post_order(std::slice::from_ref(f)) {
            if is_hyperbolic(&h) && !map.contains_key(&h) {
                let r = self.rewrite(&h, crate::rewrite::Target::Exp)?;
                map.insert(h, r);
            }
        }
        Ok(self.xreplace_one(f, &map))
    }
    fn meijer_indefinite1(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
        self.check(f)?;
        self.check(x)?;
        // `sqrt(1 + 1/x)` is not `sqrt(x + 1)/sqrt(x)`, as the rewrite takes
        // it, between -1 and 0.
        if root_of_reciprocal(f, x) {
            let saved = super::branch_check::counters();
            let substituted = self.meijer_repair_power(f, x);
            super::branch_check::restore_counters(saved);
            match substituted {
                Ok(Some(e)) if self.meijer_valid_everywhere(f, x, &e) => return Ok(Some(e)),
                Err(e) if crate::recursion::is_recursion_error(&e) => return Err(e),
                _ => {}
            }
        }
        let Some(r) = self.meijer_rewrite1(f, x)? else {
            return Ok(None);
        };
        let res = self.meijer_indefinite_assemble(f, x, &r, false)?;
        // An answer only compared with the one of the rules has to pass their
        // check in the end. The probes below take much longer with special
        // functions, and the repairs are for powers and logarithms.
        let special =
            |n: &Expr| matches!(n.node(), Node::Func(g, _) if !crate::rule_based::elementary(*g));
        if crate::rule_based::is_compared()
            && !matches!(res.node(), Node::Func(Func::Piecewise, _))
            && has_node(f, special)
            && !crate::rule_based::choose::right(self, f, x, &res)
        {
            super::branch_check::note_declined();
            return Ok(None);
        }
        // bela correction: a demonstrably wrong result is no answer (see
        // branch_check.rs and docs/known-differences-index.md) unless a repair that
        // avoids meijerint's polar assumption on x is right everywhere
        // (repair.rs).
        let mut condition = self.unpolarify(&r.rewrite.condition, false)?;
        let res = match self.meijer_verify_branches(f, x, &res)? {
            super::branch_check::Verdict::Keep(res) => res,
            super::branch_check::Verdict::Conditional(conditional) => 'cond: {
                // A rewrite right for every parameter value, if any
                // (repair.rs, polar parameters).
                let saved = super::branch_check::counters();
                let repaired = self.meijer_repair_param_denominators(f, x, &res);
                super::branch_check::restore_counters(saved);
                match repaired {
                    Ok(Some(e)) if self.meijer_valid_everywhere(f, x, &e) => {
                        // `integrate` keeps its next method's answer when
                        // there is one (no previously right result changes)
                        // and falls back to this one otherwise.
                        super::branch_check::note_wrong_kept();
                        break 'cond e;
                    }
                    Err(e) if crate::recursion::is_recursion_error(&e) => return Err(e),
                    _ => {}
                }
                // The binomial closed form (repair_binomial.rs), right for
                // every parameter value: `1/sqrt(a + b/x**2)`; then the
                // power substitution (repair.rs), whose substituted integral
                // can have a closed form right for every parameter value:
                // `x**2/sqrt(a + x**6)` with `u = x**3` gets manualintegrate's
                // `log(2*u + 2*sqrt(a + u**2))` where meijerint's
                // `asinh(x**3/sqrt(a))/3` holds only for `a > 0`.
                type Repair = fn(&Context, &Expr, &Expr) -> Result<Option<Expr>>;
                let repairs: [Repair; 2] = [
                    Context::meijer_repair_binomial,
                    Context::meijer_repair_power,
                ];
                for repair in repairs {
                    let saved = super::branch_check::counters();
                    let repaired = repair(self, f, x);
                    super::branch_check::restore_counters(saved);
                    match repaired {
                        Ok(Some(e)) if self.meijer_valid_everywhere(f, x, &e) => {
                            super::branch_check::note_wrong_kept();
                            break 'cond e;
                        }
                        Err(e) if crate::recursion::is_recursion_error(&e) => return Err(e),
                        _ => {}
                    }
                }
                let res = conditional;
                // Right only for positive parameters: say so.
                let mut params: Vec<Expr> = self
                    .free_symbols(f)
                    .into_iter()
                    .filter(|s| s != x)
                    .collect();
                params.sort_by_cached_key(crate::order::sort_key);
                let mut conds = vec![condition];
                for p in params {
                    conds.push(self.mgt(&p, &self.zero())?);
                }
                condition = self.mand(conds)?;
                super::branch_check::note_conditional();
                res
            }
            verdict => match self.meijer_repair(f, x, &r)? {
                Some(repaired) => repaired,
                None => match verdict {
                    super::branch_check::Verdict::Flawed(res) => res,
                    _ if let Some(res) = reflected(self, f, x)? => return Ok(Some(res)),
                    super::branch_check::Verdict::WrongKept(_)
                        if crate::rule_based::is_compared() =>
                    {
                        super::branch_check::note_declined();
                        return Ok(None);
                    }
                    super::branch_check::Verdict::WrongKept(res)
                        if let Some(even) = by_absolute_value(self, f, x, &res)? =>
                    {
                        even
                    }
                    super::branch_check::Verdict::WrongKept(_)
                        if let Some(res) = by_plain_variable(self, f, x)? =>
                    {
                        return Ok(Some(res));
                    }
                    super::branch_check::Verdict::WrongKept(res) => {
                        super::branch_check::note_wrong_kept();
                        res
                    }
                    _ => {
                        super::branch_check::note_declined();
                        return Ok(None);
                    }
                },
            },
        };
        Ok(Some(self.piecewise(
            vec![(res, condition), (self.integral_indef(f, x)?, truth(self))],
            true,
        )))
    }
    fn meijer_indefinite_assemble(
        &self,
        f: &Expr,
        x: &Expr,
        r: &Rewrite1,
        gamma_polar: bool,
    ) -> Result<Expr> {
        let mut held = vec![];
        let mut out = vec![];
        for term in r.rewrite.terms.iter().cloned() {
            let g = &term.g;
            // a, b = _get_coeff_exp(g.argument, x); _, c = _get_coeff_exp(po, x)
            let (a, b) = get_coeff_exp(self, &g.argument, x)?;
            let (_, power) = get_coeff_exp(self, &r.power, x)?;
            let exponent = self.add_(vec![power.clone(), term.exponent, self.one()]);
            let rho = self.div_(&exponent, &b);

            let mut h = g.clone();
            let alt = g.bm.iter().any(|z| {
                let v = self.add_(vec![z.clone(), rho.clone()]);
                facts(&v).integer() == Some(true) && facts(&v).nonpositive() == Some(true)
            });
            let (coefficient, sign) = if alt {
                h.ap.push(self.sub_(&self.one(), &rho));
                h.bm.push(self.neg_(&rho));
                (self.int(-1), true)
            } else {
                h.an.push(self.sub_(&self.one(), &rho));
                h.bq.push(self.neg_(&rho));
                (self.one(), false)
            };
            let _ = sign;
            // Upstream constructs the augmented G before expansion. Raw G
            // structs must not bypass its finite-parameter/pole validation.
            h.expr(self)?;
            if let Some(closed) = super::bessel_expand::primitive(
                self,
                g,
                x,
                &exponent,
                &r.coefficient,
                &term.coefficient,
            )? {
                out.push(closed);
                continue;
            }

            // The antiderivative is most often expected to be defined in the
            // neighborhood of x = 0: place = 0 when it can be expanded there.
            let place0 = facts(&b).extended_nonnegative() == Some(true) && {
                let at0 = self.subs(f, x, &self.zero())?;
                !has_node(&at0, |e| {
                    matches!(
                        e.node(),
                        Node::Special(Special::NaN | Special::ComplexInfinity)
                    )
                })
            };
            let z = self.mul_(vec![a, self.pow_(x, &b)]);
            h.argument = z;
            let h = if place0 {
                super::expand::expand_g_at_zero(self, &h)?
            } else {
                super::expand::expand_g(self, &h)?
            };
            // At the logarithmic exponential residue the primitive's E1
            // coefficient is independent of x. Rewrite it to Ei up to its
            // additive sheet constant, which _clean below discards. Definite
            // uppergamma tails must *not* undergo this antiderivative rule.
            let h = if exponent.is_zero()
                && g.an.is_empty()
                && g.ap.is_empty()
                && g.bq.is_empty()
                && g.bm == [self.zero()]
            {
                self.replace_bottom_up(&h, &mut |n| {
                    Ok(match n.node() {
                        Node::Func(Func::Expint, a) if a[0].is_one() => {
                            Some(self.neg_(&self.func_(
                                Func::Ei,
                                vec![self.mul_(vec![
                                    a[1].clone(),
                                    self.func_(
                                        Func::ExpPolar,
                                        vec![self.mul_(vec![
                                            self.imaginary_unit(),
                                            self.special(crate::expr::Special::Pi),
                                        ])],
                                    ),
                                ])],
                            )))
                        }
                        _ => None,
                    })
                })?
            } else {
                h
            };
            let h = if gamma_polar {
                self.meijer_hold_lowergamma(&h, x, &mut held)?
            } else {
                h
            };
            let fac = self.div_(
                &self.mul_(vec![
                    r.coefficient.clone(),
                    term.coefficient,
                    coefficient,
                    self.pow_(x, &exponent),
                ]),
                &b,
            );
            // `res += powdenest(fac_*r, polar=True)`.
            let v = self.powdenest_opts(&self.mul_(vec![fac, h]), false, true)?;
            out.push(v);
        }
        let res = self.add_(out);
        // piecewise_fold, then each piece cleaned (`_clean`, unpolarified)
        let res = self.piecewise_fold(&res, None)?;
        let res = match res.node() {
            Node::Func(Func::Piecewise, pairs) => {
                let mut cleaned = Vec::with_capacity(pairs.len());
                for pair in pairs.iter() {
                    let (e, c) = (&pair.args()[0], &pair.args()[1]);
                    cleaned.push((self.meijer_clean(e, x)?, c.clone()));
                }
                self.piecewise(cleaned, false)
            }
            _ => self.meijer_clean(&res, x)?,
        };
        if held.is_empty() {
            return Ok(res);
        }
        let map: crate::hash::ExprMap<Expr> = held.into_iter().collect();
        Ok(self.xreplace_one(&res, &map))
    }
    fn meijer_clean(&self, res: &Expr, x: &Expr) -> Result<Expr> {
        // expand_mul(cancel(res), deep=False)
        let res = self.expand_hints(
            &self.cancel(res, &[])?,
            &crate::build::expand::Hints {
                deep: false,
                ..Default::default()
            },
        )?;
        // Number.as_coeff_add ignores deps and retains non-rationals;
        // unlike Expr.as_coeff_add this is not a free-symbol filter.
        if matches!(res.node(), Node::Number(crate::number::Number::Float(_)))
            || matches!(res.node(), Node::Special(s) if s.is_number_class())
        {
            return super::rewrite::project(self, &res);
        }
        let parts = match res.node() {
            Node::Add(v) => v.to_vec(),
            _ => vec![res],
        };
        let res = self.add_(parts.into_iter().filter(|t| has(t, x)).collect());
        let res = super::rewrite::project(self, &res)?;
        self.meijer_join_ei(res)
    }
    fn meijer_join_ei(&self, mut res: Expr) -> Result<Expr> {
        for n in crate::traverse::post_order(std::slice::from_ref(&res)) {
            let Node::Func(Func::Shi, z) = n.node() else {
                continue;
            };
            let chi = self.func_(Func::Chi, vec![z[0].clone()]);
            if !has(&res, &chi) {
                continue;
            }
            let ei = self.func_(Func::Ei, vec![z[0].clone()]);
            let joined = self.expand_hints(
                &self.subs_(&res, &n, &self.sub_(&ei, &chi))?,
                &crate::build::expand::Hints {
                    deep: false,
                    ..Default::default()
                },
            )?;
            if !has(&joined, &chi) {
                res = joined;
            }
        }
        Ok(res)
    }
}
