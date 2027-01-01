use super::*;

/// Read a Gaussian integer in the ordinary, evaluated arithmetic form.
pub(super) fn gaussian_parts(x: &Expr) -> Option<(i64, i64)> {
    let integer = |e: &Expr| match e.node() {
        Node::Number(Number::Integer(i)) => i.to_i64(),
        _ => None,
    };
    let is_i = |e: &Expr| matches!(e.node(), Node::Special(Special::ImaginaryUnit));
    let imaginary = |e: &Expr| {
        if is_i(e) {
            return Some(1);
        }
        if let Node::Mul(factors) = e.node()
            && !e.is_ordered()
            && let [a, b] = &**factors
        {
            if is_i(a) {
                return integer(b);
            }
            if is_i(b) {
                return integer(a);
            }
        }
        None
    };
    let (re, im) = match x.node() {
        Node::Add(parts) if !x.is_ordered() => {
            let [a, b] = &**parts else {
                return None;
            };
            if let Some(re) = integer(a) {
                (re, imaginary(b)?)
            } else {
                (integer(b)?, imaginary(a)?)
            }
        }
        Node::Mul(_) => (0, imaginary(x)?),
        _ => return None,
    };
    (im != 0).then_some((re, im))
}

pub(super) fn integer_bits(part: i64) -> i64 {
    i64::from(64 - part.unsigned_abs().leading_zeros())
}

/// Skip visiting the arithmetic when neither component can round.
fn exact_gaussian_integer(x: &Expr, prec: i64) -> Option<MpNum> {
    let (re, im) = gaussian_parts(x)?;
    if integer_bits(re).max(integer_bits(im)) > prec {
        return None;
    }
    Some(MpNum::C((
        mp::from_int(re, 0, FAST),
        mp::from_int(im, 0, FAST),
    )))
}

impl Evaluator<'_> {
    /// `x._to_mpmath(prec, allow_ints)`; `None` is SymPy's `ValueError`.
    pub fn to_mpmath(self, x: &Expr, prec: i64, allow_ints: bool) -> Option<MpNum> {
        if let Node::Number(Number::Integer(i)) = x.node() {
            if allow_ints {
                return Some(MpNum::R(mp::from_int(i.to_big(), 0, FAST)));
            }
        }
        if let Some(v) = self.to_mpmath_atom(x, prec) {
            return Some(v);
        }
        if let Some(v) = exact_gaussian_integer(x, prec) {
            return Some(v);
        }
        match self.evalf_(x, prec, &mut Opts::default()) {
            Ok(Res::Val(q)) => Some(match (q.re, q.im) {
                (re, Some(im)) => MpNum::C((re.unwrap_or_else(Mpf::zero), im)),
                (Some(re), None) => MpNum::R(re),
                (None, None) => MpNum::R(Mpf::zero()),
            }),
            Ok(Res::Zoo) | Err(Fail::NotImpl) => {
                let v = self.eval_evalf(x, prec)?;
                if let Some(Number::Float(f)) = v.as_number() {
                    return Some(MpNum::R(f.mpf().clone()));
                }
                // `v.as_real_imag()`, also of a symbolic value whose
                // parts are numbers (`2.0**(x - oo)` has parts 0, 0).
                let (re, im) = match self.numeric_real_imag(&v) {
                    Some(parts) => parts,
                    None => self.as_real_imag(&v, true, None)?,
                };
                let part = |p: &Expr| match p.as_number() {
                    Some(Number::Integer(i)) if allow_ints => {
                        Some(mp::from_int(i.to_big(), 0, FAST))
                    }
                    Some(Number::Float(f)) => Some(f.mpf().clone()),
                    _ => None,
                };
                Some(MpNum::C((part(&re)?, part(&im)?)))
            }
            Err(Fail::Err(_) | Fail::MagnitudeUnknown) => None,
        }
    }
}
