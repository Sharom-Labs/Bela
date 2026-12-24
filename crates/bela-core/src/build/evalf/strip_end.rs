//! Numbers whose real part is exactly a multiple of `pi/2`, though rounded it is
//! on either side of it: the end of a strip of an elliptic integral.
use crate::assume::facts;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::order::sympy_args;

impl Context {
    /// Whether the real part of the amplitude `z` of an elliptic integral is
    /// exactly an odd multiple of `pi/2`, where the integral has a branch cut
    /// away from the real axis.
    pub fn ends_strip(&self, z: &Expr) -> bool {
        if facts(z).extended_real() != Some(false) {
            return false;
        }
        let terms = match z.node() {
            Node::Add(_) => sympy_args(z),
            _ => vec![z.clone()],
        };
        let Some(turns) = terms
            .iter()
            .map(|term| self.real_turns(term))
            .collect::<Option<Vec<_>>>()
        else {
            return false;
        };
        let halves = self.mul_(vec![self.int(2), self.add_(turns)]);
        facts(&halves).odd() == Some(true)
    }

    /// The real part of `term` divided by `pi`, where it is known to be
    /// rational.
    fn real_turns(&self, term: &Expr) -> Option<Expr> {
        let turns = self.div_(term, &self.special(Special::Pi));
        if turns
            .as_number()
            .is_some_and(|n| n.to_big_rational().is_some())
        {
            return Some(turns);
        }
        if facts(term).imaginary() == Some(true) {
            return Some(self.zero());
        }
        let factors = match term.node() {
            Node::Mul(_) => sympy_args(term),
            _ => vec![term.clone()],
        };
        let (mut coefficient, mut by_i, mut function) = (vec![], false, None);
        for factor in factors {
            if factor
                .as_number()
                .is_some_and(|n| n.to_big_rational().is_some())
            {
                coefficient.push(factor);
            } else if factor == self.imaginary_unit() && !by_i {
                by_i = true;
            } else if function.replace(factor).is_some() {
                return None;
            }
        }
        let function = function?;
        let Node::Func(f, args) = function.node() else {
            return None;
        };
        let halves = self.halves_beyond_one(*f, args.first()?, by_i)?;
        coefficient.push(self.rat(halves.into(), 2.into()));
        Some(self.mul_(coefficient))
    }

    /// The real part of `f(x)`, or of `I*f(x)`, in units of `pi/2`, for an
    /// inverse function at a real `x` from which on it is no longer real.
    fn halves_beyond_one(&self, f: Func, x: &Expr, by_i: bool) -> Option<i64> {
        // The sign of `x` if `|x|` is above 1, or below 1 and not 0.
        let sign = |above: bool| {
            let distance = |x: &Expr| {
                let past = self.add_(vec![x.clone(), self.int(-1)]);
                if above {
                    facts(&past).positive() == Some(true)
                } else {
                    facts(&past).negative() == Some(true) && facts(x).positive() == Some(true)
                }
            };
            if distance(x) {
                Some(1)
            } else {
                distance(&self.neg_(x)).then_some(-1)
            }
        };
        match (f, by_i) {
            (Func::Asin, false) => sign(true),
            (Func::Acsc, false) => sign(false),
            (Func::Acos, false) => sign(true).map(|s| 1 - s),
            (Func::Asec, false) => sign(false).map(|s| 1 - s),
            (Func::Atanh, true) => sign(true),
            (Func::Acoth, true) => sign(false),
            (Func::Acosh, true) => sign(true).map(|s| s - 1),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_real_part_of_an_inverse_function_beyond_one() {
        let c = Context::new();
        let (i, pi) = (c.imaginary_unit(), c.special(Special::Pi));
        let two = c.int(2);
        let asin = c.func_(Func::Asin, vec![two.clone()]);
        let acos = c.func_(Func::Acos, vec![two.clone()]);
        let atanh = c.mul_(vec![i.clone(), c.func_(Func::Atanh, vec![two.clone()])]);
        let half = c.div_(&pi, &two);
        let ends =
            |parts: &[&Expr]| c.ends_strip(&c.add_(parts.iter().copied().cloned().collect()));
        assert!(ends(&[&asin]) && ends(&[&atanh]) && ends(&[&half, &i]) && ends(&[&half, &acos]));
        assert!(!ends(&[&acos]) && !ends(&[&asin, &half]) && !ends(&[&half]));
        assert!(!ends(&[&asin, &c.int(1)]));
        assert!(!ends(&[&c.mul_(vec![two, asin.clone()])]));
    }
}
