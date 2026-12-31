//! The series methods of `floor`, `ceiling`, `frac`, `Mod`, `Piecewise`,
//! `factorial`, `binomial`, `gamma` and `loggamma`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_core::display::text::Excerpt;

use super::leading::Logx;
use super::*;

#[cfg(test)]
#[path = "special/singular_rounding_series_tests.rs"]
mod singular_rounding_series_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticSpecialContextInternal {
    /// Equality on a punctured neighbourhood. A nonzero finite-coefficient
    /// Laurent polynomial has only isolated zeros. An analytic germ with a known
    /// nonzero value or first derivative is likewise not identically zero.
    /// Unknown coefficients and essential singularities prove nothing.
    fn piecewise_punctured_equality(&self, condition: &Expr, x: &Expr, cdir: &Expr)
    -> Option<bool>;
    /// Use a strict margin or an exactly linear comparison on the ray,
    /// not its boundary truth value.
    fn piecewise_punctured_ordering(&self, condition: &Expr, x: &Expr, cdir: &Expr)
    -> Option<bool>;
    /// Select a whole Piecewise branch only when every preceding equality
    /// germ is decided. An unresolved earlier condition cannot be skipped.
    fn piecewise_punctured_branch(&self, e: &Expr, x: &Expr, cdir: &Expr) -> Option<Expr>;
    /// Certify a dominance comparison without globally rewriting ordered
    /// Piecewise series into a different conditional representation.
    fn piecewise_branch_for_dominance(&self, e: &Expr, x: &Expr, cdir: &Expr) -> Option<Expr>;
    /// Whether `condition` holds next to zero, `None` where that is not known.
    fn piecewise_punctured_condition(
        &self,
        condition: &Expr,
        x: &Expr,
        cdir: &Expr,
        ordered: bool,
    ) -> Option<bool>;
    fn piecewise_germ_branch(&self, e: &Expr, x: &Expr, cdir: &Expr, ordered: bool)
    -> Option<Expr>;
    /// `f(x0)` with `x -> 0` replaced (`self.subs(x, 0)`), and the
    /// argument's value there.
    fn round_at0(&self, e: &Expr, arg: &Expr, x: &Expr) -> Result<(Expr, Expr)>;
    /// `floor` and `ceiling` `._eval_as_leading_term`.
    fn round_leading_term(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `floor` and `ceiling` `._eval_nseries`.
    fn round_nseries(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `_eval_as_leading_term` of the classes in this file, or `None`
    /// for other functions.
    fn special_leading_term(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>>;
    /// `polygamma._eval_aseries` at `oo` for a nonnegative integer
    /// order.
    fn polygamma_aseries(
        &self,
        order: &Expr,
        z: &Expr,
        n: &Expr,
        x: &Expr,
        logx: Logx,
    ) -> Result<Expr>;
    /// `_eval_nseries` of the classes in this file, or `None` for other
    /// functions.
    fn special_nseries(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>>;
    /// `self.rewrite(floor)`: every `Mod(a, b)` in it, the arguments
    /// included, as `a - b*floor(a/b)`.
    fn mod_as_floor(&self, e: &Expr) -> Result<Expr>;
    /// `loggamma(z)` near `at <= 0` as `loggamma(z + n) - log(z) - ... -
    /// log(z + n - 1)` with `at + n > 0`. This holds on the whole plane with
    /// the cut of `loggamma` on the negative axis; `log(gamma(z))` differs
    /// from it by multiples of `2*I*pi`. `None` when `at` isn't a real
    /// number, or is positive.
    fn loggamma_shifted(&self, z: &Expr, at: &Expr) -> Result<Option<Expr>>;
    /// `loggamma._eval_aseries` at `oo`: Stirling's series.
    fn loggamma_aseries(&self, z: &Expr, n: &Expr, x: &Expr, logx: Logx) -> Result<Expr>;
}

impl AsymptoticSpecialContextInternal for crate::Context {
    fn piecewise_punctured_equality(
        &self,
        condition: &Expr,
        x: &Expr,
        cdir: &Expr,
    ) -> Option<bool> {
        if super::local_minmax::bound_scope_active()
            && self
                .free_symbols(condition)
                .iter()
                .any(|symbol| symbol != x)
        {
            // A parameter-dependent isolated zero need not have a uniform
            // exclusion radius when a surrounding operation binds it.
            return None;
        }
        if crate::assume::ask(x, crate::assume::Fact::Commutative) != Some(true) {
            return None;
        }
        let unequal = match condition.node() {
            Node::Compound(Compound::Unequality, _) => true,
            Node::Compound(Compound::Equality, _) => false,
            _ => return None,
        };
        let difference = self
            .sub_r(&condition.args()[0], &condition.args()[1])
            .ok()?;
        if crate::assume::ask(&difference, crate::assume::Fact::Commutative) != Some(true) {
            return None;
        }
        // Leading terms approach along the requested ray. Projecting onto a
        // fresh positive real coordinate also proves identities such as
        // im(x)=0 on the real ray without changing the user's symbol facts.
        let direction = if cdir.is_zero() {
            self.one()
        } else {
            cdir.clone()
        };
        if finite(&direction) != Some(true) || zero(&direction) != Some(false) {
            return None;
        }
        let coordinate = self
            .dummy(
                Some("piecewise_germ"),
                &[(crate::assume::Fact::Positive, true)],
                None,
            )
            .ok()?;
        let difference = self
            .subs1(
                &difference,
                x,
                &self.mul_(vec![direction, coordinate.clone()]),
            )
            .ok()?;
        let x = &coordinate;
        // Use the existing sparse parser: neither expanding a huge power nor
        // allocating a dense polynomial is needed for this nonidentity proof.
        let reciprocal = self.pow_(x, &self.int(-1));
        if let Ok(polys) = crate::ext::polys::polys().sparse_dicts(
            self,
            std::slice::from_ref(&difference),
            &[x.clone(), reciprocal],
        ) {
            let mut terms: hashbrown::HashMap<Integer, Expr, crate::hash::MixBuildHasher> =
                Default::default();
            for (m, coefficient) in &polys[0] {
                let power = m[0].sub(&m[1]);
                if let Some(old) = terms.get_mut(&power) {
                    *old = self.py_add(old, coefficient).ok()?;
                } else {
                    terms.insert(power, coefficient.clone());
                }
            }
            // Check the sparse interpretation against the actual expression;
            // raw/unevaluated products must not acquire invented exponents.
            let reconstructed = self.add_(
                terms
                    .iter()
                    .map(|(power, coefficient)| {
                        let exponent = self.number(crate::number::Number::Integer(power.clone()));
                        self.mul_(vec![coefficient.clone(), self.pow_(x, &exponent)])
                    })
                    .collect(),
            );
            if reconstructed == difference
                && terms
                    .values()
                    .all(|c| !self.has_free_expr(c, x) && finite(c) == Some(true))
            {
                if terms.values().any(|c| zero(c) == Some(false)) {
                    return Some(unequal);
                }
                if terms.values().all(|c| zero(c) == Some(true)) {
                    return Some(!unequal);
                }
            }
        }
        let at_zero = self.subs1(&difference, x, &self.zero()).ok()?;
        if finite(&at_zero) != Some(true)
            || self
                .asymptotic_is_meromorphic(&difference, x, &self.zero())
                .ok()?
                != Some(true)
        {
            return None;
        }
        if zero(&at_zero) == Some(false) {
            return Some(unequal);
        }
        let derivative = crate::diff::diff(&difference, x).ok()?;
        let derivative_at_zero = self.subs1(&derivative, x, &self.zero()).ok()?;
        (finite(&derivative_at_zero) == Some(true) && zero(&derivative_at_zero) == Some(false))
            .then_some(unequal)
    }
    fn piecewise_punctured_ordering(
        &self,
        condition: &Expr,
        x: &Expr,
        cdir: &Expr,
    ) -> Option<bool> {
        let less = match condition.node() {
            Node::Compound(Compound::StrictLessThan | Compound::LessThan, _) => true,
            Node::Compound(Compound::StrictGreaterThan | Compound::GreaterThan, _) => false,
            _ => return None,
        };
        if crate::assume::ask(x, crate::assume::Fact::Commutative) != Some(true)
            || (super::local_minmax::bound_scope_active()
                && self
                    .free_symbols(condition)
                    .iter()
                    .any(|symbol| symbol != x))
        {
            return None;
        }
        let direction = if cdir.is_zero() {
            self.one()
        } else {
            cdir.clone()
        };
        if finite(&direction) != Some(true) || zero(&direction) != Some(false) {
            return None;
        }
        let coordinate = self
            .dummy(
                Some("piecewise_order_germ"),
                &[(crate::assume::Fact::Positive, true)],
                None,
            )
            .ok()?;
        let difference = self
            .sub_r(&condition.args()[0], &condition.args()[1])
            .ok()?;
        let on_path = self
            .subs1(
                &difference,
                x,
                &self.mul_(vec![direction, coordinate.clone()]),
            )
            .ok()?;
        if facts(&on_path).extended_real() != Some(true) {
            return None;
        }
        let value = self.subs1(&on_path, &coordinate, &self.zero()).ok()?;
        if finite(&value) != Some(true)
            || self
                .asymptotic_is_meromorphic(&on_path, &coordinate, &self.zero())
                .ok()?
                != Some(true)
        {
            return None;
        }
        if positive(&value) == Some(true) {
            Some(!less)
        } else if negative(&value) == Some(true) {
            Some(less)
        } else if zero(&value) == Some(true) {
            // Recognize an exactly linear comparison on the ray. A zero
            // value by itself says nothing about a strict inequality.
            let slope = self.subs1(&on_path, &coordinate, &self.one()).ok()?;
            if finite(&slope) != Some(true)
                || self.mul_(vec![slope.clone(), coordinate.clone()]) != on_path
            {
                return None;
            }
            if positive(&slope) == Some(true) {
                Some(!less)
            } else if negative(&slope) == Some(true) {
                Some(less)
            } else {
                None
            }
        } else {
            None
        }
    }
    fn piecewise_punctured_condition(
        &self,
        condition: &Expr,
        x: &Expr,
        cdir: &Expr,
        ordered: bool,
    ) -> Option<bool> {
        if let Node::Compound(kind @ (Compound::And | Compound::Or), args) = condition.node() {
            let mut all_known = true;
            for a in args {
                match self.piecewise_punctured_condition(a, x, cdir, ordered) {
                    Some(value) if value == (*kind == Compound::Or) => return Some(value),
                    Some(_) => (),
                    None => all_known = false,
                }
            }
            return all_known.then_some(*kind == Compound::And);
        }
        self.piecewise_punctured_equality(condition, x, cdir)
            .or_else(|| {
                ordered
                    .then(|| self.piecewise_punctured_ordering(condition, x, cdir))
                    .flatten()
            })
    }
    fn piecewise_punctured_branch(&self, e: &Expr, x: &Expr, cdir: &Expr) -> Option<Expr> {
        self.piecewise_germ_branch(e, x, cdir, false)
    }
    fn piecewise_branch_for_dominance(&self, e: &Expr, x: &Expr, cdir: &Expr) -> Option<Expr> {
        self.piecewise_germ_branch(e, x, cdir, true)
    }
    fn piecewise_germ_branch(
        &self,
        e: &Expr,
        x: &Expr,
        cdir: &Expr,
        ordered: bool,
    ) -> Option<Expr> {
        let Node::Func(Func::Piecewise, pairs) = e.node() else {
            return None;
        };
        for pair in pairs {
            let (branch, condition) = (&pair.args()[0], &pair.args()[1]);
            if *condition == self.boolean(true) {
                return Some(branch.clone());
            }
            if *condition == self.boolean(false) {
                continue;
            }
            match self.piecewise_punctured_condition(condition, x, cdir, ordered)? {
                true => return Some(branch.clone()),
                false => continue,
            }
        }
        None
    }
    fn round_at0(&self, e: &Expr, arg: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
        Ok((
            self.subs1(arg, x, &self.zero())?,
            self.subs1(e, x, &self.zero())?,
        ))
    }
    fn round_leading_term(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let (mut arg0, mut r) = self.round_at0(e, arg, x)?;
        // Singular substitution can now stay symbolic (e.g. atan(zoo)).
        // Resolve its directional limit before applying the rounding map.
        if has_illegal(&arg0) || crate::calculus::accumbounds::is_accum(&arg0) {
            let d = if negative(&self.re_(cdir)) == Some(true) {
                "-"
            } else {
                "+"
            };
            arg0 = self.asymptotic_limit(arg, x, &self.zero(), d)?;
            r = self.func_r(f, vec![arg0.clone()])?;
        }
        if finite(&arg0) == Some(true) {
            if arg0 == r {
                let cd = if cdir.is_zero() {
                    self.one()
                } else {
                    cdir.clone()
                };
                let ndir = self.asymptotic_dir(arg, x, &cd)?;
                return if negative(&ndir) == Some(true) {
                    if f == Func::Floor {
                        self.sub_r(&r, &self.one())
                    } else {
                        Ok(r)
                    }
                } else if positive(&ndir) == Some(true) {
                    if f == Func::Floor {
                        Ok(r)
                    } else {
                        self.add_r(vec![r, self.one()])
                    }
                } else {
                    Err(not_impl(format!("Not sure of sign of {ndir}")))
                };
            }
            return Ok(r);
        }
        self.asymptotic_lterm(arg, x, logx, cdir)
    }
    fn round_nseries(
        &self,
        e: &Expr,
        f: Func,
        arg: &Expr,
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let (mut arg0, mut r) = self.round_at0(e, arg, x)?;
        // A held atan(zoo) represents the directionless value that the
        // adopted inverse-function correction no longer turns into an
        // AccumBounds. Resolve its original direction before rounding.
        // Held arithmetic such as zoo*m or k**(zoo/r) is not this case:
        // those substitutions must retain their 1.14 series coefficients.
        let held_atan = post_order(std::slice::from_ref(&arg0)).iter().any(|node| {
            matches!(node.node(), Node::Func(Func::Atan, args)
                if matches!(args[0].node(), Node::Special(Special::ComplexInfinity)))
        });
        if matches!(arg0.node(), Node::Special(Special::NaN)) || held_atan {
            let d = if negative(&self.re_(cdir)) == Some(true) {
                "-"
            } else {
                "+"
            };
            arg0 = self.asymptotic_limit(arg, x, &self.zero(), d)?;
            r = self.func_r(f, vec![arg0.clone()])?;
        }
        if infinite(&arg0) == Some(true) {
            let s = self.asymptotic_eval_nseries(arg, x, n, logx, cdir)?;
            let o = if self.py_le(n, &self.zero())? {
                self.asymptotic_order(&self.one(), Some(&[(x.clone(), self.zero())]))?
            } else if f == Func::Floor {
                self.accum_bounds(&self.int(-1), &self.zero())?
            } else {
                self.accum_bounds(&self.zero(), &self.one())?
            };
            return self.py_add(&s, &o);
        }
        if arg0 == r {
            let cd = if cdir.is_zero() {
                self.one()
            } else {
                cdir.clone()
            };
            let ndir = self.asymptotic_dir(arg, x, &cd)?;
            return if negative(&ndir) == Some(true) {
                if f == Func::Floor {
                    self.sub_r(&r, &self.one())
                } else {
                    Ok(r)
                }
            } else if positive(&ndir) == Some(true) {
                if f == Func::Floor {
                    Ok(r)
                } else {
                    self.add_r(vec![r, self.one()])
                }
            } else {
                Err(not_impl(format!("Not sure of sign of {ndir}")))
            };
        }
        Ok(r)
    }
    fn special_leading_term(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>> {
        use Func::*;
        Ok(Some(match f {
            Floor | Ceiling => self.round_leading_term(e, f, &args[0], x, logx, cdir)?,
            Frac => {
                let arg = &args[0];
                let (arg0, r) = self.round_at0(e, arg, x)?;
                if finite(&arg0) == Some(true) {
                    if zero(&r) == Some(true) {
                        let ndir = self.asymptotic_dir(arg, x, cdir)?;
                        if negative(&ndir) == Some(true) {
                            return Ok(Some(self.one()));
                        }
                        return Ok(Some(self.asymptotic_lterm(
                            &self.sub_r(arg, &arg0)?,
                            x,
                            logx,
                            cdir,
                        )?));
                    }
                    return Ok(Some(r));
                }
                if matches!(
                    arg0.node(),
                    Node::Special(
                        Special::ComplexInfinity | Special::Infinity | Special::NegativeInfinity
                    )
                ) {
                    return Ok(Some(self.accum_bounds(&self.zero(), &self.one())?));
                }
                // A failed finiteness test is not a justification for
                // replacing frac(arg) by arg: even at a regular finite
                // specialization that loses the entire integer part.
                return Err(not_impl(format!(
                    "Cannot determine fractional-part germ of {arg}"
                )));
            }
            Mod => {
                let r = self.mod_as_floor(e)?;
                self.asymptotic_eval_as_leading_term(&r, x, logx, cdir)?
            }
            Piecewise => {
                if args
                    .iter()
                    .all(|pair| !self.has_free_expr(&pair.args()[1], x))
                {
                    let branches = args
                        .iter()
                        .map(|pair| {
                            Ok((
                                self.asymptotic_lterm(&pair.args()[0], x, logx, cdir)?,
                                pair.args()[1].clone(),
                            ))
                        })
                        .collect::<Result<Vec<_>>>()?;
                    return Ok(Some(self.piecewise(branches, true)));
                }
                for pair in args {
                    let (pe, c) = (&pair.args()[0], &pair.args()[1]);
                    let t = self.boolean(true);
                    let select = if matches!(
                        c.node(),
                        Node::Compound(Compound::Equality | Compound::Unequality, _)
                    ) {
                        // Substitution at the centre can reverse an isolated
                        // equality, or discard an unknown parameter branch.
                        // If no germ is certified, do not choose the default.
                        self.piecewise_punctured_equality(c, x, cdir)
                            .ok_or_else(|| {
                                not_impl(format!(
                                    "Cannot determine a punctured neighbourhood for {c}"
                                ))
                            })?
                    } else {
                        let at_center = self.subs1(c, x, &self.zero())?;
                        if *c == t || at_center == t {
                            true
                        } else if at_center == self.boolean(false)
                            || !matches!(at_center.node(), Node::Compound(kind, _) if kind.is_boolean())
                        {
                            // Scalar/Boolean-symbol conditions are not numeric
                            // relational predicates. Preserve their existing
                            // downstream interpretation and diagnostic path.
                            false
                        } else {
                            // An undecided earlier condition is not False.
                            // A common leading term needs no branch choice,
                            // but its fixed-parameter proof must not be used
                            // across a binder's potentially nonuniform limit.
                            let common_proof_safe = !super::local_minmax::bound_scope_active()
                                && args.iter().all(|candidate| {
                                    crate::traverse::post_order(std::slice::from_ref(
                                        &candidate.args()[0],
                                    ))
                                    .into_iter()
                                    .all(|node| {
                                        !matches!(node.node(), Node::Func(Func::Piecewise, _))
                                    })
                                });
                            if common_proof_safe {
                                let common =
                                    self.asymptotic_lterm(&args[0].args()[0], x, logx, cdir)?;
                                let mut identical = true;
                                for candidate in &args[1..] {
                                    if self.asymptotic_lterm(&candidate.args()[0], x, logx, cdir)?
                                        != common
                                    {
                                        identical = false;
                                        break;
                                    }
                                }
                                if identical {
                                    return Ok(Some(common));
                                }
                            }
                            return Err(not_impl(format!(
                                "Cannot select an ordered Piecewise branch for {c}"
                            )));
                        }
                    };
                    if select {
                        return Ok(Some(self.asymptotic_lterm(pe, x, logx, cdir)?));
                    }
                }
                return Err(not_impl(format!("as_leading_term({}, {x})", Excerpt(e))));
            }
            Factorial => {
                let a = self.asymptotic_lt0(&args[0], x)?;
                let a0 = self.subs1(&a, x, &self.zero())?;
                if zero(&a0) == Some(true) {
                    self.one()
                } else if infinite(&a0) != Some(true) {
                    self.func_r(Factorial, vec![a])?
                } else {
                    return Err(pole(format!("Cannot expand {} around 0", Excerpt(e))));
                }
            }
            Binomial => {
                // self.rewrite(gamma) is deep: its parameters (e.g. beta)
                // must be rewritten before the binomial's own gamma rule.
                let r = self.rewrite(e, crate::rewrite::Target::Gamma { piecewise: true })?;
                self.asymptotic_eval_as_leading_term(&r, x, logx, cdir)?
            }
            Gamma => {
                let arg = &args[0];
                let x0 = self.subs1(arg, x, &self.zero())?;
                if facts(&x0).integer() == Some(true) && facts(&x0).nonpositive() == Some(true) {
                    let n = self.neg_(&x0);
                    let res = self.div_r(
                        &self.pow_r(&self.int(-1), &n)?,
                        &self.func_r(Gamma, vec![self.add_r(vec![n.clone(), self.one()])?])?,
                    )?;
                    let lt = self.asymptotic_lt0(&self.add_r(vec![arg.clone(), n])?, x)?;
                    self.div_r(&res, &lt)?
                } else if infinite(&x0) != Some(true) {
                    self.func_r(Gamma, vec![x0])?
                } else {
                    return Err(pole(""));
                }
            }
            Polygamma => {
                let nn = self.asymptotic_lt0(&args[0], x)?;
                let z = self.asymptotic_lt0(&args[1], x)?;
                let o = self.asymptotic_order_x(&z, x)?;
                if nn.is_zero()
                    && self.asymptotic_order_contains(&o, &self.div_r(&self.one(), x)?)?
                        == Some(true)
                {
                    let lx = match logx {
                        Some(l) => l.clone(),
                        None => self.log_(x)?,
                    };
                    let g = self.asymptotic_getn(&o)?.ok_or_else(|| not_impl("getn"))?;
                    self.mul_r(vec![g, lx])?
                } else {
                    self.func_r(Polygamma, vec![nn, z])?
                }
            }
            _ => return Ok(None),
        }))
    }
    fn polygamma_aseries(
        &self,
        order: &Expr,
        z: &Expr,
        n: &Expr,
        x: &Expr,
        logx: Logx,
    ) -> Result<Expr> {
        let nn = self.to_int(n)?;
        let half_up = |n: i64| (n + 1).div_euclid(2);
        let bern = |k: i64| {
            self.number(Number::from_big_rational(super::elementary::bernoulli_pub(
                k as usize,
            )))
        };
        if order.is_zero() {
            let mut r = self.sub_r(
                &self.log_(z)?,
                &self.div_r(&self.one(), &self.mul_r(vec![self.int(2), z.clone()])?)?,
            )?;
            let o = if nn < 2 {
                self.asymptotic_order_x(&self.div_r(&self.one(), z)?, x)?
            } else {
                let m = half_up(nn);
                let mut l = vec![];
                for k in 1..m {
                    let den =
                        self.mul_r(vec![self.int_(2 * k), self.pow_r(z, &self.int_(2 * k))?])?;
                    l.push(self.div_r(&bern(2 * k), &den)?);
                }
                r = self.sub_r(&r, &self.add_r(l)?)?;
                self.asymptotic_order_x(&self.div_r(&self.one(), &self.pow_r(z, n)?)?, x)?
            };
            return self.add_r(vec![
                self.asymptotic_eval_nseries(&r, x, n, logx, &self.zero())?,
                o,
            ]);
        }
        let big_n = order;
        let mut fac = self.func_r(Func::Gamma, vec![big_n.clone()])?;
        let mut e0 = self.add_r(vec![
            fac.clone(),
            self.div_r(
                &self.mul_r(vec![big_n.clone(), fac.clone()])?,
                &self.mul_r(vec![self.int(2), z.clone()])?,
            )?,
        ])?;
        let m = half_up(nn);
        for k in 1..m {
            let num = self.mul_r(vec![
                fac.clone(),
                self.add_r(vec![self.int_(2 * k - 1), big_n.clone()])?,
                self.add_r(vec![self.int_(2 * k - 2), big_n.clone()])?,
            ])?;
            fac = self.div_r(&num, &self.int_(2 * k * (2 * k - 1)))?;
            let t = self.div_r(
                &self.mul_r(vec![bern(2 * k), fac.clone()])?,
                &self.pow_r(z, &self.int_(2 * k))?,
            )?;
            e0 = self.add_r(vec![e0, t])?;
        }
        let o = match nn {
            0 => self.asymptotic_order_x(&self.div_r(&self.one(), z)?, x)?,
            1 => self
                .asymptotic_order_x(&self.div_r(&self.one(), &self.pow_r(z, &self.int(2))?)?, x)?,
            _ => self.asymptotic_order_x(
                &self.div_r(&self.one(), &self.pow_r(z, &self.int_(2 * m))?)?,
                x,
            )?,
        };
        let r = self.add_r(vec![
            self.asymptotic_eval_nseries(&e0, z, n, logx, &self.zero())?,
            o,
        ])?;
        let mz = self.pow_r(&self.div_r(&self.int(-1), z)?, big_n)?;
        let t = self.mul_r(vec![self.int(-1), mz, r])?;
        self.asymptotic_eval_nseries(&t, x, n, logx, &self.zero())
    }
    fn special_nseries(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>> {
        use Func::*;
        Ok(Some(match f {
            Floor | Ceiling => self.round_nseries(e, f, &args[0], x, n, logx, cdir)?,
            Frac => {
                let arg = &args[0];
                let (arg0, r) = self.round_at0(e, arg, x)?;
                if infinite(&arg0) == Some(true) {
                    if self.py_le(n, &self.zero())? {
                        return Ok(Some(self.asymptotic_order(
                            &self.one(),
                            Some(&[(x.clone(), self.zero())]),
                        )?));
                    }
                    let o = self
                        .asymptotic_order(&self.pow_r(x, n)?, Some(&[(x.clone(), self.zero())]))?;
                    let ab = self.accum_bounds(&self.zero(), &self.one())?;
                    return Ok(Some(self.py_add(&ab, &o)?));
                }
                let mut res =
                    self.asymptotic_eval_nseries(&self.sub_r(arg, &arg0)?, x, n, logx, cdir)?;
                if zero(&r) == Some(true) {
                    let ndir = self.asymptotic_dir(arg, x, cdir)?;
                    let add = if negative(&ndir) == Some(true) {
                        self.one()
                    } else {
                        self.zero()
                    };
                    res = self.add_r(vec![res, add])?;
                } else {
                    res = self.add_r(vec![res, r])?;
                }
                res
            }
            Mod => {
                if !self.has_free_expr(&args[0], x) {
                    let factors = match args[1].node() {
                        Node::Mul(v) => v.as_ref(),
                        _ => std::slice::from_ref(&args[1]),
                    };
                    for factor in factors {
                        if let Node::Func(Piecewise, branches) = factor.node() {
                            for branch in branches {
                                let [value, condition] = branch.args() else {
                                    continue;
                                };
                                if !crate::set_node::is_true(condition)
                                    && !self.has_free_expr(condition, x)
                                    && self.has_free_expr(value, x)
                                    && self.subs1(value, x, &self.zero())?.is_zero()
                                {
                                    // The active divisor can shrink to zero. Taking
                                    // floor at the center then loses its oscillation.
                                    return Err(not_impl(
                                        "Cannot determine modulo germ with a conditional vanishing divisor",
                                    ));
                                }
                            }
                        }
                    }
                }
                if matches!(args[0].node(), Node::Func(Sinc, _))
                    && self.has_free_expr(&args[0], x)
                    && !self.has_free_expr(&args[1], x)
                    && !self.free_symbols(&args[1]).is_empty()
                {
                    let center = self.subs1(&args[0], x, &self.zero())?;
                    let quotient = self.div_r(&center, &args[1])?;
                    if facts(&quotient).integer().is_none() {
                        // Evaluating floor at the center discards the
                        // one-sided jump on integer parameter fibers.
                        return Err(not_impl(
                            "Cannot determine modulo germ at a symbolic rounding boundary",
                        ));
                    }
                }
                let r = self.mod_as_floor(e)?;
                self.asymptotic_eval_nseries(&r, x, n, logx, cdir)?
            }
            Piecewise => {
                let mut pairs = vec![];
                for pair in args {
                    let (pe, c) = (&pair.args()[0], &pair.args()[1]);
                    // Piecewise calls each branch's _eval_nseries without
                    // cdir; inherited Expr methods require that argument.
                    pairs.push((self.eval_nseries_omitted_cdir(pe, x, n, logx)?, c.clone()));
                }
                self.piecewise_new(pairs, true)?
            }
            Gamma => {
                let arg = &args[0];
                let x0 = self.asymptotic_limit(arg, x, &self.zero(), "+")?;
                if !(is_integer_lit(&x0) && self.py_le(&x0, &self.zero())?) {
                    return Ok(Some(self.asymptotic_function_eval_nseries(e, x, n, logx)?));
                }
                let t = self.sub_r(arg, &x0)?;
                let num = self.func_r(Gamma, vec![self.add_r(vec![t, self.one()])?])?;
                let den = self.func_r(
                    RisingFactorial,
                    vec![arg.clone(), self.add_r(vec![self.neg_(&x0), self.one()])?],
                )?;
                self.asymptotic_eval_nseries(&self.div_r(&num, &den)?, x, n, logx, &self.zero())?
            }
            LogGamma => {
                let arg = &args[0];
                let x0 = self.asymptotic_limit(arg, x, &self.zero(), "+")?;
                if let Some(f) = self.loggamma_shifted(arg, &x0)? {
                    return Ok(Some(self.asymptotic_eval_nseries(
                        &f,
                        x,
                        n,
                        logx,
                        &self.zero(),
                    )?));
                }
                self.asymptotic_function_eval_nseries(e, x, n, logx)?
            }
            _ => return Ok(None),
        }))
    }
    fn mod_as_floor(&self, e: &Expr) -> Result<Expr> {
        self.rewrite(e, crate::rewrite::Target::Floor)
    }
    fn loggamma_shifted(&self, z: &Expr, at: &Expr) -> Result<Option<Expr>> {
        if facts(at).real() != Some(true) || facts(at).nonpositive() != Some(true) {
            return Ok(None);
        }
        let floor = self.func_r(Func::Floor, vec![at.clone()])?;
        let Some(steps) = floor.as_number().and_then(|n| n.as_integer()?.to_i64()) else {
            return Ok(None);
        };
        let steps = 1 - steps;
        if steps > 200 {
            return Err(not_impl("loggamma far along its branch cut"));
        }
        let mut terms = vec![self.func_r(
            Func::LogGamma,
            vec![self.add_r(vec![z.clone(), self.int(steps)])?],
        )?];
        for k in 0..steps {
            terms.push(self.neg_(&self.log_(&self.add_r(vec![z.clone(), self.int(k)])?)?));
        }
        Ok(Some(self.add_r(terms)?))
    }
    fn loggamma_aseries(&self, z: &Expr, n: &Expr, x: &Expr, logx: Logx) -> Result<Expr> {
        let half = self.rat(Integer::ONE, Integer::Small(2));
        let pi = self.special(Special::Pi);
        let mut r = self.mul_r(vec![self.log_(z)?, self.sub_r(z, &half)?])?;
        r = self.sub_r(&r, z)?;
        r = self.add_r(vec![
            r,
            self.div_r(
                &self.log_(&self.mul_r(vec![self.int(2), pi])?)?,
                &self.int(2),
            )?,
        ])?;
        let nn = self.to_int(n)?;
        let mut l = vec![];
        for k in 1..nn {
            let b = self.number(Number::from_big_rational(super::elementary::bernoulli_pub(
                (2 * k) as usize,
            )));
            let den = self.mul_r(vec![
                self.int_(2 * k),
                self.int_(2 * k - 1),
                self.pow_r(z, &self.int_(2 * k - 1))?,
            ])?;
            l.push(self.div_r(&b, &den)?);
        }
        let o = if nn == 0 {
            self.asymptotic_order_x(&self.one(), x)?
        } else {
            self.asymptotic_order_x(&self.div_r(&self.one(), &self.pow_r(z, n)?)?, x)?
        };
        let s = self.add_r(vec![r, self.add_r(l)?])?;
        self.add_r(vec![
            self.asymptotic_eval_nseries(&s, x, n, logx, &self.zero())?,
            o,
        ])
    }
}
