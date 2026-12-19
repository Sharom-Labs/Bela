//! Wigner 3j, 6j and 9j symbols, Clebsch-Gordan, Racah and Gaunt
//! coefficients and the Wigner D matrices (`sympy/physics/wigner.py`,
//! SymPy 1.14, BSD-3-Clause). The angular momenta are integers or half
//! integers, held here doubled; `int(x)` of such a value truncates toward
//! zero as Python's does.
#[allow(unused_imports)]
use crate::prelude::*;
use std::cell::RefCell;

use num_bigint::BigInt;
use num_traits::{Signed as _, ToPrimitive as _, Zero as _};

use crate::expr::{Func, Special};
use crate::number::Number;
use crate::{Error, Expr, Result};

thread_local! {
    /// `_Factlist`: the factorials computed so far.
    static FACTLIST: RefCell<Vec<BigInt>> = RefCell::new(vec![BigInt::from(1)]);
}

/// `_Factlist[n]`.
fn fact(n: i64) -> Result<BigInt> {
    let n = usize::try_from(n).map_err(|_| Error::Index("list index out of range".into()))?;
    FACTLIST.with(|f| {
        let mut f = f.borrow_mut();
        while f.len() <= n {
            let k = f.len();
            let next = &f[k - 1] * BigInt::from(k);
            f.push(next);
        }
        Ok(f[n].clone())
    })
}

/// `int(x/2)` of a doubled value: truncation toward zero.
fn int_half(x2: i64) -> i64 {
    x2 / 2
}

const TRIANGLE: &str = "j values must be integer or half integer and fulfill the triangle relation";

/// The doubled value of an integer or half-integer number, `None` for
/// another value.
fn doubled(e: &Expr) -> Option<i64> {
    match e.as_number()? {
        Number::Integer(i) => i.to_i64().and_then(|v| v.checked_mul(2)),
        Number::Rational(r) => {
            if r.denom().to_i64() == Some(2) {
                r.numer().to_i64()
            } else {
                None
            }
        }
        Number::Float(_) => {
            let v = e.as_number()?.to_f64();
            let twice = 2.0 * v;
            if twice.fract() == 0.0 && twice.abs() < 9.0e15 {
                Some(twice as i64)
            } else {
                None
            }
        }
    }
}

/// `_int_or_halfint(value)` (doubled), without narrowing exact inputs.
fn int_or_halfint(e: &Expr) -> Result<BigInt> {
    let value = match e.as_number() {
        Some(Number::Integer(i)) => Some(i.to_big() << 1usize),
        Some(Number::Rational(r)) if r.denom().to_i64() == Some(2) => Some(r.numer().to_big()),
        Some(Number::Float(_)) => doubled(e).map(BigInt::from),
        _ => None,
    };
    value.ok_or_else(|| {
        Error::InvalidArgument(format!(
            "expecting integer or half-integer, got {}",
            py_text(e)
        ))
    })
}

/// How the message shows a value: a `Float` as the Python float it is
/// converted to first.
fn py_text(e: &Expr) -> String {
    match e.as_number() {
        Some(n @ Number::Float(_)) => format!("{:?}", n.to_f64()),
        _ => crate::display::to_str(e),
    }
}

/// `as_int(value)`.
fn as_int(e: &Expr) -> Result<i64> {
    match e.as_number() {
        Some(Number::Integer(i)) => i.to_i64(),
        _ => None,
    }
    .ok_or_else(|| Error::InvalidArgument(format!("{} is not an integer", py_text(e))))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait WignerContext {
    /// `wigner_3j(j_1, j_2, j_3, m_1, m_2, m_3)`.
    fn wigner_3j(&self, args: &[Expr; 6]) -> Result<Expr>;
    /// `clebsch_gordan(j_1, j_2, j_3, m_1, m_2, m_3)`.
    fn clebsch_gordan(&self, args: &[Expr; 6]) -> Result<Expr>;
    /// `racah(aa, bb, cc, dd, ee, ff, prec)`.
    fn racah(&self, args: &[Expr; 6], prec: Option<i64>) -> Result<Expr>;
    /// `wigner_6j(j_1, ..., j_6, prec)`.
    fn wigner_6j(&self, args: &[Expr; 6], prec: Option<i64>) -> Result<Expr>;
    /// `wigner_9j(j_1, ..., j_9, prec)`.
    fn wigner_9j(&self, args: &[Expr; 9], prec: Option<i64>) -> Result<Expr>;
    /// `gaunt(l_1, l_2, l_3, m_1, m_2, m_3, prec)`.
    fn gaunt(&self, args: &[Expr; 6], prec: Option<i64>) -> Result<Expr>;
    /// `real_gaunt(l_1, l_2, l_3, mu_1, mu_2, mu_3, prec)`.
    fn real_gaunt(&self, args: &[Expr; 6], prec: Option<i64>) -> Result<Expr>;
    /// The rows of `wigner_d_small(J, beta)`, `half_beta` being `beta/2`.
    fn wigner_d_small(&self, j: &Expr, half_beta: &Expr) -> Result<Vec<Vec<Expr>>>;
    /// `wigner_d_small(J, beta)` as an immutable matrix.
    fn wigner_d_small_matrix(&self, j: &Expr, half_beta: &Expr) -> Result<Expr>;
    /// `wigner_d(J, alpha, beta, gamma)`.
    fn wigner_d(&self, j: &Expr, alpha: &Expr, half_beta: &Expr, gamma: &Expr) -> Result<Expr>;
}

impl WignerContext for crate::Context {
    fn wigner_3j(&self, args: &[Expr; 6]) -> Result<Expr> {
        let v: Vec<BigInt> = args.iter().map(int_or_halfint).collect::<Result<_>>()?;
        let [j1, j2, j3, m1, m2, m3] = [&v[0], &v[1], &v[2], &v[3], &v[4], &v[5]];
        // Forbidden couplings are exactly zero regardless of the size of
        // their inputs. Do not narrow until after the selection rules.
        if !(m1 + m2 + m3).is_zero()
            || j1 + j2 < *j3
            || j1 + j3 < *j2
            || j2 + j3 < *j1
            || [(j1, m1), (j2, m2), (j3, m3)]
                .into_iter()
                .any(|(j, m)| m.abs() > *j || j.bit(0) != m.bit(0))
        {
            return Ok(self.zero());
        }
        // The largest factorial argument, doubled, bounds the remaining
        // index arithmetic; all |m| <= j and the triangle inequalities hold.
        if (j1 + j2 + j3 + BigInt::from(2)).to_i64().is_none() {
            return Err(Error::Overflow(
                "Wigner 3j factorial index is too large".into(),
            ));
        }
        let narrow = |x: &BigInt| x.to_i64().expect("selection rules bound the argument");
        let [j1, j2, j3, m1, m2, m3] = [j1, j2, j3, m1, m2, m3].map(narrow);
        let f = |x2: i64| fact(int_half(x2));
        let num = f(j1 + j2 - j3)?
            * f(j1 - j2 + j3)?
            * f(-j1 + j2 + j3)?
            * f(j1 - m1)?
            * f(j1 + m1)?
            * f(j2 - m2)?
            * f(j2 + m2)?
            * f(j3 - m3)?
            * f(j3 + m3)?;
        let argsqrt = self.big_ratio(num, f(j1 + j2 + j3 + 2)?)?;
        let ressqrt = self.sqrt(&argsqrt)?;
        let imin = (-j3 + j1 + m2).max(-j3 + j2 - m1).max(0);
        let imax = (j2 + m2).min(j1 - m1).min(j1 + j2 - j3);
        let mut sumres = self.zero();
        for ii in int_half(imin)..=int_half(imax) {
            let i2 = 2 * ii;
            let den = fact(ii)?
                * f(i2 + j3 - j1 - m2)?
                * f(j2 + m2 - i2)?
                * f(j1 - i2 - m1)?
                * f(i2 + j3 - j2 + m1)?
                * f(j1 + j2 - j3 - i2)?;
            let sign = if ii % 2 == 0 { 1 } else { -1 };
            sumres = self.add([sumres, self.big_ratio(BigInt::from(sign), den)?])?;
        }
        let prefid = if int_half(j1 - j2 - m3) % 2 == 0 {
            1
        } else {
            -1
        };
        self.mul([self.mul([ressqrt, sumres])?, self.int(prefid)])
    }
    fn clebsch_gordan(&self, args: &[Expr; 6]) -> Result<Expr> {
        let [j1, j2, j3, m1, m2, m3] = args;
        let w = self.wigner_3j(&[
            j1.clone(),
            j2.clone(),
            j3.clone(),
            m1.clone(),
            m2.clone(),
            self.neg(m3)?,
        ])?;
        if w.is_zero() {
            return Ok(w);
        }
        let sign = self.pow(&self.int(-1), &self.add([self.sub(j1, j2)?, m3.clone()])?)?;
        let root = self.sqrt(&self.add([self.mul([self.int(2), j3.clone()])?, self.one()])?)?;
        self.mul([self.mul([sign, root])?, w])
    }
    fn racah(&self, args: &[Expr; 6], prec: Option<i64>) -> Result<Expr> {
        let v: Vec<i64> = args.iter().map(Self::racah_arg).collect::<Result<_>>()?;
        self.racah2([v[0], v[1], v[2], v[3], v[4], v[5]], prec)
    }
    fn wigner_6j(&self, args: &[Expr; 6], prec: Option<i64>) -> Result<Expr> {
        let v: Vec<i64> = args.iter().map(Self::racah_arg).collect::<Result<_>>()?;
        let sign = if int_half(v[0] + v[1] + v[3] + v[4]) % 2 == 0 {
            1
        } else {
            -1
        };
        let r = self.racah2([v[0], v[1], v[4], v[3], v[2], v[5]], prec)?;
        self.mul([self.int(sign), r])
    }
    fn wigner_9j(&self, args: &[Expr; 9], prec: Option<i64>) -> Result<Expr> {
        let j: Vec<i64> = args.iter().map(Self::racah_arg).collect::<Result<_>>()?;
        let imax = (j[0] + j[8]).min(j[1] + j[5]).min(j[3] + j[7]);
        let imin = imax.rem_euclid(2);
        let mut sumres = self.zero();
        let mut kk = imin;
        // Round only the complete exact 9j sum. Rounding individual Delta
        // coefficients in the Racah factors loses precision before cancellation.
        while kk <= imax {
            let a = self.racah2([j[0], j[1], j[8], j[5], j[2], kk], None)?;
            let b = self.racah2([j[3], j[5], j[7], j[1], j[4], kk], None)?;
            let c = self.racah2([j[0], j[3], j[8], j[7], j[6], kk], None)?;
            let term = self.mul([self.mul([self.mul([self.int(kk + 1), a])?, b])?, c])?;
            sumres = self.add([sumres, term])?;
            kk += 2;
        }
        match prec {
            Some(p) if p != 0 && !sumres.is_zero() => self.wigner_evalf(&sumres, p),
            _ => Ok(sumres),
        }
    }
    fn gaunt(&self, args: &[Expr; 6], prec: Option<i64>) -> Result<Expr> {
        let v: Vec<i64> = args.iter().map(as_int).collect::<Result<_>>()?;
        self.gaunt_int([v[0], v[1], v[2], v[3], v[4], v[5]], prec)
    }
    fn real_gaunt(&self, args: &[Expr; 6], prec: Option<i64>) -> Result<Expr> {
        let v: Vec<i64> = args.iter().map(as_int).collect::<Result<_>>()?;
        let [l1, l2, l3, mu1, mu2, mu3] = [v[0], v[1], v[2], v[3], v[4], v[5]];
        if [mu1, mu2, mu3].iter().filter(|&&m| m < 0).count() % 2 != 0 {
            return Ok(self.zero());
        }
        if (l1 + l2 + l3).rem_euclid(2) != 0 {
            return Ok(self.zero());
        }
        let lmax = l2 + l3;
        let mut lmin = (l2 - l3)
            .abs()
            .max((mu2 + mu3).abs().min((mu2 - mu3).abs()));
        if (lmin + lmax).rem_euclid(2) != 0 {
            lmin += 1;
        }
        if lmin > lmax {
            return Ok(self.zero());
        }
        let kd = |i: i64, j: i64| i64::from(i == j);
        let s = |e: i64| if e.rem_euclid(2) != 0 { -1 } else { 1 };
        let t = |x: i64| i64::from(x > 0);
        let a = |mu: i64, m: i64| t(-mu) * (s(m) * kd(m, mu) - kd(m, -mu));
        let b = |mu: i64, m: i64| t(mu) * (kd(m, mu) + s(m) * kd(m, -mu));
        let sqrt2 = self.sqrt(&self.int(2))?;
        let i = self.special(Special::ImaginaryUnit);
        let u = |mu: i64, m: i64| -> Result<Expr> {
            let complex = self.add([
                self.int(b(mu, m)),
                self.mul([i.clone(), self.int(a(mu, m))])?,
            ])?;
            let inner = self.add([self.int(kd(mu, 0) * kd(m, 0)), self.div(&complex, &sqrt2)?])?;
            self.mul([self.int(kd(mu.abs(), m.abs())), inner])
        };
        let mut ugnt = self.zero();
        for m1 in -l1..=l1 {
            let u1 = u(mu1, m1)?;
            for m2 in -l2..=l2 {
                let u2 = u(mu2, m2)?;
                let u3 = u(mu3, -m1 - m2)?;
                let product = self.mul([self.mul([u1.clone(), u2])?, u3])?;
                let re = self.func(Func::Re, &[product])?;
                let g = self.gaunt_int([l1, l2, l3, m1, m2, -m1 - m2], prec)?;
                ugnt = self.add([ugnt, self.mul([re, g])?])?;
            }
        }
        Ok(ugnt)
    }
    fn wigner_d_small(&self, j: &Expr, half_beta: &Expr) -> Result<Vec<Vec<Expr>>> {
        let n2 = self.add([self.mul([self.int(2), j.clone()])?, self.one()])?;
        let n = match n2.as_number() {
            Some(Number::Integer(i)) => i.to_i64(),
            _ => None,
        }
        .ok_or_else(|| {
            Error::Type("'Rational' object cannot be interpreted as an integer".into())
        })?;
        let n = n.max(0);
        let m: Vec<Expr> = (0..n)
            .map(|i| self.sub(j, &self.int(i)))
            .collect::<Result<_>>()?;
        let as_i = |e: &Expr| -> Result<i64> {
            match e.as_number() {
                Some(Number::Integer(i)) => i.to_i64(),
                _ => None,
            }
            .ok_or_else(|| Error::Type("expected an integer".into()))
        };
        let fac = |e: Expr| self.func(Func::Factorial, &[e]);
        let cos = self.func(Func::Cos, std::slice::from_ref(half_beta))?;
        let sin = self.func(Func::Sin, std::slice::from_ref(half_beta))?;
        let mut rows = Vec::with_capacity(m.len());
        for mi in &m {
            let mut row = Vec::with_capacity(m.len());
            for mj in &m {
                let j_mi = self.sub(j, mi)?;
                let j_mj = self.sub(j, mj)?;
                let sigmamax = as_i(&j_mi)?.min(as_i(&j_mj)?);
                let sigmamin = 0.max(as_i(&self.neg(&self.add([mi.clone(), mj.clone()])?)?)?);
                let ratio = self.div(
                    &self.div(
                        &self
                            .mul([fac(self.add([j.clone(), mi.clone()])?)?, fac(j_mi.clone())?])?,
                        &fac(self.add([j.clone(), mj.clone()])?)?,
                    )?,
                    &fac(j_mj.clone())?,
                )?;
                let dij = self.sqrt(&ratio)?;
                let mut terms = Vec::new();
                for s in sigmamin..=sigmamax {
                    let sv = self.int(s);
                    let k = self.sub(&j_mi, &sv)?;
                    let sign = self.pow(&self.int(-1), &k)?;
                    let b1 = self.func(Func::Binomial, &[self.add([j.clone(), mj.clone()])?, k])?;
                    let b2 = self.func(Func::Binomial, &[j_mj.clone(), sv.clone()])?;
                    let ce =
                        self.add([self.mul([self.int(2), sv.clone()])?, mi.clone(), mj.clone()])?;
                    let se = self.sub(
                        &self.sub(
                            &self.sub(
                                &self.mul([self.int(2), j.clone()])?,
                                &self.mul([self.int(2), sv])?,
                            )?,
                            mj,
                        )?,
                        mi,
                    )?;
                    let term = self.mul([
                        self.mul([self.mul([self.mul([sign, b1])?, b2])?, self.pow(&cos, &ce)?])?,
                        self.pow(&sin, &se)?,
                    ])?;
                    terms.push(term);
                }
                row.push(self.mul([dij, self.add(terms)?])?);
            }
            rows.push(row);
        }
        Ok(rows)
    }
    fn wigner_d_small_matrix(&self, j: &Expr, half_beta: &Expr) -> Result<Expr> {
        let rows = self.wigner_d_small(j, half_beta)?;
        let n = rows.len();
        bela_core::matrix_node::new(self, n, n, rows.into_iter().flatten().collect())
    }
    fn wigner_d(&self, j: &Expr, alpha: &Expr, half_beta: &Expr, gamma: &Expr) -> Result<Expr> {
        let d = self.wigner_d_small(j, half_beta)?;
        let n = d.len();
        let i = self.special(Special::ImaginaryUnit);
        let m: Vec<Expr> = (0..n as i64)
            .map(|k| self.sub(j, &self.int(k)))
            .collect::<Result<_>>()?;
        let mut values = Vec::with_capacity(n * n);
        for (a, mi) in m.iter().enumerate() {
            for (b, mj) in m.iter().enumerate() {
                let left = self.func(
                    Func::Exp,
                    &[self.mul([self.mul([i.clone(), mi.clone()])?, alpha.clone()])?],
                )?;
                let right = self.func(
                    Func::Exp,
                    &[self.mul([self.mul([i.clone(), mj.clone()])?, gamma.clone()])?],
                )?;
                values.push(self.mul([self.mul([left, d[a][b].clone()])?, right])?);
            }
        }
        bela_core::matrix_node::new(self, n, n, values)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait WignerContextInternal {
    fn big_ratio(&self, num: BigInt, den: BigInt) -> Result<Expr>;
    /// `_big_delta_coeff(aa, bb, cc, prec)`, the arguments doubled.
    fn big_delta_coeff(&self, aa: i64, bb: i64, cc: i64, prec: Option<i64>) -> Result<Expr>;
    fn wigner_evalf(&self, e: &Expr, prec: i64) -> Result<Expr>;
    /// `racah(aa, bb, cc, dd, ee, ff, prec)`, the arguments doubled.
    fn racah2(&self, a: [i64; 6], prec: Option<i64>) -> Result<Expr>;
    /// The doubled value of an argument of `racah` and the Wigner 6j and
    /// 9j symbols.
    fn racah_arg(e: &Expr) -> Result<i64>;
    fn gaunt_int(&self, v: [i64; 6], prec: Option<i64>) -> Result<Expr>;
}

impl WignerContextInternal for crate::Context {
    fn big_ratio(&self, num: BigInt, den: BigInt) -> Result<Expr> {
        self.div(&self.big(num), &self.big(den))
    }
    fn big_delta_coeff(&self, aa: i64, bb: i64, cc: i64, prec: Option<i64>) -> Result<Expr> {
        for s in [aa + bb - cc, aa + cc - bb, bb + cc - aa] {
            if s % 2 != 0 {
                return Err(Error::InvalidArgument(TRIANGLE.into()));
            }
        }
        if aa + bb - cc < 0 || aa + cc - bb < 0 || bb + cc - aa < 0 {
            return Ok(self.zero());
        }
        let f = |x2: i64| fact(int_half(x2));
        let num = f(aa + bb - cc)? * f(aa + cc - bb)? * f(bb + cc - aa)?;
        let argsqrt = self.big_ratio(num, f(aa + bb + cc + 2)?)?;
        let ressqrt = self.sqrt(&argsqrt)?;
        match prec {
            Some(p) if p != 0 => self.wigner_evalf(&ressqrt, p),
            _ => Ok(ressqrt),
        }
    }
    fn wigner_evalf(&self, e: &Expr, prec: i64) -> Result<Expr> {
        let v = self
            .evalf(e, prec, &crate::EvalfOptions::default())
            .map_err(|err| Error::InvalidArgument(format!("{err:?}")))?;
        self.func(Func::Re, &[v])
    }
    fn racah2(&self, a: [i64; 6], prec: Option<i64>) -> Result<Expr> {
        let [aa, bb, cc, dd, ee, ff] = a;
        let prefac = self.mul([
            self.mul([
                self.mul([
                    self.big_delta_coeff(aa, bb, ee, prec)?,
                    self.big_delta_coeff(cc, dd, ee, prec)?,
                ])?,
                self.big_delta_coeff(aa, cc, ff, prec)?,
            ])?,
            self.big_delta_coeff(bb, dd, ff, prec)?,
        ])?;
        if prefac.is_zero() {
            return Ok(self.zero());
        }
        let imin = (aa + bb + ee)
            .max(cc + dd + ee)
            .max(aa + cc + ff)
            .max(bb + dd + ff);
        let imax = (aa + bb + cc + dd)
            .min(aa + dd + ee + ff)
            .min(bb + cc + ee + ff);
        let f = |x2: i64| fact(int_half(x2));
        let mut sumres = self.zero();
        for kk in int_half(imin)..=int_half(imax) {
            let k2 = 2 * kk;
            let den = f(k2 - aa - bb - ee)?
                * f(k2 - cc - dd - ee)?
                * f(k2 - aa - cc - ff)?
                * f(k2 - bb - dd - ff)?
                * f(aa + bb + cc + dd - k2)?
                * f(aa + dd + ee + ff - k2)?
                * f(bb + cc + ee + ff - k2)?;
            let mut num = fact(kk + 1)?;
            if kk % 2 != 0 {
                num = -num;
            }
            sumres = self.add([sumres, self.big_ratio(num, den)?])?;
        }
        let sign = if int_half(aa + bb + cc + dd) % 2 == 0 {
            1
        } else {
            -1
        };
        self.mul([self.mul([prefac, sumres])?, self.int(sign)])
    }
    fn racah_arg(e: &Expr) -> Result<i64> {
        doubled(e).ok_or_else(|| Error::InvalidArgument(TRIANGLE.into()))
    }
    fn gaunt_int(&self, v: [i64; 6], prec: Option<i64>) -> Result<Expr> {
        let [l1, l2, l3, m1, m2, m3] = v;
        if l1 + l2 - l3 < 0 || l1 - l2 + l3 < 0 || -l1 + l2 + l3 < 0 {
            return Ok(self.zero());
        }
        if m1 + m2 + m3 != 0 {
            return Ok(self.zero());
        }
        if m1.abs() > l1 || m2.abs() > l2 || m3.abs() > l3 {
            return Ok(self.zero());
        }
        let (big_l, rem_l) = ((l1 + l2 + l3).div_euclid(2), (l1 + l2 + l3).rem_euclid(2));
        if rem_l % 2 != 0 {
            return Ok(self.zero());
        }
        let imin = (-l3 + l1 + m2).max(-l3 + l2 - m1).max(0);
        let imax = (l2 + m2).min(l1 - m1).min(l1 + l2 - l3);
        let n = BigInt::from((2 * l1 + 1) * (2 * l2 + 1) * (2 * l3 + 1))
            * fact(l1 - m1)?
            * fact(l1 + m1)?
            * fact(l2 - m2)?
            * fact(l2 + m2)?
            * fact(l3 - m3)?
            * fact(l3 + m3)?;
        let four_pi = self.mul([self.int(4), self.special(Special::Pi)])?;
        let ressqrt = self.sqrt(&self.div(&self.big(n), &four_pi)?)?;
        let prefac = self.big_ratio(
            fact(big_l)? * fact(l2 - l1 + l3)? * fact(l1 - l2 + l3)? * fact(l1 + l2 - l3)?,
            fact(2 * big_l + 1)?,
        )?;
        let prefac = self.div(
            &prefac,
            &self.big(fact(big_l - l1)? * fact(big_l - l2)? * fact(big_l - l3)?),
        )?;
        let mut sumres = self.zero();
        for ii in imin..=imax {
            let den = fact(ii)?
                * fact(ii + l3 - l1 - m2)?
                * fact(l2 + m2 - ii)?
                * fact(l1 - ii - m1)?
                * fact(ii + l3 - l2 + m1)?
                * fact(l1 + l2 - l3 - ii)?;
            let sign = if ii % 2 == 0 { 1 } else { -1 };
            sumres = self.add([sumres, self.big_ratio(BigInt::from(sign), den)?])?;
        }
        let sign = if (big_l + l3 + m1 - m2).rem_euclid(2) == 0 {
            1
        } else {
            -1
        };
        let res = self.mul([
            self.mul([self.mul([ressqrt, prefac])?, sumres])?,
            self.int(sign),
        ])?;
        match prec {
            Some(p) => self
                .evalf(&res, p, &crate::EvalfOptions::default())
                .map_err(|err| Error::InvalidArgument(format!("{err:?}"))),
            None => Ok(res),
        }
    }
}
