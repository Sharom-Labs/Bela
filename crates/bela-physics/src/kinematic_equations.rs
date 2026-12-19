//! Explicit body/space kinematic equations, preserving source evaluation order.
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Expr, Result};

struct Term<'a> {
    core: &'a Context,
    expr: Expr,
}
impl<'a> KinematicTerm for Term<'a> {
    type Error = crate::Error;
    fn sub(&self, other: &Self) -> Result<Self> {
        Ok(Self {
            core: self.core,
            expr: self.core.py_sub(&self.expr, &other.expr)?,
        })
    }
    fn add(&self, other: &Self) -> Result<Self> {
        Ok(Self {
            core: self.core,
            expr: self.core.py_add(&self.expr, &other.expr)?,
        })
    }
    fn mul(&self, other: &Self) -> Result<Self> {
        Ok(Self {
            core: self.core,
            expr: self.core.py_mul(&self.expr, &other.expr)?,
        })
    }
    fn div(&self, other: &Self) -> Result<Self> {
        Ok(Self {
            core: self.core,
            expr: self.core.py_div(&self.expr, &other.expr)?,
        })
    }
    fn neg(&self) -> Result<Self> {
        Ok(Self {
            core: self.core,
            expr: self.core.py_neg(&self.expr)?,
        })
    }
}

pub trait KinematicTerm: Sized {
    type Error;
    fn sub(&self, other: &Self) -> std::result::Result<Self, Self::Error>;
    fn add(&self, other: &Self) -> std::result::Result<Self, Self::Error>;
    fn mul(&self, other: &Self) -> std::result::Result<Self, Self::Error>;
    fn div(&self, other: &Self) -> std::result::Result<Self, Self::Error>;
    fn neg(&self) -> std::result::Result<Self, Self::Error>;
}

pub fn kinematic_table<T: KinematicTerm>(
    speeds: &[T; 3],
    derivatives: &[T; 3],
    s: &[T; 3],
    c: &[T; 3],
    kind: &str,
    order: &str,
) -> std::result::Result<Option<Vec<T>>, T::Error> {
    let [w1, w2, w3] = speeds;
    let (q1d, q2d, q3d) = (&derivatives[0], &derivatives[1], &derivatives[2]);
    let (s1, s2, s3) = (&s[0], &s[1], &s[2]);
    let (c1, c2, c3) = (&c[0], &c[1], &c[2]);
    let result = match (kind, order) {
        ("body", "123") => vec![
            q1d.sub(&w1.mul(c3)?.sub(&w2.mul(s3)?)?.div(c2)?)?,
            q2d.sub(&w1.mul(s3)?)?.sub(&w2.mul(c3)?)?,
            q3d.sub(&w1.neg()?.mul(c3)?.add(&w2.mul(s3)?)?.mul(s2)?.div(c2)?)?
                .sub(&w3)?,
        ],
        ("body", "231") => vec![
            q1d.sub(&w2.mul(c3)?.sub(&w3.mul(s3)?)?.div(c2)?)?,
            q2d.sub(&w2.mul(s3)?)?.sub(&w3.mul(c3)?)?,
            q3d.sub(&w1)?
                .sub(&w2.neg()?.mul(c3)?.add(&w3.mul(s3)?)?.mul(s2)?.div(c2)?)?,
        ],
        ("body", "312") => vec![
            q1d.sub(&w1.neg()?.mul(s3)?.add(&w3.mul(c3)?)?.div(c2)?)?,
            q2d.sub(&w1.mul(c3)?)?.sub(&w3.mul(s3)?)?,
            q3d.sub(&w1.mul(s3)?.sub(&w3.mul(c3)?)?.mul(s2)?.div(c2)?)?
                .sub(&w2)?,
        ],
        ("body", "132") => vec![
            q1d.sub(&w1.mul(c3)?.add(&w3.mul(s3)?)?.div(c2)?)?,
            q2d.add(&w1.mul(s3)?)?.sub(&w3.mul(c3)?)?,
            q3d.sub(&w1.mul(c3)?.add(&w3.mul(s3)?)?.mul(s2)?.div(c2)?)?
                .sub(&w2)?,
        ],
        ("body", "213") => vec![
            q1d.sub(&w1.mul(s3)?.add(&w2.mul(c3)?)?.div(c2)?)?,
            q2d.sub(&w1.mul(c3)?)?.add(&w2.mul(s3)?)?,
            q3d.sub(&w1.mul(s3)?.add(&w2.mul(c3)?)?.mul(s2)?.div(c2)?)?
                .sub(&w3)?,
        ],
        ("body", "321") => vec![
            q1d.sub(&w2.mul(s3)?.add(&w3.mul(c3)?)?.div(c2)?)?,
            q2d.sub(&w2.mul(c3)?)?.add(&w3.mul(s3)?)?,
            q3d.sub(&w1)?
                .sub(&w2.mul(s3)?.add(&w3.mul(c3)?)?.mul(s2)?.div(c2)?)?,
        ],
        ("body", "121") => vec![
            q1d.sub(&w2.mul(s3)?.add(&w3.mul(c3)?)?.div(s2)?)?,
            q2d.sub(&w2.mul(c3)?)?.add(&w3.mul(s3)?)?,
            q3d.sub(&w1)?
                .add(&w2.mul(s3)?.add(&w3.mul(c3)?)?.mul(c2)?.div(s2)?)?,
        ],
        ("body", "131") => vec![
            q1d.sub(&w2.neg()?.mul(c3)?.add(&w3.mul(s3)?)?.div(s2)?)?,
            q2d.sub(&w2.mul(s3)?)?.sub(&w3.mul(c3)?)?,
            q3d.sub(&w1)?
                .sub(&w2.mul(c3)?.sub(&w3.mul(s3)?)?.mul(c2)?.div(s2)?)?,
        ],
        ("body", "212") => vec![
            q1d.sub(&w1.mul(s3)?.sub(&w3.mul(c3)?)?.div(s2)?)?,
            q2d.sub(&w1.mul(c3)?)?.sub(&w3.mul(s3)?)?,
            q3d.sub(&w1.neg()?.mul(s3)?.add(&w3.mul(c3)?)?.mul(c2)?.div(s2)?)?
                .sub(&w2)?,
        ],
        ("body", "232") => vec![
            q1d.sub(&w1.mul(c3)?.add(&w3.mul(s3)?)?.div(s2)?)?,
            q2d.add(&w1.mul(s3)?)?.sub(&w3.mul(c3)?)?,
            q3d.add(&w1.mul(c3)?.add(&w3.mul(s3)?)?.mul(c2)?.div(s2)?)?
                .sub(&w2)?,
        ],
        ("body", "313") => vec![
            q1d.sub(&w1.mul(s3)?.add(&w2.mul(c3)?)?.div(s2)?)?,
            q2d.sub(&w1.mul(c3)?)?.add(&w2.mul(s3)?)?,
            q3d.add(&w1.mul(s3)?.add(&w2.mul(c3)?)?.mul(c2)?.div(s2)?)?
                .sub(&w3)?,
        ],
        ("body", "323") => vec![
            q1d.sub(&w1.neg()?.mul(c3)?.add(&w2.mul(s3)?)?.div(s2)?)?,
            q2d.sub(&w1.mul(s3)?)?.sub(&w2.mul(c3)?)?,
            q3d.sub(&w1.mul(c3)?.sub(&w2.mul(s3)?)?.mul(c2)?.div(s2)?)?
                .sub(&w3)?,
        ],
        ("space", "123") => vec![
            q1d.sub(&w1)?
                .sub(&w2.mul(s1)?.add(&w3.mul(c1)?)?.mul(s2)?.div(c2)?)?,
            q2d.sub(&w2.mul(c1)?)?.add(&w3.mul(s1)?)?,
            q3d.sub(&w2.mul(s1)?.add(&w3.mul(c1)?)?.div(c2)?)?,
        ],
        ("space", "231") => vec![
            q1d.sub(&w1.mul(c1)?.add(&w3.mul(s1)?)?.mul(s2)?.div(c2)?)?
                .sub(&w2)?,
            q2d.add(&w1.mul(s1)?)?.sub(&w3.mul(c1)?)?,
            q3d.sub(&w1.mul(c1)?.add(&w3.mul(s1)?)?.div(c2)?)?,
        ],
        ("space", "312") => vec![
            q1d.sub(&w1.mul(s1)?.add(&w2.mul(c1)?)?.mul(s2)?.div(c2)?)?
                .sub(&w3)?,
            q2d.sub(&w1.mul(c1)?)?.add(&w2.mul(s1)?)?,
            q3d.sub(&w1.mul(s1)?.add(&w2.mul(c1)?)?.div(c2)?)?,
        ],
        ("space", "132") => vec![
            q1d.sub(&w1)?
                .sub(&w2.neg()?.mul(c1)?.add(&w3.mul(s1)?)?.mul(s2)?.div(c2)?)?,
            q2d.sub(&w2.mul(s1)?)?.sub(&w3.mul(c1)?)?,
            q3d.sub(&w2.mul(c1)?.sub(&w3.mul(s1)?)?.div(c2)?)?,
        ],
        ("space", "213") => vec![
            q1d.sub(&w1.mul(s1)?.sub(&w3.mul(c1)?)?.mul(s2)?.div(c2)?)?
                .sub(&w2)?,
            q2d.sub(&w1.mul(c1)?)?.sub(&w3.mul(s1)?)?,
            q3d.sub(&w1.neg()?.mul(s1)?.add(&w3.mul(c1)?)?.div(c2)?)?,
        ],
        ("space", "321") => vec![
            q1d.sub(&w1.neg()?.mul(c1)?.add(&w2.mul(s1)?)?.mul(s2)?.div(c2)?)?
                .sub(&w3)?,
            q2d.sub(&w1.mul(s1)?)?.sub(&w2.mul(c1)?)?,
            q3d.sub(&w1.mul(c1)?.sub(&w2.mul(s1)?)?.div(c2)?)?,
        ],
        ("space", "121") => vec![
            q1d.sub(&w1)?
                .add(&w2.mul(s1)?.add(&w3.mul(c1)?)?.mul(c2)?.div(s2)?)?,
            q2d.sub(&w2.mul(c1)?)?.add(&w3.mul(s1)?)?,
            q3d.sub(&w2.mul(s1)?.add(&w3.mul(c1)?)?.div(s2)?)?,
        ],
        ("space", "131") => vec![
            q1d.sub(&w1)?
                .sub(&w2.mul(c1)?.sub(&w3.mul(s1)?)?.mul(c2)?.div(s2)?)?,
            q2d.sub(&w2.mul(s1)?)?.sub(&w3.mul(c1)?)?,
            q3d.sub(&w2.neg()?.mul(c1)?.add(&w3.mul(s1)?)?.div(s2)?)?,
        ],
        ("space", "212") => vec![
            q1d.sub(&w1.neg()?.mul(s1)?.add(&w3.mul(c1)?)?.mul(c2)?.div(s2)?)?
                .sub(&w2)?,
            q2d.sub(&w1.mul(c1)?)?.sub(&w3.mul(s1)?)?,
            q3d.sub(&w1.mul(s1)?.sub(&w3.mul(c1)?)?.div(s2)?)?,
        ],
        ("space", "232") => vec![
            q1d.add(&w1.mul(c1)?.add(&w3.mul(s1)?)?.mul(c2)?.div(s2)?)?
                .sub(&w2)?,
            q2d.add(&w1.mul(s1)?)?.sub(&w3.mul(c1)?)?,
            q3d.sub(&w1.mul(c1)?.add(&w3.mul(s1)?)?.div(s2)?)?,
        ],
        ("space", "313") => vec![
            q1d.add(&w1.mul(s1)?.add(&w2.mul(c1)?)?.mul(c2)?.div(s2)?)?
                .sub(&w3)?,
            q2d.sub(&w1.mul(c1)?)?.add(&w2.mul(s1)?)?,
            q3d.sub(&w1.mul(s1)?.add(&w2.mul(c1)?)?.div(s2)?)?,
        ],
        ("space", "323") => vec![
            q1d.sub(&w1.mul(c1)?.sub(&w2.mul(s1)?)?.mul(c2)?.div(s2)?)?
                .sub(&w3)?,
            q2d.sub(&w1.mul(s1)?)?.sub(&w2.mul(c1)?)?,
            q3d.sub(&w1.neg()?.mul(c1)?.add(&w2.mul(s1)?)?.div(s2)?)?,
        ],
        _ => return Ok(None),
    };
    Ok(Some(result))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait KinematicEquationsContext {
    /// The complete 24 body/space Euler-angle tables. Derivatives and trig
    /// values are supplied separately so adapters retain genuine callbacks.
    fn vector_kinematic_table(
        &self,
        speeds: &[Expr; 3],
        derivatives: &[Expr; 3],
        sine: &[Expr; 3],
        cosine: &[Expr; 3],
        kind: &str,
        order: &str,
    ) -> Result<Option<Vec<Expr>>>;
    /// Quaternion kinematics with the source matrix's floating half factor.
    fn vector_quaternion_equations(
        &self,
        w: &[Expr; 3],
        q: &[Expr; 4],
        derivatives: &[Expr; 4],
    ) -> Result<Vec<Expr>>;
}

impl KinematicEquationsContext for crate::Context {
    fn vector_kinematic_table(
        &self,
        speeds: &[Expr; 3],
        derivatives: &[Expr; 3],
        sine: &[Expr; 3],
        cosine: &[Expr; 3],
        kind: &str,
        order: &str,
    ) -> Result<Option<Vec<Expr>>> {
        let terms = |values: &[Expr; 3]| values.clone().map(|expr| Term { core: self, expr });
        let [w1, w2, w3] = terms(speeds);
        let derivatives = terms(derivatives);
        let s = terms(sine);
        let c = terms(cosine);
        Ok(
            kinematic_table(&[w1, w2, w3], &derivatives, &s, &c, kind, order)?
                .map(|values| values.into_iter().map(|term| term.expr).collect()),
        )
    }
    fn vector_quaternion_equations(
        &self,
        w: &[Expr; 3],
        q: &[Expr; 4],
        derivatives: &[Expr; 4],
    ) -> Result<Vec<Expr>> {
        let rows = [
            [
                q[0].clone(),
                self.py_neg(&q[3])?,
                q[2].clone(),
                q[1].clone(),
            ],
            [
                q[3].clone(),
                q[0].clone(),
                self.py_neg(&q[1])?,
                q[2].clone(),
            ],
            [
                self.py_neg(&q[2])?,
                q[1].clone(),
                q[0].clone(),
                q[3].clone(),
            ],
            [
                self.py_neg(&q[1])?,
                self.py_neg(&q[2])?,
                self.py_neg(&q[3])?,
                q[0].clone(),
            ],
        ];
        let half = self.float(0.5);
        let w = [
            self.py_mul(&w[0], &half)?,
            self.py_mul(&w[1], &half)?,
            self.py_mul(&w[2], &half)?,
            self.py_mul(&self.zero(), &half)?,
        ];
        rows.iter()
            .zip(derivatives)
            .map(|(row, d)| {
                let terms = w
                    .iter()
                    .zip(row)
                    .map(|(a, b)| self.py_mul(a, b))
                    .collect::<Result<Vec<_>>>()?;
                self.py_sub(d, &self.add(terms)?)
            })
            .collect()
    }
}
