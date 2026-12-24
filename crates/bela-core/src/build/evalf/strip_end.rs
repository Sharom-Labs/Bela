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
        if facts(z).extended_real() != Some(false) {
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
        let square = self.pow_(&self.func_(Func::Sin, vec![z.clone()]), &self.int(2));
        cut(&|m| {
            let product = self.expand_(&self.mul_(vec![m.clone(), square.clone()]));
            facts(&product).extended_real() == Some(true)
        })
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
}
