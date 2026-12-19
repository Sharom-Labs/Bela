//! Bounded recognition of closed forms, with exact input bounds and certified
//! candidate enclosures. A compatible expression is a guess, not an identity.
use num_bigint::BigInt;
use num_rational::BigRational as Q;
use num_traits::{One, Signed, Zero};
use bela_ball::{Ball, Dyadic, Precision};

mod basis;

pub enum Input<'a> {
    Decimal(&'a str),
    Interval(&'a str, &'a str),
    Radius(&'a str, &'a str),
    Ball(&'a Ball),
}

#[derive(Debug)]
pub enum Error {
    Input(&'static str),
    Arithmetic(bela_ball::Error),
}
impl From<bela_ball::Error> for Error {
    fn from(error: bela_ball::Error) -> Self {
        Self::Arithmetic(error)
    }
}

pub enum Outcome {
    InsufficientPrecision,
    NoMatch,
    Candidates(Vec<Candidate>),
}

pub struct Candidate {
    pub expression: String,
    pub cost_bits: u32,
    pub enclosure: (Dyadic, Dyadic),
    pub residual: (Dyadic, Dyadic),
    pub codata_edition: Option<&'static str>,
}

type Result<T> = std::result::Result<T, Error>;

fn whole(n: i64) -> Q {
    Q::from_integer(n.into())
}

/// Decimal value and the unit in its last written place. Validate before
/// expanding powers so both storage and search precision remain bounded.
fn decimal(text: &str) -> Result<(Q, Q)> {
    const INVALID: Error = Error::Input(
        "expected a finite decimal string (at most 120 digits and exponent magnitude 120)",
    );
    let text = text.trim();
    if text.len() > 128 {
        return Err(INVALID);
    }
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i32>().map_err(|_| INVALID)?),
        None => (text, 0),
    };
    let unsigned = mantissa.strip_prefix(['+', '-']).unwrap_or(mantissa);
    let (integral, fractional) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits = format!("{integral}{fractional}");
    if digits.is_empty()
        || digits.len() > 120
        || exponent.unsigned_abs() > 120
        || !digits.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(INVALID);
    }
    let mut n = digits.parse::<BigInt>().map_err(|_| INVALID)?;
    if mantissa.starts_with('-') {
        n = -n;
    }
    let scale = exponent - fractional.len() as i32;
    let power = BigInt::from(10).pow(scale.unsigned_abs());
    let quantum = if scale < 0 {
        Q::new(1.into(), power)
    } else {
        Q::from_integer(power)
    };
    Ok((quantum.clone() * n, quantum))
}

fn exact(x: &Dyadic) -> Result<Q> {
    let e = x.exponent();
    if e.unsigned_abs() > 4096 || x.coefficient().bits() > 4096 {
        return Err(Error::Input(
            "ball exceeds recognition's dyadic bounds budget",
        ));
    }
    if e < 0 {
        Ok(Q::new(
            x.coefficient().clone(),
            BigInt::one() << e.unsigned_abs() as usize,
        ))
    } else {
        Ok(Q::from_integer(x.coefficient() << e as usize))
    }
}

fn enclose(x: &Q, p: Precision) -> bela_ball::Result<Ball> {
    Ball::rational(x.numer().clone(), x.denom().clone(), p)
}

fn bounds(input: Input<'_>) -> Result<(Q, Q)> {
    let around = |center: Q, radius: Q| (&center - &radius, center + radius);
    let (lo, hi) = match input {
        Input::Decimal(s) => {
            let (center, quantum) = decimal(s)?;
            around(center, quantum / whole(2))
        }
        Input::Radius(c, r) => around(decimal(c)?.0, decimal(r)?.0),
        Input::Interval(l, h) => (decimal(l)?.0, decimal(h)?.0),
        Input::Ball(ball) => {
            let (l, h) = ball.bounds()?;
            (exact(&l)?, exact(&h)?)
        }
    };
    if lo > hi {
        return Err(Error::Input("reversed interval or negative radius"));
    }
    Ok((lo, hi))
}

/// Floor of log2 on a positive exact rational.
fn information(x: &Q) -> i64 {
    let n = x.numer();
    let d = x.denom();
    let k = n.bits() as i64 - d.bits() as i64;
    let below = if k >= 0 {
        n < &(d << k as usize)
    } else {
        &(n << (-k) as usize) < d
    };
    k - i64::from(below)
}

fn convergents(x: Q) -> Vec<Q> {
    let negative = x.is_negative();
    let (mut n, mut d) = x.abs().into_raw();
    let (mut h0, mut h1) = (BigInt::zero(), BigInt::one());
    let (mut k0, mut k1) = (BigInt::one(), BigInt::zero());
    let mut out = Vec::new();
    while !d.is_zero() {
        let a = &n / &d;
        let (h, k) = (&a * &h1 + &h0, &a * &k1 + &k0);
        if h > 1_000_000.into() || k > 1_000.into() {
            break;
        }
        out.push(Q::new(if negative { -&h } else { h.clone() }, k.clone()));
        (h0, h1, k0, k1) = (h1, h, k1, k);
        (n, d) = (d.clone(), n % d);
    }
    out
}

fn coefficient_cost(x: &Q) -> u32 {
    (x.numer().bits() + x.denom().bits()) as u32
}

pub fn recognize(input: Input<'_>) -> Result<Outcome> {
    let (lo, hi) = bounds(input)?;
    let center = (&lo + &hi) / whole(2);
    let width = &hi - &lo;
    let budget = if width.is_zero() {
        1024
    } else {
        information(&(center.abs().max(Q::one()) / width))
    };
    if budget < 24 {
        return Ok(Outcome::InsufficientPrecision);
    }
    let p = Precision::new((budget.clamp(24, 960) + 64) as u32)?;
    let center_ball = enclose(&center, p)?;
    let mut ranked = Vec::new();
    let mut withheld = false;
    let mut consider =
        |expression: String, cost_bits: u32, ball: Ball, codata_edition| -> Result<()> {
            let enclosure = ball.bounds()?;
            if exact(&enclosure.0)? < lo || exact(&enclosure.1)? > hi {
                return Ok(());
            }
            if i64::from(cost_bits) + 12 > budget {
                withheld = true;
                return Ok(());
            }
            let residual = ball.sub(&center_ball, p)?.bounds()?;
            let distance = (exact(ball.midpoint())? - &center).abs();
            ranked.push((
                distance,
                Candidate {
                    expression,
                    cost_bits,
                    enclosure,
                    residual,
                    codata_edition,
                },
            ));
            Ok(())
        };
    for q in convergents(center.clone()) {
        consider(
            q.to_string(),
            4 + coefficient_cost(&q),
            enclose(&q, p)?,
            None,
        )?;
    }
    if let Some((name, edition, ratio)) = basis::pressure_ratio()? {
        consider(name, 16, enclose(&ratio, p)?, Some(edition))?;
    }
    // A point cannot certify irrational expressions via a positive-width
    // enclosure. Avoid the transcendental search for exact point input.
    if lo != hi {
        for (name, cost, ball) in basis::algebraic(p)? {
            consider(name, cost, ball, None)?;
        }
        for (name, value) in basis::transcendental(p)? {
            let b = exact(value.midpoint())?;
            for q in convergents(&center / &b) {
                if q.is_zero() {
                    continue;
                }
                let formula = if q == Q::one() {
                    name.to_owned()
                } else if q.numer().is_one() {
                    format!("{name}/{}", q.denom())
                } else {
                    format!("({q})*{name}")
                };
                consider(
                    formula,
                    12 + coefficient_cost(&q),
                    value.mul(&enclose(&q, p)?, p)?,
                    None,
                )?;
            }
        }
    }
    ranked.sort_by(|(d1, a), (d2, b)| {
        a.cost_bits
            .cmp(&b.cost_bits)
            .then(d1.cmp(d2))
            .then(a.expression.cmp(&b.expression))
    });
    ranked.truncate(8);
    Ok(if ranked.is_empty() {
        if withheld {
            Outcome::InsufficientPrecision
        } else {
            Outcome::NoMatch
        }
    } else {
        Outcome::Candidates(ranked.into_iter().map(|(_, c)| c).collect())
    })
}
