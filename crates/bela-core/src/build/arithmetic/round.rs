//! SymPy's `Expr.round(n=None)`: a number rounded to `n` decimal digits
//! (to an `Integer` when `n` is None), ties to even, with SymPy's
//! precision bookkeeping (the `Float`s' own precision caps the digits).

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{Signed, Zero};

use crate::assume::{Fact, ask};
use crate::build::evalf::{EvalfError, EvalfOptions, dps_to_prec, prec_to_dps};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node, Special};
use crate::number::{Float, Integer, Number, python_int};

/// How often rounding goes on to the real part of a number that isn't known to
/// be real. Each step can bring the part into a form whose realness is known.
const REAL_PART_SPLITS: u8 = 4;

fn evalf_error(e: EvalfError) -> Error {
    match e {
        EvalfError::PrecisionExhausted(m) => Error::PrecisionExhausted(m),
        EvalfError::NotImplemented(m) => Error::NotImplemented(m),
        EvalfError::Unsupported(m) => Error::Unsupported(m),
        EvalfError::Value(m) => Error::InvalidArgument(m),
        EvalfError::Type(m) => Error::Type(m),
    }
}

/// `pure_complex(v, or_real=True)`: `v` is `h + c*I` (or a real number)
/// with `h` and `c` numbers.
fn pure_complex(v: &Expr) -> bool {
    let imag = |t: &Expr| match t.node() {
        Node::Special(Special::ImaginaryUnit) => true,
        Node::Mul(_) => {
            let a = t.args();
            a.len() == 2
                && a[0].as_number().is_some()
                && matches!(a[1].node(), Node::Special(Special::ImaginaryUnit))
        }
        _ => false,
    };
    match v.node() {
        Node::Number(_) => true,
        Node::Add(_) => {
            let a = v.args();
            a.len() == 2 && a[0].as_number().is_some() && imag(&a[1])
        }
        _ => imag(v),
    }
}

fn float_of(e: &Expr) -> Option<&Float> {
    match e.as_number() {
        Some(Number::Float(f)) => Some(f),
        _ => None,
    }
}

fn decimal_shift(scale: i64) -> Result<usize> {
    usize::try_from(scale.unsigned_abs())
        .map_err(|_| Error::Overflow("rounding decimal scale does not fit usize".into()))
}

impl Context {
    fn round_evalf(&self, e: &Expr, n: i64) -> Result<Expr> {
        self.evalf(e, n, &EvalfOptions::default())
            .map_err(evalf_error)
    }

    /// `Float._new` of an exact rational at `dps` digits.
    fn round_float(&self, p: &BigInt, q: &BigInt, dps: i64) -> Result<Expr> {
        let prec = dps_to_prec(dps);
        let mpf = bela_mp::mpf::from_rational(p, q, prec, bela_mp::Rnd::Nearest)?;
        Ok(self.float_mpf(mpf, prec, false))
    }

    /// `_mag(x)`: the decimal magnitude of a number (`_mag(12) == 2`,
    /// `_mag(0.012) == -1`).
    fn round_mag(&self, x: &Expr) -> Result<i64> {
        // `xpos = abs(x.n())`; the magnitude is `floor(log10(xpos)) + 1`
        // (SymPy's float `log10` estimate, corrected by its check), found
        // exactly here so that values beyond a float's range work too.
        let v = self.round_evalf(x, 15)?;
        let (p, q): (BigInt, BigInt) = match v.as_number() {
            Some(Number::Float(f)) => {
                let r = f.to_big_rational().ok_or_else(crate::number::too_large)?;
                (r.numer().clone(), r.denom().clone())
            }
            Some(n) => match n.to_big_rational() {
                Some(r) => (r.numer().clone(), r.denom().clone()),
                None => return Err(Error::Type("Cannot convert expression to float".into())),
            },
            None => return Err(Error::Type("Cannot convert expression to float".into())),
        };
        let (p, q) = (p.abs(), q.abs());
        if p.is_zero() {
            return Ok(0);
        }
        // SymPy's estimate `ceil(log10(float(xpos)))`, then its check
        // `xpos/10**mag >= 1` in `Float` arithmetic at `xpos`'s precision.
        if let Some(Number::Float(f)) = v.as_number() {
            let xf = f.value().abs();
            if xf.is_finite() && xf > 0.0 {
                let prec = f.prec();
                let mut mag = xf.log10().ceil() as i64;
                let rnd = bela_mp::Rnd::Nearest;
                let ten = num_traits::pow(BigInt::from(10), decimal_shift(mag)?);
                let rhs = if mag >= 0 {
                    bela_mp::mpf::from_int(ten, prec, rnd)
                } else {
                    bela_mp::mpf::from_rational(&BigInt::from(1), &ten, prec, rnd)?
                };
                let xpos = bela_mp::mpf::mpf_abs(f.mpf(), prec, rnd);
                let ratio = bela_mp::mpf::mpf_div(&xpos, &rhs, prec, rnd)?;
                if bela_mp::mpf::mpf_ge(&ratio, &bela_mp::mpf::from_int(1, prec, rnd)) {
                    mag += 1;
                }
                return Ok(mag);
            }
        }
        if p >= q {
            let whole = &p / &q;
            return Ok(whole.to_string().len() as i64);
        }
        // `p/q < 1`: the smallest `m` with `p*10**m >= q` gives `1 - m`.
        let mut m = (q.to_string().len() as i64 - p.to_string().len() as i64).max(1);
        let ten =
            |k: i64| -> Result<BigInt> { Ok(num_traits::pow(BigInt::from(10), decimal_shift(k)?)) };
        while m > 1 && &p * ten(m - 1)? >= q {
            m -= 1;
        }
        while &p * ten(m)? < q {
            m += 1;
        }
        Ok(1 - m)
    }

    /// `x.round(n)` (see the module docs).
    pub fn expr_round(&self, x: &Expr, n: Option<&Integer>) -> Result<Expr> {
        self.round_parts(x, n, REAL_PART_SPLITS)
    }

    /// [`Context::expr_round`], with at most `splits` more steps to the real
    /// part of a number that isn't known to be real. A real part can be the
    /// number itself, still without a known sign or realness.
    fn round_parts(&self, x: &Expr, n: Option<&Integer>, splits: u8) -> Result<Expr> {
        if !crate::assume::is_number(x) {
            return Err(Error::Type("Cannot round symbolic expression".into()));
        }
        if !x.args().is_empty() {
            let approx = self.round_evalf(x, 2)?;
            if !pure_complex(&approx) {
                return Err(Error::Type(format!(
                    "Expected a number but got {}:",
                    crate::order::class_name(x)
                )));
            }
        } else if matches!(
            x.node(),
            Node::Special(
                Special::NaN
                    | Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
            )
        ) {
            return Ok(x.clone());
        }
        let xr = ask(x, Fact::ExtendedReal);
        if xr != Some(true) && splits > 0 {
            let (r, i) = self.as_real_imag_pub(x)?;
            if xr == Some(false) {
                // Both parts are real, so each step must come to an end.
                let left = splits.saturating_sub(1);
                let r = self.round_parts(&r, n, left)?;
                let i = self.round_parts(&i, n, left)?;
                let ii = self.mul([self.imaginary_unit(), i])?;
                return self.add([r, ii]);
            }
            if r != *x && self.equals(&i, &self.zero())? == Some(true) {
                return self.round_parts(&r, n, splits - 1);
            }
        }
        if x.as_number().is_some_and(Number::is_zero) {
            return Ok(if n.is_none() { self.zero() } else { x.clone() });
        }
        // `as_int(n or 0)`.
        let p: i64 = match n {
            Some(n) => i64::try_from(n.to_big())
                .map_err(|_| Error::Overflow("Python int too large to convert to C long".into()))?,
            None => 0,
        };
        if let Some(Number::Integer(i)) = x.as_number() {
            let r = python_int::round(&i.to_big(), &BigInt::from(p));
            return Ok(self.integer(Integer::from_big(r)));
        }
        let digits = self.round_mag(x)?;
        let mut allow = digits + p;
        let precs: Vec<i64> = crate::traverse::post_order(std::slice::from_ref(x))
            .iter()
            .filter_map(|e| float_of(e).map(Float::prec))
            .collect();
        let dps = match precs.iter().max() {
            Some(&m) => {
                let d = prec_to_dps(m);
                allow = allow.min(d);
                d
            }
            None => allow.max(15),
        };
        let shift = dps - digits;
        let extra = 1;
        let xn = self.round_evalf(x, dps + extra)?;
        let ten_shift = self.pow(&self.integer(10), &self.integer(shift))?;
        let xf = self.mul([xn.clone(), ten_shift.clone()])?;
        if float_of(&xf).is_some_and(|f| f.prec() == 1) {
            if self.equals(x, &self.zero())? == Some(true) {
                return Ok(self.float(0.0));
            }
            return Err(Error::InvalidArgument(
                "not computing with precision".into(),
            ));
        }
        // `Integer(xf)`: truncated toward zero.
        let mut xi: BigInt = match xf.as_number() {
            Some(n) => n.truncated()?.to_big(),
            None => return Err(Error::Type("Cannot convert to Integer".into())),
        };
        // `x > 0`, from the exact value of `xf` (a float underflows).
        let positive = match xf.as_number() {
            Some(Number::Float(f)) => !f.is_zero() && !f.is_negative(),
            Some(n) => n.to_big_rational().is_some_and(|r| r.is_positive()),
            None => false,
        };
        let sign: i64 = if positive { 1 } else { -1 };
        let d = self.sub(&xf, &self.integer(Integer::from_big(xi.clone())))?;
        let d = self.round_evalf(&d, extra)?;
        let dif2 = sign as f64
            * match d.as_number() {
                Some(Number::Float(f)) => f.value(),
                Some(n) => n.to_f64(),
                None => 0.0,
            };
        if dif2 < 0.0 {
            return Err(Error::NotImplemented(
                "not expecting int(x) to round away from 0".into(),
            ));
        }
        if dif2 > 0.5 {
            xi += sign;
        } else if dif2 == 0.5 {
            xi += if xi.is_odd() { sign } else { -sign };
        }
        let ip = p - shift;
        let xr = python_int::round(&xi, &BigInt::from(ip));
        let ten = num_traits::pow(BigInt::from(10), decimal_shift(shift)?);
        let (num, den) = if shift >= 0 {
            (xr, ten)
        } else {
            (xr * ten, BigInt::from(1))
        };
        let g = num.gcd(&den);
        let (num, den) = if g.is_zero() {
            (num, den)
        } else {
            (&num / &g, &den / &g)
        };
        if den == BigInt::from(1) {
            if n.is_none() {
                return Ok(self.integer(Integer::from_big(num)));
            }
            return self.round_float(&num, &den, dps);
        }
        // `if not allow and rv > self: allow += 1`.
        if allow == 0 {
            let rv = num.to_string().parse::<f64>().unwrap_or(0.0)
                / den.to_string().parse::<f64>().unwrap_or(1.0);
            let xv = match float_of(&xn) {
                Some(f) => f.value(),
                None => xn.as_number().map_or(0.0, Number::to_f64),
            };
            if rv > xv {
                allow += 1;
            }
        }
        self.round_float(&num, &den, allow)
    }
}
