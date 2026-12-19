//! Exact reality checks for small, closed radical expressions near the
//! square-root branch cut. A numerically tiny imaginary part is not a proof
//! of reality: the sign on either side of the cut changes the dominant part.

use super::*;

impl Evaluator<'_> {
    /// Retry a radicand after replacing exact conjugate reciprocal pairs.
    /// Returns only when the rewrite removes the imaginary part entirely.
    pub(super) fn real_reciprocal_radicand(self, expr: &Expr, prec: i64, o: &Opts) -> Option<Mpf> {
        self.quietly(|| {
            // No functions, callbacks, inexact coefficients or open
            // expressions. Bound the tree walk even for shared subgraphs.
            let mut todo = vec![expr];
            let mut budget = 256;
            while let Some(e) = todo.pop() {
                if budget == 0 || e.is_ordered() {
                    return None;
                }
                budget -= 1;
                match e.node() {
                    Node::Number(n) if n.is_exact() => {}
                    Node::Special(Special::ImaginaryUnit) => {}
                    Node::Add(a) | Node::Mul(a) => todo.extend(a.iter()),
                    Node::Pow(a) if small_rational(&a[1]) => todo.extend(a.iter()),
                    _ => return None,
                }
            }
            let z = self
                .replace_bottom_up_pure(expr, &mut |e| Ok(self.rewrite_reciprocal_pairs(e)))
                .ok()?;
            if z == *expr {
                return None;
            }
            let mut opts = o.clone();
            let Res::Val(v) = self.evalf_(&z, prec + 5, &mut opts).ok()? else {
                return None;
            };
            let re = v.re?;
            (v.im.is_none() && v.re_acc >= prec && !is_inf_nan(&re)).then_some(re)
        })
    }

    fn rewrite_reciprocal_pairs(self, expr: &Expr) -> Option<Expr> {
        let Node::Add(args) = expr.node() else {
            return None;
        };
        if args.len() > 16 {
            return None;
        }
        let parse = |arg: &Expr| {
            let (c, factor) = self.as_coeff_mul(arg);
            if !c.is_rational() || c.is_zero() {
                return None;
            }
            let Node::Pow([z, exponent]) = factor.node() else {
                return None;
            };
            small_rational(exponent).then(|| (c, z.clone(), exponent.clone(), factor.clone()))
        };
        let parts: Vec<_> = args.iter().map(parse).collect();
        let mut used = vec![false; args.len()];
        let mut terms = vec![];
        for (i, part) in parts.iter().enumerate() {
            let Some((c, z, q, u)) = part else { continue };
            if used[i] || !q.as_number()?.is_positive() {
                continue;
            }
            let minus_q = self.neg_(q);
            let Some((j, (d, ..))) = parts.iter().enumerate().find_map(|(j, part)| {
                let part = part.as_ref()?;
                (!used[j] && part.1 == *z && part.2 == minus_q).then_some((j, part))
            }) else {
                continue;
            };
            let Some(squared_modulus) = self.squares_of_parts(z) else {
                continue;
            };
            if !squared_modulus
                .as_number()
                .is_some_and(|n| n.is_exact() && n.is_positive())
            {
                continue;
            }
            let modulus_power = self.pow_(&squared_modulus, q);
            let Some(norm) = Coeff::of(&modulus_power).filter(Coeff::is_rational) else {
                continue;
            };
            // |z^q|^2 = |z|^(2q) for real q on the principal branch.
            // Thus c*z^q + d/z^q = 2*c*re(z^q) if d = c*|z^q|^2.
            if c.mul(&norm) != *d {
                continue;
            }
            used[i] = true;
            used[j] = true;
            let re = self.func(Func::Re, std::slice::from_ref(u)).ok()?;
            terms.push(self.mul_(vec![c.mul(&Coeff::int(2)).expr(self.0), re]));
        }
        if terms.is_empty() {
            return None;
        }
        terms.extend(
            args.iter()
                .zip(used)
                .filter_map(|(a, used)| (!used).then(|| a.clone())),
        );
        Some(self.add_(terms))
    }
}

fn small_rational(expr: &Expr) -> bool {
    expr.as_number()
        .filter(|n| n.is_exact())
        .and_then(Number::as_fraction)
        .is_some_and(|(p, q)| {
            p.to_i64().is_some_and(|p| p.unsigned_abs() <= 16)
                && q.to_i64().is_some_and(|q| (1..=16).contains(&q))
        })
}
