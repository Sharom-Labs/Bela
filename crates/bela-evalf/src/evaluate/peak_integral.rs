//! Definite integrals of explicit peak profiles, using stable differences
//! of primitives rather than asking the quadrature grid to find them.

use super::*;
use kernel::build::evalf::quadratic_peak::QuadraticPeak;

impl Evaluator<'_> {
    pub(super) fn visible_peak_integral(self, expr: &Expr) -> Option<Expr> {
        let [x, a, b] = expr.args()[1].args() else {
            return None;
        };
        let integrand = &expr.args()[0];
        let terms = match integrand.node() {
            Node::Add(terms) => &terms[..],
            Node::Func(Func::Exp, _) | Node::Mul(_) => std::slice::from_ref(integrand),
            // Skip ordinary powers, including all endpoint-singular pure
            // powers, before constructing an exact-primitive candidate.
            Node::Pow([base, _])
                if matches!(base.node(), Node::Special(Special::E) | Node::Add(_)) =>
            {
                std::slice::from_ref(integrand)
            }
            _ => return None,
        };
        // These branches use exact endpoints. In particular, subtracting a
        // nearby center from an already rounded Float can lose the width.
        let endpoint = |e: &Expr| {
            matches!(
                e.as_number(),
                Some(Number::Integer(_) | Number::Rational(_))
            ) || matches!(
                e.node(),
                Node::Special(Special::Infinity | Special::NegativeInfinity)
            )
        };
        if !endpoint(a) || !endpoint(b) || a == b {
            return None;
        }
        let mut result = Vec::with_capacity(terms.len());
        let mut found = false;
        // What is no peak: its own quadrature then has none to miss, and the
        // area of the peaks is finite in any case.
        let mut smooth = vec![];
        for term in terms {
            if matches!(
                term.as_number(),
                Some(Number::Integer(_) | Number::Rational(_))
            ) {
                // An improper integral of a sum with a constant background
                // is not the sum of two finite areas.
                if a.as_number().is_none() || b.as_number().is_none() {
                    return None;
                }
                result.push(self.mul_(vec![term.clone(), self.sub_(b, a)]));
                continue;
            }
            let (coeff, rest) = self.as_coeff_mul_rational(term);
            let Some(profile) = QuadraticPeak::recognize_exact(self.0, &rest, x) else {
                smooth.push(term.clone());
                continue;
            };
            found = true;
            let integral = self.profile_integral(&profile, a, b);
            result.push(self.mul_(vec![coeff.expr(self.0), profile.height, integral]));
        }
        if !found {
            return None;
        }
        if !smooth.is_empty() {
            let rest = self.add_(smooth);
            result.push(self.xreplace1(expr, integrand, &rest));
        }
        Some(self.add_(result))
    }

    fn profile_integral(self, p: &QuadraticPeak, a: &Expr, b: &Expr) -> Expr {
        let pi = self.special(Special::Pi);
        let sqrt_scale = self.pow_(&p.scale, &self.half());
        let endpoint = |v: &Expr| {
            if v.as_number().is_none() {
                v.clone()
            } else {
                self.mul_(vec![sqrt_scale.clone(), self.sub_(v, &p.center)])
            }
        };
        let low = endpoint(a);
        let high = endpoint(b);
        let infinite = |v: &Expr| {
            matches!(
                v.node(),
                Node::Special(Special::Infinity | Special::NegativeInfinity)
            )
        };
        let apply = |head, x: &Expr| self.func_(head, vec![x.clone()]);
        let area = if p.gaussian {
            let nonnegative = |v: &Expr| {
                v.is_zero()
                    || facts(v).positive() == Some(true)
                    || matches!(v.node(), Node::Special(Special::Infinity))
            };
            let erfc = |v: &Expr| {
                if infinite(v) {
                    self.zero()
                } else {
                    apply(Func::Erfc, v)
                }
            };
            let erf = |v: &Expr| match v.node() {
                Node::Special(Special::Infinity) => self.one(),
                Node::Special(Special::NegativeInfinity) => self.int(-1),
                _ => apply(Func::Erf, v),
            };
            // Same-side tails must not be subtracted as two almost-unit erfs.
            // Near the center the erfs, not erfc, remain well-conditioned.
            let separated = |v: &Expr| infinite(v) || self.is_ge(v, &self.one()) == Some(true);
            let nlow = self.neg_(&low);
            let nhigh = self.neg_(&high);
            let delta =
                if nonnegative(&low) && nonnegative(&high) && separated(&low) && separated(&high) {
                    self.sub_(&erfc(&low), &erfc(&high))
                } else if nonnegative(&nlow)
                    && nonnegative(&nhigh)
                    && separated(&nlow)
                    && separated(&nhigh)
                {
                    self.sub_(&erfc(&nhigh), &erfc(&nlow))
                } else {
                    self.sub_(&erf(&high), &erf(&low))
                };
            self.mul_(vec![self.half(), self.pow_(&pi, &self.half()), delta])
        } else if !infinite(&low) && !infinite(&high) {
            // atan(high)-atan(low) lies in (-pi, pi); atan2 keeps that
            // branch and shares a denominator, avoiding loss in the tails.
            let delta = self.mul_(vec![sqrt_scale.clone(), self.sub_(b, a)]);
            let dot = self.add_(vec![self.one(), self.mul_(vec![low, high])]);
            self.func_(Func::Atan2, vec![delta, dot])
        } else {
            let positive_infinity = |v: &Expr| matches!(v.node(), Node::Special(Special::Infinity));
            let to_infinity = |finite: &Expr, end: &Expr| {
                let (dy, dx) = if positive_infinity(end) {
                    (self.one(), finite.clone())
                } else {
                    (self.int(-1), self.neg_(finite))
                };
                self.func_(Func::Atan2, vec![dy, dx])
            };
            match (infinite(&low), infinite(&high)) {
                (true, true) if positive_infinity(&high) => pi,
                (true, true) => self.neg_(&pi),
                (true, false) => self.neg_(&to_infinity(&high, &low)),
                (false, true) => to_infinity(&low, &high),
                (false, false) => unreachable!(),
            }
        };
        self.div_(&area, &sqrt_scale)
    }
}
