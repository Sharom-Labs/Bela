//! Exact one-sided germs of functions that jump, before they are composed with
//! other functions.

use super::*;
use crate::hash::ExprMap;

/// The largest argument of a rounding function whose germ is examined.
const NODES: usize = 64;

/// A rounded subexpression is not continuous at an integer threshold, a
/// `Heaviside` or `Piecewise` not where its condition changes. Replace each by
/// an expression equal throughout the punctured half-interval, not by its
/// value at the center (or even by its one-sided limit: a fractional part
/// still varies, which matters in an indeterminate power). `None` where one
/// can't be decided.
pub(super) fn replace(
    c: &Context,
    e: &Expr,
    x: &Expr,
    at: &Expr,
    dir: &str,
) -> Result<Option<Expr>> {
    let at_infinity = *at == c.oo();
    if !jumps(e, x) || !at_infinity && facts(at).real() != Some(true) || !matches!(dir, "+" | "-") {
        return Ok(Some(e.clone()));
    }
    // The walk below is an arithmetic rewrite, not a scoped substitution.
    let mut opaque: ExprMap<Expr> = ExprMap::default();
    let mut back: ExprMap<Expr> = ExprMap::default();
    for n in post_order(std::slice::from_ref(e)) {
        let Node::Compound(kind, _) = n.node() else {
            continue;
        };
        if matches!(
            kind,
            Compound::ExprCondPair | Compound::Tuple | Compound::TupleArg
        ) || kind.is_boolean()
            || kind.is_relational()
        {
            continue;
        }
        if has(&n, x) && c.free_symbols(&n).contains(x) && jumps(&n, x) {
            return Ok(None);
        }
        let held = c.new_dummy(None, &[]);
        back.insert(held.clone(), n.clone());
        opaque.insert(n, held);
    }
    let held = |e: &Expr, map: &ExprMap<Expr>| {
        if map.is_empty() {
            e.clone()
        } else {
            c.xreplace_one(e, map)
        }
    };
    let e = held(e, &opaque);
    let side = Side::new(c, x, at, dir)?;
    let mut undecided = false;
    let value = c.replace_walk_shared(&e, false, &mut |node| {
        let found = side.germ(node)?;
        undecided |= matches!(found, Germ::Undecided);
        Ok(match found {
            Germ::Same(value) => Some(value),
            _ => None,
        })
    })?;
    Ok((!undecided).then(|| held(&value, &back)))
}

/// What is known of a function next to the point.
enum Germ {
    /// It is equal to this expression.
    Same(Expr),
    /// It isn't one that jumps, or its limit is found without this.
    Other,
    Undecided,
}

/// The points `near`, a function of `t > 0`, on one side of `at`.
struct Side<'a> {
    c: &'a Context,
    x: &'a Expr,
    at: &'a Expr,
    dir: &'a str,
    t: Expr,
    near: Expr,
}

/// The limit of an expression with a jump that can't be decided, where that
/// doesn't matter: a bounded factor beside one that tends to zero.
pub(super) fn squeezed(
    c: &Context,
    e: &Expr,
    x: &Expr,
    at: &Expr,
    dir: &str,
) -> Result<Option<Expr>> {
    if (*at != c.oo() && facts(at).real() != Some(true)) || !matches!(dir, "+" | "-") {
        return Ok(None);
    }
    Side::new(c, x, at, dir)?.squeezed(e)
}

impl<'a> Side<'a> {
    fn new(c: &'a Context, x: &'a Expr, at: &'a Expr, dir: &'a str) -> Result<Self> {
        let t = c.new_dummy(None, &[(Fact::Positive, true)]);
        let near = if *at == c.oo() {
            c.div_r(&c.one(), &t)?
        } else if dir == "-" {
            c.sub_r(at, &t)?
        } else {
            c.add2_(at, &t)
        };
        Ok(Side {
            c,
            x,
            at,
            dir,
            t,
            near,
        })
    }
}

impl Side<'_> {
    fn squeezed(&self, e: &Expr) -> Result<Option<Expr>> {
        let Side { c, x, .. } = *self;
        if !jumps(e, x) {
            let value = self.limit(e)?;
            return Ok(value.filter(|v| finite(v) == Some(true) && !has_illegal(v)));
        }
        match e.node() {
            Node::Add(terms) => {
                let mut rest = vec![];
                for term in terms {
                    if !jumps(term, x) || !self.is_bounded(term)? {
                        rest.push(term.clone());
                    }
                }
                if !rest.is_empty()
                    && rest.len() < terms.len()
                    && let Some(value) = self.limit(&c.add_r(rest)?)?
                    && (value == c.oo() || value == c.neg_oo())
                {
                    return Ok(Some(value));
                }
                let mut sum = vec![];
                for term in terms {
                    let value = match self.squeezed(term)? {
                        None => self.limit(term)?.filter(|v| finite(v) == Some(true)),
                        value => value,
                    };
                    match value {
                        Some(value) => sum.push(value),
                        None => return Ok(None),
                    }
                }
                Ok(Some(c.add_r(sum)?))
            }
            Node::Mul(factors) => {
                let mut rest = vec![];
                for factor in factors {
                    if !jumps(factor, x) || !self.is_bounded(factor)? {
                        rest.push(factor.clone());
                    }
                }
                if rest.len() == factors.len() {
                    return Ok(None);
                }
                let rest = self.squeezed(&c.mul_r(rest)?)?;
                Ok(rest.filter(|v| zero(v) == Some(true)))
            }
            Node::Func(f @ (Func::Exp | Func::Sin | Func::Cos | Func::Atan | Func::Tanh), a) => {
                match self.squeezed(&a[0])? {
                    Some(value) => Ok(Some(c.func_r(*f, vec![value])?)),
                    None => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }
    /// Whether a function is shown to be bounded next to the point.
    fn is_bounded(&self, e: &Expr) -> Result<bool> {
        use Func::*;
        let all = |args: &[Expr]| -> Result<bool> {
            for a in args {
                if !self.is_bounded(a)? {
                    return Ok(false);
                }
            }
            Ok(true)
        };
        if !has(e, self.x) {
            return Ok(finite(e) == Some(true));
        }
        match e.node() {
            Node::Add(args) | Node::Mul(args) => all(args),
            Node::Pow([base, power]) => Ok(facts(power).integer() == Some(true)
                && facts(power).nonnegative() == Some(true)
                && self.is_bounded(base)?),
            Node::Func(Sin | Cos | Tanh | Sech | Atan | Acot | Erf | Erfc | Sign | Frac, args) => {
                self.is_real(&args[0])
            }
            Node::Func(Heaviside, args) => Ok(self.is_real(&args[0])? && all(&args[1..])?),
            Node::Func(Floor | Ceiling | Abs, args) => all(args),
            _ => Ok(false),
        }
    }
    fn germ(&self, node: &Expr) -> Result<Germ> {
        let Side { c, x, .. } = *self;
        let Node::Func(f, args) = node.node() else {
            return Ok(Germ::Other);
        };
        if !has(node, x) {
            return Ok(Germ::Other);
        }
        match f {
            Func::Floor | Func::Ceiling | Func::Frac => {
                let arg = &args[0];
                let n = match self.rounded(arg, *f == Func::Ceiling)? {
                    Germ::Same(n) => n,
                    other => return Ok(other),
                };
                Ok(Germ::Same(if *f == Func::Frac {
                    c.sub_r(arg, &n)?
                } else {
                    n
                }))
            }
            // `p - q*floor(p/q)`
            Func::Mod => {
                let (p, q) = (&args[0], &args[1]);
                let ratio = c.div_r(p, q)?;
                if !has(q, x)
                    && self.is_real(&ratio)?
                    && self
                        .limit(&ratio)?
                        .is_some_and(|v| infinite(&v) == Some(true))
                {
                    // The parts grow, but not their difference.
                    let part = c.func_r(Func::Frac, vec![ratio])?;
                    return Ok(Germ::Same(c.mul_r(vec![q.clone(), part])?));
                }
                Ok(match self.rounded(&ratio, false)? {
                    Germ::Same(n) => Germ::Same(c.sub_r(p, &c.mul_r(vec![q.clone(), n])?)?),
                    other => other,
                })
            }
            Func::Heaviside => Ok(match self.sign(&args[0])? {
                Some(1) => Germ::Same(c.one()),
                Some(-1) => Germ::Same(c.zero()),
                Some(_) if args.len() > 1 => Germ::Same(args[1].clone()),
                _ => self.unknown(&args[0]),
            }),
            Func::Piecewise => self.branch(node),
            Func::Acot | Func::Atan => self.quarter_turn(*f, &args[0]),
            _ => Ok(Germ::Other),
        }
    }
    /// `acot` jumps where its argument passes zero, and `atan` where it passes
    /// infinity: for a real `u`, `atan(u) + atan(1/u)` is `sign(u)*pi/2`.
    fn quarter_turn(&self, f: Func, u: &Expr) -> Result<Germ> {
        let Side { c, x, at, .. } = *self;
        if *at == c.oo() || !turns(f, u, x) || !self.is_real(u)? {
            return Ok(Germ::Other);
        }
        let inverse = c.div_r(&c.one(), u)?;
        let small = if f == Func::Acot { u } else { &inverse };
        if self.limit(small)?.is_none_or(|v| zero(&v) != Some(true)) {
            return Ok(Germ::Other);
        }
        Ok(match self.sign_at_zero(small)? {
            Some(s @ (1 | -1)) => {
                let quarter = c.mul_(vec![
                    c.rat(i64::from(s).into(), 2.into()),
                    c.special(Special::Pi),
                ]);
                let rest = c.func_r(Func::Atan, vec![small.clone()])?;
                Germ::Same(c.sub_r(&quarter, &rest)?)
            }
            Some(_) => Germ::Other,
            None => self.unknown(u),
        })
    }
    /// For an argument with another symbol nothing is known, and the generic
    /// limit is kept.
    fn unknown(&self, e: &Expr) -> Germ {
        if self.c.free_symbols(e).iter().all(|s| s == self.x) {
            Germ::Undecided
        } else {
            Germ::Other
        }
    }
    /// The floor (or ceiling) of `arg` next to the point.
    fn rounded(&self, arg: &Expr, up: bool) -> Result<Germ> {
        let Side { c, x, .. } = *self;
        if !has(arg, x) {
            return Ok(Germ::Other);
        }
        let Some(mid) = self.limit(arg)? else {
            return Ok(self.unknown(arg));
        };
        if infinite(&mid) == Some(true) || crate::calculus::accumbounds::is_accum(&mid) {
            return Ok(Germ::Other);
        }
        if facts(&mid).real() != Some(true) || !self.is_real(arg)? {
            return Ok(self.unknown(arg));
        }
        Ok(match facts(&mid).integer() {
            Some(false) => {
                let round = if up { Func::Ceiling } else { Func::Floor };
                Germ::Same(c.func_r(round, vec![mid])?)
            }
            Some(true) => match self.sign_at_zero(&c.sub_r(arg, &mid)?)? {
                Some(1) if up => Germ::Same(c.add2_(&mid, &c.one())),
                Some(-1) if !up => Germ::Same(c.sub_r(&mid, &c.one())?),
                Some(_) => Germ::Same(mid),
                None => Germ::Undecided,
            },
            None => {
                // Digits show that it lies between two integers.
                let below = c.func_r(Func::Floor, vec![mid.clone()])?;
                let above = c.add2_(&below, &c.one());
                let between = below.as_number().is_some()
                    && positive(&c.sub_r(&mid, &below)?) == Some(true)
                    && positive(&c.sub_r(&above, &mid)?) == Some(true);
                if between {
                    Germ::Same(if up { above } else { below })
                } else {
                    Germ::Undecided
                }
            }
        })
    }
    /// The branch of a `Piecewise` that holds next to the point.
    fn branch(&self, node: &Expr) -> Result<Germ> {
        let Side { c, x, at, .. } = *self;
        // The other branches must go, even if this one is what substitution
        // finds: the generic limit of a composition takes the last one.
        let conditions = |test: &dyn Fn(&Expr) -> bool| {
            let mut pairs = node.args().iter();
            pairs.any(|pair| c.free_symbols(&pair.args()[1]).iter().any(test))
        };
        if !conditions(&|s| s == x) {
            return Ok(Germ::Other);
        }
        for pair in node.args() {
            match self.holds(&pair.args()[1])? {
                Some(true) => return Ok(Germ::Same(pair.args()[0].clone())),
                Some(false) => (),
                None => break,
            }
        }
        let (moved, back) = if *at == c.oo() {
            let inverse = c.div_r(&c.one(), x)?;
            (inverse.clone(), inverse)
        } else {
            (c.add_r(vec![x.clone(), at.clone()])?, c.sub_r(x, at)?)
        };
        let cdir = c.int(if self.dir == "-" && *at != c.oo() {
            -1
        } else {
            1
        });
        let near = c.subs1(node, x, &moved)?;
        let branch = match near.node() {
            Node::Func(Func::Piecewise, _) => c.piecewise_germ_branch(&near, x, &cdir, true),
            _ => Some(near),
        };
        Ok(match branch {
            Some(branch) => Germ::Same(c.subs1(&branch, x, &back)?),
            None if conditions(&|s| s != x) => Germ::Other,
            None => Germ::Undecided,
        })
    }
    /// Whether `condition` is true next to the point.
    fn holds(&self, condition: &Expr) -> Result<Option<bool>> {
        use Compound::*;
        let kind = match condition.node() {
            Node::Special(Special::True) => return Ok(Some(true)),
            Node::Special(Special::False) => return Ok(Some(false)),
            Node::Compound(kind, _) => *kind,
            _ => return Ok(None),
        };
        let args = condition.args();
        if matches!(kind, And | Or) {
            let mut all_known = true;
            for a in args {
                match self.holds(a)? {
                    Some(value) if value == (kind == Or) => return Ok(Some(value)),
                    Some(_) => (),
                    None => all_known = false,
                }
            }
            return Ok(all_known.then_some(kind == And));
        }
        if kind == Not {
            return Ok(self.holds(&args[0])?.map(|value| !value));
        }
        if !kind.is_relational() || args.len() != 2 {
            return Ok(None);
        }
        let Some(sign) = self.sign(&self.c.sub_r(&args[0], &args[1])?)? else {
            return Ok(None);
        };
        Ok(match kind {
            Equality => Some(sign == 0),
            Unequality => Some(sign != 0),
            StrictLessThan => Some(sign < 0),
            LessThan => Some(sign <= 0),
            StrictGreaterThan => Some(sign > 0),
            GreaterThan => Some(sign >= 0),
            _ => None,
        })
    }
    /// The limit of `e`, by substitution where it is analytic.
    fn limit(&self, e: &Expr) -> Result<Option<Expr>> {
        let Side { c, x, at, dir, .. } = *self;
        if *at != c.oo() && c.asymptotic_is_meromorphic(e, x, at)? == Some(true) {
            let value = c.subs1(e, x, at)?;
            if facts(&value).real() == Some(true) {
                return Ok(Some(value));
            }
        }
        match c.asymptotic_limit(e, x, at, dir) {
            Ok(value) if is_limit(&value) || has(&value, x) => Ok(None),
            Ok(value) => Ok(Some(value)),
            Err(err) if crate::recursion::is_recursion_error(&err) => Err(err),
            Err(Error::Foreign(err)) => Err(Error::Foreign(err)),
            Err(_) => Ok(None),
        }
    }
    /// Whether `e` is shown to be real next to the point. A continuous
    /// complex function can have a real limit, but is rounded in both parts.
    fn is_real(&self, e: &Expr) -> Result<bool> {
        if post_order(std::slice::from_ref(e)).len() > NODES {
            return Ok(false);
        }
        self.real_node(e)
    }
    fn real_node(&self, e: &Expr) -> Result<bool> {
        use Func::*;
        let Side { c, x, .. } = *self;
        if e == x || facts(&c.subs1(e, x, &self.near)?).extended_real() == Some(true) {
            return Ok(true);
        }
        if !has(e, x) {
            return Ok(false);
        }
        let all = |args: &[Expr]| -> Result<bool> {
            for a in args {
                if !self.real_node(a)? {
                    return Ok(false);
                }
            }
            Ok(true)
        };
        match e.node() {
            Node::Add(args) | Node::Mul(args) => all(args),
            Node::Pow([base, power]) => {
                if facts(power).integer() == Some(true) {
                    return self.real_node(base);
                }
                Ok(self.real_node(power)?
                    && self.real_node(base)?
                    && self.sign(base)?.is_some_and(|s| s > 0))
            }
            Node::Func(Log, args) if args.len() == 1 => {
                Ok(self.real_node(&args[0])? && self.sign(&args[0])? == Some(1))
            }
            Node::Func(
                Exp | Sin | Cos | Tan | Cot | Sec | Csc | Sinh | Cosh | Tanh | Coth | Sech | Csch
                | Asinh | Atan | Acot | Abs | Sign | Floor | Ceiling | Frac | Heaviside | Sinc
                | Erf | Erfc | Erfi | Si | Shi | Max | Min | Gamma | Digamma | Factorial | Fresnels
                | Fresnelc | Airyai | Airybi,
                args,
            ) => all(args),
            Node::Func(Zeta, args) if args.len() == 1 => all(args),
            Node::Func(Asin | Acos | Atanh, args) => {
                let one = c.one();
                Ok(self.real_node(&args[0])?
                    && self.sign(&c.sub_r(&one, &args[0])?)? == Some(1)
                    && self.sign(&c.add2_(&one, &args[0]))? == Some(1))
            }
            _ => Ok(false),
        }
    }
    /// The sign of `u` next to the point, if it is real there and has one.
    fn sign(&self, u: &Expr) -> Result<Option<i8>> {
        if !self.is_real(u)? {
            return Ok(None);
        }
        let Some(value) = self.limit(u)? else {
            return Ok(None);
        };
        match (positive(&value), negative(&value), zero(&value)) {
            _ if value == self.c.oo() => Ok(Some(1)),
            _ if value == self.c.neg_oo() => Ok(Some(-1)),
            (Some(true), ..) => Ok(Some(1)),
            (_, Some(true), _) => Ok(Some(-1)),
            (.., Some(true)) => self.sign_at_zero(u),
            _ => Ok(None),
        }
    }
    /// The sign of a real `u` that tends to zero.
    fn sign_at_zero(&self, u: &Expr) -> Result<Option<i8>> {
        let Side { c, x, at, dir, .. } = *self;
        let sign = |e: &Expr| match (zero(e), positive(e), negative(e)) {
            (Some(true), ..) => Some(0),
            (_, Some(true), _) => Some(1),
            (.., Some(true)) => Some(-1),
            _ => None,
        };
        let ray = c.subs1(u, x, &self.near)?;
        if let Some(s) = sign(&ray) {
            return Ok(Some(s));
        }
        // A zero that isn't written as one has no leading term to find.
        let sample = c.subs1(&ray, &self.t, &c.rat(1.into(), 7.into())).ok();
        let vanishes = sample
            .and_then(|v| crate::numeric::complex_value(&v))
            .is_none_or(|v| v.norm() < 1e-12);
        if vanishes && let Some(s) = sign(&c.simplify(&ray, Default::default())?) {
            return Ok(Some(s));
        }
        if *at != c.oo() && c.asymptotic_is_meromorphic(u, x, at)? == Some(true) {
            let found = leading_sign(c, u, x, at, dir == "-")?;
            if found.is_some() {
                return Ok(found);
            }
        }
        // `u = coefficient*t**power*(1 + o(1))`
        if let Ok((coefficient, power)) = c.asymptotic_leadterm(&ray, &self.t, None, &c.one())
            && !has(&coefficient, &self.t)
            && positive(&power) == Some(true)
            && let Some(s @ (1 | -1)) = sign(&coefficient)
        {
            return Ok(Some(s));
        }
        if !vanishes && let Some(s) = sign(&c.simplify(&ray, Default::default())?) {
            return Ok(Some(s));
        }
        // A coefficient with a logarithm, or an exponential: the inverse
        // tends to one of the infinities.
        Ok(match self.limit(&c.div_r(&c.one(), u)?)? {
            Some(v) if v == c.oo() => Some(1),
            Some(v) if v == c.neg_oo() => Some(-1),
            _ => None,
        })
    }
}

/// Whether `e` has a function that jumps with `x`.
pub(super) fn jumps(e: &Expr, x: &Expr) -> bool {
    crate::traverse::any_post_order(std::slice::from_ref(e), |n| {
        let Node::Func(f, args) = n.node() else {
            return false;
        };
        let jump = match f {
            Func::Floor
            | Func::Ceiling
            | Func::Frac
            | Func::Mod
            | Func::Heaviside
            | Func::Piecewise => true,
            Func::Acot | Func::Atan => turns(*f, &args[0], x),
            _ => false,
        };
        jump && has(n, x)
    })
}

/// Whether `f(u)`, an `acot` or `atan`, may pass from one end of its values to
/// the other: an `atan` only where `u` has a denominator with `x`.
fn turns(f: Func, u: &Expr, x: &Expr) -> bool {
    has(u, x)
        && (f == Func::Acot
            || crate::traverse::any_post_order(std::slice::from_ref(u), |n| {
                matches!(n.node(), Node::Pow([base, power])
                    if has(base, x) && facts(power).negative() == Some(true))
            }))
}

/// For an analytic real germ, the first nonzero derivative fixes the sign
/// of its change. Unknown derivatives are not treated as zero.
fn leading_sign(c: &Context, arg: &Expr, x: &Expr, at: &Expr, left: bool) -> Result<Option<i8>> {
    let mut d = arg.clone();
    for k in 1..=8 {
        d = c.diff1(&d, x)?;
        if zero(&d) == Some(true) {
            return Ok(Some(0));
        }
        let coefficient = c.subs1(&d, x, at)?;
        if zero(&coefficient) == Some(true) {
            continue;
        }
        let sign = match (
            facts(&coefficient).positive(),
            facts(&coefficient).negative(),
        ) {
            (Some(true), _) => 1,
            (_, Some(true)) => -1,
            _ => return Ok(None),
        };
        return Ok(Some(if left && k % 2 != 0 { -sign } else { sign }));
    }
    Ok(None)
}
