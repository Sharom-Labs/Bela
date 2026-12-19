//! Raw-coefficient differentiation and Horner evaluation at any variable.
use super::{Ring, Seq, child, degree, eligible, strip, truthy, zero};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use num_bigint::BigInt;
use bela_polys::domain::Dom;

impl Ring<'_, '_> {
    fn tree_diff(&self, f: Seq, m: usize, j: usize, u: usize) -> Result<Seq> {
        if j > 0 {
            let result = Seq::list(
                f.items
                    .iter()
                    .map(|c| self.tree_diff(child(c), m, j - 1, u - 1).map(Seq::value))
                    .collect::<Result<_>>()?,
            );
            return Ok(strip(result, u));
        }
        if u == 0 {
            return self.dup_diff(f, m as i64);
        }
        if m == 0 {
            return Ok(f);
        }
        let n = degree(&f, u);
        if n < 0 || (n as usize) < m {
            return Ok(zero(u));
        }
        let mut result = vec![];
        for (index, c) in f.items.iter().take(f.items.len() - m).enumerate() {
            let n = n as usize - index;
            let factor = (0..m).fold(BigInt::from(1), |product, i| product * (n - i));
            result.push(
                self.tree_mul_ground(child(c), &self.of(factor), u - 1)?
                    .value(),
            );
        }
        Ok(strip(Seq::list(result), u))
    }
    fn tree_eval(&self, f: Seq, a: &Value, j: usize, u: usize) -> Result<Value> {
        if j > 0 {
            let result = Seq::list(
                f.items
                    .iter()
                    .map(|c| self.tree_eval(child(c), a, j - 1, u - 1))
                    .collect::<Result<_>>()?,
            );
            return Ok(if u == 1 {
                self.strip(result)
            } else {
                strip(result, u - 1)
            }
            .value());
        }
        if u == 0 {
            return self.dup_eval(f, a);
        }
        let edge = if truthy(a) {
            f.items.first()
        } else {
            f.items.last()
        };
        let Some(first) = edge else {
            return Ok(self.zero());
        };
        if !truthy(a) {
            return Ok(first.clone());
        }
        let mut result = child(first);
        for c in f.items.iter().skip(1) {
            result = self.tree_add(
                self.tree_mul_ground(result, a, u - 1)?,
                child(c),
                u - 1,
                false,
            )?;
        }
        Ok(result.value())
    }
}

pub fn diff(
    ctx: &Ctx<'_>,
    k: &Dom,
    f: &Value,
    m: usize,
    j: usize,
    u: usize,
) -> Option<Result<Value>> {
    if !eligible(k, &[f], &[], u) {
        return None;
    }
    Some(
        Ring::new(ctx, k)
            .tree_diff(child(f), m, j, u)
            .map(Seq::value),
    )
}

pub fn eval(
    ctx: &Ctx<'_>,
    k: &Dom,
    f: &Value,
    a: &Value,
    j: usize,
    u: usize,
) -> Option<Result<Value>> {
    if !eligible(k, &[f], &[a], u) {
        return None;
    }
    Some(Ring::new(ctx, k).tree_eval(child(f), a, j, u))
}
