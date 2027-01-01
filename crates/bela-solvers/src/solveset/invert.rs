//! `_invert`, `invert_real`, `invert_complex`: `f(x) = y` reduced to
//! `g(x) in set_h`, with `g` simpler than `f`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::FancysetsImagesetContext as _;
use bela_sets::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use super::invert_range::{reachable_targets, without_zero};
use crate::assume::{Fact, facts};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::set_node::is_finiteset;
use crate::set_node::set_kind;
use crate::util::{exp_arg, func_inverse, has, is_trig_or_hyp};
use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};

/// `integer_log(n, b)` from `sympy.core.intfunc`.
fn integer_log_big(n: &BigInt, b: &BigInt) -> Result<(BigInt, bool)> {
    if b.is_negative() {
        let (e, t) = integer_log_big(&n.abs(), &-b)?;
        let odd = (&e % BigInt::from(2)).is_one();
        return Ok((e, t && odd == n.is_negative()));
    }
    if *b <= BigInt::one() {
        return Err(Error::InvalidArgument("base must be 2 or more".into()));
    }
    if n.is_negative() {
        if *b != BigInt::from(2) {
            return Ok((BigInt::zero(), false));
        }
        let (e, _) = integer_log_big(&-n, b)?;
        return Ok((e, false));
    }
    if n.is_zero() {
        return Err(Error::InvalidArgument("n cannot be 0".into()));
    }
    if n < b {
        return Ok((BigInt::zero(), n.is_one()));
    }
    let mut e = BigInt::zero();
    let mut v = BigInt::one();
    while &v * b <= *n {
        v *= b;
        e += 1;
    }
    Ok((e, v == *n))
}

#[cfg(test)]
#[path = "invert/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolvesetInvertContext {
    /// `_invert(f_x, y, x, domain)`.
    fn invert_dom(&self, f: &Expr, y: &Expr, x: &Expr, domain: &Expr) -> Result<(Expr, Expr)>;
    /// `invert_real(f_x, y, x)`.
    fn invert_real(&self, f: &Expr, y: &Expr, x: &Expr) -> Result<(Expr, Expr)>;
    /// `invert_complex(f_x, y, x, domain)`.
    fn invert_complex(&self, f: &Expr, y: &Expr, x: &Expr, domain: &Expr) -> Result<(Expr, Expr)>;
}

impl SolvesetInvertContext for crate::Context {
    fn invert_dom(&self, f: &Expr, y: &Expr, x: &Expr, domain: &Expr) -> Result<(Expr, Expr)> {
        if !matches!(x.node(), Node::Symbol(_)) {
            return Err(Error::InvalidArgument("x must be a symbol".into()));
        }
        if !self.free_symbols(f).contains(x) {
            return Err(Error::InvalidArgument(
                "Inverse of constant function doesn't exist".into(),
            ));
        }
        if self.free_symbols(y).contains(x) {
            return Err(Error::InvalidArgument(
                "y should be independent of x ".into(),
            ));
        }
        let ys = self.finite_set(vec![y.clone()], true)?;
        let (x1, s) = if self.is_real_domain(domain)? {
            self.invert_real_(f, &ys, x)?
        } else {
            self.invert_complex_(f, &ys, x)?
        };
        if x1 != *x {
            return Ok((x1, s));
        }
        if self.is_complexes(domain) {
            return Ok((x1, s));
        }
        if is_finiteset(&s) {
            let intersection = self.intersect2(&s, domain)?;
            // Validate the membership queries actually needed by this domain,
            // not every real subset: discrete predicates may remain unknown.
            if set_kind(&intersection) != Some(Compound::EmptySet) && self.is_real_domain(domain)? {
                self.check_real_error_inverse_candidates(&s, domain)?;
            }
            return Ok((x1, intersection));
        }
        if set_kind(domain) == Some(Compound::Reals) {
            return Ok((x1, s));
        }
        Ok((x1, self.intersect2(&s, domain)?))
    }
    fn invert_real(&self, f: &Expr, y: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
        self.invert_dom(f, y, x, &self.reals())
    }
    fn invert_complex(&self, f: &Expr, y: &Expr, x: &Expr, domain: &Expr) -> Result<(Expr, Expr)> {
        self.invert_dom(f, y, x, domain)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolvesetInvertContextInternal {
    /// `imageset(Lambda(n, body), set)`.
    fn img(&self, n: &Expr, body: &Expr, set: &Expr) -> Result<Expr>;
    /// Match the numeric `erfinv` domain error exposed by SymPy when it
    /// tests a finite inverse candidate for membership in a real domain.
    /// Keep this solver-local: `_invert_real` alone does not perform that
    /// intersection, and symbolic candidates must retain unknown membership.
    fn check_real_error_inverse_candidates(&self, candidates: &Expr, domain: &Expr) -> Result<()>;
    /// `_invert_real(f, g_ys, symbol)`.
    fn invert_real_(&self, f: &Expr, g_ys: &Expr, symbol: &Expr) -> Result<(Expr, Expr)>;
    /// The `Pow` case of `_invert_real`.
    fn invert_real_pow(
        &self,
        f: &Expr,
        base: &Expr,
        expo: &Expr,
        g_ys: &Expr,
        symbol: &Expr,
        n: &Expr,
    ) -> Result<Option<(Expr, Expr)>>;
    /// `exp(e) in g_ys` for an exponent `e` with `I` that is not real for
    /// real `symbol`: every branch of the logarithm is kept. `f` is the
    /// equation's own form of `exp(e)`; `None` for a real exponent.
    fn invert_real_periodic(
        &self,
        f: &Expr,
        e: &Expr,
        g_ys: &Expr,
        symbol: &Expr,
    ) -> Result<Option<(Expr, Expr)>>;
    /// The complex `z` with `exp(z)` in `g_ys`, for a finite set or an
    /// `ImageSet`.
    fn all_logarithms(&self, g_ys: &Expr) -> Result<Option<Expr>>;
    /// `real_root(n, expo)`: the `Piecewise` of `real_root` with a given
    /// index, evaluated.
    fn real_root_body(&self, n: &Expr, expo: &Expr) -> Result<Expr>;
    /// The integer `e` with `n == b**e`, and whether there is one. `None`
    /// unless `b` or `1/b` is an integer and `n` is rational.
    fn integer_log(&self, n: &Expr, b: &Expr) -> Result<Option<(Expr, bool)>>;
    /// `_invert_complex(f, g_ys, symbol)`.
    fn invert_complex_(&self, f: &Expr, g_ys: &Expr, symbol: &Expr) -> Result<(Expr, Expr)>;
    /// `_invert_abs(f, g_ys, symbol)`.
    fn invert_abs(&self, f: &Expr, g_ys: &Expr, symbol: &Expr) -> Result<(Expr, Expr)>;
    /// `values` under conditions on the parameters, as a `ConditionSet` over
    /// `g_x`, or over a placeholder when that is not a symbol.
    fn guarded_values(&self, g_x: &Expr, conditions: Vec<Expr>, values: &Expr) -> Result<Expr>;
    /// The positive members of `set`, whose logarithms are real. A finite set
    /// or one with a parameter stays: its members are looked at later.
    fn positive_part(&self, set: &Expr) -> Result<Expr>;
}

/// The union of what `invert` gives for each member of the finite set `ys`.
fn one_by_one(
    c: &crate::Context,
    ys: &Expr,
    invert: &dyn Fn(&Expr) -> Result<(Expr, Expr)>,
) -> Result<(Expr, Expr)> {
    let mut found: Option<(Expr, Expr)> = None;
    for y in c.elements(ys).to_vec() {
        let (g_x, values) = invert(&c.finite_set(vec![y], true)?)?;
        found = Some(match found {
            None => (g_x, values),
            Some((x, earlier)) if x == g_x => (x, c.union2(&earlier, &values)?),
            Some(_) => return Err(Error::NotImplemented(String::new())),
        });
    }
    found.ok_or_else(|| Error::NotImplemented(String::new()))
}

impl SolvesetInvertContextInternal for crate::Context {
    fn positive_part(&self, set: &Expr) -> Result<Expr> {
        if crate::set_node::is_finiteset_flag(set) || !self.free_symbols(set).is_empty() {
            return Ok(set.clone());
        }
        self.intersect2(set, &self.interval(&self.zero(), &self.oo(), true, true)?)
    }
    fn img(&self, n: &Expr, body: &Expr, set: &Expr) -> Result<Expr> {
        let lam = self.lambda1(n, body)?;
        self.imageset(&lam, vec![set.clone()])
    }
    fn guarded_values(&self, g_x: &Expr, conditions: Vec<Expr>, values: &Expr) -> Result<Expr> {
        let condition = self.and_or(true, conditions)?;
        let variable = if matches!(g_x.node(), Node::Symbol(_)) {
            g_x.clone()
        } else {
            self.dummy(Some("t"), &[], None)?
        };
        self.condition_set(&variable, &condition, values)
    }
    fn check_real_error_inverse_candidates(&self, candidates: &Expr, domain: &Expr) -> Result<()> {
        if set_kind(domain) == Some(Compound::Union) {
            // Union membership asks each constituent's predicate. In particular,
            // Complement(Reals, {0}) becomes a union of open intervals. Preserve
            // the empty-intersection shortcut separately for each constituent:
            // {0} beside Integers must not force numerical evaluation of an
            // otherwise unknown integer-membership query.
            for part in domain.args() {
                if set_kind(&self.intersect2(candidates, part)?) != Some(Compound::EmptySet) {
                    self.check_real_error_inverse_candidates(candidates, part)?;
                }
            }
            return Ok(());
        }
        if !matches!(
            set_kind(domain),
            Some(Compound::Reals | Compound::Interval | Compound::FiniteSet)
        ) {
            return Ok(());
        }
        for candidate in self.elements(candidates) {
            if !crate::assume::is_number(candidate) {
                continue;
            }
            for inv in crate::util::atoms_where(candidate, |e| {
                matches!(e.node(), Node::Func(Func::Erfinv, _))
            }) {
                let z = &inv.args()[0];
                let nonreal =
                    facts(z).extended_real() == Some(false) && facts(z).finite() == Some(true);
                let above = facts(&self.sub(z, &self.one())?).extended_positive() == Some(true);
                let below =
                    facts(&self.add([z.clone(), self.one()])?).extended_negative() == Some(true);
                if nonreal || above || below {
                    return Err(Error::InvalidArgument(
                        "erfinv(x) is defined only for -1 <= x <= 1".into(),
                    ));
                }
            }
        }
        Ok(())
    }
    fn invert_real_(&self, f: &Expr, g_ys: &Expr, symbol: &Expr) -> Result<(Expr, Expr)> {
        if f == symbol || set_kind(g_ys) == Some(Compound::EmptySet) {
            return Ok((symbol.clone(), g_ys.clone()));
        }
        let n = self.dummy(Some("n"), &[(Fact::Real, true)], None)?;
        if let Some(e) = exp_arg(f) {
            // `exp(g) = y` means `g in log(y) + 2*pi*I*Integers`; only a real
            // `g` drops the period. An exponent with `I` that is not real for
            // real `symbol` (`exp(I*x) = 1`) keeps every branch.
            if let Some(inverted) = self.invert_real_periodic(f, &e, g_ys, symbol)? {
                return Ok(inverted);
            }
            let ln = self.func(Func::Log, std::slice::from_ref(&n))?;
            return self.invert_real_(&e, &self.img(&n, &ln, &self.positive_part(g_ys)?)?, symbol);
        }
        if let Node::Func(func, args) = f.node()
            && let Some(inv) = func_inverse(*func)
            && !is_trig_or_hyp(f)
        {
            if args.len() > 1 {
                return Err(Error::InvalidArgument(
                    "Only functions with one argument are supported.".into(),
                ));
            }
            let (ys, conditions) = reachable_targets(self, *func, g_ys, true)?;
            if !conditions.is_empty() && self.elements(&ys).len() > 1 {
                // Each value has its own condition.
                return one_by_one(self, &ys, &|y| self.invert_real_(f, y, symbol));
            }
            let body = self.func(inv, std::slice::from_ref(&n))?;
            let (g_x, values) = self.invert_real_(&args[0], &self.img(&n, &body, &ys)?, symbol)?;
            if conditions.is_empty() {
                return Ok((g_x, values));
            }
            return Ok((g_x.clone(), self.guarded_values(&g_x, conditions, &values)?));
        }
        if let Node::Func(Func::Abs, a) = f.node() {
            return self.invert_abs(&a[0], g_ys, symbol);
        }
        if let Node::Add(_) = f.node() {
            let (g, h) = self.indep_add(f, symbol);
            if !g.is_zero() {
                let body = self.sub(&n, &g)?;
                return self.invert_real_(&h, &self.img(&n, &body, g_ys)?, symbol);
            }
        }
        if let Node::Mul(_) = f.node() {
            let (g, h) = self.indep_mul(f, symbol);
            if !g.is_one() {
                let body = self.div(&n, &g)?;
                return self.invert_real_(&h, &self.img(&n, &body, g_ys)?, symbol);
            }
        }
        if let Node::Pow([base, expo]) = f.node() {
            if let Some(r) = self.invert_real_pow(f, base, expo, g_ys, symbol, &n)? {
                return Ok(r);
            }
        }
        if is_trig_or_hyp(f) {
            return self.invert_trig_hyp_real(f, g_ys, symbol);
        }
        Ok((f.clone(), g_ys.clone()))
    }
    fn invert_real_pow(
        &self,
        f: &Expr,
        base: &Expr,
        expo: &Expr,
        g_ys: &Expr,
        symbol: &Expr,
        n: &Expr,
    ) -> Result<Option<(Expr, Expr)>> {
        let base_has = has(base, symbol);
        let expo_has = has(expo, symbol);
        let pos = || self.interval(&self.zero(), &self.oo(), false, false);
        if !expo_has {
            if facts(expo).rational() == Some(true) {
                // `b**(-p) = 0` has no solution.
                let nonzero;
                let g_ys = if facts(expo).negative() == Some(true) {
                    nonzero = without_zero(self, g_ys)?;
                    &nonzero
                } else {
                    g_ys
                };
                let (num, den) = self.as_numer_denom(expo);
                let two = self.int(2);
                let m2 = |e: &Expr| self.func(Func::Mod, &[e.clone(), two.clone()]);
                let (nm, dm) = (m2(&num)?, m2(&den)?);
                let even = |m: &Expr| m.is_zero();
                let odd = |m: &Expr| m.is_one();
                if even(&dm) && odd(&nm) && facts(&den).zero() == Some(false) {
                    let root = self.real_root_body(n, expo)?;
                    let ys = self.intersect2(g_ys, &pos()?)?;
                    let res = self.img(n, &root, &ys)?;
                    return self.invert_real_(base, &res, symbol).map(Some);
                }
                if odd(&dm) && !den.is_one() {
                    // In the real domain `b**(p/q)` (q > 1) is the principal
                    // power, real only for b >= 0 (b > 0 when p < 0), where it
                    // is nonnegative: not the real `q`-th root of `b**p`.
                    let negative = facts(expo).negative() == Some(true);
                    let ys = self.intersect2(
                        g_ys,
                        &self.interval(&self.zero(), &self.oo(), negative, true)?,
                    )?;
                    let root = self.real_root_body(n, expo)?;
                    let res = self.img(n, &root, &ys)?;
                    return self.invert_real_(base, &res, symbol).map(Some);
                }
                if odd(&dm) {
                    let root = self.real_root_body(n, expo)?;
                    // An even power is nonnegative: a negative member of an
                    // infinite target set (sin(x**2) = 0 gives n*pi) has no
                    // real preimage. Finite targets are filtered by the domain.
                    let ys = if even(&nm) && !is_finiteset(g_ys) {
                        self.intersect2(g_ys, &pos()?)?
                    } else {
                        g_ys.clone()
                    };
                    let res = self.img(n, &root, &ys)?;
                    if even(&nm) {
                        let neg = self.img(n, &self.neg(n)?, &res)?;
                        let both = self.union2(&res, &neg)?;
                        return self.invert_real_(base, &both, symbol).map(Some);
                    }
                    if odd(&nm) {
                        return self.invert_real_(base, &res, symbol).map(Some);
                    }
                }
            } else if facts(expo).irrational() == Some(true) {
                let root = self.real_root_body(n, expo)?;
                let ys = self.intersect2(g_ys, &pos()?)?;
                let res = self.img(n, &root, &ys)?;
                return self.invert_real_(base, &res, symbol).map(Some);
            }
        }
        if !base_has {
            let rhs = match g_ys.args().first() {
                Some(r) => r.clone(),
                None => return Ok(None),
            };
            let fb = facts(base);
            if fb.positive() == Some(true) {
                // `b**g = exp(g*log(b))`
                let e = self.mul([
                    expo.clone(),
                    self.func(Func::Log, std::slice::from_ref(base))?,
                ])?;
                if let Some(inverted) = self.invert_real_periodic(f, &e, g_ys, symbol)? {
                    return Ok(Some(inverted));
                }
                let ys = if is_finiteset(g_ys) {
                    let mut v = vec![];
                    for y in self.elements(g_ys).to_vec() {
                        v.push(self.log_base(&y, base)?);
                    }
                    self.finite_set(v, true)?
                } else {
                    let ln = self.func(Func::Log, std::slice::from_ref(n))?;
                    let lb = self.func(Func::Log, std::slice::from_ref(base))?;
                    let body = self.div(&ln, &lb)?;
                    self.img(n, &body, &self.positive_part(g_ys)?)?
                };
                return self.invert_real_(expo, &ys, symbol).map(Some);
            } else if fb.negative() == Some(true) {
                // Principal (-1)**g is exp(I*pi*g). Unlike the other
                // negative integer bases, its magnitude is constant; use
                // the periodic inverse rather than an integer logarithm.
                if base == &self.int(-1) {
                    let phase = self.mul([
                        self.special(Special::ImaginaryUnit),
                        self.pi(),
                        expo.clone(),
                    ])?;
                    return self.invert_real_periodic(f, &phase, g_ys, symbol);
                }
                if !is_finiteset(g_ys) {
                    return Ok(None);
                }
                if self.elements(g_ys).len() > 1 {
                    let one = |y: &Expr| self.invert_real_(f, y, symbol);
                    return one_by_one(self, g_ys, &one).map(Some);
                }
                // A power with a negative base is real at the integers alone.
                let Some((s, ok)) = self.integer_log(&rhs, base)? else {
                    return Ok(None);
                };
                if ok {
                    let fs = self.finite_set(vec![s], true)?;
                    return self.invert_real_(expo, &fs, symbol).map(Some);
                }
                return Ok(Some((expo.clone(), self.empty_set())));
            } else if fb.zero() == Some(true)
                && is_finiteset(g_ys)
                && self.elements(g_ys).len() == 1
                && facts(&rhs).zero() == Some(false)
            {
                // `0**g = 0` holds for all positive `g`.
                let one = self.relational(Compound::Equality, &rhs, &self.one())?;
                if crate::set_node::is_true(&one) {
                    let fs = self.finite_set(vec![self.zero()], true)?;
                    return self.invert_real_(expo, &fs, symbol).map(Some);
                } else if crate::set_node::is_false(&one) {
                    return Ok(Some((expo.clone(), self.empty_set())));
                }
            }
        }
        Ok(None)
    }
    fn invert_real_periodic(
        &self,
        f: &Expr,
        e: &Expr,
        g_ys: &Expr,
        symbol: &Expr,
    ) -> Result<Option<(Expr, Expr)>> {
        let has_i = crate::util::has_where(e, |a| {
            matches!(a.node(), Node::Special(Special::ImaginaryUnit))
        });
        if !has_i {
            return Ok(None);
        }
        let xr = self.dummy(Some("x"), &[(Fact::Real, true)], None)?;
        if facts(&self.subs(e, symbol, &xr)?).extended_real() == Some(true) {
            return Ok(None);
        }
        if let Some(logarithms) = self.all_logarithms(g_ys)? {
            let (g_x, values) = self.invert_complex_(e, &logarithms, symbol)?;
            if g_x == *symbol {
                return Ok(Some((g_x, self.intersect2(&values, &self.reals())?)));
            }
        }
        Ok(Some((f.clone(), g_ys.clone())))
    }
    fn real_root_body(&self, n: &Expr, expo: &Expr) -> Result<Expr> {
        let inv = self.pow(expo, &self.int(-1))?;
        let root = self.pow(n, &inv)?;
        let eq = |a: &Expr, b: &Expr| self.relational(Compound::Equality, a, b);
        let c1 = self.and_or(
            false,
            vec![eq(expo, &self.one())?, eq(expo, &self.int(-1))?],
        )?;
        let s = self.func(Func::Sign, std::slice::from_ref(n))?;
        let a = self.func(Func::Abs, std::slice::from_ref(n))?;
        let e2 = self.mul([s, self.pow(&a, &inv)?])?;
        let im = self.func(Func::Im, std::slice::from_ref(n))?;
        let m = self.func(Func::Mod, &[expo.clone(), self.int(2)])?;
        let c2 = self.and_or(true, vec![eq(&im, &self.zero())?, eq(&m, &self.one())?])?;
        let pairs = vec![(root.clone(), c1), (e2, c2), (root, self.boolean(true))];
        let pairs = pairs
            .into_iter()
            .map(|(e, c)| self.expr_cond_pair_new(&e, &c))
            .collect::<Result<Vec<_>>>()?;
        self.func(Func::Piecewise, &pairs)
    }
    fn integer_log(&self, n: &Expr, b: &Expr) -> Result<Option<(Expr, bool)>> {
        // An integer as it is, and `1/k` as `k` with the exponent's sign.
        let whole = |v: &Expr| {
            let (numer, denom) = v.as_number()?.as_fraction()?;
            if denom.is_one() {
                Some(Some((numer.to_big(), 1)))
            } else if numer.abs().is_one() {
                Some(Some((numer.to_big() * denom.to_big(), -1)))
            } else {
                Some(None)
            }
        };
        let (Some(n), Some(Some((b, side)))) = (whole(n), whole(b)) else {
            return Ok(None);
        };
        // No power of an integer is a fraction such as 2/3.
        let Some((n, sign)) = n else {
            return Ok(Some((self.zero(), false)));
        };
        if n.is_zero() {
            return Ok(Some((self.zero(), false)));
        }
        let (e, ok) = integer_log_big(&n, &b)?;
        Ok(Some((
            self.integer(Integer::from_big(e * (side * sign))),
            ok,
        )))
    }
    fn invert_complex_(&self, f: &Expr, g_ys: &Expr, symbol: &Expr) -> Result<(Expr, Expr)> {
        if f == symbol || set_kind(g_ys) == Some(Compound::EmptySet) {
            return Ok((symbol.clone(), g_ys.clone()));
        }
        let n = self.dummy(Some("n"), &[], None)?;
        if let Node::Add(_) = f.node() {
            let (g, h) = self.indep_add(f, symbol);
            if !g.is_zero() {
                let body = self.sub(&n, &g)?;
                return self.invert_complex_(&h, &self.img(&n, &body, g_ys)?, symbol);
            }
        }
        if let Node::Mul(_) = f.node() {
            let (g, h) = self.indep_mul(f, symbol);
            if !g.is_one() {
                if matches!(
                    g.node(),
                    Node::Special(
                        Special::NegativeInfinity | Special::ComplexInfinity | Special::Infinity
                    )
                ) {
                    return Ok((h, self.empty_set()));
                }
                let body = self.div(&n, &g)?;
                return self.invert_complex_(&h, &self.img(&n, &body, g_ys)?, symbol);
            }
        }
        if let Node::Pow([base, expo]) = f.node() {
            let zero = self.finite_set(vec![self.zero()], true)?;
            if matches!(
                expo.as_number(),
                Some(Number::Integer(_) | Number::Rational(_))
            ) && self.set_eq(g_ys, &zero)
                && facts(expo).positive() == Some(true)
            {
                return self.invert_complex_(base, g_ys, symbol);
            }
        }
        if let Node::Func(func, args) = f.node()
            && let Some(inv) = func_inverse(*func)
            && !is_trig_or_hyp(f)
            && *func != Func::Exp
        {
            if args.len() > 1 {
                return Err(Error::InvalidArgument(
                    "Only functions with one argument are supported.".into(),
                ));
            }
            let (ys, conditions) = reachable_targets(self, *func, g_ys, false)?;
            if !conditions.is_empty() && self.elements(&ys).len() > 1 {
                // Each value has its own condition.
                return one_by_one(self, &ys, &|y| self.invert_complex_(f, y, symbol));
            }
            let body = self.func(inv, std::slice::from_ref(&n))?;
            let (g_x, values) =
                self.invert_complex_(&args[0], &self.img(&n, &body, &ys)?, symbol)?;
            if conditions.is_empty() {
                return Ok((g_x, values));
            }
            return Ok((g_x.clone(), self.guarded_values(&g_x, conditions, &values)?));
        }
        if let Some(e) = exp_arg(f)
            && let Some(logarithms) = self.all_logarithms(g_ys)?
        {
            return self.invert_complex_(&e, &logarithms, symbol);
        }
        if is_trig_or_hyp(f) {
            return self.invert_trig_hyp_complex(f, g_ys, symbol);
        }
        Ok((f.clone(), g_ys.clone()))
    }
    fn all_logarithms(&self, g_ys: &Expr) -> Result<Option<Expr>> {
        let n = self.dummy(Some("n"), &[], None)?;
        let i = self.imaginary_unit();
        let pi = self.special(Special::Pi);
        if crate::set_node::is_imageset(g_ys) {
            let lam = &g_ys.args()[0];
            let g_expr = self.lambda_expr(lam)?;
            let g_vars = self.lambda_variables(lam)?;
            let k = self.dummy(Some(&format!("k{}", g_vars.len())), &[], None)?;
            let mut vars1 = vec![k.clone()];
            vars1.extend(g_vars.iter().cloned());
            let argx = self.func(Func::Arg, std::slice::from_ref(&g_expr))?;
            let absx = self.func(Func::Abs, std::slice::from_ref(&g_expr))?;
            let two_k_pi = self.mul([self.int(2), k, pi])?;
            let body = self.add([
                self.mul([i, self.add([two_k_pi, argx])?])?,
                self.func(Func::Log, &[absx])?,
            ])?;
            let sig = self.tuple_(vec![self.tuple_(vars1.clone())]);
            let lam = self.lambda_new(&sig, &body)?;
            let integers = self.set_singleton(Compound::Integers);
            let base = &g_ys.args()[1];
            let mut bases = vec![integers.clone()];
            match set_kind(base) {
                Some(Compound::ProductSet) if base.args().len() == g_vars.len() => {
                    bases.extend(base.args().iter().cloned());
                }
                _ if g_vars.len() == 1 => bases.push(base.clone()),
                _ => bases.extend(vec![integers; g_vars.len()]),
            }
            let base = self.product_set(bases)?;
            let invs = self.imageset(&lam, vec![base])?;
            return self.set_union(vec![invs], true).map(Some);
        } else if is_finiteset(g_ys) {
            let mut parts = vec![];
            for gy in self.elements(g_ys).to_vec() {
                if gy.is_zero() {
                    continue;
                }
                let argx = self.func(Func::Arg, std::slice::from_ref(&gy))?;
                let absx = self.func(Func::Abs, std::slice::from_ref(&gy))?;
                let two_n_pi = self.mul([self.int(2), n.clone(), pi.clone()])?;
                let body = self.add([
                    self.mul([i.clone(), self.add([two_n_pi, argx])?])?,
                    self.func(Func::Log, &[absx])?,
                ])?;
                parts.push(self.img(&n, &body, &self.set_singleton(Compound::Integers))?);
            }
            return self.set_union(parts, true).map(Some);
        }
        Ok(None)
    }
    fn invert_abs(&self, f: &Expr, g_ys: &Expr, symbol: &Expr) -> Result<(Expr, Expr)> {
        if !crate::set_node::is_finiteset_flag(g_ys) {
            let pos = self.interval(&self.zero(), &self.oo(), false, false)?;
            let pos = self.set_intersection(vec![g_ys.clone(), pos], true)?;
            let parg = self.invert_real_(f, &pos, symbol)?;
            let narg = self.invert_real_(&self.neg(f)?, &pos, symbol)?;
            if parg.0 != narg.0 {
                return Err(Error::NotImplemented(String::new()));
            }
            return Ok((parg.0, self.union2(&narg.1, &parg.1)?));
        }
        let (mut known, mut unknown) = (vec![], vec![]);
        for a in self.elements(g_ys).to_vec() {
            // An absolute value takes no negative one, but it can be 0.
            let is_number = matches!(a.node(), Node::Number(_))
                || matches!(a.node(), Node::Special(s) if s.is_number_class());
            match facts(&a).nonnegative() {
                Some(false) => {}
                Some(true) if is_number || facts(&a).positive() == Some(true) => known.push(a),
                _ => unknown.push(a),
            }
        }
        let n = self.dummy(Some("n"), &[(Fact::Real, true)], None)?;
        let both = |values: Vec<Expr>| {
            let values = self.finite_set(values, true)?;
            let negative = self.img(&n, &self.neg(&n)?, &values)?;
            self.invert_real_(f, &self.union2(&values, &negative)?, symbol)
        };
        if known.is_empty() && unknown.is_empty() {
            return Ok((symbol.clone(), self.empty_set()));
        }
        // Each value that can be negative has its own condition.
        let nonnegative = self.interval(&self.zero(), &self.oo(), false, false)?;
        let guarded = |y: &Expr| {
            let a = self.elements(y)[0].clone();
            let condition = self.contains_new(&a, &nonnegative, true)?;
            let (g_x, values) = both(vec![a])?;
            if crate::set_node::is_true(&condition) {
                return Ok((g_x, values));
            }
            if !matches!(g_x.node(), Node::Symbol(_)) {
                return Err(Error::InvalidArgument(format!(
                    "`{}` is not symbol-like",
                    crate::display::to_str(&g_x)
                )));
            }
            let values = self.condition_set(&g_x, &condition, &values)?;
            Ok((g_x, values))
        };
        if unknown.is_empty() {
            return both(known);
        }
        let others = one_by_one(self, &self.finite_set(unknown, true)?, &guarded)?;
        if known.is_empty() {
            return Ok(others);
        }
        let (g_x, values) = both(known)?;
        if g_x != others.0 {
            return Err(Error::NotImplemented(String::new()));
        }
        Ok((g_x, self.union2(&values, &others.1)?))
    }
}
