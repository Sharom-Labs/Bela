//! Proving `|x| = 1`, where `log(x)` has a real part that no precision tells
//! from zero.

use super::*;

/// The most terms an expression is expanded to.
const MOST_TERMS: usize = 1000;

impl Evaluator<'_> {
    /// Whether `|x| = 1` is proved, for an `x` with a finite nonzero value.
    pub(super) fn has_unit_modulus(self, x: &Expr) -> bool {
        self.quietly(|| Some(self.unit_modulus(x, 4, true))) == Some(true)
    }

    /// Whether `|x| = 1` is proved without expanding anything: cheap enough
    /// to ask before evaluating `|x| - 1` to ever more bits.
    pub(super) fn has_plain_unit_modulus(self, x: &Expr) -> bool {
        self.quietly(|| Some(self.unit_modulus(x, 4, false))) == Some(true)
    }

    fn unit_modulus(self, x: &Expr, depth: u32, expand: bool) -> bool {
        if self
            .func(Func::Abs, std::slice::from_ref(x))
            .is_ok_and(|x| x.is_one())
        {
            return true;
        }
        if depth == 0 {
            return false;
        }
        match x.node() {
            Node::Func(Func::Abs, args) => self.unit_modulus(&args[0], depth - 1, expand),
            Node::Pow([base, exponent]) if is_rational(exponent) => {
                self.unit_modulus(base, depth - 1, expand)
            }
            Node::Mul(_) => match self.without_phases(x) {
                Some(rest) => self.unit_modulus(&rest, depth - 1, expand),
                None => expand && self.expands_to_unit(x),
            },
            Node::Add(_) => expand && self.expands_to_unit(x),
            _ => false,
        }
    }

    /// A product without its factors `y**q/|y|**q`, when it has some.
    fn without_phases(self, x: &Expr) -> Option<Expr> {
        let mut powers: Vec<(Expr, Expr)> = Vec::new();
        for factor in x.args() {
            let (base, exponent) = match factor.node() {
                Node::Pow([base, exponent]) if is_rational(exponent) => {
                    match self.squared_modulus(base, x) {
                        Some(z) => (z, self.mul([self.int(2), exponent.clone()]).ok()?),
                        None => (base.clone(), exponent.clone()),
                    }
                }
                _ => (factor.clone(), self.one()),
            };
            let base = match base.node() {
                Node::Func(Func::Abs, args) => args[0].clone(),
                _ => base,
            };
            match powers.iter_mut().find(|(b, _)| *b == base) {
                Some((_, sum)) => *sum = self.add([sum.clone(), exponent]).ok()?,
                None => powers.push((base, exponent)),
            }
        }
        if !powers.iter().any(|(_, exponent)| exponent.is_zero()) {
            return None;
        }
        let rest = powers
            .iter()
            .filter(|(_, exponent)| !exponent.is_zero())
            .map(|(base, exponent)| self.pow(base, exponent).ok())
            .collect::<Option<Vec<_>>>()?;
        self.mul(rest).ok()
    }

    /// A factor `z` of `x` (or the base of one) with `|z|**2 = s`: written
    /// `p + q*I` with `p` and `q` real, where `s` is `p**2 + q**2` as built.
    /// `s**e` is then `|z|**(2*e)` (a nonnegative base, `e` rational).
    fn squared_modulus(self, s: &Expr, x: &Expr) -> Option<Expr> {
        let Node::Add(_) = s.node() else {
            return None;
        };
        x.args()
            .iter()
            .map(|f| match f.node() {
                Node::Pow([base, _]) => base,
                _ => f,
            })
            .find(|z| self.squares_of_parts(z).is_some_and(|sum| sum == *s))
            .cloned()
    }

    /// `p**2 + q**2` for a sum `z = p + q*I` whose terms are real or real
    /// times `I`, with both kinds.
    pub(super) fn squares_of_parts(self, z: &Expr) -> Option<Expr> {
        let Node::Add(_) = z.node() else {
            return None;
        };
        let i = self.imaginary_unit();
        let (mut p, mut q) = (Vec::new(), Vec::new());
        for t in z.args() {
            let imaginary = *t == i || matches!(t.node(), Node::Mul(_)) && t.args().contains(&i);
            if imaginary {
                q.push(self.mul([self.int(-1), i.clone(), t.clone()]).ok()?);
            } else {
                p.push(t.clone());
            }
        }
        if p.is_empty() || q.is_empty() {
            return None;
        }
        let (p, q) = (self.add(p).ok()?, self.add(q).ok()?);
        // Extended real is enough: `x`, which has a finite value, is built
        // from `z` and `p**2 + q**2`, so neither part is infinite.
        if facts(&p).extended_real() != Some(true) || facts(&q).extended_real() != Some(true) {
            return None;
        }
        let two = self.int(2);
        self.add([self.pow(&p, &two).ok()?, self.pow(&q, &two).ok()?])
            .ok()
    }

    /// Whether an expression has modulus 1 once expanded, with its sines and
    /// cosines written as exponentials. These combine, so every identity
    /// between angles that are sums of each other is found.
    fn expands_to_unit(self, x: &Expr) -> bool {
        let expanded = || {
            let mut functions = Vec::new();
            if terms(x, &mut functions) > MOST_TERMS {
                return None;
            }
            let pairs = functions
                .into_iter()
                .map(|f| Some((f.clone(), self.as_exponentials(&f)?)))
                .collect::<Option<Vec<_>>>()?;
            let x = self.expand(&self.subs_all(x, &pairs)).ok()?;
            self.func(Func::Abs, &[x]).ok()
        };
        expanded().is_some_and(|x| x.is_one())
    }

    /// `sin`, `cos`, `sinh` or `cosh` as a sum of two exponentials.
    fn as_exponentials(self, x: &Expr) -> Option<Expr> {
        let Node::Func(f, args) = x.node() else {
            return None;
        };
        let i = self.imaginary_unit();
        let circular = matches!(f, Func::Sin | Func::Cos);
        let power = if circular {
            self.mul([i.clone(), args[0].clone()]).ok()?
        } else {
            args[0].clone()
        };
        let half = self.half();
        let first = match f {
            Func::Sin => self.mul([self.int(-1), i, half]).ok()?,
            _ => half,
        };
        let second = match f {
            Func::Sin | Func::Sinh => self.mul([self.int(-1), first.clone()]).ok()?,
            _ => first.clone(),
        };
        let opposite = self.mul([self.int(-1), power.clone()]).ok()?;
        let exp = |c: Expr, power: Expr| self.mul([c, self.func(Func::Exp, &[power]).ok()?]).ok();
        self.add([exp(first, power)?, exp(second, opposite)?]).ok()
    }
}

fn is_rational(x: &Expr) -> bool {
    matches!(
        x.node(),
        Node::Number(Number::Integer(_) | Number::Rational(_))
    )
}

/// A bound of the number of terms that `x` expands to with the sines and
/// cosines in it, which are collected, written as two terms each.
fn terms(x: &Expr, functions: &mut Vec<Expr>) -> usize {
    match x.node() {
        Node::Add(_) => x
            .args()
            .iter()
            .fold(0, |sum: usize, x| sum.saturating_add(terms(x, functions))),
        Node::Mul(_) => x.args().iter().fold(1, |product: usize, x| {
            product.saturating_mul(terms(x, functions))
        }),
        Node::Pow([base, exponent]) => {
            let base = terms(base, functions);
            match exponent.node() {
                Node::Number(Number::Integer(n)) if base > 1 => n
                    .to_i64()
                    .and_then(|n| u32::try_from(n.unsigned_abs()).ok())
                    .map_or(usize::MAX, |n| base.saturating_pow(n)),
                _ => base,
            }
        }
        Node::Func(Func::Sin | Func::Cos | Func::Sinh | Func::Cosh, _) => {
            if !functions.contains(x) {
                functions.push(x.clone());
            }
            2
        }
        _ => 1,
    }
}
