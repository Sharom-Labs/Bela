//! The host-coefficient path of the dense ring operations over `ZZ` and
//! `QQ`: SymPy's functions keep the coefficient objects they are given
//! and compute with Python's operators, so `dup_add([True, 2], [1], ZZ)`
//! is `[True, 3]`, `dup_add([1, 2], [3], QQ)` keeps `int`s, `dup_mul`
//! over `QQ` starts each sum at `QQ.zero` (an `MPQ`) and a tuple argument
//! meets Python's `tuple + list` `TypeError`. These mirrors are SymPy's
//! code step for step over [`Value`]s; they run only for such inputs (a
//! `bool` coefficient, an `int` over `QQ`, a tuple polynomial), the
//! canonical ones keep the word-sized and engine paths.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[path = "mirror/tree.rs"]
pub mod tree;

use num_bigint::BigInt;
use num_traits::{One, Signed, Zero};
use bela_core::{Error, Integer};
use bela_polys::domain::{Coef, Dom};

use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::ops::polys::elements::operators::{Arith, binary};
use crate::value::Value;

/// A polynomial as given: its items and whether it is a tuple.
#[derive(Clone)]
pub struct Seq {
    items: Vec<Value>,
    tuple: bool,
}

impl Seq {
    fn list(items: Vec<Value>) -> Seq {
        Seq {
            items,
            tuple: false,
        }
    }

    fn value(self) -> Value {
        if self.tuple {
            Value::Tuple(self.items)
        } else {
            Value::List(self.items)
        }
    }

    fn slice(&self, a: usize, b: usize) -> Seq {
        let (a, b) = (a.min(self.items.len()), b.min(self.items.len()));
        Seq {
            items: self.items[a..b.max(a)].to_vec(),
            tuple: self.tuple,
        }
    }

    /// Python's `self + other`.
    fn concat(self, other: Seq) -> Result<Seq> {
        if self.tuple != other.tuple {
            let (a, b) = if self.tuple {
                ("tuple", "list")
            } else {
                ("list", "tuple")
            };
            return Err(NativeError::Core(Error::Type(format!(
                "can only concatenate {a} (not \"{b}\") to {a}"
            ))));
        }
        let mut items = self.items;
        items.extend(other.items);
        Ok(Seq {
            items,
            tuple: self.tuple,
        })
    }

    fn degree(&self) -> i64 {
        self.items.len() as i64 - 1
    }
}

fn seq(v: &Value) -> Option<Seq> {
    match v {
        Value::List(xs) => Some(Seq {
            items: xs.clone(),
            tuple: false,
        }),
        Value::Tuple(xs) => Some(Seq {
            items: xs.clone(),
            tuple: true,
        }),
        _ => None,
    }
}

/// Whether the call takes this path: the domain is `ZZ` or `QQ` and a
/// polynomial is a tuple, or a coefficient is a `bool` (or, over `QQ`, an
/// `int`). `polys` are polynomial arguments, `coefs` ground ones.
pub fn wanted(k: &Dom, polys: &[&Value], coefs: &[&Value]) -> bool {
    let qq = match k {
        Dom::ZZ => false,
        Dom::QQ => true,
        _ => return false,
    };
    let odd = |c: &Value| match c {
        Value::Bool(_) => true,
        Value::Int(_) => qq,
        _ => false,
    };
    // Only plain numbers take the path (other objects keep the engine's
    // conversion and its errors).
    let plain = |c: &Value| match c {
        Value::Bool(_) | Value::Int(_) => true,
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            qq && matches!(e.dom, Dom::QQ)
        }
        _ => false,
    };
    // One pass for the common case (no odd coefficient, lists): no path.
    let seqs = || {
        polys.iter().filter_map(|p| match p {
            Value::List(xs) | Value::Tuple(xs) => Some(xs),
            _ => None,
        })
    };
    let any = polys.iter().any(|p| matches!(p, Value::Tuple(_)))
        || coefs.iter().any(|c| odd(c))
        || seqs().any(|xs| xs.iter().any(odd));
    any && polys
        .iter()
        .all(|p| matches!(p, Value::List(_) | Value::Tuple(_)))
        && seqs().all(|xs| xs.iter().all(plain))
        && coefs.iter().all(|c| plain(c))
}

/// `(p, q)` of a plain number.
fn ratio(v: &Value) -> (BigInt, BigInt) {
    match v {
        Value::Bool(b) => (BigInt::from(u8::from(*b)), BigInt::one()),
        Value::Int(i) => (i.to_big(), BigInt::one()),
        Value::Payload(__n16_payload_0)
            if crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            match &e.coef {
                Coef::Rat(r) => (r.numer().clone(), r.denom().clone()),
                Coef::Int(i) => (i.clone(), BigInt::one()),
                _ => (BigInt::zero(), BigInt::one()),
            }
        }
        _ => (BigInt::zero(), BigInt::one()),
    }
}

fn num_eq(a: &Value, b: &Value) -> bool {
    let ((p, q), (r, s)) = (ratio(a), ratio(b));
    p * s == r * q
}

fn num_gt(a: &Value, b: &Value) -> bool {
    let ((p, q), (r, s)) = (ratio(a), ratio(b));
    p * s > r * q
}

fn truthy(v: &Value) -> bool {
    !ratio(v).0.is_zero()
}

pub struct Ring<'a, 'b> {
    ctx: &'a Ctx<'b>,
    k: Dom,
}

impl<'a, 'b> Ring<'a, 'b> {
    pub fn new(ctx: &'a Ctx<'b>, k: &Dom) -> Self {
        Ring { ctx, k: k.clone() }
    }

    /// `K(n)`.
    fn of(&self, n: BigInt) -> Value {
        match self.k {
            Dom::QQ => Value::element(&Dom::QQ, Coef::Rat(num_rational::BigRational::from(n))),
            _ => Value::Int(Integer::from_big(n)),
        }
    }

    fn zero(&self) -> Value {
        self.of(BigInt::zero())
    }

    fn one(&self) -> Value {
        self.of(BigInt::one())
    }

    fn add(&self, a: &Value, b: &Value) -> Result<Value> {
        binary(self.ctx, Arith::Add, a, b)
    }

    fn sub(&self, a: &Value, b: &Value) -> Result<Value> {
        binary(self.ctx, Arith::Sub, a, b)
    }

    fn mul(&self, a: &Value, b: &Value) -> Result<Value> {
        binary(self.ctx, Arith::Mul, a, b)
    }

    /// `-a`.
    fn neg(&self, a: &Value) -> Result<Value> {
        binary(self.ctx, Arith::Sub, &Value::int(0), a)
    }

    /// `K.abs(a)`: `abs(a)`.
    fn abs(&self, a: &Value) -> Value {
        match a {
            Value::Bool(b) => Value::int(i64::from(*b)),
            Value::Int(i) => Value::Int(Integer::from_big(i.to_big().abs())),
            Value::Payload(__n16_payload_0)
                if crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let e = crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                match &e.coef {
                    Coef::Rat(r) => Value::element(&e.dom, Coef::Rat(r.abs())),
                    _ => a.clone(),
                }
            }
            v => v.clone(),
        }
    }

    fn strip(&self, f: Seq) -> Seq {
        match f.items.iter().position(truthy) {
            Some(0) => f,
            Some(i) => f.slice(i, f.items.len()),
            None if f.items.is_empty() => f,
            None => f.slice(f.items.len(), f.items.len()),
        }
    }

    fn neg_seq(&self, f: &Seq) -> Result<Seq> {
        Ok(Seq::list(
            f.items.iter().map(|c| self.neg(c)).collect::<Result<_>>()?,
        ))
    }

    pub fn dup_add(&self, f: Seq, g: Seq) -> Result<Seq> {
        if f.items.is_empty() {
            return Ok(g);
        }
        if g.items.is_empty() {
            return Ok(f);
        }
        let (df, dg) = (f.degree(), g.degree());
        if df == dg {
            let h = f
                .items
                .iter()
                .zip(&g.items)
                .map(|(a, b)| self.add(a, b))
                .collect::<Result<_>>()?;
            return Ok(self.strip(Seq::list(h)));
        }
        let k = (df - dg).unsigned_abs() as usize;
        let (h, f, g) = if df > dg {
            (f.slice(0, k), f.slice(k, f.items.len()), g)
        } else {
            (g.slice(0, k), f, g.slice(k, g.items.len()))
        };
        let tail = f
            .items
            .iter()
            .zip(&g.items)
            .map(|(a, b)| self.add(a, b))
            .collect::<Result<_>>()?;
        h.concat(Seq::list(tail))
    }

    pub fn dup_sub(&self, f: Seq, g: Seq) -> Result<Seq> {
        if f.items.is_empty() {
            return self.neg_seq(&g);
        }
        if g.items.is_empty() {
            return Ok(f);
        }
        let (df, dg) = (f.degree(), g.degree());
        if df == dg {
            let h = f
                .items
                .iter()
                .zip(&g.items)
                .map(|(a, b)| self.sub(a, b))
                .collect::<Result<_>>()?;
            return Ok(self.strip(Seq::list(h)));
        }
        let k = (df - dg).unsigned_abs() as usize;
        let (h, f, g) = if df > dg {
            (f.slice(0, k), f.slice(k, f.items.len()), g)
        } else {
            (self.neg_seq(&g.slice(0, k))?, f, g.slice(k, g.items.len()))
        };
        let tail = f
            .items
            .iter()
            .zip(&g.items)
            .map(|(a, b)| self.sub(a, b))
            .collect::<Result<_>>()?;
        h.concat(Seq::list(tail))
    }

    fn seq_eq(f: &Seq, g: &Seq) -> bool {
        f.tuple == g.tuple
            && f.items.len() == g.items.len()
            && f.items.iter().zip(&g.items).all(|(a, b)| num_eq(a, b))
    }

    pub fn dup_mul(&self, f: Seq, g: Seq) -> Result<Seq> {
        if Self::seq_eq(&f, &g) {
            return self.dup_sqr(f);
        }
        if f.items.is_empty() || g.items.is_empty() {
            return Ok(Seq::list(vec![]));
        }
        let (df, dg) = (f.degree() as usize, g.degree() as usize);
        // SymPy's Karatsuba (degree 100 on) adds the same products in
        // another grouping; plain numbers give the same values.
        let mut h = Vec::with_capacity(df + dg + 1);
        for i in 0..=df + dg {
            let mut coeff = self.zero();
            for j in i.saturating_sub(dg)..=df.min(i) {
                coeff = self.add(&coeff, &self.mul(&f.items[j], &g.items[i - j])?)?;
            }
            h.push(coeff);
        }
        Ok(self.strip(Seq::list(h)))
    }

    pub fn dup_sqr(&self, f: Seq) -> Result<Seq> {
        let df = f.items.len() as i64 - 1;
        let mut h = vec![];
        for i in 0..=(2 * df).max(-1) {
            if df < 0 {
                break;
            }
            let mut c = self.zero();
            let jmin = (i - df).max(0);
            let jmax = i.min(df);
            let n = jmax - jmin + 1;
            let jmax = jmin + n / 2 - 1;
            for j in jmin..=jmax {
                c = self.add(
                    &c,
                    &self.mul(&f.items[j as usize], &f.items[(i - j) as usize])?,
                )?;
            }
            c = self.add(&c, &c)?;
            if n & 1 == 1 {
                let elem = &f.items[(jmax + 1) as usize];
                c = self.add(&c, &self.mul(elem, elem)?)?;
            }
            h.push(c);
        }
        Ok(self.strip(Seq::list(h)))
    }

    pub fn dup_pow(&self, f: Seq, n: i64) -> Result<Seq> {
        if n == 0 {
            return Ok(Seq::list(vec![self.one()]));
        }
        if n < 0 {
            return Err(NativeError::Core(Error::InvalidArgument(
                "Cannot raise polynomial to a negative power".into(),
            )));
        }
        let one = Seq::list(vec![self.one()]);
        if n == 1 || f.items.is_empty() || Self::seq_eq(&f, &one) {
            return Ok(f);
        }
        let (mut f, mut n) = (f, n);
        let mut g = one;
        loop {
            let m = n;
            n /= 2;
            if m % 2 == 1 {
                g = self.dup_mul(g, f.clone())?;
                if n == 0 {
                    break;
                }
            }
            f = self.dup_sqr(f)?;
        }
        Ok(g)
    }

    pub fn dup_neg(&self, f: Seq) -> Result<Seq> {
        self.neg_seq(&f)
    }

    pub fn dup_abs(&self, f: Seq) -> Seq {
        Seq::list(f.items.iter().map(|c| self.abs(c)).collect())
    }

    pub fn dup_max_norm(&self, f: Seq) -> Value {
        if f.items.is_empty() {
            return self.zero();
        }
        let abs = self.dup_abs(f);
        let mut best = abs.items[0].clone();
        for c in &abs.items[1..] {
            if num_gt(c, &best) {
                best = c.clone();
            }
        }
        best
    }

    pub fn dup_l1_norm(&self, f: Seq) -> Result<Value> {
        if f.items.is_empty() {
            return Ok(self.zero());
        }
        f.items
            .iter()
            .try_fold(Value::int(0), |sum, c| self.add(&sum, &self.abs(c)))
    }

    pub fn dup_l2_norm_squared(&self, f: Seq) -> Result<Value> {
        f.items
            .iter()
            .try_fold(self.zero(), |sum, c| self.add(&sum, &self.mul(c, c)?))
    }

    /// `dup_add_term` (`sub == false`) or `dup_sub_term`.
    pub fn dup_term(&self, f: Seq, c: &Value, i: i64, sub: bool) -> Result<Seq> {
        if !truthy(c) {
            return Ok(f);
        }
        let i = usize::try_from(i).map_err(|_| Error::Index("list index out of range".into()))?;
        let op = |a: &Value| if sub { self.sub(a, c) } else { self.add(a, c) };
        let n = f.items.len();
        if n > 0 && i == n - 1 {
            let head = Seq::list(vec![op(&f.items[0])?]);
            return Ok(self.strip(head.concat(f.slice(1, n))?));
        }
        if i >= n {
            let lead = if sub { self.neg(c)? } else { c.clone() };
            let mut items = vec![lead];
            items.extend(std::iter::repeat_n(self.zero(), i - n));
            return Seq::list(items).concat(f);
        }
        let m = n - i - 1;
        f.slice(0, m)
            .concat(Seq::list(vec![op(&f.items[m])?]))?
            .concat(f.slice(m + 1, n))
    }

    pub fn dup_mul_term(&self, f: Seq, c: &Value, i: usize) -> Result<Seq> {
        if !truthy(c) || f.items.is_empty() {
            return Ok(Seq::list(vec![]));
        }
        let mut items = f
            .items
            .iter()
            .map(|cf| self.mul(cf, c))
            .collect::<Result<Vec<_>>>()?;
        items.extend(std::iter::repeat_n(self.zero(), i));
        Ok(Seq::list(items))
    }

    pub fn dup_mul_ground(&self, f: Seq, c: &Value) -> Result<Seq> {
        self.dup_mul_term(f, c, 0)
    }

    pub fn dup_eval(&self, f: Seq, a: &Value) -> Result<Value> {
        if !truthy(a) {
            // `K.convert(dup_TC(f, K))`
            let tc = f.items.last().cloned().unwrap_or_else(|| self.zero());
            return Ok(match (&self.k, &tc) {
                (Dom::QQ, Value::Int(_) | Value::Bool(_)) => self.of(ratio(&tc).0),
                _ => tc,
            });
        }
        let mut result = self.zero();
        for c in &f.items {
            result = self.mul(&result, a)?;
            result = self.add(&result, c)?;
        }
        Ok(result)
    }

    pub fn dup_diff(&self, f: Seq, m: i64) -> Result<Seq> {
        if m <= 0 {
            return Ok(f);
        }
        let mut n = f.degree();
        if n < m {
            return Ok(Seq::list(vec![]));
        }
        let mut deriv = vec![];
        let len = f.items.len() - m as usize;
        for coeff in &f.items[..len] {
            let mut k = BigInt::from(n);
            for i in (n - m + 1..n).rev() {
                k *= i;
            }
            deriv.push(self.mul(&self.of(k), coeff)?);
            n -= 1;
        }
        Ok(self.strip(Seq::list(deriv)))
    }
}

/// Run a mirror over the polynomial arguments when [`wanted`]; None to
/// take the other paths.
pub fn run(
    ctx: &Ctx<'_>,
    k: &Dom,
    polys: &[&Value],
    coefs: &[&Value],
    f: impl FnOnce(&Ring<'_, '_>, Vec<Seq>) -> Result<Value>,
) -> Option<Result<Value>> {
    if !wanted(k, polys, coefs) {
        return None;
    }
    let seqs = polys.iter().map(|p| seq(p).expect("checked")).collect();
    Some(f(&Ring::new(ctx, k), seqs))
}

/// A sequence result as a value.
pub fn out(s: Result<Seq>) -> Result<Value> {
    s.map(Seq::value)
}

pub fn take(v: &mut Vec<Seq>) -> Seq {
    v.remove(0)
}
