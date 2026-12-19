//! Checked real-axis comparisons of asymptotic germs. The general limit
//! engine proposes a ratio limit; a result is not evidence by itself. Exact
//! orders and elementary estimates provide independent certificates here.
use num_rational::BigRational;
use bela_core::assume::{Fact, facts};
use bela_core::{Compound, Context, Expr, Func, Node, Number, Result, Special};
use bela_polytools::options::{PolyOpts, domain_from_name};
use bela_polytools::prelude::OptionsConstructContextInternal as _;

use super::limits::AsymptoticLimitsContext as _;

#[derive(Clone, Copy, Debug)]
pub enum Relation {
    Less,
    AtMost,
    Same,
    Equivalent,
    AtLeast,
    Greater,
}

pub enum Decision {
    True,
    False,
    Undecided,
    /// Exact conditions for the two outcomes, over the parameter's domain.
    Conditional {
        when_true: Expr,
        when_false: Expr,
    },
}

#[derive(Clone, Copy)]
enum Test {
    Zero,
    Bounded,
    One,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scale {
    Zero,
    One,
    FiniteNonzero,
    Unbounded,
}

impl Test {
    fn holds(self, scale: Scale) -> bool {
        match self {
            Self::Zero => scale == Scale::Zero,
            Self::Bounded => scale != Scale::Unbounded,
            Self::One => scale == Scale::One,
        }
    }
}

struct Approach<'a> {
    ctx: &'a Context,
    variable: &'a Expr,
    point: &'a Expr,
    rays: &'static [&'static str],
    infinity: bool,
}

impl Relation {
    /// Decide a relation on the real punctured neighbourhood (both rays
    /// at a finite point, restricted by a known sign at zero).
    pub fn in_limit(self, ctx: &Context, a: &Expr, b: &Expr, x: &Expr, to: &Expr) -> Decision {
        self.compare(ctx, a, b, x, to)
            .unwrap_or(Decision::Undecided)
    }

    fn compare(self, ctx: &Context, a: &Expr, b: &Expr, x: &Expr, to: &Expr) -> Result<Decision> {
        let Node::Symbol(symbol) = x.node() else {
            return Ok(Decision::Undecided);
        };
        let sign = facts(x);
        // Do not infer that a point is an accumulation point of an arbitrary
        // declared set. These are the real domains with a known interval germ.
        if let Some(domain) = symbol.declared_domain()
            && domain != &ctx.complexes()
            && !ctx.is_reals(domain)
            && !ctx.iv(domain).is_some_and(|iv| {
                (iv.start.is_zero() && iv.end == ctx.oo() && sign.nonnegative() == Some(true))
                    || (iv.start == ctx.neg_oo()
                        && iv.end.is_zero()
                        && sign.nonpositive() == Some(true))
            })
        {
            return Ok(Decision::Undecided);
        }
        let infinity = to == &ctx.oo() || to == &ctx.neg_oo();
        let exact = to.as_number().filter(|n| n.is_exact());
        if sign.real() == Some(false)
            || sign.zero() == Some(true)
            || (!infinity && (exact.is_none() || sign.integer() == Some(true)))
        {
            return Ok(Decision::Undecided);
        }
        let positive = sign.nonnegative() == Some(true);
        let negative = sign.nonpositive() == Some(true);
        let rays: &[_] = if to == &ctx.oo() {
            if negative { &[] } else { &["-"] }
        } else if to == &ctx.neg_oo() {
            if positive { &[] } else { &["+"] }
        } else if to.is_zero() {
            if positive {
                &["+"]
            } else if negative {
                &["-"]
            } else {
                &["+", "-"]
            }
        } else if (positive && exact.is_some_and(Number::is_negative))
            || (negative && exact.is_some_and(Number::is_positive))
        {
            &[]
        } else {
            &["+", "-"]
        };
        if rays.is_empty() {
            return Ok(Decision::Undecided);
        }
        let p = Approach {
            ctx,
            variable: x,
            point: to,
            rays,
            infinity,
        };
        if let Some(decision) = p.positive_axis_comparison(self, a, b)? {
            return Ok(decision);
        }
        let result = match self {
            Self::Less => p.test(a, b, Test::Zero)?,
            Self::AtMost => p.test(a, b, Test::Bounded)?,
            Self::Same => match (p.test(a, b, Test::Bounded)?, p.test(b, a, Test::Bounded)?) {
                (Some(a), Some(b)) => Some(a && b),
                _ => None,
            },
            Self::Equivalent => p.test(a, b, Test::One)?,
            Self::AtLeast => p.test(b, a, Test::Bounded)?,
            Self::Greater => p.test(b, a, Test::Zero)?,
        };
        Ok(decision(result))
    }
}

fn decision(result: Option<bool>) -> Decision {
    match result {
        Some(true) => Decision::True,
        Some(false) => Decision::False,
        None => Decision::Undecided,
    }
}

/// Growth exponent (larger means faster growth), and leading coefficient
/// in x at infinity or in (x - point) at a finite point. No floating
/// coefficient or unproved parameter cancellation enters this proof.
enum Germ {
    Zero,
    Term(i64, BigRational),
}

impl Approach<'_> {
    fn test(&self, a: &Expr, b: &Expr, test: Test) -> Result<Option<bool>> {
        let Some(Germ::Term(order_b, coeff_b)) = self.germ(b)? else {
            // In particular 0/0 is not a ratio, even when a == b.
            return Ok(None);
        };
        let scale = match self.germ(a)? {
            Some(Germ::Zero) => Scale::Zero,
            Some(Germ::Term(order_a, _)) if order_a < order_b => Scale::Zero,
            Some(Germ::Term(order_a, _)) if order_a > order_b => Scale::Unbounded,
            Some(Germ::Term(_, coeff_a)) if coeff_a == coeff_b => Scale::One,
            Some(Germ::Term(..)) => Scale::FiniteNonzero,
            // Squeeze a bounded numerator by a divergent denominator. A
            // bounded nonconvergent ratio can also prove Big O directly.
            None if self.bounded_trig(a) && order_b > 0 => Scale::Zero,
            None if self.bounded_trig(a) && order_b == 0 && matches!(test, Test::Bounded) => {
                return Ok(Some(true));
            }
            _ => return Ok(None),
        };
        self.check(a, b, test, scale)
    }

    fn check(&self, a: &Expr, b: &Expr, test: Test, proof: Scale) -> Result<Option<bool>> {
        let ratio = self.ctx.div_r(a, b)?;
        for &dir in self.rays {
            let Ok(limit) = self
                .ctx
                .asymptotic_limit(&ratio, self.variable, self.point, dir)
            else {
                continue;
            };
            let reported = match limit.node() {
                Node::Special(
                    Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity,
                ) => Some(Scale::Unbounded),
                Node::Special(Special::NaN) => return Ok(None),
                _ if limit.is_zero() => Some(Scale::Zero),
                _ if limit == self.ctx.one() => Some(Scale::One),
                Node::Number(n) if n.is_exact() => Some(Scale::FiniteNonzero),
                // Held, conditional or unclassified answers are not evidence
                // against an independent proof.
                _ => None,
            };
            if reported.is_some_and(|s| s != proof) {
                return Ok(None);
            }
        }
        Ok(Some(test.holds(proof)))
    }

    fn germ(&self, e: &Expr) -> Result<Option<Germ>> {
        if let Some(germ) = self.rational(e)? {
            return Ok(Some(germ));
        }
        let ctx = self.ctx;
        if let Node::Func(f, arg) = e.node()
            && let [arg] = &**arg
            && matches!(f, Func::Sin | Func::Cos | Func::Exp | Func::Log)
            && rational_budget(arg, self.variable, 16).is_some()
        {
            let adjusted = if *f == Func::Log {
                ctx.sub_r(arg, &ctx.one())?
            } else {
                arg.clone()
            };
            if let Some(germ) = self.rational(&adjusted)?
                && (matches!(germ, Germ::Zero)
                    || matches!(&germ, Germ::Term(order, _) if *order < 0))
            {
                return Ok(Some(match f {
                    Func::Sin | Func::Log => germ,
                    _ => Germ::Term(0, BigRational::from_integer(1.into())),
                }));
            }
        }
        Ok(None)
    }

    fn bounded_trig(&self, e: &Expr) -> bool {
        matches!(e.node(), Node::Func(Func::Sin | Func::Cos, args)
            if matches!(&**args, [arg] if matches!(self.rational(arg), Ok(Some(_)))))
    }

    fn rational(&self, e: &Expr) -> Result<Option<Germ>> {
        // Check the *input*, before normalization can hide domain errors.
        if rational_budget(e, self.variable, 16).is_none() {
            return Ok(None);
        }
        let c = self.ctx;
        let (num, den) = c.as_numer_denom(e);
        let shifted;
        let (var, num, den) = if self.infinity || self.point.is_zero() {
            (self.variable, num, den)
        } else {
            shifted = c.dummy(None, &[(Fact::Real, true)], None)?;
            let at = c.add_r(vec![self.point.clone(), shifted.clone()])?;
            (
                &shifted,
                c.subs1(&num, self.variable, &at)?,
                c.subs1(&den, self.variable, &at)?,
            )
        };
        let opts = PolyOpts {
            domain: Some(domain_from_name(c, "QQ")?),
            ..PolyOpts::with_gens(std::slice::from_ref(var))
        };
        let (Ok(num), Ok(den)) = (
            c.poly_from_expr_opts(&num, &opts)?,
            c.poly_from_expr_opts(&den, &opts)?,
        ) else {
            return Ok(None);
        };
        let lead = |p: &bela_polytools::poly::Poly| -> Option<(i64, BigRational)> {
            let coefficients = p.rep.leaf();
            let (i, coefficient) = if self.infinity {
                (0, coefficients.first()?)
            } else {
                coefficients
                    .iter()
                    .enumerate()
                    .rfind(|(_, c)| !c.is_zero())?
            };
            let order = if self.infinity {
                coefficients.len() as i64 - 1
            } else {
                i as i64 + 1 - coefficients.len() as i64
            };
            Some((order, coefficient.as_rat().clone()))
        };
        let Some((d, b)) = lead(&den) else {
            return Ok(None);
        };
        if num.rep.leaf().is_empty() {
            return Ok(Some(Germ::Zero));
        }
        Ok(lead(&num).map(|(n, a)| Germ::Term(n - d, a / b)))
    }

    /// On a positive axis, the difference of real power exponents gives
    /// the ratio's growth. At infinity log(x) beats a constant but is
    /// below any positive power, so it breaks ties in the power order.
    fn positive_axis_comparison(
        &self,
        relation: Relation,
        a: &Expr,
        b: &Expr,
    ) -> Result<Option<Decision>> {
        use std::cmp::Ordering::{Equal, Greater, Less};
        let c = self.ctx;
        let at_infinity = self.point == &c.oo();
        if !(at_infinity || (self.point.is_zero() && self.rays == ["+"])) {
            return Ok(None);
        }
        let grade = |e: &Expr| match e.node() {
            _ if e == self.variable => Some((c.one(), false)),
            _ if e == &c.one() => Some((c.zero(), false)),
            Node::Func(Func::Log, args)
                if at_infinity && &**args == std::slice::from_ref(self.variable) =>
            {
                Some((c.zero(), true))
            }
            Node::Pow([base, exponent])
                if base == self.variable
                    && exponent != self.variable
                    && (exponent.as_number().is_some_and(Number::is_exact)
                        || matches!(exponent.node(), Node::Symbol(_))
                            && facts(exponent).real() == Some(true)) =>
            {
                Some((exponent.clone(), false))
            }
            _ => None,
        };
        let (a, b, test) = match relation {
            Relation::Less => (a, b, Test::Zero),
            Relation::Greater => (b, a, Test::Zero),
            Relation::AtMost | Relation::Same => (a, b, Test::Bounded),
            Relation::AtLeast => (b, a, Test::Bounded),
            Relation::Equivalent => (a, b, Test::One),
        };
        let (Some((p, log_a)), Some((q, log_b))) = (grade(a), grade(b)) else {
            return Ok(None);
        };
        let growth = if at_infinity {
            c.sub_r(&p, &q)?
        } else {
            c.sub_r(&q, &p)?
        };
        let tie = match log_a.cmp(&log_b) {
            Less => Scale::Zero,
            Equal => Scale::One,
            Greater => Scale::Unbounded,
        };
        let facts = facts(&growth);
        let cases = [
            (facts.negative(), Compound::StrictLessThan, Scale::Zero),
            (facts.zero(), Compound::Equality, tie),
            (
                facts.positive(),
                Compound::StrictGreaterThan,
                Scale::Unbounded,
            ),
        ];
        if let Some((_, _, scale)) = cases.iter().find(|(fact, _, _)| *fact == Some(true)) {
            let verdict = self.check(a, b, test, *scale)?;
            let verdict = if matches!(relation, Relation::Same) {
                let inverse = match scale {
                    Scale::Zero => Scale::Unbounded,
                    Scale::Unbounded => Scale::Zero,
                    other => *other,
                };
                verdict
                    .zip(self.check(b, a, test, inverse)?)
                    .map(|(l, r)| l && r)
            } else {
                verdict
            };
            return Ok(Some(decision(verdict)));
        }
        let (mut yes, mut no) = (Vec::new(), Vec::new());
        for (known, op, scale) in cases {
            if known == Some(false) {
                continue;
            }
            let condition = c.relational(op, &growth, &c.zero())?;
            let holds = if matches!(relation, Relation::Same) {
                scale == Scale::One
            } else {
                test.holds(scale)
            };
            if holds {
                yes.push(condition)
            } else {
                no.push(condition)
            }
        }
        Ok(Some(match (yes.is_empty(), no.is_empty()) {
            (true, true) => Decision::Undecided,
            (true, false) => Decision::False,
            (false, true) => Decision::True,
            (false, false) => Decision::Conditional {
                when_true: c.and_or(false, yes)?,
                when_false: c.and_or(false, no)?,
            },
        }))
    }
}

/// Bound the size of the normalized rational pair before asking for dense
/// polynomials. Compositions with opaque/partial functions are not rational
/// certificates even if some algebraic heuristic can simplify them.
fn rational_budget(e: &Expr, variable: &Expr, depth: u8) -> Option<usize> {
    if depth == 0 {
        return None;
    }
    let n = match e.node() {
        _ if e == variable => 1,
        Node::Number(n) if n.is_exact() => 1,
        Node::Add(_) | Node::Mul(_) => e.args().iter().try_fold(0usize, |sum, item| {
            let total = sum + rational_budget(item, variable, depth - 1)?;
            (total <= 128).then_some(total)
        })?,
        Node::Pow([base, exponent]) => {
            let Number::Integer(n) = exponent.as_number()? else {
                return None;
            };
            let n = usize::try_from(n.to_i64()?.unsigned_abs()).ok()?;
            rational_budget(base, variable, depth - 1)?.checked_mul(n.max(1))?
        }
        _ => return None,
    };
    (n <= 128).then_some(n)
}
