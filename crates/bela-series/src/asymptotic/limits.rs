//! `limit` and `Limit` (`sympy/series/limits.py`).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::Fact;
use crate::per_node::PerNode;
use bela_polytools::options::{PolyOpts, domain_from_name};
use bela_polytools::prelude::OptionsConstructContextInternal as _;

use super::branch_cuts;
use super::order::{order_expr, order_vp};
use super::*;

mod geometric_modulus;
mod rounding_germ;
mod transcendental_germs;

/// Another variable for a limit that is taken as one at `oo`, if `z` can't get
/// there. For a negative `z`, `z -> -z` at `-oo` would give an expression in
/// a variable that tends to `oo` and counts as negative.
pub(super) fn variable_to_infinity(c: &Context, z: &Expr) -> Result<Option<Expr>> {
    if facts(z).extended_nonpositive() != Some(true) {
        return Ok(None);
    }
    Ok(Some(c.dummy(Some("x"), &[], None)?))
}

/// `int(n)` for a number (truncating toward zero).
fn int_trunc(n: &Number) -> i64 {
    match n {
        Number::Integer(i) => i.to_i64().unwrap_or(0),
        _ => n.truncated().ok().and_then(|i| i.to_i64()).unwrap_or(0),
    }
}

/// A zero or infinite argument with varying order must not be handled by
/// substituting independent limits, or by a fixed-order Bessel expansion.
/// `None` lets the ordinary engine handle a regular point or bounded order
/// at infinity; an inner `None` leaves an unresolved joint limit intact.
fn joint_bessel_limit(
    c: &Context,
    node: &Expr,
    x: &Expr,
    end: &Expr,
    dir: &str,
) -> Result<Option<Option<Expr>>> {
    let Node::Func(f, args) = node.node() else {
        return Ok(None);
    };
    if !f.is_bessel() || !has(&args[0], x) || !has(&args[1], x) {
        return Ok(None);
    }
    let undecided = Ok(Some(None));
    let (Ok(order), Ok(argument)) = (
        c.asymptotic_limit(&args[0], x, end, dir),
        c.asymptotic_limit(&args[1], x, end, dir),
    ) else {
        return undecided;
    };
    if finite(&order) == Some(true)
        && (facts(&argument).zero() == Some(false) && finite(&argument) == Some(true)
            || argument == c.oo())
    {
        return Ok(None);
    }
    if order != c.oo() || argument != c.oo() {
        return undecided;
    }
    let t = c.new_dummy(None, &[(Fact::Positive, true)]);
    let near = if end == &c.oo() {
        t
    } else if end == &c.neg_oo() {
        c.neg_(&t)
    } else if dir == "+" {
        c.add_r(vec![end.clone(), t])?
    } else {
        c.sub_r(end, &t)?
    };
    for a in args.iter() {
        if facts(&c.subs1(a, x, &near)?).extended_real() != Some(true) {
            return undecided;
        }
    }
    let ratio = c.div_r(&args[0], &args[1])?;
    let Ok(ratio) = c.asymptotic_limit(&ratio, x, end, dir) else {
        return undecided;
    };
    let value = if c.is_gt(&ratio, &c.ratq(7, 4)) == Some(true) {
        // Eventually ν/u ≥ 7/4. On [1, 11/10], cosh(t) < 7/4, so
        // exp(-u*cosh(t))*cosh(ν*t) grows exponentially. For I, the
        // defining series bounds it by (u/2)^ν exp(u²/(4(ν+1)))/Γ(ν+1),
        // which decays by Stirling. The same bound dominates |J_ν|.
        match f {
            Func::Besselk => Some(c.oo()),
            Func::Besseli | Func::Besselj | Func::Jn => Some(c.zero()),
            _ => None,
        }
    } else if c.is_lt(&ratio, &c.ratq(5, 4)) == Some(true) {
        // Eventually 0 < ν/u ≤ 5/4. The first term (u/2)^ν/Γ(ν+1)
        // diverges; completing the square bounds K by
        // sqrt(2*pi/u)*exp(-u + ν²/(2*u)), which tends to zero.
        match f {
            Func::Besselk => Some(c.zero()),
            Func::Besseli => Some(c.oo()),
            _ => None,
        }
    } else {
        None
    };
    Ok(Some(value))
}

/// Preserve a Gaussian tail as one factor when an exponential might
/// balance its decay. Expanding `erf(u) - 1` first loses its small part.
fn gaussian_tail_product(c: &Context, e: &Expr) -> Result<Option<Expr>> {
    let Node::Mul(factors) = e.node() else {
        return Ok(None);
    };
    if !factors.iter().any(|f| {
        matches!(f.node(), Node::Func(Func::Exp, _))
            || matches!(f.node(), Node::Pow([base, _]) if is_special(base, Special::E))
    }) {
        return Ok(None);
    }
    for (index, factor) in factors.iter().enumerate() {
        let Node::Add(terms) = factor.node() else {
            continue;
        };
        let [a, b] = terms.as_ref() else { continue };
        let (constant, term) = if a.as_number().is_some() {
            (a, b)
        } else {
            (b, a)
        };
        let (erf, negate) = if constant == &c.int(-1) {
            (term.clone(), true)
        } else if constant.is_one() {
            (c.neg_(term), false)
        } else {
            continue;
        };
        if let Node::Func(Func::Erf, args) = erf.node() {
            let tail = c.func_r(Func::Erfc, vec![args[0].clone()])?;
            let mut product = factors.to_vec();
            product[index] = if negate { c.neg_(&tail) } else { tail };
            return c.mul_r(product).map(Some);
        }
    }
    Ok(None)
}

/// Recognize the unit-circle identity before separately taking limits of
/// oscillatory terms. Restrict the argument to a Laurent polynomial: it
/// is defined off zero, unlike e.g. a function undefined on an interval.
fn unit_circle_laurent(e: &Expr, z: &Expr) -> bool {
    if !matches!(z.node(), Node::Symbol(_)) || !matches!(e.node(), Node::Add(_)) {
        return false;
    }
    let [a, b] = e.args() else { return false };
    fn squared_trig(e: &Expr) -> Option<(Func, &Expr)> {
        let Node::Pow([base, exp]) = e.node() else {
            return None;
        };
        if !matches!(exp.as_number(), Some(Number::Integer(i)) if i.to_i64() == Some(2)) {
            return None;
        }
        match base.node() {
            Node::Func(f @ (Func::Sin | Func::Cos), args) if args.len() == 1 => {
                Some((*f, &args[0]))
            }
            _ => None,
        }
    }
    fn laurent(e: &Expr, z: &Expr, budget: usize) -> bool {
        if budget == 0 {
            return false;
        }
        if e == z {
            return true;
        }
        match e.node() {
            Node::Add(_) | Node::Mul(_) => e.args().iter().all(|a| laurent(a, z, budget - 1)),
            Node::Pow([base, exponent]) => {
                base == z && matches!(exponent.as_number(), Some(Number::Integer(_)))
            }
            _ => e.as_number().is_some_and(|n| n.is_exact()),
        }
    }
    match (squared_trig(a), squared_trig(b)) {
        (Some((f, u)), Some((g, v))) => f != g && u == v && laurent(u, z, 12),
        _ => false,
    }
}

/// A divisor of the form floor(z) + k or ceiling(z) + k may be zero
/// on a whole punctured one-sided neighborhood, not just at the center.
fn zero_step_divisor(c: &Context, e: &Expr, z: &Expr, at: &Expr, dir: &str) -> Result<bool> {
    let Some(n) = at.as_number().filter(|n| n.is_exact()) else {
        return Ok(false);
    };
    if !matches!(z.node(), Node::Symbol(_))
        || !(has_func(e, Func::Floor) || has_func(e, Func::Ceiling))
        || !matches!(dir, "+" | "-" | "+-")
    {
        return Ok(false);
    }
    let floor = c.func_r(Func::Floor, vec![at.clone()])?;
    let ceil = c.func_r(Func::Ceiling, vec![at.clone()])?;
    let jump = matches!(n, Number::Integer(_));
    let floor_left = if jump {
        c.sub_r(&floor, &c.one())?
    } else {
        floor.clone()
    };
    let ceil_right = if jump {
        c.add_r(vec![ceil.clone(), c.one()])?
    } else {
        ceil.clone()
    };
    let rounded = |term: &Expr| match term.node() {
        Node::Func(f @ (Func::Floor | Func::Ceiling), args) if matches!(&**args, [arg] if arg == z) => {
            Some(*f)
        }
        _ => None,
    };
    Ok(crate::traverse::any_post_order(
        std::slice::from_ref(e),
        |node| {
            let Node::Pow([divisor, exponent]) = node.node() else {
                return false;
            };
            if !matches!(exponent.as_number(), Some(Number::Integer(i)) if i.is_negative()) {
                return false;
            }
            let constant = |term: &Expr| term.as_number().is_some_and(|n| n.is_exact());
            let (round, offset) = match divisor.args() {
                [a, b] if is_add(divisor) && constant(b) => (rounded(a), b.clone()),
                [a, b] if is_add(divisor) && constant(a) => (rounded(b), a.clone()),
                _ => (rounded(divisor), c.zero()),
            };
            let (left, right) = match round {
                Some(Func::Floor) => (&floor_left, &floor),
                Some(Func::Ceiling) => (&ceil, &ceil_right),
                _ => return false,
            };
            let vanishes = |step: &Expr| step.as_number().is_some() && c.neg_(step) == offset;
            (dir != "+" && vanishes(left)) || (dir != "-" && vanishes(right))
        },
    ))
}

/// Rewrite the phase on a rational polynomial germ. The constant real
/// coefficient determines the half-plane. On the negative half-plane the
/// first nonzero imaginary coefficient distinguishes the two cut banks.
fn polynomial_phase_germ(
    c: &Context,
    value: &Expr,
    z: &Expr,
    z0: &Expr,
    dir: &str,
) -> Result<Option<(Expr, bool)>> {
    if !matches!(dir, "+" | "-")
        || z0.as_number().is_none_or(|n| !n.is_exact())
        || !has_special(value, Special::ImaginaryUnit)
    {
        return Ok(None);
    }
    let t = c.dummy(None, &[(Fact::Positive, true)], None)?;
    let near = if dir == "+" {
        c.add_r(vec![z0.clone(), t.clone()])?
    } else {
        c.sub_r(z0, &t)?
    };
    let value = c.subs1(value, z, &near)?;
    let (re, im) = (c.re_(&value), c.im_(&value));
    let opts = PolyOpts {
        domain: Some(domain_from_name(c, "QQ")?),
        ..PolyOpts::with_gens(std::slice::from_ref(&t))
    };
    let polynomial = |e| match c.poly_from_expr_opts(e, &opts) {
        Ok(p) => Ok(p.ok()),
        Err(err) if crate::recursion::is_recursion_error(&err) => Err(err),
        Err(_) => Ok(None),
    };
    let (Some(r), Some(i)) = (polynomial(&re)?, polynomial(&im)?) else {
        return Ok(None);
    };
    let real = r.rep.leaf();
    let Some(center) = real.last().filter(|v| !v.is_zero()) else {
        return Ok(None);
    };
    let principal = c.func_r(Func::Atan, vec![c.div_r(&im, &re)?])?;
    let left_half = r.dom.is_negative(center);
    let lower_bank = left_half
        && i.rep
            .leaf()
            .iter()
            .rev()
            .find(|n| !n.is_zero())
            .is_some_and(|n| i.dom.is_negative(n));
    let phase = if left_half {
        let bank = if lower_bank { c.neg_(&c.pi()) } else { c.pi() };
        c.add_r(vec![bank, principal])?
    } else {
        principal
    };
    // Substitute back rather than replacing the phase by its limit: the
    // varying part matters if this Arg is nested inside a quotient or sum.
    let delta = if dir == "+" {
        c.sub_r(z, z0)?
    } else {
        c.sub_r(z0, z)?
    };
    Ok(Some((c.subs1(&phase, &t, &delta)?, lower_bank)))
}

/// Whether a hypergeometric `e` with the parameter lists and argument `at`
/// is continuous there, so that its limit is its value: `pFq` with `p <= q`
/// is entire in its argument and upper parameters, and analytic in a lower
/// parameter away from 0, -1, -2, ... Other functions are not judged here.
fn continuous_in_parameters(c: &Context, e: &Expr, at: &[Expr]) -> bool {
    let regular_lower = |lower: &Expr| {
        lower
            .args()
            .iter()
            .all(|b| positive(b) == Some(true) || facts(b).integer() == Some(false))
    };
    match (e.node(), at) {
        (Node::Func(Func::Meijerg, _), _) => false,
        // At the branch point 1 the function is continuous when the lower
        // parameters exceed the upper ones.
        (Node::Func(Func::Hyper, given), [upper, lower, z])
            if upper.args().len() == lower.args().len() + 1
                && z.is_one()
                && given[0] == *upper
                && given[1] == *lower =>
        {
            let excess = c.sub_(
                &c.add_(lower.args().to_vec()),
                &c.add_(upper.args().to_vec()),
            );
            regular_lower(lower) && positive(&excess) == Some(true)
        }
        (Node::Func(Func::Hyper, _), [upper, lower, _]) => {
            let mut parameters = upper.args().iter().chain(lower.args());
            parameters.all(|p| infinite(p) != Some(true))
                && upper.args().len() <= lower.args().len()
                && regular_lower(lower)
        }
        _ => true,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticLimitsContext {
    /// `limit(e, z, z0, dir)`: `Limit(e, z, z0, dir).doit(deep=False)`.
    fn asymptotic_limit(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr>;
    /// `Limit.doit(deep=deep)`.
    fn asymptotic_limit_doit(&self, l: &Expr, deep: bool) -> Result<Expr>;
    /// The existing power-limit heuristic for a checked public receiver.
    fn asymptotic_limit_pow_heuristics(
        &self,
        e: &Expr,
        z: &Expr,
        z0: &Expr,
        dir: &str,
    ) -> Result<Option<Expr>>;
    /// `heuristics(e, z, z0, dir)`.
    fn asymptotic_heuristics(
        &self,
        e: &Expr,
        z: &Expr,
        z0: &Expr,
        dir: &str,
    ) -> Result<Option<Expr>>;
}

impl AsymptoticLimitsContext for crate::Context {
    fn asymptotic_limit(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr> {
        let l = self.limit_node(e, z, z0, dir)?;
        self.asymptotic_limit_doit(&l, false)
    }
    fn asymptotic_limit_doit(&self, l: &Expr, deep: bool) -> Result<Expr> {
        bela_core::interrupt::check()?;
        let inner = super::is_nested();
        let a = l.args();
        if !inner && let Some(e) = super::hidden_zeros::centered(self, &a[0], &a[1], &a[2])? {
            let dir = match a[3].node() {
                Node::Symbol(s) => s.name(),
                _ => "+",
            };
            let value = self.asymptotic_limit(&e, &a[1], &self.zero(), dir)?;
            let open = |n: &Expr| is_limit(n);
            if !crate::traverse::any_post_order(std::slice::from_ref(&value), open) {
                return Ok(value);
            }
            return Ok(l.clone());
        }
        self.limit_doit_known(l, deep)
            .or_else(|error| parameter_signs::by_cases(self, l, deep, inner, error))
    }
    fn asymptotic_limit_pow_heuristics(
        &self,
        e: &Expr,
        z: &Expr,
        z0: &Expr,
        dir: &str,
    ) -> Result<Option<Expr>> {
        self.check(e)?;
        self.check(z)?;
        self.check(z0)?;
        self.pow_heuristics(e, z, z0, dir)
    }
    fn asymptotic_heuristics(
        &self,
        e: &Expr,
        z: &Expr,
        z0: &Expr,
        dir: &str,
    ) -> Result<Option<Expr>> {
        if *z0 == self.oo() {
            let rv = self.asymptotic_limit(
                &self.subs1(e, z, &self.div_r(&self.one(), z)?)?,
                z,
                &self.zero(),
                "+",
            )?;
            if is_limit(&rv) {
                return Ok(None);
            }
            return Ok(Some(rv));
        }
        let applicable = match e.node() {
            Node::Mul(_) | Node::Add(_) | Node::Pow(_) => true,
            Node::Func(..) => true,
            Node::Apply(h, _) => !h.is_undefined(),
            _ => false,
        };
        if !applicable {
            return Ok(None);
        }
        let mut r = vec![];
        for a in sympy_args(e) {
            let l = self.series_arg_limit(&a, z, z0, dir)?;
            // An unevaluated value at an infinite point, as `polylog(2, -oo)`.
            let unknown_at_infinity = finite(&l).is_none()
                && [
                    Special::Infinity,
                    Special::NegativeInfinity,
                    Special::ComplexInfinity,
                ]
                .iter()
                .any(|s| has_special(&l, *s));
            if unknown_at_infinity {
                if is_add(e) {
                    let mut m = self.factor_terms(e, false, false, true);
                    if !is_mul(&m) {
                        m = self.together_(&m);
                    }
                    if !is_mul(&m) {
                        m = self.factor(e, &[])?;
                    }
                    if is_mul(&m) {
                        return self.asymptotic_heuristics(&m, z, z0, dir);
                    }
                    return Ok(None);
                }
                return Ok(None);
            } else if is_limit(&l) || is_nan(&l) {
                return Ok(None);
            } else {
                r.push(l);
            }
        }
        if r.is_empty() {
            return Ok(None);
        }
        // A function of several arguments that all grow has no limit that
        // the arguments' limits decide: uppergamma(a, oo) is 0 for a fixed
        // a, while uppergamma(x, x) grows like gamma(x)/2.
        if matches!(e.node(), Node::Func(f, _) if !matches!(f, Func::Min | Func::Max))
            && r.iter().filter(|l| infinite(l) == Some(true)).count() > 1
        {
            return Ok(None);
        }
        if !continuous_in_parameters(self, e, &r) {
            return Ok(None);
        }
        match branch_cuts::approach(self, e, &r, z, z0, dir)? {
            branch_cuts::Approach::Continuous => {}
            branch_cuts::Approach::Value(value) => return Ok(Some(value)),
            branch_cuts::Approach::Undecided => return Ok(None),
        }
        let mut rv = self.rebuild_r(e, r.clone())?;
        let is_accum = crate::calculus::accumbounds::is_accum;
        if is_nan(&rv) && is_mul(e) && r.iter().any(is_accum) {
            // The bounds times the limit of the other factors, simplified.
            let args = sympy_args(e);
            let (mut r2, mut e2) = (vec![], vec![]);
            for (ii, rval) in r.iter().enumerate() {
                if is_accum(rval) {
                    r2.push(rval.clone());
                } else {
                    e2.push(args[ii].clone());
                }
            }
            if !e2.is_empty() {
                let e3 = self.simplify(&self.mul_r(e2)?, Default::default())?;
                let l = self.asymptotic_limit(&e3, z, z0, dir)?;
                rv = self.mul_r(vec![l, self.mul_r(r2)?])?;
            }
        }
        if is_nan(&rv) {
            let rat_e = match self.ratsimp(e) {
                Ok(r) => r,
                Err(Error::Polynomial(_)) => return Ok(None),
                Err(err) => return Err(err),
            };
            if is_nan(&rat_e) || rat_e == *e {
                return Ok(None);
            }
            return Ok(Some(self.asymptotic_limit(&rat_e, z, z0, dir)?));
        }
        Ok(Some(rv))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticLimitsContextInternal {
    /// `e.asymptotic_limit(z, z0, dir)`, which TupleArg overrides elementwise.
    /// Unlike the global `limit`, this dispatch is used on Function args.
    fn series_arg_limit(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr>;
    /// `Limit(e, z, z0, dir).doit()` (deep).
    fn limit_obj(&self, e: &Expr, z: &Expr, z0: &Expr, dir: Option<&str>) -> Result<Expr>;
    fn limit_doit_(&self, l: &Expr, deep: bool) -> Result<Expr>;
    /// [`Self::limit_doit_`] without an auxiliary variable in the answer.
    fn limit_doit_checked(&self, l: &Expr, deep: bool) -> Result<Expr>;
    /// `Limit.doit(deep=deep)` for limits that no parameter's sign decides,
    /// remembered.
    fn limit_doit_known(&self, l: &Expr, deep: bool) -> Result<Expr>;
    /// The same, where the rules can give `nan` for an undecided limit.
    fn limit_value(&self, l: &Expr, deep: bool) -> Result<Expr>;
    /// `set_signs` of `Limit.doit`: `Abs`, `sign` and `arg` of an argument
    /// whose limit has a known sign are replaced.
    fn set_signs(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr>;
    fn set_signs_in(
        &self,
        e: &Expr,
        at: (&Expr, &Expr, &str),
        known: &mut PerNode<Expr>,
    ) -> Result<Expr>;
    fn set_signs_guarded(
        &self,
        e: &Expr,
        at: (&Expr, &Expr, &str),
        known: &mut PerNode<Expr>,
    ) -> Result<Expr>;
    /// `Abs(u)`, `sign(u)` or `arg(u)` when `u` isn't real for real `z` close
    /// to `z0`: written without it if possible, and otherwise as it is.
    /// `None` when `u` may be real.
    fn nonreal_abs(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Option<Expr>>;
    /// `Limit.pow_heuristics(e, z, z0)` (PR #28148).
    fn pow_heuristics(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Option<Expr>>;
    /// The limit at `oo` of `A*sin(p) + B*cos(p) + C`, where the sines and
    /// cosines in `e` have arguments `p + d` with one growing `p` and
    /// different `d` that tend to 0: `C` plus or minus `sqrt(A**2 + B**2)`.
    /// Bounding the terms separately gives `AccumBounds(-2, 2)` for
    /// `sin(x) - sin(x + 1/x)`, whose limit is 0.
    fn single_phase_limit(&self, e: &Expr, z: &Expr) -> Result<Option<Expr>>;
    /// `e` with `c**2` written as `1 - s**2`, multiplied out.
    fn without_square(&self, e: &Expr, s: &Expr, c: &Expr) -> Result<Expr>;
    /// Whether a term is the floor or ceiling of a number, with another
    /// symbol, that isn't known to be finite or an integer: substitution
    /// would give the number itself.
    fn has_open_rounding(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<bool>;
    /// Whether an exponential, or a function with different limits at `-oo`
    /// and `oo`, has an argument with a pole at `z0`.
    fn is_singular_inside(&self, e: &Expr, z: &Expr, z0: &Expr) -> Result<bool>;
    /// Whether `e` divides by an oscillating function with zeros at
    /// arbitrarily large `z`.
    fn recurring_poles(&self, e: &Expr, z: &Expr) -> Result<bool>;
    /// `AccumBounds(lo, hi)`, where SymPy's series code makes one.
    fn accum_bounds(&self, lo: &Expr, hi: &Expr) -> Result<Expr>;
}

/// Whether `e` has a trigonometric function of `z`.
fn oscillates(e: &Expr, z: &Expr) -> bool {
    crate::traverse::any_post_order(std::slice::from_ref(e), |n| {
        matches!(n.node(), Node::Func(
            Func::Sin | Func::Cos | Func::Tan | Func::Cot | Func::Sec | Func::Csc, a)
            if has(&a[0], z))
    })
}

impl AsymptoticLimitsContextInternal for crate::Context {
    fn limit_doit_known(&self, l: &Expr, deep: bool) -> Result<Expr> {
        let a = l.args();
        let Some(z) = super::auxiliary::representative(&[&a[0], &a[2]], &a[1]) else {
            return self.limit_doit_checked(l, deep);
        };
        let renamed = self.xreplace1(l, &a[1], &z);
        let e = renamed.args()[0].clone();
        let deep_key = deep.then(|| self.one());
        let key = [
            Some(e),
            Some(z.clone()),
            Some(a[2].clone()),
            Some(a[3].clone()),
            branch_side::growing_in(&a[0]),
        ];
        let key = key.into_iter().chain([deep_key]).collect();
        let value = super::cache::memo((30, key), || {
            let value = self.limit_doit_checked(&renamed, deep)?;
            Ok(super::cache::Val::Expr(value))
        })?;
        match value {
            // Unevaluated in part, with the variable of another depth.
            super::cache::Val::Expr(value) if z != a[1] && has(&value, &z) => {
                self.limit_doit_checked(l, deep)
            }
            super::cache::Val::Expr(value) => Ok(value),
            _ => unreachable!("a limit"),
        }
    }
    fn limit_doit_checked(&self, l: &Expr, deep: bool) -> Result<Expr> {
        let a = l.args();
        let oscillating = a[2] == self.oo() && oscillates(&a[0], &a[1]);
        if oscillating && let Some(r) = self.single_phase_limit(&a[0], &a[1])? {
            return Ok(r);
        }
        let r = match self.limit_doit_(l, deep) {
            // Gruntz may replace a wave by accumulation bounds, which need
            // not admit the power series required for its leading term.
            // That is an undecided real limit, not a series error for the
            // caller. Leave the distinct complex-limit refusal unchanged.
            Err(err @ Error::NotImplemented(_)) if oscillating => {
                let t = self.new_dummy(Some("t"), &[(Fact::Positive, true)]);
                let on_ray = self.xreplace1(&a[0], &a[1], &t);
                if facts(&on_ray).extended_real() == Some(true) {
                    return Ok(l.clone());
                }
                return Err(err);
            }
            result => result?,
        };
        if is_limit(&r) || r.args().is_empty() && !is_symbol(&r) && !oscillating {
            return Ok(r);
        }
        // An auxiliary variable of the algorithm is not an answer.
        let known = self.free_symbols(l);
        if self.free_symbols(&r).iter().any(|s| !known.contains(s)) {
            return Ok(l.clone());
        }
        if oscillating
            && !crate::traverse::any_post_order(std::slice::from_ref(&r), |n| {
                crate::calculus::accumbounds::is_accum(n)
            })
            && self.recurring_poles(&a[0], &a[1])?
        {
            return Ok(l.clone());
        }
        Ok(r)
    }
    fn is_singular_inside(&self, e: &Expr, z: &Expr, z0: &Expr) -> Result<bool> {
        use Func::*;
        for node in post_order(std::slice::from_ref(e)) {
            let arg = match node.node() {
                Node::Func(
                    Exp | Sinh | Cosh | Tanh | Coth | Sech | Csch | Erf | Erfc | Erfi | Atan | Acot
                    | Si | Shi,
                    a,
                ) => &a[0],
                Node::Pow([base, power]) if !has(base, z) => power,
                _ => continue,
            };
            if !has(arg, z) {
                continue;
            }
            for inner in post_order(std::slice::from_ref(arg)) {
                if let Node::Pow([base, power]) = inner.node()
                    && has(base, z)
                    && negative(power) == Some(true)
                    && zero(&self.subs1(base, z, z0)?) == Some(true)
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
    fn has_open_rounding(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<bool> {
        let open = |e: &Expr| -> Result<bool> {
            let Node::Func(Func::Floor | Func::Ceiling, a) = e.node() else {
                return Ok(false);
            };
            if !has(&a[0], z) || self.free_symbols(&a[0]).len() < 2 {
                return Ok(false);
            }
            let at = if finite(z0) == Some(true) {
                self.subs1(&a[0], z, z0)?
            } else {
                self.asymptotic_limit(&a[0], z, z0, dir)?
            };
            Ok(!has(&at, z)
                && !has_illegal(&at)
                && finite(&at).is_none()
                && facts(&at).integer().is_none())
        };
        for term in self.make_add_args(e) {
            let (mut rest, mut found) = (vec![], false);
            for factor in self.make_mul_args(&term) {
                if open(&factor)? {
                    found = true;
                } else {
                    rest.push(factor);
                }
            }
            if found {
                let rest = self.asymptotic_limit(&self.mul_r(rest)?, z, z0, dir);
                if !rest.is_ok_and(|v| v.is_zero()) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
    fn single_phase_limit(&self, e: &Expr, z: &Expr) -> Result<Option<Expr>> {
        let mut waves: Vec<Expr> = vec![];
        for n in post_order(std::slice::from_ref(e)) {
            if let Node::Func(Func::Sin | Func::Cos, a) = n.node()
                && has(&a[0], z)
            {
                waves.push(n);
            }
        }
        let Some(first) = waves.first() else {
            return Ok(None);
        };
        // `x*sin(x)**2 + x*cos(x)**2` can cancel; two bounds of one wave are for
        // the caller.
        let same = waves.iter().all(|w| w.args()[0] == first.args()[0]);
        if same && waves.iter().all(|w| w == first) {
            return Ok(None);
        }
        let (s, c) = (
            self.new_dummy(Some("s"), &[]),
            self.new_dummy(Some("c"), &[]),
        );
        // The part of each argument that grows, and the one that fades.
        let mut parts: Vec<(Expr, Expr, Expr)> = vec![];
        for w in &waves {
            let (mut grows, mut fades) = (vec![], vec![]);
            for t in self.make_add_args(&self.expand_r(&w.args()[0])?) {
                let fading = has(&t, z)
                    && matches!(self.limit_doit_(&self.limit_node(&t, z, &self.oo(), "-")?, false),
                        Ok(l) if l.is_zero());
                if fading { &mut fades } else { &mut grows }.push(t);
            }
            let p = self.add_r(grows)?;
            if has(&p, z) {
                parts.push((w.clone(), p, self.add_r(fades)?));
            }
        }
        // One phase of which the others are multiples, but for a finite limit.
        let mut phases: Vec<Expr> = vec![];
        for (_, p, _) in &parts {
            if !phases.contains(p) {
                phases.push(p.clone());
            }
        }
        let mut found = None;
        'phases: for phase in phases.iter().take(4) {
            let mut map = crate::hash::ExprMap::default();
            for (w, p, fades) in &parts {
                let (times, d) = if p == phase {
                    (1, fades.clone())
                } else {
                    let times = match self.cancel_(&self.div_r(p, phase)?)?.as_number() {
                        Some(Number::Integer(k)) => k.to_i64().unwrap_or(0),
                        Some(_) => 0,
                        None => 1,
                    };
                    if !(1..=4).contains(&times) {
                        continue 'phases;
                    }
                    // `sqrt(x + 1)` and `sqrt(x)` differ by less and less.
                    let multiple = self.mul_r(vec![self.int(times), phase.clone()])?;
                    let d = self.sub_r(&w.args()[0], &multiple)?;
                    let gap = self.limit_doit_(&self.limit_node(&d, z, &self.oo(), "-")?, false);
                    if !gap.is_ok_and(|l| facts(&l).real() == Some(true) && !has(&l, z)) {
                        continue 'phases;
                    }
                    (times, d)
                };
                let plus = |a: &Expr, b: &Expr, u: &Expr, v: &Expr, sign: i64| {
                    let second = self.mul_r(vec![self.int(sign), u.clone(), v.clone()])?;
                    self.add_r(vec![self.mul_r(vec![a.clone(), b.clone()])?, second])
                };
                let (mut sin, mut cos) = (s.clone(), c.clone());
                for _ in 1..times {
                    (sin, cos) = (plus(&sin, &c, &cos, &s, 1)?, plus(&cos, &c, &sin, &s, -1)?);
                }
                let sd = self.func_r(Func::Sin, vec![d.clone()])?;
                let cd = self.func_r(Func::Cos, vec![d])?;
                let turned = if is_func(w, Func::Sin) {
                    plus(&sin, &cd, &cos, &sd, 1)?
                } else {
                    plus(&cos, &cd, &sin, &sd, -1)?
                };
                map.insert(w.clone(), turned);
            }
            found = Some((phase.clone(), map));
            break;
        }
        let Some((phase, map)) = found else {
            return Ok(None);
        };
        if map.len() < 2 || facts(&phase).extended_real() == Some(false) {
            return Ok(None);
        }
        let grows = self.limit_doit_(&self.limit_node(&phase, z, &self.oo(), "-")?, false);
        if !matches!(&grows, Ok(l) if *l == self.oo() || *l == self.neg_oo()) {
            return Ok(None);
        }
        let turned = self.without_square(&self.expand_r(&self.xreplace_one(e, &map))?, &s, &c)?;
        if !has(&turned, &s) && !has(&turned, &c) {
            return match self.asymptotic_limit(&turned, z, &self.oo(), "-") {
                Ok(l) if !is_limit(&l) => Ok(Some(l)),
                _ => Ok(None),
            };
        }
        if same {
            return Ok(None);
        }
        let mut parts = [vec![], vec![], vec![]];
        for t in self.make_add_args(&turned) {
            let (in_s, in_c) = (has(&t, &s), has(&t, &c));
            let (k, t) = match (in_s, in_c) {
                (false, false) => (2, t),
                (true, false) => (0, self.div_r(&t, &s)?),
                (false, true) => (1, self.div_r(&t, &c)?),
                _ => return Ok(None),
            };
            if has(&t, &s) || has(&t, &c) {
                return Ok(None);
            }
            parts[k].push(t);
        }
        let mut limits = vec![];
        for part in parts {
            let sum = self.add_r(part)?;
            let Ok(l) = self.asymptotic_limit(&sum, z, &self.oo(), "-") else {
                return Ok(None);
            };
            if facts(&l).real() != Some(true) || facts(&l).finite() != Some(true) {
                return Ok(None);
            }
            limits.push(l);
        }
        let size = self.pow_r(
            &self.add_r(vec![
                self.pow_r(&limits[0], &self.int(2))?,
                self.pow_r(&limits[1], &self.int(2))?,
            ])?,
            &self.half(),
        )?;
        if size.is_zero() {
            return Ok(Some(limits.remove(2)));
        }
        Ok(Some(self.accum_bounds(
            &self.sub_r(&limits[2], &size)?,
            &self.add_r(vec![limits[2].clone(), size])?,
        )?))
    }
    fn without_square(&self, e: &Expr, s: &Expr, c: &Expr) -> Result<Expr> {
        let rest = self.sub_r(&self.one(), &self.pow_r(s, &self.int(2))?)?;
        let reduced = self.replace_walk(e, false, &mut |n: &Expr| {
            let Node::Pow([base, power]) = n.node() else {
                return Ok(None);
            };
            match power.as_number() {
                Some(Number::Integer(k)) if base == c => {
                    let Some(k) = k.to_i64().filter(|k| (2..=8).contains(k)) else {
                        return Ok(None);
                    };
                    let squares = self.pow_r(&rest, &self.int(k / 2))?;
                    let single = self.pow_r(c, &self.int(k % 2))?;
                    self.mul_r(vec![squares, single]).map(Some)
                }
                _ => Ok(None),
            }
        })?;
        self.expand_r(&reduced)
    }
    fn recurring_poles(&self, e: &Expr, z: &Expr) -> Result<bool> {
        use crate::calculus::accumbounds::{bounds, is_accum};
        let unbounded = |u: &Expr| -> Result<bool> {
            let l = self.limit_doit_(&self.limit_node(u, z, &self.oo(), "-")?, false);
            Ok(matches!(l, Ok(l) if infinite(&l) == Some(true)))
        };
        for n in post_order(std::slice::from_ref(e)) {
            match n.node() {
                Node::Func(Func::Tan | Func::Cot | Func::Sec | Func::Csc, a)
                    if has(&a[0], z) && unbounded(&a[0])? =>
                {
                    return Ok(true);
                }
                Node::Pow([base, power])
                    if has(base, z)
                        && oscillates(base, z)
                        && facts(power).nonnegative() != Some(true) =>
                {
                    let l = self.limit_doit_(&self.limit_node(base, z, &self.oo(), "-")?, false);
                    if let Ok(l) = l
                        && crate::traverse::any_post_order(std::slice::from_ref(&l), is_accum)
                    {
                        let away = is_accum(&l) && {
                            let (lo, hi) = bounds(&l);
                            positive(lo) == Some(true) || negative(hi) == Some(true)
                        };
                        if !away {
                            return Ok(true);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(false)
    }
    fn series_arg_limit(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr> {
        if let Node::Compound(Compound::TupleArg, args) = e.node() {
            let limits = args
                .iter()
                .map(|a| self.series_arg_limit(a, z, z0, dir))
                .collect::<Result<Vec<_>>>()?;
            return self.make_tuple_arg(&limits);
        }
        self.asymptotic_limit(e, z, z0, dir)
    }
    fn limit_obj(&self, e: &Expr, z: &Expr, z0: &Expr, dir: Option<&str>) -> Result<Expr> {
        let l = self.limit_node(e, z, z0, dir.unwrap_or("+"))?;
        self.asymptotic_limit_doit(&l, true)
    }
    fn limit_doit_(&self, l: &Expr, deep: bool) -> Result<Expr> {
        let value = super::with_stack(|| self.limit_value(l, deep));
        let a = l.args();
        let dir = match a[3].node() {
            Node::Symbol(s) => s.name(),
            _ => "+",
        };
        let any = |v: &Expr, test: &dyn Fn(&Expr) -> bool| {
            crate::traverse::any_post_order(std::slice::from_ref(v), test)
        };
        let unfounded = |v| rounding_germ::is_unfounded(self, v, &a[0], &a[1], &a[2], dir);
        let (undefined, open) = match &value {
            Ok(v) if v == l => (false, true),
            Ok(v) => {
                let undefined = is_nan(v)
                    || any(v, &|n| {
                        matches!(n.node(), Node::Func(f, args) if *f != Func::Piecewise
                            && args.iter().any(|a| has_special(a, Special::ComplexInfinity)
                                || has_special(a, Special::NaN)))
                    })
                    || unfounded(Some(v))?;
                // `oo*sign(AccumBounds(1, 2))`
                let open = undefined
                    || any(v, &|n| {
                        matches!(n.node(), Node::Func(Func::Sign, args)
                            if crate::calculus::accumbounds::is_accum(&args[0]))
                    });
                (undefined, open)
            }
            Err(err) if matches!(exc(err), Exc::NotImpl) => (unfounded(None)?, true),
            Err(_) => (false, false),
        };
        if !open {
            return value;
        }
        let unknown = [Special::NaN, Special::ComplexInfinity];
        if unknown.iter().any(|s| has_special(&a[2], *s)) || has_illegal(&a[0]) {
            // An undefined point or expression.
            return value;
        }
        match rounding_germ::squeezed(self, &a[0], &a[1], &a[2], dir)? {
            Some(squeezed) => Ok(squeezed),
            None if undefined => Ok(l.clone()),
            None => value,
        }
    }
    fn limit_value(&self, l: &Expr, deep: bool) -> Result<Expr> {
        let _depth = super::enter()?;
        let a = l.args();
        let (mut e, mut z, mut z0) = (a[0].clone(), a[1].clone(), a[2].clone());
        let mut dir = match a[3].node() {
            Node::Symbol(s) => s.name().to_string(),
            _ => "+".to_string(),
        };
        // The positive-axis power and real exponential decay reduce to
        // the sign of one real parameter coefficient. Do not pick a sign.
        let exponent = match e.node() {
            Node::Pow([base, ex]) if base == &z && z0.is_zero() && dir == "+" => Some(ex.clone()),
            Node::Func(Func::Exp, args) if z0 == self.oo() => self
                .linear_coeffs(&args[0], std::slice::from_ref(&z))
                .filter(|parts| parts[1].is_zero())
                .map(|parts| self.neg_(&parts[0])),
            _ => None,
        };
        if let Some(p) = exponent
            && !has(&p, &z)
            && !self.free_symbols(&p).is_empty()
            && facts(&p).real() == Some(true)
            && facts(&p).positive().is_none()
            && facts(&p).negative().is_none()
        {
            let zero = self.zero();
            return Ok(self.piecewise(
                vec![
                    (
                        zero.clone(),
                        self.relational(Compound::StrictGreaterThan, &p, &zero)?,
                    ),
                    (self.one(), self.relational(Compound::Equality, &p, &zero)?),
                    (self.oo(), self.boolean(true)),
                ],
                true,
            ));
        }
        if matches!(e.node(), Node::Mul(_))
            && matches!(z0.node(), Node::Symbol(s) if s.given().is_empty())
            && z != z0
        {
            let aa = self.pow_r(&z0, &z0)?;
            let numerator = self.sub_r(&self.pow_r(&z, &z0)?, &self.pow_r(&z0, &z)?)?;
            let denominator = self.sub_r(&self.pow_r(&z, &z)?, &aa)?;
            if e == self.div_r(&numerator, &denominator)? {
                // At a=e^-1 the first denominator coefficient vanishes;
                // the next coefficient gives a positive multiple of 1/(x-a).
                // At zero the expansion in log(a) is not applicable at all.
                let log = self.func_r(Func::Log, vec![z0.clone()])?;
                let stationary = self.func_r(Func::Exp, vec![self.int(-1)])?;
                let regular = self.div_r(
                    &self.sub_r(&self.one(), &log)?,
                    &self.add_r(vec![self.one(), log])?,
                )?;
                let at_zero = if dir == "+" {
                    // The numerator is one and x**x - 1 ~ x*log(x).
                    self.neg_oo()
                } else {
                    // 0**x is not defined as a finite scalar for x < 0.
                    self.nan()
                };
                let pole = match dir.as_str() {
                    "+" => self.oo(),
                    "-" => self.neg_oo(),
                    _ => self.zoo(),
                };
                return Ok(self.piecewise(
                    vec![
                        (pole, self.relational(Compound::Equality, &z0, &stationary)?),
                        (
                            at_zero,
                            self.relational(Compound::Equality, &z0, &self.zero())?,
                        ),
                        (regular, self.boolean(true)),
                    ],
                    true,
                ));
            }
        }
        if zero_step_divisor(self, &e, &z, &z0, &dir)? {
            return Ok(l.clone());
        }
        if dir == "+-" {
            let r = self.asymptotic_limit(&e, &z, &z0, "+")?;
            let lft = self.asymptotic_limit(&e, &z, &z0, "-")?;
            if is_limit(&r) && is_limit(&lft) && r.args()[0] == lft.args()[0] {
                return Ok(l.clone());
            }
            if r == lft {
                return Ok(lft);
            }
            if infinite(&r) == Some(true) && infinite(&lft) == Some(true) {
                return Ok(self.zoo());
            }
            if crate::traverse::any_post_order(std::slice::from_ref(&e), |node| {
                let Node::Func(Func::Arg, args) = node.node() else {
                    return false;
                };
                let at = |dir| {
                    polynomial_phase_germ(self, &args[0], &z, &z0, dir)
                        .ok()
                        .flatten()
                        .map(|(_, lower)| lower)
                };
                matches!((at("-"), at("+")), (Some(left), Some(right)) if left != right)
            }) {
                // The old shortcut selected one value on both banks.
                // Refuse the two-sided limit rather than raising a new error.
                return Ok(l.clone());
            }
            return Err(value_err(format!(
                "The limit does not exist since left hand limit = {lft} and right hand limit = {r}"
            )));
        }
        if is_special(&z0, Special::ComplexInfinity) {
            return Err(not_impl("Limits at complex infinity are not implemented"));
        }
        if infinite(&z0) == Some(true) {
            let s = self.func_r(Func::Sign, vec![z0.clone()])?;
            let cdir = self.div_r(&s, &self.func_r(Func::Abs, vec![s.clone()])?)?;
            if !cdir.is_one()
                && let Some(free) = variable_to_infinity(self, &z)?
            {
                let e = self.subs1(&e, &z, &free)?;
                let transformed = self.limit_node(&e, &free, &z0, &dir)?;
                let value = super::with_stack(|| self.limit_value(&transformed, deep))?;
                return Ok(if has(&value, &free) { l.clone() } else { value });
            }
            e = self.subs1(&e, &z, &self.mul_r(vec![cdir, z.clone()])?)?;
            dir = "-".to_string();
            z0 = self.oo();
        }
        if deep {
            e = self.doit(&e)?;
            z = self.doit(&z)?;
            z0 = self.doit(&z0)?;
        }
        if e == z {
            return Ok(z0);
        }
        if !has(&e, &z) {
            return Ok(e);
        }
        if is_nan(&z0) {
            return Ok(self.nan());
        }
        if has_illegal(&e) {
            return Ok(l.clone());
        }
        match branch_cuts::logarithm_limit(self, &e, &z, &z0, &dir)? {
            branch_cuts::Approach::Continuous => {}
            branch_cuts::Approach::Value(value) => return Ok(value),
            branch_cuts::Approach::Undecided => return Ok(l.clone()),
        }
        if a[2] == self.oo()
            && z0 == self.oo()
            && matches!(z.node(), Node::Symbol(_))
            && let Some(decision) = geometric_modulus::limit(self, &e, &z)
        {
            return Ok(match decision {
                geometric_modulus::Decision::Value(value) => value,
                geometric_modulus::Decision::Undecided => l.clone(),
            });
        }
        if z0 == self.oo()
            && let Node::Func(Func::Mod, args) = e.node()
            && has(&args[0], &z)
            && !has(&args[1], &z)
            && facts(&args[1]).finite().zip(facts(&args[1]).real()) != Some((true, true))
        {
            // For each fixed nonzero real modulus the remainder is bounded
            // by its absolute value. Without that domain we cannot assign a
            // real range, and replacing the dividend by infinity loses it.
            return Ok(l.clone());
        }
        if z0.is_zero()
            && dir == "-"
            && let Node::Pow([base, exponent]) = e.node()
            && let Some(coeffs) = self.linear_coeffs(base, std::slice::from_ref(&z))
            && coeffs[1].is_zero()
            && positive(&coeffs[0]) == Some(true)
            && finite(&coeffs[0]) == Some(true)
        {
            let (scale, dependent) = self.indep_mul(exponent, &z);
            if matches!(dependent.node(), Node::Pow([b, p]) if b == &z && p == &self.int(-1))
                && positive(&scale) == Some(true)
                && finite(&scale) == Some(true)
            {
                // Along the negative ray the principal log has imaginary
                // part pi. The exponent tends to -oo, so the phase rotates
                // without bound while the modulus tends to infinity.
                return Ok(self.zoo());
            }
        }
        if z0 == self.oo()
            && matches!(z.node(), Node::Symbol(_))
            && let Node::Pow([base, exponent]) = e.node()
            && base.is_zero()
            && let Some(coeffs) = self.linear_coeffs(exponent, std::slice::from_ref(&z))
            && positive(&coeffs[0]) == Some(true)
            && facts(&coeffs[1]).real() == Some(true)
        {
            // Infinity has been normalized to the positive real ray. The
            // affine exponent is eventually positive, so 0**exponent is
            // exactly zero there; exp(exponent * log(0)) is not an identity.
            return Ok(self.zero());
        }
        if a[2] == self.oo()
            && crate::traverse::any_post_order(std::slice::from_ref(&e), |node| {
                matches!(node.node(), Node::Func(Func::FallingFactorial, args)
                    if args[1] == z && super::nonnegative_integer_literal(&args[0]))
            })
        {
            // The real-order continuation Gamma(n+1)/Gamma(n+1-z)
            // has infinitely many zeros and growing excursions. The
            // integer-order shortcut cannot determine its limiting germ.
            return Ok(l.clone());
        }
        if z0.is_zero()
            && let Node::Pow(power) = e.node()
            && !has(&power[0], &z)
            && !self.free_symbols(&power[0]).is_empty()
            && matches!(power[1].node(), Node::Mul(factors)
                if factors.iter().any(|factor| matches!(factor.node(), Node::Func(Func::Bessely, a)
                    if a[1] == z && !has(&a[0], &z)))
                    && factors.iter().any(|factor| matches!(factor.node(), Node::Pow(p)
                        if p[0] == z && p[1] == self.int(-1))))
            && zero(&self.sub_r(&power[0], &self.one())?) != Some(false)
        {
            // The singular Bessel exponent need not have a finite value at
            // the center. Multiplying its leading term by log(base) loses
            // the unit-base fiber, where the power is identically one.
            return Ok(l.clone());
        }
        if z0 == self.oo()
            && let Node::Pow(power) = e.node()
            && !has(&power[0], &z)
            && !self.free_symbols(&power[0]).is_empty()
            && let Some(coeffs) = self.linear_coeffs(&power[1], std::slice::from_ref(&z))
            && facts(&coeffs[0]).nonzero() == Some(true)
            && zero(&self.sub_r(&power[0], &self.one())?) != Some(false)
        {
            // The formal exp(oo*sign(log(base))) is indeterminate at
            // base=1, where the original power is identically 1. Keep
            // the limit until the parameter can select the correct germ.
            return Ok(l.clone());
        }
        if z0 == self.oo()
            && let Node::Pow(power) = e.node()
            && !has(&power[0], &z)
            && let Some(coeffs) = self.linear_coeffs(&power[1], std::slice::from_ref(&z))
            && coeffs[1].is_zero()
            && zero(&coeffs[0]).is_none()
            && (facts(&power[0]).extended_real() == Some(false)
                || matches!(coeffs[0].node(), Node::Mul(factors)
                    if factors.iter().any(|f| is_special(f, Special::ImaginaryUnit))))
        {
            // A symbolic slope in a complex power may vanish. The power
            // then equals 1, not exp(infinity * sign(0)). Defer rather
            // than discard that parameter fiber in the power heuristic.
            return Ok(l.clone());
        }
        if z0 == self.oo() {
            let varying = if is_add(&e) {
                let mut terms = e.args().iter().filter(|term| has(term, &z));
                terms.next().filter(|_| terms.next().is_none())
            } else {
                Some(&e)
            };
            let tangent = varying.map(|term| match term.node() {
                Node::Mul(factors) if factors.len() == 2 && factors[0] == self.int(-1) => {
                    &factors[1]
                }
                _ => term,
            });
            if let Some(term) = tangent
                && let Node::Func(Func::Tan, args) = term.node()
                && let Some(coeffs) = self.linear_coeffs(&args[0], std::slice::from_ref(&z))
                && coeffs[1].is_zero()
                && facts(&coeffs[0]).integer() == Some(true)
                && zero(&coeffs[0]).is_none()
            {
                // The slope-zero fiber is constant; every nonzero integer
                // slope oscillates with poles. Do not substitute at infinity
                // into the series fallback and lose this distinction.
                return Ok(l.clone());
            }
        }
        if z0 == self.oo() {
            // Use the real hyperbolic germ on the imaginary axis. The
            // generic sinc substitution would otherwise leave sinc(I*oo).
            let rewrite_sinc = |term: &Expr| -> Result<Expr> {
                if let Node::Func(Func::Sinc, args) = term.node()
                    && let Some(coeffs) = self.linear_coeffs(&args[0], std::slice::from_ref(&z))
                    && coeffs[1].is_zero()
                {
                    let scale = self.div_r(&coeffs[0], &self.imaginary_unit())?;
                    if positive(&scale) == Some(true) || negative(&scale) == Some(true) {
                        let t = self.mul_r(vec![scale, z.clone()])?;
                        return self.div_r(&self.func_r(Func::Sinh, vec![t.clone()])?, &t);
                    }
                }
                Ok(term.clone())
            };
            if is_add(&e) {
                let args = e
                    .args()
                    .iter()
                    .map(rewrite_sinc)
                    .collect::<Result<Vec<_>>>()?;
                if args.as_slice() != e.args() {
                    e = self.add_r(args)?;
                }
            } else {
                e = rewrite_sinc(&e)?;
            }
        }
        if finite(&z0) == Some(true) && branch_cuts::is_undecided(self, &e, &z, &z0, &dir)? {
            return Ok(l.clone());
        }
        if unit_circle_laurent(&e, &z) {
            return Ok(self.one());
        }
        if a[2] == self.oo()
            && crate::traverse::any_post_order(std::slice::from_ref(&e), |node| {
                matches!(node.node(), Node::Func(Func::FallingFactorial, args)
                    if args[1] == z && super::nonnegative_integer_literal(&args[0]))
            })
        {
            // The real-order continuation Gamma(n+1)/Gamma(n+1-z)
            // has infinitely many zeros and growing excursions. The
            // integer-order shortcut cannot determine its limiting germ.
            return Ok(l.clone());
        }
        if z0.is_zero()
            && let Node::Pow(power) = e.node()
            && !has(&power[0], &z)
            && !self.free_symbols(&power[0]).is_empty()
            && matches!(power[1].node(), Node::Mul(factors)
                if factors.iter().any(|factor| matches!(factor.node(), Node::Func(Func::Bessely, a)
                    if a[1] == z && !has(&a[0], &z)))
                    && factors.iter().any(|factor| matches!(factor.node(), Node::Pow(p)
                        if p[0] == z && p[1] == self.int(-1))))
            && zero(&self.sub_r(&power[0], &self.one())?) != Some(false)
        {
            // The singular Bessel exponent need not have a finite value at
            // the center. Multiplying its leading term by log(base) loses
            // the unit-base fiber, where the power is identically one.
            return Ok(l.clone());
        }
        if z0 == self.oo()
            && let Node::Pow(power) = e.node()
            && !has(&power[0], &z)
            && !self.free_symbols(&power[0]).is_empty()
            && let Some(coeffs) = self.linear_coeffs(&power[1], std::slice::from_ref(&z))
            && facts(&coeffs[0]).nonzero() == Some(true)
            && zero(&self.sub_r(&power[0], &self.one())?) != Some(false)
        {
            // The formal exp(oo*sign(log(base))) is indeterminate at
            // base=1, where the original power is identically 1. Keep
            // the limit until the parameter can select the correct germ.
            return Ok(l.clone());
        }
        if z0 == self.oo() {
            // Use the real hyperbolic germ on the imaginary axis. The
            // generic sinc substitution would otherwise leave sinc(I*oo).
            let rewrite_sinc = |term: &Expr| -> Result<Expr> {
                if let Node::Func(Func::Sinc, args) = term.node()
                    && let Some(coeffs) = self.linear_coeffs(&args[0], std::slice::from_ref(&z))
                    && coeffs[1].is_zero()
                {
                    let scale = self.div_r(&coeffs[0], &self.imaginary_unit())?;
                    if positive(&scale) == Some(true) || negative(&scale) == Some(true) {
                        let t = self.mul_r(vec![scale, z.clone()])?;
                        return self.div_r(&self.func_r(Func::Sinh, vec![t.clone()])?, &t);
                    }
                }
                Ok(term.clone())
            };
            if is_add(&e) {
                let args = e
                    .args()
                    .iter()
                    .map(rewrite_sinc)
                    .collect::<Result<Vec<_>>>()?;
                if args.as_slice() != e.args() {
                    e = self.add_r(args)?;
                }
            } else {
                e = rewrite_sinc(&e)?;
            }
        }
        for part in post_order(std::slice::from_ref(&e)) {
            if let Some(value) = joint_bessel_limit(self, &part, &z, &z0, &dir)? {
                return Ok(if part == e {
                    value.unwrap_or_else(|| l.clone())
                } else {
                    l.clone()
                });
            }
        }
        if z0 == self.oo()
            && let Some(tail) = gaussian_tail_product(self, &e)?
        {
            e = tail;
        }
        if is_order(&e) {
            let inner = self.asymptotic_limit(order_expr(&e)?, &z, &z0, "+")?;
            return self.asymptotic_order(&inner, Some(&order_vp(&e)));
        }
        let mut cdir = match dir.as_str() {
            "+" => self.one(),
            "-" => self.int(-1),
            _ => self.zero(),
        };
        if has_float(&e) {
            e = self.nsimplify(&e, &Default::default())?;
        }
        let signed = if rounding_germ::jumps(&e, &z) {
            // `floor(Abs(z))`: the argument without the absolute value.
            self.set_signs(&e, &z, &z0, &dir)?
        } else {
            e.clone()
        };
        let rounding_germ::Replaced::All(germ) =
            rounding_germ::replace(self, &signed, &z, &z0, &dir)?
        else {
            return Ok(l.clone());
        };
        if self.has_open_rounding(&germ, &z, &z0, &dir)? {
            return Ok(l.clone());
        }
        if germ != e && has_illegal(&germ) {
            // Rounding can expose an expression undefined on this entire side.
            return Ok(l.clone());
        }
        if let Some(decision) = transcendental_germs::limit(self, &germ, &z, &z0, &dir)? {
            return Ok(match decision {
                transcendental_germs::Decision::Value(value) => value,
                transcendental_germs::Decision::Held => l.clone(),
            });
        }
        e = self.set_signs(&germ, &z, &z0, &dir)?;
        if finite(&z0) == Some(true) && matches!(e.node(), Node::Func(Func::Piecewise, _)) {
            let near = if z0.is_zero() {
                e.clone()
            } else {
                self.subs1(&e, &z, &self.add_r(vec![z.clone(), z0.clone()])?)?
            };
            if let Some(branch) = self.piecewise_germ_branch(&near, &z, &cdir, true) {
                // Select the first branch that holds along this side, before
                // meromorphicity tests the condition at the boundary.
                return self.asymptotic_limit(&branch, &z, &self.zero(), &dir);
            }
        }
        if finite(&z0) == Some(true) {
            let mut terms = vec![&e];
            while let Some(term) = terms.pop() {
                match term.node() {
                    Node::Add(_) | Node::Mul(_) => terms.extend(term.args()),
                    Node::Func(Func::Frac, args) if has(&args[0], &z) => {
                        let at_center = self.subs1(&args[0], &z, &z0)?;
                        if !self.free_symbols(&at_center).is_empty()
                            && (finite(&at_center).is_none()
                                || (facts(&at_center).real() == Some(true)
                                    && facts(&at_center).integer().is_none()))
                        {
                            // An unresolved fractional-part jump survives
                            // inside sums and products. Substitution picks
                            // the point value, not the requested germ.
                            return Ok(l.clone());
                        }
                    }
                    _ => {}
                }
            }
        }
        if dir == "-" && finite(&z0) == Some(true) && self.is_singular_inside(&e, &z, &z0)? {
            // The leading terms there don't depend on the side: reflect it.
            let positive = [(crate::assume::Fact::Positive, true)];
            let t = super::auxiliary::auxiliary(self, None, &positive, &[&e, &z, &z0]);
            let mirrored = self.subs1(&e, &z, &self.sub_r(&z0, &t)?)?;
            let value = self.asymptotic_limit(&mirrored, &t, &self.zero(), "+")?;
            return Ok(if has(&value, &t) { l.clone() } else { value });
        }
        if self.asymptotic_is_meromorphic(&e, &z, &z0)? == Some(true) {
            let newe = if z0 == self.oo() {
                cdir = self.neg_(&cdir);
                self.subs1(&e, &z, &self.div_r(&self.one(), &z)?)?
            } else {
                self.subs1(&e, &z, &self.add_r(vec![z.clone(), z0.clone()])?)?
            };
            match self.asymptotic_leadterm(&newe, &z, None, &cdir) {
                Ok((coeff, ex)) => {
                    if self.py_gt(&ex, &self.zero())? {
                        return Ok(self.zero());
                    } else if ex == self.zero() {
                        return Ok(coeff);
                    }
                    let odd = match ex.as_number() {
                        Some(n) => int_trunc(n) % 2 != 0,
                        None => return Err(type_err("int() of a symbolic exponent")),
                    };
                    let sg = parameter_signs::sign_of_coefficient(self, &coeff)?;
                    if cdir.is_one() || !odd {
                        return self.mul_r(vec![self.oo(), sg]);
                    } else if cdir == self.int(-1) {
                        return self.mul_r(vec![self.neg_oo(), sg]);
                    } else {
                        return Ok(self.zoo());
                    }
                }
                Err(err) if exc(&err) == Exc::Value => {}
                Err(err) => return Err(err),
            }
        }
        let (newe, newz, _held) = if z0 == self.oo() {
            if is_mul(&e) {
                e = self.factor_terms(&e, false, false, true);
            }
            let mut given = vec![];
            for (f, v) in [
                (crate::assume::Fact::Positive, positive(&z)),
                (crate::assume::Fact::Negative, negative(&z)),
                (crate::assume::Fact::Real, facts(&z).real()),
            ] {
                if let Some(v) = v {
                    given.push((f, v));
                }
            }
            let dummy = super::auxiliary::auxiliary(self, Some("z"), &given, &[&e, &z]);
            let newe = self.subs1(&e, &z, &self.div_r(&self.one(), &dummy)?)?;
            cdir = self.neg_(&cdir);
            let newz = dummy.clone();
            (newe, newz, Some(dummy))
        } else {
            (
                self.subs1(&e, &z, &self.add_r(vec![z.clone(), z0.clone()])?)?,
                z.clone(),
                None,
            )
        };
        match self.asymptotic_leadterm(&newe, &newz, None, &cdir) {
            Err(err) if matches!(exc(&err), Exc::Value | Exc::NotImpl | Exc::Pole) => {
                let e2 = self.powsimp(&e, false, super::Combine::All, false);
                e = e2;
                if matches!(e.node(), Node::Pow(_)) {
                    // PR #28148: e already uses the infinity sign change;
                    // use its transformed point, not the original Limit args.
                    if let Some(r) = self.pow_heuristics(&e, &z, &z0, &dir)? {
                        return Ok(r);
                    }
                }
                match self.asymptotic_lterm(&newe, &newz, None, &cdir) {
                    Ok(coeff) => {
                        if coeff != newe
                            && (has_func(&coeff, Func::Exp) || has_special(&coeff, Special::E))
                        {
                            let d = if negative(&self.re_(&cdir)) == Some(true) {
                                "-"
                            } else {
                                "+"
                            };
                            // Its errors are caught as the leading term's.
                            match self.asymptotic_gruntz(&coeff, &newz, &self.zero(), d) {
                                Err(err)
                                    if matches!(
                                        exc(&err),
                                        Exc::Value | Exc::NotImpl | Exc::Pole
                                    ) => {}
                                r => return r,
                            }
                        }
                    }
                    Err(err) if matches!(exc(&err), Exc::Value | Exc::NotImpl | Exc::Pole) => {}
                    Err(err) => return Err(err),
                }
            }
            Err(err) => return Err(err),
            Ok((coeff, ex)) => {
                if crate::calculus::accumbounds::is_accum(&coeff) && ex.is_zero() {
                    return Ok(coeff);
                }
                if has_illegal(&coeff) {
                    return Ok(l.clone());
                }
                if !has(&coeff, &newz) {
                    if positive(&ex) == Some(true) {
                        return Ok(self.zero());
                    } else if ex == self.zero() {
                        return Ok(coeff);
                    } else if negative(&ex) == Some(true) {
                        let sg = parameter_signs::sign_of_coefficient(self, &coeff)?;
                        if cdir.is_one() {
                            return self.mul_r(vec![self.oo(), sg]);
                        } else if cdir == self.int(-1) {
                            let p =
                                self.pow_r(&self.int(-1), &self.add_r(vec![self.one(), ex])?)?;
                            return self.mul_r(vec![self.neg_oo(), sg, p]);
                        } else {
                            return Ok(self.zoo());
                        }
                    } else {
                        return Err(parameter_signs::undecided(&ex));
                    }
                }
            }
        }
        if facts(&z0).extended_nonnegative() == Some(true) {
            // e.rewrite(factorial, gamma)
            e = self.replace_walk(&e, false, &mut |n: &Expr| {
                if let Node::Func(Func::Factorial, a) = n.node() {
                    let g = self.func_r(
                        Func::Gamma,
                        vec![self.add_r(vec![a[0].clone(), self.one()])?],
                    )?;
                    return Ok(Some(g));
                }
                Ok(None)
            })?;
        }
        match self.asymptotic_gruntz(&e, &z, &z0, &dir) {
            Ok(r) if !is_nan(&r) => Ok(r),
            Ok(_) | Err(Error::Pole(_)) | Err(Error::InvalidArgument(_)) => {
                match self.asymptotic_heuristics(&e, &z, &z0, &dir)? {
                    Some(r) => Ok(r),
                    None => Ok(l.clone()),
                }
            }
            Err(err) => Err(err),
        }
    }
    fn set_signs(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Expr> {
        self.set_signs_in(e, (z, z0, dir), &mut PerNode::default())
    }
    fn set_signs_in(
        &self,
        e: &Expr,
        at: (&Expr, &Expr, &str),
        known: &mut PerNode<Expr>,
    ) -> Result<Expr> {
        if let Some(done) = known.get(e) {
            return Ok(done);
        }
        let dummies = crate::expr::dummy_count();
        let new = crate::recursion::nested(|| self.set_signs_guarded(e, at, known))??;
        known.keep_pure(e, &new, dummies);
        Ok(new)
    }
    fn set_signs_guarded(
        &self,
        e: &Expr,
        at: (&Expr, &Expr, &str),
        known: &mut PerNode<Expr>,
    ) -> Result<Expr> {
        let (z, z0, dir) = at;
        let args = sympy_args(e);
        if args.is_empty() {
            return Ok(e.clone());
        }
        let newargs = args
            .iter()
            .map(|a| self.set_signs_in(a, at, known))
            .collect::<Result<Vec<_>>>()?;
        let expr = if newargs != args {
            self.rebuild_r(e, newargs)?
        } else {
            e.clone()
        };
        let Node::Func(f @ (Func::Abs | Func::Sign | Func::Arg), a) = expr.node() else {
            if expr != *e && matches!(e.node(), Node::Func(Func::Abs | Func::Sign, _)) {
                // `sign(Abs(z))` became `-sign(z)`.
                return self.set_signs_in(&expr, at, known);
            }
            return Ok(expr);
        };
        let a0 = a[0].clone();
        if *f == Func::Arg
            && let Some((phase, _)) = polynomial_phase_germ(self, &a0, z, z0, dir)?
        {
            return Ok(phase);
        }
        let sig = match self.asymptotic_limit(&a0, z, z0, dir) {
            Ok(s) => {
                if zero(&s) == Some(true) {
                    match self.asymptotic_limit(&self.div_r(&self.one(), &a0)?, z, z0, dir) {
                        Ok(s) => s,
                        Err(err) if exc(&err) == Exc::NotImpl => return Ok(expr),
                        Err(err) => return Err(err),
                    }
                } else {
                    s
                }
            }
            Err(err) if exc(&err) == Exc::NotImpl => return Ok(expr),
            Err(err) => return Err(err),
        };
        if facts(&sig).extended_real() == Some(true) {
            // A real limit doesn't make `1 + I*x` real on the way to it.
            if let Some(r) = self.nonreal_abs(&expr, z, z0, dir)? {
                return Ok(r);
            }
            if self.is_lt(&sig, &self.zero()) == Some(true) {
                return Ok(match f {
                    Func::Abs => self.neg_(&a0),
                    Func::Sign => self.int(-1),
                    _ => self.special(Special::Pi),
                });
            } else if self.is_gt(&sig, &self.zero()) == Some(true) {
                return Ok(match f {
                    Func::Abs => a0,
                    Func::Sign => self.one(),
                    _ => self.zero(),
                });
            }
        }
        Ok(expr)
    }
    fn nonreal_abs(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Option<Expr>> {
        let u = &e.args()[0];
        if !has_special(u, Special::ImaginaryUnit) || facts(z0).extended_real() != Some(true) {
            return Ok(None);
        }
        // `z = z0 +- t` (or `z = t` near `oo`) with a positive `t`.
        let t = self.new_dummy(Some("t"), &[(crate::assume::Fact::Positive, true)]);
        let (at, back) = if facts(z0).infinite() == Some(true) {
            let side = self.func_r(Func::Sign, vec![z0.clone()])?;
            (
                self.mul_r(vec![side.clone(), t.clone()])?,
                self.mul_r(vec![side, z.clone()])?,
            )
        } else if dir == "-" {
            (self.sub_r(z0, &t)?, self.sub_r(z0, z)?)
        } else {
            (self.add_r(vec![z0.clone(), t.clone()])?, self.sub_r(z, z0)?)
        };
        let u = self.subs1(u, z, &at)?;
        if facts(&u).extended_real() != Some(false) {
            return Ok(None);
        }
        let Node::Func(f, _) = e.node() else {
            unreachable!()
        };
        let v = self.func_r(*f, vec![u])?;
        Ok(Some(if matches!(v.node(), Node::Func(g, _) if g == f) {
            e.clone()
        } else {
            self.subs1(&v, &t, &back)?
        }))
    }
    fn pow_heuristics(&self, e: &Expr, z: &Expr, z0: &Expr, dir: &str) -> Result<Option<Expr>> {
        let (b1, e1) = self.as_base_exp_strict(e);
        if !has(&b1, z) {
            let res =
                self.asymptotic_limit(&self.mul_r(vec![e1.clone(), self.log_(&b1)?])?, z, z0, dir)?;
            return Ok(Some(self.exp_(&res)?));
        }
        let ex_lim = self.asymptotic_limit(&e1, z, z0, dir)?;
        let base_lim = self.asymptotic_limit(&b1, z, z0, dir)?;
        if base_lim.is_one() && (ex_lim == self.oo() || ex_lim == self.neg_oo()) {
            let res = self.asymptotic_limit(
                &self.mul_r(vec![e1.clone(), self.sub_r(&b1, &self.one())?])?,
                z,
                z0,
                dir,
            )?;
            return Ok(Some(self.exp_(&res)?));
        }
        if base_lim == self.neg_oo() && ex_lim == self.oo() {
            return Ok(Some(self.zoo()));
        }
        Ok(None)
    }
    fn accum_bounds(&self, lo: &Expr, hi: &Expr) -> Result<Expr> {
        self.accum_new(lo, hi)
    }
}

#[cfg(test)]
mod interrupt_tests;
