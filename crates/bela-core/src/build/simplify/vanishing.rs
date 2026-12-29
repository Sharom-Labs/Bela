//! The test for a zero that is not written as one, shared by every division
//! by a pivot, a leading coefficient, or a determinant.
use crate::assume::{Fact, ask, facts};
use crate::expr::{Compound, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::{Integer, Number};
use crate::traverse::post_order;
use crate::{Context, Error, Expr, Result};

/// How many points are tried.
const POINTS: usize = 3;

/// Values below this are computed twice.
const TINY: f64 = 1e-6;

const UNDECIDED: &str = "cannot decide whether a pivot or divisor is zero";

/// Whether a computed value is a number other than zero, with correct digits.
fn certain(value: &Expr) -> bool {
    value
        .as_number()
        .is_some_and(|n| !n.is_zero() && n.prec() != 1 && n.to_f64().is_finite())
}

impl Context {
    /// Whether `e` is zero for all values of its symbols.
    ///
    /// `Some(false)` means that it has a value other than zero at some point
    /// that the symbols' assumptions allow, or that a fact says so: a symbol
    /// without assumptions is not zero in this sense. `None` means that it
    /// can't be told, and then nobody may divide by `e`: it is either a zero
    /// that no rule proves, or something without numerical values.
    pub fn vanishes(&self, e: &Expr) -> Result<Option<bool>> {
        // For a number one value is enough, and the signs of all of its parts
        // can take long.
        if !e.args().is_empty() && crate::assume::is_number(e) {
            if self.has_value_other_than_zero(e)? {
                return Ok(Some(false));
            }
            // An infinite value, like that of beta(-1, -1), hides in it, or
            // a part has no value, which may still cancel.
            if let Some((re, im)) = self.parts_of_value(e) {
                let parts = [re.node(), im.node()];
                if parts.contains(&&Node::Special(Special::NaN)) {
                    return Ok(self.simplified_number(e).map(|n| n.is_zero()));
                }
                if parts.iter().any(|part| matches!(part, Node::Special(_))) {
                    return Ok(None);
                }
            }
            if let Ok(zero) = crate::ext::certified_sign::algebraic_zero(e) {
                return Ok(zero);
            }
        }
        if let Some(zero) = facts(e).zero() {
            return Ok(Some(zero));
        }
        if matches!(e.node(), Node::Symbol(_)) {
            return Ok(Some(false));
        }
        let commutative = crate::assume::commutes(e);
        let (plain, simple) = self.without_opaque_parts(std::slice::from_ref(e))?;
        let plain = &plain[0];
        if commutative && self.has_value_other_than_zero(plain)? {
            // Unevaluated parts with different arguments count as different
            // values, though the arguments may be equal in another form.
            if simple || self.proves_zero(e)? != Some(true) {
                return Ok(Some(false));
            }
            return Ok(Some(true));
        }
        self.proves_zero(plain)
    }

    /// The exact number that `e` simplifies to.
    fn simplified_number(&self, e: &Expr) -> Option<Expr> {
        let simple = self.simplify(e, Default::default());
        if crate::build::take_pending_error().is_some() {
            return None;
        }
        simple.ok().filter(|n| n.as_number().is_some())
    }

    /// [`Context::vanishes`] for an expression that is to be divided by:
    /// an error if it can't be told.
    pub fn vanishes_for_certain(&self, e: &Expr) -> Result<bool> {
        self.vanishes(e)?.ok_or_else(Context::undecided_divisor)
    }

    /// The error for a pivot or divisor that may be zero.
    pub fn undecided_divisor() -> Error {
        Error::InvalidArgument(UNDECIDED.into())
    }

    /// Whether `error` is [`Context::undecided_divisor`].
    pub fn is_undecided_divisor(error: &Error) -> bool {
        matches!(error, Error::InvalidArgument(message) if message == UNDECIDED)
    }

    /// `equals(e, 0)`, where what it can't do is undecided.
    fn proves_zero(&self, e: &Expr) -> Result<Option<bool>> {
        // exp(w)*w = z defines w = LambertW(z), and for real numbers the
        // inverse hyperbolic functions undo the hyperbolic ones.
        if crate::assume::is_number(e) {
            let mut inverse: ExprMap<Expr> = ExprMap::default();
            for n in post_order(std::slice::from_ref(e)) {
                if let Node::Func(Func::Exp, a) = n.node()
                    && let Node::Func(Func::LambertW, z) = a[0].node()
                {
                    inverse.insert(n.clone(), self.div(&z[0], &a[0])?);
                }
                if let Node::Func(f, a) = n.node()
                    && let Node::Func(g, z) = a[0].node()
                    && matches!(
                        (f, g),
                        (Func::Asinh, Func::Sinh)
                            | (Func::Atanh, Func::Tanh)
                            | (Func::Acoth, Func::Coth)
                    )
                    && ask(&z[0], Fact::Real) == Some(true)
                {
                    inverse.insert(n.clone(), z[0].clone());
                }
            }
            if !inverse.is_empty()
                && self
                    .simplify(&self.xreplace_one(e, &inverse), Default::default())?
                    .is_zero()
            {
                return Ok(Some(true));
            }
        }
        if let Some(polynomial) = self.in_independent_logarithms(e)?
            && self.expand(&polynomial)?.is_zero()
        {
            return Ok(Some(true));
        }
        match self.equals(e, &self.zero()) {
            Err(Error::Unsupported(_) | Error::NotImplemented(_)) => Ok(None),
            other => other,
        }
    }

    /// `e` with the logarithms of positive rational numbers written in terms
    /// of those of pairwise coprime integers, each of which is a new symbol:
    /// log(6) - log(2) - log(3) expands to zero then, also inside a product.
    /// `None` when there is nothing to combine.
    fn in_independent_logarithms(&self, e: &Expr) -> Result<Option<Expr>> {
        const MOST: usize = 32;
        const BITS: u64 = 512;
        let mut logs: Vec<(Expr, Integer, Integer)> = vec![];
        for n in post_order(std::slice::from_ref(e)) {
            if let Node::Func(Func::Log, a) = n.node()
                && let Some((p, q)) = a[0].as_number().and_then(Number::as_fraction)
                && !p.is_zero()
                && !p.is_negative()
            {
                if p.bit_length().max(q.bit_length()) > BITS {
                    return Ok(None);
                }
                logs.push((n.clone(), p, q));
            }
        }
        if !(2..=MOST).contains(&logs.len()) {
            return Ok(None);
        }
        let divide = |a: &Integer, b: &Integer| {
            let (quotient, rest) = a.div_mod_floor(b);
            rest.is_zero().then_some(quotient)
        };
        // Split numbers by their common divisors until all are coprime.
        let mut base: Vec<Integer> = vec![];
        let mut open: Vec<Integer> = logs
            .iter()
            .flat_map(|(_, p, q)| [p.clone(), q.clone()])
            .collect();
        while let Some(n) = open.pop() {
            if n.is_one() {
                continue;
            }
            let shared = base
                .iter()
                .enumerate()
                .map(|(k, b)| (k, b.gcd(&n)))
                .find(|(_, g)| !g.is_one());
            let Some((k, g)) = shared else {
                base.push(n);
                continue;
            };
            let b = base.swap_remove(k);
            if b == n {
                base.push(b);
                continue;
            }
            // Smaller product each time, so this ends.
            open.extend([&b, &n].into_iter().filter_map(|x| divide(x, &g)));
            open.push(g);
        }
        let symbols = base
            .iter()
            .map(|_| self.dummy(Some("log"), &[], None))
            .collect::<Result<Vec<_>>>()?;
        let mut map: ExprMap<Expr> = ExprMap::default();
        for (log, p, q) in logs {
            let mut terms = vec![];
            for (b, symbol) in base.iter().zip(&symbols) {
                let count = |n: &Integer| {
                    let (mut n, mut k) = (n.clone(), 0);
                    while let Some(rest) = divide(&n, b) {
                        n = rest;
                        k += 1;
                    }
                    k
                };
                let k: i64 = count(&p) - count(&q);
                if k != 0 {
                    terms.push(self.mul([self.integer(k), symbol.clone()])?);
                }
            }
            map.insert(log, self.add(terms)?);
        }
        Ok(Some(self.xreplace_one(e, &map)))
    }

    /// The values of all of `list` at one point where they are finite, to the
    /// digits that `evalf` vouches for. A zero that is not written as one has
    /// no such value: there the numerical evaluation gives only its own error.
    pub fn values_somewhere(&self, list: &[Expr]) -> Result<Option<Vec<num_complex::Complex64>>> {
        let (plain, _) = self.without_opaque_parts(list)?;
        let mut symbols: Vec<Expr> = plain.iter().flat_map(|e| self.free_symbols(e)).collect();
        symbols.sort_by_cached_key(crate::order::sort_key);
        symbols.dedup();
        for point in 0..if symbols.is_empty() { 1 } else { POINTS } {
            crate::interrupt::check_work()?;
            let Some(at) = self.point(&symbols, point) else {
                return Ok(None);
            };
            let values = plain
                .iter()
                .map(|e| {
                    let (re, im) = self.parts_of_value(&self.xreplace_one(e, &at))?;
                    let zero =
                        |e: &Expr| e.as_number().is_some_and(|n| n.is_zero() && n.prec() != 1);
                    if !(certain(&re) || certain(&im) || zero(&re) && zero(&im)) {
                        return None;
                    }
                    // A part without certain digits is small against the other.
                    let part = |e: &Expr| {
                        if certain(e) {
                            e.as_number().map_or(0.0, |n| n.to_f64())
                        } else {
                            0.0
                        }
                    };
                    let value = num_complex::Complex64::new(part(&re), part(&im));
                    // What is too small for these numbers is not a zero.
                    (value.norm() != 0.0 || zero(&re) && zero(&im)).then_some(value)
                })
                .collect();
            if let Some(values) = values {
                return Ok(Some(values));
            }
        }
        Ok(None)
    }

    /// Values for the symbols that their assumptions allow.
    fn point(&self, symbols: &[Expr], point: usize) -> Option<ExprMap<Expr>> {
        symbols
            .iter()
            .enumerate()
            .map(|(k, s)| Some((s.clone(), self.allowed_value(s, k, point)?)))
            .collect()
    }

    /// `list` with a symbol for each of the parts that have no value (undefined
    /// functions, derivatives, elements of a matrix), and whether these have
    /// only symbols and numbers as arguments.
    fn without_opaque_parts(&self, list: &[Expr]) -> Result<(Vec<Expr>, bool)> {
        let mut map: ExprMap<Expr> = ExprMap::default();
        let mut simple = true;
        let mut stack = list.to_vec();
        let mut seen: ExprMap<()> = ExprMap::default();
        while let Some(e) = stack.pop() {
            if seen.insert(e.clone(), ()).is_some() {
                continue;
            }
            let opaque = match e.node() {
                Node::Apply(..) | Node::Compound(Compound::Derivative, _) => true,
                Node::Compound(Compound::Ext(h), _) => {
                    crate::ext::family(h.family).is_pivot_atom(*h)
                }
                _ => false,
            };
            if !opaque {
                stack.extend(e.args().iter().cloned());
                continue;
            }
            simple &= !post_order(std::slice::from_ref(&e)).iter().any(|n| {
                matches!(
                    n.node(),
                    Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(..)
                )
            });
            let known: Vec<(Fact, bool)> = [Fact::Real, Fact::Positive, Fact::Commutative]
                .into_iter()
                .filter_map(|f| Some((f, ask(&e, f)?)))
                .collect();
            let symbol = self.dummy(Some("part"), &known, None)?;
            map.insert(e, symbol);
        }
        if map.is_empty() {
            return Ok((list.to_vec(), true));
        }
        Ok((
            list.iter().map(|e| self.xreplace_one(e, &map)).collect(),
            simple,
        ))
    }

    /// Whether `e` has a value that is not zero, to the digits that `evalf`
    /// vouches for, at one of a few points.
    pub fn has_value_other_than_zero(&self, e: &Expr) -> Result<bool> {
        let mut symbols: Vec<Expr> = self.free_symbols(e).into_iter().collect();
        symbols.sort_by_cached_key(crate::order::sort_key);
        for point in 0..if symbols.is_empty() { 1 } else { POINTS } {
            crate::interrupt::check_work()?;
            let Some(at) = self.point(&symbols, point) else {
                return Ok(false);
            };
            if self.is_certainly_nonzero(&self.xreplace_one(e, &at)) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether the number `e` has a value, and no digit other than zero can be
    /// computed.
    pub fn has_only_zero_digits(&self, e: &Expr) -> bool {
        self.parts_of_value(e)
            .is_some_and(|(re, im)| [&re, &im].iter().all(|p| p.as_number().is_some()))
            && !self.is_certainly_nonzero(e)
    }

    /// Whether the number `e` has digits other than zero. The digits left over
    /// from a cancellation can look certain, above all in one part of a complex
    /// number: a tiny value has to come out again with more digits.
    fn is_certainly_nonzero(&self, e: &Expr) -> bool {
        let Some((re, im)) = self.parts_of_value(e) else {
            return false;
        };
        if !certain(&re) && !certain(&im) {
            return false;
        }
        let float = |e: &Expr| e.as_number().map_or(f64::NAN, |n| n.to_f64());
        let size = float(&re).abs().max(float(&im).abs());
        if size > TINY {
            return true;
        }
        let Some((re2, im2)) = self.parts_of_digits(e, 60) else {
            return false;
        };
        // The quotient is not too small for a float.
        [(re, re2), (im, im2)].iter().any(|(a, b)| {
            certain(a)
                && self
                    .div(b, a)
                    .is_ok_and(|quotient| (float(&quotient) - 1.0).abs() < 1e-6)
        })
    }

    /// Whether `e` has a value at one of a few points where no digit other
    /// than zero can be computed. These points are in general position, so
    /// that this doesn't find the zeros of a polynomial.
    pub fn zero_at_some_point(&self, e: &Expr) -> Result<bool> {
        let mut symbols: Vec<Expr> = self.free_symbols(e).into_iter().collect();
        symbols.sort_by_cached_key(crate::order::sort_key);
        for point in 0..if symbols.is_empty() { 1 } else { 2 * POINTS } {
            crate::interrupt::check_work()?;
            let Some(mut at) = self.point(&symbols, point % POINTS) else {
                return Ok(false);
            };
            if point >= POINTS {
                // The same signs for all symbols in the first points, and
                // here the second one differs from its neighbors.
                for (k, s) in symbols.iter().enumerate().skip(1).step_by(2) {
                    if let Some(value) = self.allowed_value(s, k, (point + 1) % POINTS) {
                        at.insert(s.clone(), value);
                    }
                }
            }
            let there = self.xreplace_one(e, &at);
            if self.has_only_zero_digits(&there) && self.vanishes(&there)? != Some(false) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The real and imaginary part of the value of an expression without
    /// symbols.
    pub(crate) fn parts_of_value(&self, e: &Expr) -> Option<(Expr, Expr)> {
        self.parts_of_digits(e, 15)
    }

    fn parts_of_digits(&self, e: &Expr, digits: usize) -> Option<(Expr, Expr)> {
        let value = self.evalf(
            e,
            digits as _,
            &crate::build::evalf::EvalfOptions::default(),
        );
        if crate::build::take_pending_error().is_some() {
            return None;
        }
        let value = value.ok()?;
        match value.node() {
            Node::Number(_) => Some((value.clone(), self.zero())),
            _ if post_order(std::slice::from_ref(&value)).len() > 8 => None,
            _ => self.as_real_imag(&value, true, None),
        }
    }

    /// A number that agrees with all assumptions about the `k`-th symbol,
    /// another one for each point.
    fn allowed_value(&self, symbol: &Expr, k: usize, point: usize) -> Option<Expr> {
        const PRIMES: [i64; 9] = [3, 2, 5, 7, 11, 13, 17, 19, 23];
        let at = k + 4 * point;
        let p = PRIMES[at % PRIMES.len()] + 30 * (at / PRIMES.len()) as i64;
        let i = self.imaginary_unit();
        let positive = self.rat((3 * p + 1).into(), 7.into());
        let negative = self.neg_(&positive);
        let complex = self.add_(vec![
            self.rat((p + 1).into(), 5.into()),
            self.mul_(vec![self.rat((k as i64 + 2).into(), 3.into()), i.clone()]),
        ]);
        let root = self.pow_(&self.int(p), &self.rat(1.into(), 2.into()));
        let mut candidates = match point {
            0 => vec![positive.clone(), negative.clone(), complex.clone()],
            1 => vec![complex.clone(), negative.clone(), positive.clone()],
            _ => vec![negative.clone(), complex.clone(), positive.clone()],
        };
        candidates.extend([
            self.int(p),
            self.int(PRIMES[at % PRIMES.len()]),
            self.int(-p),
            self.int(2 * p),
            self.int(-2 * p),
            self.int(6 * p + 9),
            root.clone(),
            self.neg_(&root),
            self.mul_(vec![i, positive]),
            self.pi(),
            self.neg_(&self.pi()),
        ]);
        candidates.into_iter().find(|value| {
            Fact::ALL.into_iter().all(|f| {
                // Every number is commutative and none is polar.
                matches!(f, Fact::Polar)
                    || match (ask(symbol, f), ask(value, f)) {
                        (Some(a), Some(b)) => a == b,
                        _ => true,
                    }
            })
        })
    }
}
