//! Recursive dense arithmetic over the same plain-number coefficients as the
//! univariate mirror. Prefixes and unchanged subtrees keep their original kinds.
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[path = "tree/calculus.rs"]
pub mod calculus;
#[path = "tree/integration.rs"]
pub mod integration;
#[path = "tree/norms.rs"]
pub mod norms;

use super::{Ring, Seq, num_eq, seq, truthy};
use crate::{Ctx, Result, Value};
use bela_core::Error;
use bela_polys::domain::Dom;

#[derive(Clone, Copy)]
pub enum Operation {
    Add,
    Sub,
    Mul,
    Neg,
    Abs,
    Sqr,
    Pow(i64),
    AddGround,
    SubGround,
    MulGround,
}

fn eligible(k: &Dom, polys: &[&Value], coefs: &[&Value], u: usize) -> bool {
    eligible_mode(k, polys, coefs, u, true)
}

fn plain(k: &Dom, polys: &[&Value], coefs: &[&Value], u: usize) -> bool {
    eligible_mode(k, polys, coefs, u, false)
}

fn eligible_mode(k: &Dom, polys: &[&Value], coefs: &[&Value], u: usize, raw_only: bool) -> bool {
    let qq = match k {
        Dom::ZZ => false,
        Dom::QQ => true,
        _ => return false,
    };
    fn leaf(value: &Value, qq: bool, odd: &mut bool) -> bool {
        match value {
            Value::Bool(_) => {
                *odd = true;
                true
            }
            Value::Int(_) => {
                *odd |= qq;
                true
            }
            Value::Payload(__n16_payload_0)
                if crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let e = crate::models::transport::ELEM
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                qq && e.dom == Dom::QQ
            }
            _ => false,
        }
    }
    fn visit(value: &Value, u: usize, qq: bool, odd: &mut bool) -> bool {
        let values = match value {
            Value::List(values) => values,
            Value::Tuple(values) => {
                *odd = true;
                values
            }
            _ => return false,
        };
        // An empty sequence above the coefficient level is trusted but not
        // the canonical nested zero; reductions can observe the difference.
        *odd |= u > 0 && values.is_empty();
        values.iter().all(|value| {
            if u == 0 {
                leaf(value, qq, odd)
            } else {
                visit(value, u - 1, qq, odd)
            }
        })
    }
    let mut odd = false;
    polys.iter().all(|value| visit(value, u, qq, &mut odd))
        && coefs.iter().all(|value| leaf(value, qq, &mut odd))
        && (!raw_only || odd)
}

fn zero(u: usize) -> Seq {
    let mut result = Seq::list(vec![]);
    for _ in 0..u {
        result = Seq::list(vec![result.value()]);
    }
    result
}
fn zero_p(f: &Seq, u: usize) -> bool {
    if u == 0 {
        return f.items.is_empty();
    }
    f.items.len() == 1 && seq(&f.items[0]).is_some_and(|child| zero_p(&child, u - 1))
}
fn degree(f: &Seq, u: usize) -> i64 {
    if zero_p(f, u) { -1 } else { f.degree() }
}
fn same(f: &Seq, g: &Seq, u: usize) -> bool {
    f.tuple == g.tuple
        && f.items.len() == g.items.len()
        && f.items.iter().zip(&g.items).all(|(a, b)| {
            if u == 0 {
                num_eq(a, b)
            } else {
                same(&child(a), &child(b), u - 1)
            }
        })
}
fn child(value: &Value) -> Seq {
    seq(value).expect("validated dense child")
}
fn strip(f: Seq, u: usize) -> Seq {
    if zero_p(&f, u) {
        return f;
    }
    let index = f.items.iter().position(|c| !zero_p(&child(c), u - 1));
    match index {
        Some(i) => f.slice(i, f.items.len()),
        None => zero(u),
    }
}

impl Ring<'_, '_> {
    fn tree_unary(&self, f: Seq, u: usize, absolute: bool) -> Result<Seq> {
        if u == 0 {
            return if absolute {
                Ok(self.dup_abs(f))
            } else {
                self.dup_neg(f)
            };
        }
        Ok(Seq::list(
            f.items
                .iter()
                .map(|c| self.tree_unary(child(c), u - 1, absolute).map(Seq::value))
                .collect::<Result<_>>()?,
        ))
    }
    fn tree_add(&self, f: Seq, g: Seq, u: usize, subtract: bool) -> Result<Seq> {
        if u == 0 {
            return if subtract {
                self.dup_sub(f, g)
            } else {
                self.dup_add(f, g)
            };
        }
        let (df, dg) = (degree(&f, u), degree(&g, u));
        if df < 0 {
            return if subtract {
                self.tree_unary(g, u, false)
            } else {
                Ok(g)
            };
        }
        if dg < 0 {
            return Ok(f);
        }
        let equal = df == dg;
        let k = (df - dg).unsigned_abs() as usize;
        let (prefix, f, g) = if df > dg {
            (f.slice(0, k), f.slice(k, f.items.len()), g)
        } else if df < dg {
            let prefix = g.slice(0, k);
            (
                if subtract {
                    self.tree_unary(prefix, u, false)?
                } else {
                    prefix
                },
                f,
                g.slice(k, g.items.len()),
            )
        } else {
            (Seq::list(vec![]), f, g)
        };
        let tail = Seq::list(
            f.items
                .iter()
                .zip(&g.items)
                .map(|(a, b)| {
                    self.tree_add(child(a), child(b), u - 1, subtract)
                        .map(Seq::value)
                })
                .collect::<Result<_>>()?,
        );
        if equal {
            Ok(strip(tail, u))
        } else {
            prefix.concat(tail)
        }
    }
    fn tree_mul(&self, f: Seq, g: Seq, u: usize) -> Result<Seq> {
        if u == 0 {
            return self.dup_mul(f, g);
        }
        if same(&f, &g, u) {
            return self.tree_sqr(f, u);
        }
        let (df, dg) = (degree(&f, u), degree(&g, u));
        if df < 0 {
            return Ok(f);
        }
        if dg < 0 {
            return Ok(g);
        }
        let (df, dg) = (df as usize, dg as usize);
        let mut output = vec![];
        for i in 0..=df + dg {
            let mut c = zero(u - 1);
            for j in i.saturating_sub(dg)..=df.min(i) {
                let product = self.tree_mul(child(&f.items[j]), child(&g.items[i - j]), u - 1)?;
                c = self.tree_add(c, product, u - 1, false)?;
            }
            output.push(c.value());
        }
        Ok(strip(Seq::list(output), u))
    }
    fn tree_sqr(&self, f: Seq, u: usize) -> Result<Seq> {
        if u == 0 {
            return self.dup_sqr(f);
        }
        let df = degree(&f, u);
        if df < 0 {
            return Ok(f);
        }
        let df = df as usize;
        let mut output = vec![];
        for i in 0..=2 * df {
            let lo = i.saturating_sub(df);
            let count = i.min(df) - lo + 1;
            let middle = lo + count / 2;
            let mut c = zero(u - 1);
            for j in lo..middle {
                let product = self.tree_mul(child(&f.items[j]), child(&f.items[i - j]), u - 1)?;
                c = self.tree_add(c, product, u - 1, false)?;
            }
            c = self.tree_mul_ground(c, &self.of(2.into()), u - 1)?;
            if count % 2 == 1 {
                c = self.tree_add(
                    c,
                    self.tree_sqr(child(&f.items[middle]), u - 1)?,
                    u - 1,
                    false,
                )?;
            }
            output.push(c.value());
        }
        Ok(strip(Seq::list(output), u))
    }
    fn tree_mul_ground(&self, f: Seq, c: &Value, u: usize) -> Result<Seq> {
        if u == 0 {
            return self.dup_mul_ground(f, c);
        }
        Ok(Seq::list(
            f.items
                .iter()
                .map(|f| self.tree_mul_ground(child(f), c, u - 1).map(Seq::value))
                .collect::<Result<_>>()?,
        ))
    }
    fn tree_term(&self, f: Seq, c: Seq, i: usize, u: usize, subtract: bool) -> Result<Seq> {
        if zero_p(&c, u - 1) {
            return Ok(f);
        }
        let n = f.items.len();
        if n > 0 && i == n - 1 {
            let sum = self.tree_add(child(&f.items[0]), c, u - 1, subtract)?;
            return Ok(strip(
                Seq::list(vec![sum.value()]).concat(f.slice(1, n))?,
                u,
            ));
        }
        if i >= n {
            let c = if subtract {
                self.tree_unary(c, u - 1, false)?
            } else {
                c
            };
            let mut prefix = vec![c.value()];
            prefix.extend((0..i - n).map(|_| zero(u - 1).value()));
            return Seq::list(prefix).concat(f);
        }
        let m = n - i - 1;
        let sum = self.tree_add(child(&f.items[m]), c, u - 1, subtract)?;
        f.slice(0, m)
            .concat(Seq::list(vec![sum.value()]))?
            .concat(f.slice(m + 1, n))
    }
    fn tree_ground(&self, f: Seq, c: &Value, u: usize, subtract: bool) -> Result<Seq> {
        if u == 0 {
            return self.dup_term(f, c, 0, subtract);
        }
        let mut term = if truthy(c) {
            Seq::list(vec![c.clone()])
        } else {
            Seq::list(vec![])
        };
        for _ in 1..u {
            term = Seq::list(vec![term.value()]);
        }
        self.tree_term(f, term, 0, u, subtract)
    }
    fn tree_pow(&self, f: Seq, n: i64, u: usize) -> Result<Seq> {
        if u == 0 {
            return self.dup_pow(f, n);
        }
        let mut one = Seq::list(vec![self.one()]);
        for _ in 0..u {
            one = Seq::list(vec![one.value()]);
        }
        if n == 0 {
            return Ok(one);
        }
        if n < 0 {
            return Err(Error::InvalidArgument(
                "Cannot raise polynomial to a negative power".into(),
            )
            .into());
        }
        if n == 1 || zero_p(&f, u) || same(&f, &one, u) {
            return Ok(f);
        }
        let (mut f, mut g, mut n) = (f, one, n);
        loop {
            let m = n;
            n /= 2;
            if m % 2 == 1 {
                g = self.tree_mul(g, f.clone(), u)?;
                if n == 0 {
                    break;
                }
            }
            f = self.tree_sqr(f, u)?;
        }
        Ok(g)
    }
}

pub fn run(
    ctx: &Ctx<'_>,
    k: &Dom,
    polys: &[&Value],
    coefs: &[&Value],
    u: usize,
    operation: Operation,
) -> Option<Result<Value>> {
    if !eligible(k, polys, coefs, u) {
        return None;
    }
    let ring = Ring::new(ctx, k);
    let f = child(polys[0]);
    Some(
        match operation {
            Operation::Add => ring.tree_add(f, child(polys[1]), u, false),
            Operation::Sub => ring.tree_add(f, child(polys[1]), u, true),
            Operation::Mul => ring.tree_mul(f, child(polys[1]), u),
            Operation::Neg => ring.tree_unary(f, u, false),
            Operation::Abs => ring.tree_unary(f, u, true),
            Operation::Sqr => ring.tree_sqr(f, u),
            Operation::Pow(n) => ring.tree_pow(f, n, u),
            Operation::AddGround => ring.tree_ground(f, coefs[0], u, false),
            Operation::SubGround => ring.tree_ground(f, coefs[0], u, true),
            Operation::MulGround => ring.tree_mul_ground(f, coefs[0], u),
        }
        .map(Seq::value),
    )
}
