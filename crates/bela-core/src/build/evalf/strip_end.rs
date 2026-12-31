//! Amplitudes of elliptic integrals that are exactly on a branch cut, though
//! rounded they are on either side of it.
//!
//! The integrals have cuts where `1 - m*sin(z)**2` (or `1 - n*sin(z)**2`) is
//! real and negative. On one the value is that of the side where this number has
//! a positive imaginary part, as its principal root does. So the integrals are
//! odd, `F(z + k*pi, m) = F(z, m) + 2*k*K(m)` holds on the cuts, too, and for
//! `z = asin(s)` the value is that of the straight path from 0.
use crate::assume::facts;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::order::sympy_args;

/// Where a complex amplitude is known to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amplitude {
    /// The real part is exactly 0.
    Imaginary,
    /// `sin(z)**2` times a parameter is real, for the parameters marked here (at
    /// most two): there may be a cut.
    Cut([bool; 2]),
    /// The same, where the real part is a multiple of `pi/2`: there the strips
    /// end that the numerical method uses, also if no parameter is marked.
    Turned([bool; 2]),
}

impl Context {
    /// What is known exactly of the complex amplitude `z` of an elliptic
    /// integral with these parameters.
    pub fn elliptic_amplitude(&self, z: &Expr, parameters: &[&Expr]) -> Option<Amplitude> {
        let square = || self.pow_(&self.func_(Func::Sin, vec![z.clone()]), &self.int(2));
        let known = facts(z).extended_real();
        if known == Some(true) || known.is_none() && !self.beyond_unit_interval(&square()) {
            return None;
        }
        let cut = |real: &dyn Fn(&Expr) -> bool| {
            let which = [0, 1].map(|i| parameters.get(i).is_some_and(|m| real(m)));
            which.contains(&true).then_some(Amplitude::Cut(which))
        };
        let terms = match z.node() {
            Node::Add(_) => sympy_args(z),
            _ => vec![z.clone()],
        };
        let turns = terms
            .iter()
            .map(|term| self.real_turns(term))
            .collect::<Option<Vec<_>>>();
        if let Some(turns) = turns {
            let halves = self.mul_(vec![self.int(2), self.add_(turns)]);
            if facts(&halves).zero() == Some(true) {
                return Some(Amplitude::Imaginary);
            }
            if facts(&halves).integer() == Some(true) {
                let real = |i| {
                    let parameter: Option<&&Expr> = parameters.get(i);
                    parameter.is_some_and(|m| facts(m).extended_real() == Some(true))
                };
                return Some(Amplitude::Turned([0, 1].map(real)));
            }
        }
        let square = square();
        let real = |e: &Expr| facts(e).extended_real() == Some(true);
        let cut = cut(&|m| self.known_expanded(&self.mul_(vec![m.clone(), square.clone()]), &real));
        if !self.known_expanded(&square, &real) {
            return cut;
        }
        // The sine is real and beyond 1, or imaginary.
        let negative = |e: &Expr| facts(e).negative() == Some(true);
        if matches!(z.node(), Node::Func(Func::Asin, _)) && self.known_expanded(&square, &negative)
        {
            return Some(Amplitude::Imaginary);
        }
        match cut {
            Some(Amplitude::Cut(which)) => Some(Amplitude::Turned(which)),
            _ => Some(Amplitude::Turned([false; 2])),
        }
    }

    /// Whether `known` holds for `e` expanded, as it is or with a real
    /// denominator.
    fn known_expanded(&self, e: &Expr, known: &dyn Fn(&Expr) -> bool) -> bool {
        known(&self.expand_(e))
            || self
                .with_real_denominator(e)
                .is_some_and(|e| known(&self.expand_(&e)))
    }

    /// Whether the number `square` is known to be outside of `0..1`, as
    /// `sin(z)**2` is for a `z` that isn't real only.
    fn beyond_unit_interval(&self, square: &Expr) -> bool {
        self.known_expanded(square, &|e| {
            let known = facts(e);
            known.negative() == Some(true)
                || facts(&self.add_(vec![e.clone(), self.int(-1)])).positive() == Some(true)
                || self
                    .parts_by_terms(e)
                    .is_some_and(|[_, im]| facts(&im).zero() == Some(false))
        })
    }

    /// The number `e` with a real one in place of each sum in its denominator:
    /// `1/b` is `conjugate(b)/(b*conjugate(b))`. `None` if there is no complex
    /// one, or one with a term that isn't known to be real or imaginary.
    fn with_real_denominator(&self, e: &Expr) -> Option<Expr> {
        let Node::Mul(_) = e.node() else {
            return None;
        };
        let mut changed = false;
        let mut factors = vec![];
        for factor in sympy_args(e) {
            if let Node::Pow([base, exponent]) = factor.node()
                && let Node::Add(_) = base.node()
                && facts(exponent).integer() == Some(true)
                && facts(exponent).negative() == Some(true)
                && facts(base).extended_real() != Some(true)
            {
                let [re, im] = self.parts_by_terms(base)?;
                let two = self.int(2);
                let square = self.add_(vec![self.pow_(&re, &two), self.pow_(&im, &two)]);
                let square = self.expand_(&square);
                if facts(&square).positive() != Some(true) {
                    return None;
                }
                let turned = self.mul_(vec![self.int(-1), self.imaginary_unit(), im]);
                let conjugate = self.add_(vec![re, turned]);
                factors.push(self.pow_(&conjugate, &self.neg_(exponent)));
                factors.push(self.pow_(&square, exponent));
                changed = true;
            } else {
                factors.push(factor);
            }
        }
        changed.then(|| self.mul_(factors))
    }

    /// The real and the imaginary part of a sum of terms that are known to be
    /// real, or `I` times something real.
    fn parts_by_terms(&self, sum: &Expr) -> Option<[Expr; 2]> {
        let i = self.imaginary_unit();
        let sum = self.expand_(sum);
        let terms = match sum.node() {
            Node::Add(_) => sympy_args(&sum),
            _ => vec![sum],
        };
        let (mut re, mut im) = (vec![], vec![]);
        for term in terms {
            if facts(&term).real() == Some(true) {
                re.push(term);
                continue;
            }
            let mut factors = match term.node() {
                Node::Mul(_) => sympy_args(&term),
                _ => vec![term],
            };
            let at = factors.iter().position(|factor| *factor == i)?;
            factors.remove(at);
            let rest = self.mul_(factors);
            if facts(&rest).real() != Some(true) {
                return None;
            }
            im.push(rest);
        }
        Some([self.add_(re), self.add_(im)])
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
        let place = |parts: &[&Expr]| {
            let z = c.add_(parts.iter().copied().cloned().collect());
            c.elliptic_amplitude(&z, &[&c.int(3)])
        };
        let (cut, imaginary) = (
            Some(Amplitude::Turned([true, false])),
            Some(Amplitude::Imaginary),
        );
        assert_eq!(place(&[&asin]), cut);
        assert_eq!(place(&[&atanh]), cut);
        assert_eq!(place(&[&half, &i]), cut);
        assert_eq!(place(&[&half, &acos]), cut);
        assert_eq!(place(&[&pi, &i]), cut);
        assert_eq!(place(&[&c.mul_(vec![two, asin.clone()])]), cut);
        assert_eq!(place(&[&acos]), imaginary);
        assert_eq!(place(&[&asin, &c.neg_(&half)]), imaginary);
        assert_eq!(place(&[&half]), None);
        assert_eq!(place(&[&asin, &c.int(1)]), None);
    }

    #[test]
    fn a_quotient_of_complex_numbers_that_is_real() {
        let c = Context::new();
        let i = c.imaginary_unit();
        let complex = |re, im| c.add_(vec![c.int(re), c.mul_(vec![c.int(im), i.clone()])]);
        let asin_root = |e: Expr| c.func_(Func::Asin, vec![c.pow_(&e, &c.rat(1.into(), 2.into()))]);
        // `sin(z)**2` is `3*(2 - I)`, or not a real multiple of `2 - I`.
        let parameter = c.pow_(&complex(2, -1), &c.int(-1));
        let place = |z: &Expr| c.elliptic_amplitude(z, &[&parameter, &c.int(2)]);
        let cut = Some(Amplitude::Cut([true, false]));
        assert_eq!(place(&asin_root(complex(6, -3))), cut);
        assert_eq!(place(&asin_root(complex(6, -2))), None);
        // It isn't known whether this amplitude is real.
        let hidden = c.div_(&c.mul_(vec![i.clone(), complex(3, 6)]), &c.int(-7));
        let hidden = asin_root(hidden);
        assert_eq!(facts(&hidden).extended_real(), None);
        assert_eq!(place(&hidden), cut);
        // The sine squared is 5, and -5, though that isn't seen at once.
        let factor = |re, im| c.pow_(&complex(re, im), &c.rat(1.into(), 2.into()));
        let five = |s: Expr| {
            let root = c.mul_(vec![s, factor(2, 1), factor(2, -1)]);
            c.func_(Func::Asin, vec![root])
        };
        let turned = |which| Some(Amplitude::Turned(which));
        let real = |z: &Expr| c.elliptic_amplitude(z, &[&c.int(3), &parameter]);
        assert_eq!(real(&five(c.int(1))), turned([true, false]));
        assert_eq!(real(&five(i.clone())), Some(Amplitude::Imaginary));
    }
}
