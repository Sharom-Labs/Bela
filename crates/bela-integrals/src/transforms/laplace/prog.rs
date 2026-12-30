//! The program rules of the Laplace transform (`_laplace_rule_*`) and
//! `_laplace_expand`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/laplace.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::RootsContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::Lt;
use crate::Result;
use crate::assume::{Fact, ask};
use crate::build::matching::{Repl, truthy};
use crate::build::predicates::ExprKind;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::rewrite::Target;
use bela_solvers::ode_helpers as u;

/// `m := e.match(p)` as a Python truth value: a non-empty dict.
pub(crate) fn mtch(c: &Context, e: &Expr, p: &Expr) -> Result<Option<Repl>> {
    Ok(u::mtch(c, e, p)?.filter(|m| !m.0.is_empty()))
}

/// `m[w]`.
pub(crate) fn g(m: &Repl, w: &Expr) -> Expr {
    u::get(m, w).expect("a matched Wild")
}

/// `bool(rel)` of an evaluated relational: a `TypeError` unless it
/// evaluated to a truth value.
pub(crate) fn truth(e: &Expr) -> Result<bool> {
    if u::is_true(e) {
        Ok(true)
    } else if u::is_false(e) {
        Ok(false)
    } else {
        Err(crate::Error::RelationalTruth(e.clone()))
    }
}

/// `f.func(*args)` for an applied function.
pub(crate) fn refunc(c: &Context, f: &Expr, args: &[Expr]) -> Result<Expr> {
    match f.node() {
        Node::Func(h, _) => c.func(*h, args),
        Node::Apply(h, _) => c.apply(h, args),
        _ => c.rebuild(f.node(), args.to_vec()),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsLaplaceProgContextInternal {
    /// `_laplace_apply_prog_rules(f, t, s)`.
    fn laplace_apply_prog_rules(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>>;
    /// `_laplace_rule_timescale(f, t, s)`.
    fn laplace_rule_timescale(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>>;
    /// `_laplace_rule_heaviside(f, t, s)`.
    fn laplace_rule_heaviside(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>>;
    /// `_laplace_rule_exp(f, t, s)`.
    fn laplace_rule_exp(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>>;
    /// `_laplace_rule_delta(f, t, s)`.
    fn laplace_rule_delta(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>>;
    /// `_laplace_rule_diff(f, t, s)`.
    fn laplace_rule_diff(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>>;
    /// `_laplace_rule_sdiff(f, t, s)`.
    fn laplace_rule_sdiff(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>>;
    /// `_laplace_expand(f, t, s)`.
    fn laplace_expand(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>>;
}

impl TransformsLaplaceProgContextInternal for crate::Context {
    fn laplace_apply_prog_rules(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>> {
        type Rule = fn(&Context, &Expr, &Expr, &Expr) -> Result<Option<Lt>>;
        let rules: [Rule; 7] = [
            Context::laplace_rule_heaviside,
            Context::laplace_rule_delta,
            Context::laplace_rule_timescale,
            Context::laplace_rule_exp,
            Context::laplace_rule_trig,
            Context::laplace_rule_diff,
            Context::laplace_rule_sdiff,
        ];
        for rule in rules {
            if let Some(r) = rule(self, f, t, s)? {
                return Ok(Some(r));
            }
        }
        Ok(None)
    }
    fn laplace_rule_timescale(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>> {
        let a = u::wild(self, "a", std::slice::from_ref(t))?;
        let gw = self.wild_function("g", Some(vec![1]));
        if let Some(ma1) = mtch(self, f, &gw)? {
            let gf = g(&ma1, &gw);
            let arg = u::collect(self, &u::args(&gf)[0], std::slice::from_ref(t), None)?;
            if let Some(ma2) = mtch(self, &arg, &self.mul_(vec![a.clone(), t.clone()]))? {
                let av = g(&ma2, &a);
                if ask(&av, Fact::Positive) == Some(true) && !av.is_one() {
                    let f2 = self.mul_(vec![
                        self.pow_(&av, &self.int(-1)),
                        refunc(self, &gf, std::slice::from_ref(t))?,
                    ]);
                    return self
                        .laplace_transform_(&f2, t, &self.div_(s, &av), false)
                        .map(Some);
                }
            }
        }
        Ok(None)
    }
    fn laplace_rule_heaviside(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>> {
        let a = u::wild(self, "a", std::slice::from_ref(t))?;
        let y = u::wild(self, "y", &[])?;
        let gw = u::wild(self, "g", &[])?;
        let pat = self.mul_(vec![self.heaviside1(&y)?, gw.clone()]);
        let Some(ma1) = mtch(self, f, &pat)? else {
            return Ok(None);
        };
        let (my, mg) = (g(&ma1, &y), g(&ma1, &gw));
        if let Some(ma2) = mtch(self, &my, &self.sub_(t, &a))? {
            let av = g(&ma2, &a);
            if ask(&av, Fact::Positive) == Some(true) {
                let shifted = self.subs(&mg, t, &self.add_(vec![t.clone(), av.clone()]))?;
                let (r, pr, cr) = self.laplace_transform_(&shifted, t, s, false)?;
                let e = self.mul_(vec![av.clone(), s.clone()]);
                return Ok(Some((
                    self.mul_(vec![u::exp(self, &self.neg_(&e))?, r]),
                    pr,
                    cr,
                )));
            }
            if ask(&av, Fact::Negative) == Some(true) {
                return self.laplace_transform_(&mg, t, s, false).map(Some);
            }
        }
        if let Some(ma2) = mtch(self, &my, &self.sub_(&a, t))? {
            let av = g(&ma2, &a);
            if ask(&av, Fact::Positive) == Some(true) {
                let h = self.heaviside1(&self.sub_(t, &av))?;
                let f2 = self.mul_(vec![self.sub_(&self.one(), &h), mg]);
                return self.laplace_transform_(&f2, t, s, false).map(Some);
            }
            if ask(&av, Fact::Negative) == Some(true) {
                return Ok(Some((
                    self.zero(),
                    self.zero(),
                    self.special(Special::True),
                )));
            }
            if ask(&av, Fact::Zero) != Some(true)
                && !u::has_func(&mg, Func::Heaviside)
                && !u::has_func(&mg, Func::DiracDelta)
            {
                // All of it less the part after `a`, whose transform has the
                // condition `a > 0`.
                let h = self.heaviside1(&self.sub_(t, &av))?;
                let whole = self.laplace_transform_(&mg, t, s, false)?;
                let after = self.laplace_transform_(&self.mul_(vec![h, mg]), t, s, false)?;
                if !u::has_func(&whole.0, Func::LaplaceTransform)
                    && !u::has_func(&after.0, Func::LaplaceTransform)
                {
                    return Ok(Some((
                        self.sub_(&whole.0, &after.0),
                        self.func(Func::Max, &[whole.1, after.1])?,
                        self.and_or(true, vec![whole.2, after.2])?,
                    )));
                }
            }
        }
        Ok(None)
    }
    fn laplace_rule_exp(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>> {
        let a = u::wild(self, "a", std::slice::from_ref(t))?;
        let y = u::wild(self, "y", &[])?;
        let z = u::wild(self, "z", &[])?;
        let pat = self.mul_(vec![u::exp(self, &y)?, z.clone()]);
        if let Some(ma1) = mtch(self, f, &pat)? {
            let my = u::collect(self, &g(&ma1, &y), std::slice::from_ref(t), None)?;
            if let Some(ma2) = mtch(self, &my, &self.mul_(vec![a.clone(), t.clone()]))? {
                let av = g(&ma2, &a);
                let (r, pr, cr) =
                    self.laplace_transform_(&g(&ma1, &z), t, &self.sub_(s, &av), false)?;
                let pr = self.add_(vec![pr, self.func(Func::Re, &[av])?]);
                return Ok(Some((r, pr, cr)));
            }
        }
        Ok(None)
    }
    fn laplace_rule_delta(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>> {
        let a = u::wild(self, "a", std::slice::from_ref(t))?;
        let b = u::wild(self, "b", std::slice::from_ref(t))?;
        let y = u::wild(self, "y", &[])?;
        let z = u::wild(self, "z", &[])?;
        let noo = self.special(Special::NegativeInfinity);
        let tru = self.special(Special::True);
        let pat = self.mul_(vec![
            self.func(Func::DiracDelta, std::slice::from_ref(&y))?,
            z.clone(),
        ]);
        let Some(ma1) = mtch(self, f, &pat)? else {
            return Ok(None);
        };
        let (my, mz) = (g(&ma1, &y), g(&ma1, &z));
        if u::has_func(&mz, Func::DiracDelta) {
            return Ok(None);
        }
        let cy = u::collect(self, &my, std::slice::from_ref(t), None)?;
        let bt_a = self.sub_(&self.mul_(vec![b.clone(), t.clone()]), &a);
        if let Some(ma2) = mtch(self, &cy, &bt_a)? {
            let (av, bv) = (g(&ma2, &a), g(&ma2, &b));
            if ask(&bv, Fact::Real) != Some(true) || ask(&bv, Fact::Nonzero) != Some(true) {
                return Ok(None);
            }
            let loc = self.div_(&av, &bv);
            if ask(&loc, Fact::Real) != Some(true) {
                // The real distribution's support cannot be inferred by
                // ordering the real part of an arbitrary complex location.
                return Ok(None);
            }
            let on_ray = self.relational(Compound::GreaterThan, &loc, &self.zero())?;
            if u::is_false(&on_ray) {
                return Ok(Some((self.zero(), noo, tru)));
            }
            let mut fun = self.mul_(vec![
                u::exp(self, &self.neg_(&self.mul_(vec![loc.clone(), s.clone()])))?,
                mz,
            ]);
            if u::has_func(&fun, Func::Sin) || u::has_func(&fun, Func::Cos) {
                let sinc = Target::from_name("sinc").expect("the sinc target");
                fun = self.ratsimp(&self.rewrite(&fun, sinc)?)?;
            }
            let (n, d) = u::numer_denom(self, &fun);
            let n = self.subs(&n, t, &loc)?;
            let d = self.subs(&d, t, &loc)?;
            if d.is_zero() {
                return Ok(None);
            }
            let jacobian = self.func(Func::Abs, &[bv])?;
            let value = self.div_(&self.div_(&n, &d), &jacobian);
            let transform = if u::is_true(&on_ray) {
                value
            } else {
                self.piecewise(vec![(value, on_ray), (self.zero(), tru.clone())], true)
            };
            return Ok(Some((transform, noo, tru)));
        }
        if self.is_expr_kind(&my, std::slice::from_ref(t), ExprKind::Polynomial) == Some(true) {
            let ro = match self.roots_expr(&my, std::slice::from_ref(t), Default::default())? {
                Some(raw) => self.roots_merge(raw),
                None => vec![],
            };
            let degree = crate::risch::poly::poly1(self, &my, t)
                .and_then(|p| self.poly_all_coeffs(&p))?
                .len()
                - 1;
            // Every root must be known and simple, and on or off the ray
            // t >= 0: delta(y(t)) = sum(delta(t - x)/Abs(y'(x))).
            if degree > 0 && ro.len() == degree && ro.iter().all(|(_, m)| *m == 1) {
                let slope = u::diff(self, &my, t)?;
                let (n, d) = u::numer_denom(self, &mz);
                let mut terms = vec![];
                for (x, _) in ro {
                    let im_x = self.func(Func::Im, std::slice::from_ref(&x))?;
                    if ask(&im_x, Fact::Zero) != Some(true) {
                        if ask(&im_x, Fact::Nonzero) == Some(true) {
                            continue;
                        }
                        return Ok(None);
                    }
                    let re_x = self.func(Func::Re, std::slice::from_ref(&x))?;
                    let on_ray = self.relational(Compound::GreaterThan, &re_x, &self.zero())?;
                    if u::is_false(&on_ray) {
                        continue;
                    }
                    let slope_x = self.subs(&slope, t, &x)?;
                    let d_x = self.subs(&d, t, &x)?;
                    if !u::is_true(&on_ray)
                        || ask(&slope_x, Fact::Zero) == Some(true)
                        || ask(&d_x, Fact::Zero) == Some(true)
                    {
                        return Ok(None);
                    }
                    let value = self.div_(&self.subs(&n, t, &x)?, &d_x);
                    if ask(&value, Fact::Finite) == Some(false) {
                        return Ok(None);
                    }
                    let jacobian = self.func(Func::Abs, &[slope_x])?;
                    terms.push(self.div_(
                        &self.mul_(vec![
                            u::exp(self, &self.neg_(&self.mul_(vec![x, s.clone()])))?,
                            value,
                        ]),
                        &jacobian,
                    ));
                }
                return Ok(Some((self.add_(terms), noo, tru)));
            }
        }
        Ok(None)
    }
    fn laplace_rule_diff(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>> {
        let a = u::wild(self, "a", std::slice::from_ref(t))?;
        let n = u::wild(self, "n", std::slice::from_ref(t))?;
        let gw = self.wild_function("g", None);
        let d = self.derivative_(&gw, vec![(t.clone(), n.clone())], false)?;
        let pat = self.mul_(vec![a.clone(), d]);
        let Some(ma1) = mtch(self, f, &pat)? else {
            return Ok(None);
        };
        let nv = g(&ma1, &n);
        if ask(&nv, Fact::Integer) != Some(true) {
            return Ok(None);
        }
        let gf = g(&ma1, &gw);
        if u::args(&gf).iter().filter(|z| u::has(z, t)).count() != 1 {
            return Ok(None);
        }
        let Some(nn) = nv.as_number().and_then(u::num_to_i64) else {
            return Err(crate::Error::Type(
                "'Symbol' object cannot be interpreted as an integer".into(),
            ));
        };
        let mut d = vec![];
        for k in 0..nn.max(0) {
            let y = if k == 0 {
                self.subs(&gf, t, &self.zero())?
            } else {
                let dk = self.derivative_(&gf, vec![(t.clone(), self.int(k))], false)?;
                self.subs(&dk, t, &self.zero())?
            };
            d.push(self.mul_(vec![self.pow_(s, &self.int(nn - k - 1)), y]));
        }
        let (r, pr, cr) = self.laplace_transform_(&gf, t, s, false)?;
        let res = self.mul_(vec![
            g(&ma1, &a),
            self.sub_(&self.mul_(vec![self.pow_(s, &nv), r]), &self.add_(d)),
        ]);
        Ok(Some((res, pr, cr)))
    }
    fn laplace_rule_sdiff(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>> {
        if matches!(f.node(), Node::Mul(_)) {
            let mut pfac = vec![];
            let mut ofac = vec![];
            for fac in u::mul_args(self, f) {
                if self.is_expr_kind(&fac, std::slice::from_ref(t), ExprKind::Polynomial)
                    == Some(true)
                {
                    pfac.push(fac);
                } else {
                    ofac.push(fac);
                }
            }
            if !pfac.is_empty() {
                let pex = self.mul_(pfac);
                let p = crate::risch::poly::poly1(self, &pex, t)?;
                let pc = self.poly_all_coeffs(&p)?;
                let nn = pc.len();
                if nn > 1 {
                    let oex = self.mul_(ofac);
                    let (r_, p_, c_) = self.laplace_transform_(&oex, t, s, false)?;
                    let mut deri = vec![r_.clone()];
                    let d1 = match u::diff(self, &r_, s) {
                        Ok(d) => Some(self.neg_(&d)),
                        Err(crate::Error::InvalidArgument(_)) => None,
                        Err(e) => return Err(e),
                    };
                    let d1_true = d1.as_ref().is_some_and(truthy);
                    if u::has_func(&r_, Func::LaplaceTransform) {
                        for k in 0..nn - 1 {
                            let k1 = (k + 1) as i64;
                            let sign = if k1 % 2 == 0 { 1 } else { -1 };
                            deri.push(self.mul_(vec![
                                self.int(sign),
                                self.derivative_(&r_, vec![(s.clone(), self.int(k1))], false)?,
                            ]));
                        }
                    } else if d1_true {
                        deri.push(d1.clone().unwrap());
                        for _ in 0..nn.saturating_sub(2) {
                            let last = deri.last().unwrap().clone();
                            deri.push(self.neg_(&u::diff(self, &last, s)?));
                        }
                    }
                    if d1_true {
                        let terms = (0..nn)
                            .map(|k| self.mul_(vec![pc[nn - k - 1].clone(), deri[k].clone()]))
                            .collect();
                        return Ok(Some((self.add_(terms), p_, c_)));
                    }
                }
            }
        }
        let n = u::wild(self, "n", std::slice::from_ref(t))?;
        let gw = u::wild(self, "g", &[])?;
        let pat = self.mul_(vec![self.pow_(t, &n), gw.clone()]);
        if let Some(ma1) = mtch(self, f, &pat)? {
            let nv = g(&ma1, &n);
            if ask(&nv, Fact::Integer) == Some(true) && ask(&nv, Fact::Positive) == Some(true) {
                let (r_, p_, c_) = self.laplace_transform_(&g(&ma1, &gw), t, s, false)?;
                let dr = self.derivative_(&r_, vec![(s.clone(), nv.clone())], true)?;
                return Ok(Some((
                    self.mul_(vec![self.pow_(&self.int(-1), &nv), dr]),
                    p_,
                    c_,
                )));
            }
        }
        Ok(None)
    }
    fn laplace_expand(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>> {
        use crate::build::expand::Hints;
        let is_add = |e: &Expr| matches!(e.node(), Node::Add(_));
        let r = self.expand_hints(
            f,
            &Hints {
                deep: false,
                ..Default::default()
            },
        )?;
        if is_add(&r) {
            return self.laplace_transform_(&r, t, s, false).map(Some);
        }
        let r = u::expand_mul(self, f);
        if is_add(&r) {
            return self.laplace_transform_(&r, t, s, false).map(Some);
        }
        let r = self.expand(f)?;
        if is_add(&r) {
            return self.laplace_transform_(&r, t, s, false).map(Some);
        }
        if r != *f {
            return self.laplace_transform_(&r, t, s, false).map(Some);
        }
        let trig = Hints {
            deep: true,
            trig: true,
            basic: false,
            log: false,
            mul: false,
            power_exp: false,
            power_base: false,
            multinomial: false,
            ..Default::default()
        };
        let r = self.expand(&self.expand_hints(f, &trig)?)?;
        if is_add(&r) {
            return self.laplace_transform_(&r, t, s, false).map(Some);
        }
        Ok(None)
    }
}
