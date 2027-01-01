//! bela extension (not in SymPy 1.14): integrand normal forms, tried
//! when the Risch algorithm cannot take the integrand as written.
//!
//! Each rewrite is an identity of principal branches, so an antiderivative
//! of the rewritten integrand is one of the original:
//!
//! - `exp(c*log(w) + r)` is `w**c*exp(r)` for `c` free of `x`: `w**c` is
//!   *defined* as `exp(c*log(w))`;
//! - `log(u + sqrt(u**2 + 1))` is `asinh(u)`, the principal `asinh`'s
//!   definition. (The `acosh` analogue `log(u + sqrt(u**2 - 1))` differs
//!   from `acosh(u)` for `u < -1` and is left alone.)
//! - when the only algebraic elements are powers `x**(p/q)`, `x = t**L`
//!   (`L` the lcm of the `q`) turns the integrand into an elementary one in
//!   `t`. With `t = x**(1/L)` (principal root) `|arg t| <= pi/L`, and there
//!   `(t**L)**r = t**(L*r)` and `log(t**L) = L*log(t)` hold exactly; back
//!   in `x`, `(x**(1/L))**k = x**(k/L)` and `log(x**(1/L)) = log(x)/L` hold
//!   for every `x != 0`. The chain rule then makes `G(x**(1/L))` an
//!   antiderivative of `f` wherever `G` is one of the substituted
//!   integrand, which is checked exactly (the derivative minus the
//!   integrand cancels to 0) before the answer is used.
//!
//! The rewrites run only after the Risch algorithm failed on the integrand
//! as written, so an integral answered before keeps its answer.
#[allow(unused_imports)]
use crate::prelude::*;

use super::integral::EvalKw;
use super::{has, has_integral};
use crate::error::Result;
use crate::expr::{Expr, Func, Node};
use crate::number::Number;

/// A reciprocal quadratic with real coefficients and nonzero leading term.
/// Writing u = 2*a*x+b and d = 4*a*c-b² reduces the three cases to
/// `2*du/(u²+d)`. In particular the d=0 primitive is not obtained by
/// substituting zero into the generic formula, whose constant diverges.
pub(crate) fn reciprocal_quadratic_with_parameter(
    ctx: &crate::Context,
    f: &Expr,
    x: &Expr,
) -> Result<Option<Expr>> {
    use crate::assume::facts;
    use crate::expr::{Compound, Special};
    let Node::Pow([q, exponent]) = f.node() else {
        return Ok(None);
    };
    if *exponent != ctx.int(-1)
        || !matches!(q.node(), Node::Add(_))
        || facts(x).real() != Some(true)
    {
        return Ok(None);
    }
    let slope = crate::diff::diff(q, x)?;
    let bend = crate::diff::diff(&slope, x)?;
    if facts(&bend).real() != Some(true) || facts(&bend).zero() != Some(false) || has(&bend, x) {
        return Ok(None);
    }
    let a = ctx.div_(&bend, &ctx.int(2));
    let b = ctx.subs_(&slope, x, &ctx.zero())?;
    let c = ctx.subs_(q, x, &ctx.zero())?;
    if facts(&b).real() != Some(true) || facts(&c).real() != Some(true) {
        return Ok(None);
    }
    let d = ctx.sub_(
        &ctx.mul_(vec![ctx.int(4), a, c]),
        &ctx.pow_(&b, &ctx.int(2)),
    );
    if facts(&d).zero().is_some() || ctx.free_symbols(&d).is_empty() {
        // Known discriminants already take the regular rational path.
        return Ok(None);
    }
    let positive = ctx.relational(Compound::StrictGreaterThan, &d, &ctx.zero())?;
    let negative = ctx.relational(Compound::StrictLessThan, &d, &ctx.zero())?;
    let r = ctx.pow_(&d, &ctx.half());
    let s = ctx.pow_(&ctx.neg_(&d), &ctx.half());
    let atan = ctx.func_(Func::Atan, vec![ctx.div_(&slope, &r)]);
    let ratio = ctx.div_(&ctx.sub_(&slope, &s), &ctx.add2_(&slope, &s));
    let log = ctx.func_(Func::Log, vec![ctx.func_(Func::Abs, vec![ratio])]);
    Ok(Some(ctx.piecewise(
        vec![
            (ctx.div_(&ctx.mul_(vec![ctx.int(2), atan]), &r), positive),
            (ctx.div_(&log, &s), negative),
            (ctx.div_(&ctx.int(-2), &slope), ctx.special(Special::True)),
        ],
        true,
    )))
}

/// Integrate `atan(c*x*sqrt(a + b*x²))` for rational `a, b, c` with
/// `b < 0` and `c != 0`. After integration by parts, set `u = sqrt(a + b*x²)`
/// in the remainder. The factor `x/u` is absorbed by `du/b` and the
/// rational integrand is `c*(2*u² - a)/(b + c²*u²*(u² - a))`.
/// If `r+ > 0 > r-` are the roots in `u²`, the residues give
/// `(1/c)*(1/(u²-r+) + 1/(u²-r-))`. Using atan and atanh for these two
/// terms gives a local primitive on the regular principal branches.
pub(super) fn atan_quadratic_radical(
    ctx: &crate::Context,
    f: &Expr,
    x: &Expr,
) -> Result<Option<Expr>> {
    use crate::assume::facts;
    let rational = |e: &Expr| {
        matches!(
            e.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        )
    };
    // atan is odd: its constructor can move a minus sign outside the call.
    let (scale, f) = match f.node() {
        Node::Mul(args) => match args.as_ref() {
            [scale, call] if rational(scale) => (scale.clone(), call),
            _ => return Ok(None),
        },
        _ => (ctx.one(), f),
    };
    let Node::Func(Func::Atan, args) = f.node() else {
        return Ok(None);
    };
    let (c, dependent) = ctx.indep_mul(&args[0], x);
    if !rational(&c) || c.is_zero() || !matches!(dependent.node(), Node::Mul(_)) {
        return Ok(None);
    }
    let [first, second] = dependent.args() else {
        return Ok(None);
    };
    let u = if first == x {
        second
    } else if second == x {
        first
    } else {
        return Ok(None);
    };
    let Node::Pow([base, exponent]) = u.node() else {
        return Ok(None);
    };
    if *exponent != ctx.half() {
        return Ok(None);
    }
    let (a, monomial) = ctx.indep_add(base, x);
    let (b, square) = ctx.indep_mul(&monomial, x);
    if !rational(&a)
        || !rational(&b)
        || facts(&b).negative() != Some(true)
        || square != ctx.pow_(x, &ctx.int(2))
    {
        return Ok(None);
    }
    let a2 = ctx.pow_(&a, &ctx.int(2));
    let radius = ctx.sqrt(&ctx.sub(
        &a2,
        &ctx.div(&ctx.mul([ctx.int(4), b])?, &ctx.pow_(&c, &ctx.int(2)))?,
    )?)?;
    let r = ctx.sqrt(&ctx.mul([ctx.half(), ctx.add2_(&radius, &a)])?)?;
    let s = ctx.sqrt(&ctx.mul([ctx.half(), ctx.sub(&radius, &a)?])?)?;
    let hyperbolic = ctx.func(Func::Atanh, &[ctx.div(u, &r)?])?;
    let circular = ctx.func(Func::Atan, &[ctx.div(u, &s)?])?;
    let correction = ctx.div(
        &ctx.sub(&ctx.div(&hyperbolic, &r)?, &ctx.div(&circular, &s)?)?,
        &c,
    )?;
    let primitive = ctx.add([ctx.mul([x.clone(), f.clone()])?, correction])?;
    Ok(Some(ctx.mul([scale, primitive])?))
}

/// The largest root index the substitution `x = t**L` tries.
const MAX_ROOT_INDEX: i64 = 12;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NormalFormContextInternal {
    /// `f` with `exp(c*log(w) + r)` written as `w**c*exp(r)` and
    /// `log(u + sqrt(u**2 + 1))` as `asinh(u)`, or `None` when neither
    /// occurs.
    fn integrand_normal_form(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// The antiderivative of `f` by `x = t**L` and the Risch algorithm,
    /// checked exactly, or `None`.
    fn integrate_by_root_substitution(
        &self,
        f: &Expr,
        x: &Expr,
        kw: &EvalKw,
    ) -> Result<Option<Expr>>;
    /// Root substitution, then the methods on the normal form: the
    /// antiderivative, or `None`.
    fn integrate_normal_forms(&self, f: &Expr, x: &Expr, kw: &EvalKw) -> Result<Option<Expr>>;
}

/// `(c, w)` for a term `c*log(w)` with `c` free of `x` and `w` not.
fn log_term(c: &crate::Context, term: &Expr, x: &Expr) -> Option<(Expr, Expr)> {
    let factors = c.make_mul_args(term);
    let mut found = None;
    let mut rest = vec![];
    for f in factors {
        match f.node() {
            Node::Func(Func::Log, args) if found.is_none() && has(&args[0], x) => {
                found = Some(args[0].clone());
            }
            _ if has(&f, x) => return None,
            _ => rest.push(f),
        }
    }
    found.map(|w| (c.mul_(rest), w))
}

impl NormalFormContextInternal for crate::Context {
    fn integrand_normal_form(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let candidate = crate::traverse::post_order(std::slice::from_ref(f))
            .iter()
            .any(|n| matches!(n.node(), Node::Func(Func::Exp | Func::Log, _)) && has(n, x));
        if !candidate {
            return Ok(None);
        }
        let mut changed = false;
        let g = self.replace_bottom_up(f, &mut |e| {
            let Node::Func(func, args) = e.node() else {
                return Ok(None);
            };
            if !has(e, x) {
                return Ok(None);
            }
            match func {
                Func::Exp => {
                    let mut kept = vec![];
                    let mut powers = vec![];
                    for term in self.make_add_args(&args[0]) {
                        match log_term(self, &term, x) {
                            Some((coefficient, w)) => powers.push(self.pow_(&w, &coefficient)),
                            None => kept.push(term),
                        }
                    }
                    if powers.is_empty() {
                        return Ok(None);
                    }
                    changed = true;
                    powers.push(self.exp1(&self.add_(kept)));
                    Ok(Some(self.mul_(powers)))
                }
                Func::Log => {
                    let terms = self.make_add_args(&args[0]);
                    let mut root = None;
                    let mut rest = vec![];
                    for term in terms {
                        let is_sqrt = matches!(term.node(), Node::Pow([b, e])
                            if has(b, x) && *e == self.rat(1i64.into(), 2i64.into()));
                        if is_sqrt && root.is_none() {
                            root = Some(term.args()[0].clone());
                        } else {
                            rest.push(term);
                        }
                    }
                    let Some(radicand) = root else {
                        return Ok(None);
                    };
                    let u = self.add_(rest);
                    if !has(&u, x) {
                        return Ok(None);
                    }
                    let gap = self.add_(vec![
                        radicand,
                        self.neg_(&self.pow_(&u, &self.int(2))),
                        self.int(-1),
                    ]);
                    if !self.expand(&gap)?.is_zero() {
                        return Ok(None);
                    }
                    changed = true;
                    Ok(Some(self.func_(Func::Asinh, vec![u])))
                }
                _ => Ok(None),
            }
        })?;
        Ok((changed && g != *f).then_some(g))
    }

    fn integrate_by_root_substitution(
        &self,
        f: &Expr,
        x: &Expr,
        kw: &EvalKw,
    ) -> Result<Option<Expr>> {
        let mut l: i64 = 1;
        for n in crate::traverse::post_order(std::slice::from_ref(f)) {
            let Node::Pow([b, e]) = n.node() else {
                continue;
            };
            if !has(&n, x) {
                continue;
            }
            match e.as_number() {
                Some(Number::Integer(_)) => {}
                Some(Number::Rational(r)) if b == x => {
                    let Some(q) = r.denom().to_i64() else {
                        return Ok(None);
                    };
                    l = num_integer::lcm(l, q);
                    if l > MAX_ROOT_INDEX {
                        return Ok(None);
                    }
                }
                // `b**g(x)` with `b` constant is transcendental over `x`.
                _ if !has(b, x) => {}
                // Any other algebraic (or symbolic) power of `x`.
                _ => return Ok(None),
            }
        }
        // Purely algebraic integrands (polynomials and rational functions in
        // the roots of x) already have answers from the other methods, in
        // forms the SymPy suite pins (test_issue_4884): only a transcendental
        // element of x makes the substitution worth trying first.
        let transcendental = || {
            crate::traverse::post_order(std::slice::from_ref(f))
                .iter()
                .any(|n| matches!(n.node(), Node::Func(_, _)) && has(n, x))
        };
        if l == 1 || !transcendental() {
            return Ok(None);
        }
        let t = self.dummy(Some("t"), &[], None)?;
        let h = self.mul_(vec![
            root_substitute(self, f, x, &t, l)?,
            self.int(l),
            self.pow_(&t, &self.int(l - 1)),
        ]);
        let opts = super::risch::integrate::RischOptions {
            conds: kw.conds,
            ..Default::default()
        };
        let attempt = super::dispatch::preserve_unported_hits(|| {
            super::risch::integrate::risch_integrate_separate(self, &h, &t, None, &opts)
        });
        let g = match attempt {
            Ok((g, i)) if i.is_zero() && !has_integral(&g) => g,
            Err(super::risch::RischError::Err(e)) if crate::recursion::is_recursion_error(&e) => {
                return Err(e);
            }
            _ => return Ok(None),
        };
        // The exact check: G'(t) - h(t) cancels to 0.
        let gap = self.add_(vec![
            super::risch::basics::diff(self, &g, &t)?,
            self.neg_(&h),
        ]);
        if !self.cancel(&gap, &[])?.is_zero() && !self.cancel(&self.expand(&gap)?, &[])?.is_zero() {
            return Ok(None);
        }
        let back = root_back_substitute(self, &g, x, &t, l)?;
        if has(&back, &t) {
            return Ok(None);
        }
        Ok(Some(back))
    }

    fn integrate_normal_forms(&self, f: &Expr, x: &Expr, kw: &EvalKw) -> Result<Option<Expr>> {
        use super::dispatch::DispatchContextInternal as _;
        if kw.special() || !crate::assume::commutes(f) {
            return Ok(None);
        }
        if let Some(r) = self.integrate_by_root_substitution(f, x, kw)? {
            return Ok(Some(r));
        }
        let Some(g) = self.integrand_normal_form(f, x)? else {
            return Ok(None);
        };
        let attempt = super::dispatch::preserve_unported_hits(|| self.eval_integral(&g, x, kw));
        match attempt {
            Ok(Some(r)) if !has_integral(&r) => Ok(Some(r)),
            Err(e) if crate::recursion::is_recursion_error(&e) => Err(e),
            _ => Ok(None),
        }
    }
}

/// `f` with `x = t**l`: `x**r` as `t**(l*r)`, `log(x**r)` as `l*r*log(t)`
/// for `0 < r <= 1` (exact for `|arg t| <= pi/l`).
fn root_substitute(c: &crate::Context, e: &Expr, x: &Expr, t: &Expr, l: i64) -> Result<Expr> {
    if e == x {
        return Ok(c.pow_(t, &c.int(l)));
    }
    let exponent_of_x = |e: &Expr| -> Option<Expr> {
        match e.node() {
            Node::Pow([b, r]) if b == x && r.as_number().is_some() => Some(r.clone()),
            _ if e == x => Some(c.one()),
            _ => None,
        }
    };
    match e.node() {
        Node::Pow([b, r]) if b == x && r.as_number().is_some() => {
            return Ok(c.pow_(t, &c.mul_(vec![c.int(l), r.clone()])));
        }
        Node::Func(Func::Log, args) => {
            if let Some(r) = exponent_of_x(&args[0]) {
                let positive_at_most_one =
                    c.is_gt(&r, &c.zero()) == Some(true) && c.is_gt(&r, &c.one()) == Some(false);
                if positive_at_most_one {
                    return Ok(c.mul_(vec![c.int(l), r, c.log1(t)]));
                }
            }
        }
        _ => {}
    }
    let args = crate::order::sympy_args(e);
    if args.is_empty() {
        return Ok(e.clone());
    }
    let mut new = Vec::with_capacity(args.len());
    for a in &args {
        new.push(root_substitute(c, a, x, t, l)?);
    }
    if new == args {
        return Ok(e.clone());
    }
    c.rebuild(e.node(), new)
}

/// `g` with `t = x**(1/l)`: `t**k` as `x**(k/l)` and `log(t)` as
/// `log(x)/l` (exact for every `x != 0` with the principal root).
fn root_back_substitute(c: &crate::Context, e: &Expr, x: &Expr, t: &Expr, l: i64) -> Result<Expr> {
    let inv = c.rat(1i64.into(), l.into());
    if e == t {
        return Ok(c.pow_(x, &inv));
    }
    match e.node() {
        Node::Pow([b, k]) if b == t && !has(k, t) => {
            return Ok(c.pow_(x, &c.mul_(vec![k.clone(), inv])));
        }
        Node::Func(Func::Log, args) if args[0] == *t => {
            return Ok(c.mul_(vec![inv, c.log1(x)]));
        }
        _ => {}
    }
    let args = crate::order::sympy_args(e);
    if args.is_empty() {
        return Ok(e.clone());
    }
    let mut new = Vec::with_capacity(args.len());
    for a in &args {
        new.push(root_back_substitute(c, a, x, t, l)?);
    }
    if new == args {
        return Ok(e.clone());
    }
    c.rebuild(e.node(), new)
}
