//! Functions without a machine version, by the numerical evaluator of
//! expressions (`N`).
use bela_core::hash::ExprMap;
use bela_core::{EvalfOptions, Expr, Node, Result, Special, number::Number};
use num_complex::Complex64;

use crate::Register;

/// A part with fewer correct bits has no value.
const ENOUGH_BITS: i64 = 40;
const DIGITS: i64 = 15;

/// One such function with everything below it. Its argument isn't taken from
/// registers: the value can depend on what rounding hides, such as that the
/// argument is exactly on a branch cut.
#[derive(Debug)]
pub(crate) struct Numeric {
    expr: Expr,
    inputs: Vec<(Expr, Register)>,
    /// Whether a constant in it isn't real.
    pub(crate) complex: bool,
}

impl Numeric {
    /// An error if it has no value at any of a few points.
    pub(crate) fn new(expr: &Expr, registers: &ExprMap<Register>) -> Result<Self> {
        let mut inputs: Vec<(Expr, Register)> = Vec::new();
        let mut complex = false;
        let (mut seen, mut stack) = (ExprMap::default(), vec![expr.clone()]);
        while let Some(e) = stack.pop() {
            if seen.insert(e.clone(), ()).is_some() {
                continue;
            }
            match e.node() {
                Node::Symbol(_) => match registers.get(&e) {
                    Some(&r) => inputs.push((e, r)),
                    None => return Err(crate::lower::unsupported(&e)),
                },
                Node::Special(Special::ImaginaryUnit) => complex = true,
                Node::Number(_)
                | Node::Special(_)
                | Node::Add(_)
                | Node::Mul(_)
                | Node::Pow(_)
                | Node::Func(..) => stack.extend(e.args().iter().cloned()),
                Node::Compound(head, _) if crate::condition::known(*head) => {
                    stack.extend(e.args().iter().cloned());
                }
                _ => return Err(crate::lower::unsupported(&e)),
            }
        }
        complex = complex || !real_constants(expr);
        inputs.sort_by_key(|(_, r)| *r);
        let numeric = Self {
            expr: expr.clone(),
            inputs,
            complex,
        };
        let known = [0.625, 1.5, 2.0, -1.0].into_iter().any(|x| {
            let step = |i: usize| x * (1.0 + i as f64 / 8.0);
            let at = |i: usize| Complex64::from(if x.fract() == 0.0 { x } else { step(i) });
            let values = (0..numeric.inputs.len()).map(at).collect::<Vec<_>>();
            numeric.at(&values).is_some()
        });
        if known {
            Ok(numeric)
        } else {
            Err(crate::lower::unsupported(expr))
        }
    }

    pub(crate) fn registers(&self) -> impl Iterator<Item = Register> + '_ {
        self.inputs.iter().map(|(_, r)| *r)
    }

    pub(crate) fn value(&self, input: impl Fn(Register) -> Complex64) -> Complex64 {
        let values: Vec<_> = self.registers().map(input).collect();
        self.at(&values).unwrap_or(f64::NAN.into())
    }

    fn at(&self, values: &[Complex64]) -> Option<Complex64> {
        if values.iter().any(|z| z.is_nan()) {
            return None;
        }
        let result = self.evaluated(values);
        // An error that `evalf` has set aside belongs to these inputs. It must not
        // reach the next ones, which would have no value either.
        let failed = bela_core::take_pending_error().is_some();
        result.filter(|_| !failed)
    }

    fn evaluated(&self, values: &[Complex64]) -> Option<Complex64> {
        let c = self.expr.context();
        let pairs = self.inputs.iter().zip(values);
        let pairs: Vec<_> = pairs
            .map(|((x, _), z)| (x.clone(), number(*z, x)))
            .collect();
        let result = if values.iter().all(|z| z.is_finite()) {
            let options = EvalfOptions {
                subs: Some(pairs),
                ..Default::default()
            };
            c.evalf(&self.expr, DIGITS, &options)
        } else {
            let map: ExprMap<Expr> = pairs.into_iter().collect();
            let e = bela_core::subs::xreplace(std::slice::from_ref(&self.expr), &map).ok()?;
            c.evalf(&e[0], DIGITS, &Default::default())
        };
        machine_number(&result.ok()?)
    }
}

/// Whether the largest parts of `e` without symbols are real, as far as their
/// values are known.
fn real_constants(e: &Expr) -> bool {
    if e.args().is_empty() || bela_core::assume::facts(e).extended_real() == Some(true) {
        return true;
    }
    if matches!(e.node(), Node::Compound(..)) || !e.context().free_symbols(e).is_empty() {
        return e.args().iter().all(real_constants);
    }
    !constant(e).is_ok_and(|z| z.im != 0.0)
}

fn number(z: Complex64, like: &Expr) -> Expr {
    let c = like.context();
    let part = |x: f64| match x {
        f64::INFINITY => c.special(Special::Infinity),
        f64::NEG_INFINITY => c.special(Special::NegativeInfinity),
        _ => c.float(x),
    };
    if z.im == 0.0 {
        part(z.re)
    } else {
        part(z.re) + c.special(Special::ImaginaryUnit) * part(z.im)
    }
}

/// The value of a result of `evalf`, unless digits of it are unknown.
fn machine_number(e: &Expr) -> Option<Complex64> {
    match e.node() {
        Node::Special(Special::Infinity) => return Some(f64::INFINITY.into()),
        Node::Special(Special::NegativeInfinity) => return Some(f64::NEG_INFINITY.into()),
        _ => {}
    }
    let (re, im) = e.context().numeric_real_imag(e)?;
    let part = |e: &Expr| {
        let n = e.as_number()?;
        let bits = match n {
            Number::Float(x) => x.prec(),
            _ => i64::MAX,
        };
        Some((n.to_f64(), bits))
    };
    let ((x, x_bits), (y, y_bits)) = (part(&re)?, part(&im)?);
    let size = x.abs().max(y.abs());
    let settle = |value: f64, bits: i64| {
        if bits >= ENOUGH_BITS {
            Some(value)
        } else {
            // Nothing next to the other part.
            (value.abs() < size * f64::EPSILON).then_some(0.0)
        }
    };
    Some(Complex64::new(settle(x, x_bits)?, settle(y, y_bits)?))
}

/// A constant without a machine version.
pub(crate) fn constant(e: &Expr) -> Result<Complex64> {
    let value = e.context().evalf(e, DIGITS, &Default::default());
    let value = value.ok().and_then(|v| machine_number(&v));
    value.ok_or_else(|| crate::lower::unsupported(e))
}
