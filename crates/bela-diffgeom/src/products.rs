//! Tensor and wedge products of fields: multilinear functionals of fields,
//! the wedge product antisymmetrized.

use super::{Dg, Role, Slot};
use crate::error::Result;
use crate::expr::Expr;

impl Dg<'_> {
    /// `TensorProduct(*args)` (or `WedgeProduct` with `class`): the scalar
    /// factors pulled out, a single field returned as it is.
    pub fn tensor_product(&self, class: Role, args: &[Expr]) -> Result<Expr> {
        let (mut scalars, mut fields) = (vec![], vec![]);
        for a in args {
            if self.total_order(a)? == 0 {
                scalars.push(a.clone());
            } else {
                fields.push(a.clone());
            }
        }
        let scalar = self.c.mul(scalars)?;
        match fields.len() {
            0 => Ok(scalar),
            1 => self.mul2(&scalar, &fields[0]),
            _ => self.mul2(&scalar, &self.node(class, &fields)?),
        }
    }

    /// `t(*fields)` for a tensor product: the fields, padded with `None` up
    /// to its order, split among the factors by their orders.
    pub(crate) fn call_tensor_product(&self, t: &Expr, fields: &[Slot]) -> Result<Expr> {
        let total = usize::try_from(self.total_order(t)?).unwrap_or(0);
        let mut fields = fields.to_vec();
        if fields.len() < total {
            fields.resize(total, None);
        }
        let mut parts = vec![];
        let mut start = 0;
        let n = t.args().len();
        for (k, f) in t.args().iter().enumerate() {
            let size = usize::try_from(self.total_order(f)?).unwrap_or(0);
            // The last factor takes the rest.
            let end = if k + 1 == n {
                fields.len()
            } else {
                (start + size).min(fields.len())
            };
            let group = &fields[start.min(fields.len())..end.max(start.min(fields.len()))];
            parts.push(self.rcall(f, group)?);
            start += size;
        }
        self.tensor_product(Role::TensorProduct, &parts)
    }

    /// `w(*fields)` for a wedge product: the antisymmetrized tensor
    /// product.
    pub(crate) fn call_wedge_product(&self, w: &Expr, fields: &[Slot]) -> Result<Expr> {
        let mut factorials = vec![];
        for e in w.args() {
            let o = usize::try_from(self.total_order(e)?).unwrap_or(0);
            factorials.push(self.factorial(o)?);
        }
        let mul = self.c.div(&self.c.one(), &self.c.mul(factorials)?)?;
        let tensor = self.tensor_product(Role::TensorProduct, w.args())?;
        let mut terms = vec![];
        for p in permutations(fields.len()) {
            let args: Vec<Slot> = p.iter().map(|&i| fields[i].clone()).collect();
            let t = self.call(&tensor, &args)?;
            terms.push(self.times(signature(&p), &t)?);
        }
        self.mul2(&mul, &self.c.add(terms)?)
    }
}

/// The permutations of `0..n`, in `itertools.permutations` order.
fn permutations(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![vec![]];
    }
    let mut out = vec![];
    for first in 0..n {
        for rest in permutations(n - 1) {
            let mut p = vec![first];
            p.extend(rest.into_iter().map(|i| if i >= first { i + 1 } else { i }));
            out.push(p);
        }
    }
    out
}

/// The sign of a permutation of `0..len`.
fn signature(p: &[usize]) -> i64 {
    let mut sign = 1;
    let mut seen = vec![false; p.len()];
    for i in 0..p.len() {
        if seen[i] {
            continue;
        }
        let (mut j, mut length) = (i, 0);
        while !seen[j] {
            seen[j] = true;
            j = p[j];
            length += 1;
        }
        if length % 2 == 0 {
            sign = -sign;
        }
    }
    sign
}
