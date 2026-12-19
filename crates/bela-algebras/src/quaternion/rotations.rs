//! Rotations: `from_axis_angle`, `to_axis_angle`, `from_rotation_matrix`,
//! `to_rotation_matrix` and `rotate_point`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Operand, Quaternion};
use crate::Result;
use crate::assume::{Fact, ask};
use crate::expr::{Expr, Func};

/// The rotation `rotate_point` applies.
pub enum Rotation {
    /// `(vector, angle)`.
    AxisAngle([Expr; 3], Expr),
    Quat(Quaternion),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuaternionRotationsContext {
    /// `Quaternion.from_axis_angle(vector, angle)`: a unit quaternion.
    fn quaternion_from_axis_angle(&self, v: &[Expr; 3], angle: &Expr) -> Result<Quaternion>;
    /// `Quaternion.from_rotation_matrix(M)` from the top-left 3x3 block of
    /// `M` (row-major) and `M.det()`.
    fn quaternion_from_rotation_matrix(&self, m: &[Expr; 9], det: &Expr) -> Result<Quaternion>;
    /// `q.to_axis_angle()`: `((x, y, z), angle)`.
    fn quaternion_to_axis_angle(&self, q: &Quaternion) -> Result<([Expr; 3], Expr)>;
    /// `q.to_rotation_matrix(v, homogeneous)`, row by row: 3x3, or 4x4
    /// with the translation for rotating about the point `v`.
    fn quaternion_to_rotation_matrix(
        &self,
        q: &Quaternion,
        v: Option<&[Expr; 3]>,
        homogeneous: bool,
    ) -> Result<Vec<Vec<Expr>>>;
    /// `Quaternion.rotate_point(pin, r)`: the rotated point.
    fn quaternion_rotate_point(&self, pin: &[Expr; 3], r: &Rotation) -> Result<[Expr; 3]>;
}

impl QuaternionRotationsContext for crate::Context {
    fn quaternion_from_axis_angle(&self, v: &[Expr; 3], angle: &Expr) -> Result<Quaternion> {
        let [x, y, z] = v;
        let s = self.q_add(&self.q_pow(x, 2), &self.q_pow(y, 2));
        let norm = self.q_sqrt(&self.q_add(&s, &self.q_pow(z, 2)));
        let (x, y, z) = (
            self.q_div(x, &norm),
            self.q_div(y, &norm),
            self.q_div(z, &norm),
        );
        let half = self.q_mul(angle, &self.rat(1.into(), 2.into()));
        let s = self.q_f(Func::Sin, std::slice::from_ref(&half));
        let a = self.q_f(Func::Cos, &[half]);
        self.quat(
            a,
            self.q_mul(&x, &s),
            self.q_mul(&y, &s),
            self.q_mul(&z, &s),
        )
    }
    fn quaternion_from_rotation_matrix(&self, m: &[Expr; 9], det: &Expr) -> Result<Quaternion> {
        let at = |i: usize, j: usize| &m[3 * i + j];
        let abs_q = self.pow_(det, &self.rat(1.into(), 3.into()));
        let two = self.int(2);
        // sqrt(absQ ± M[0, 0] ± M[1, 1] ± M[2, 2]) / 2
        let part = |signs: [bool; 3]| {
            let mut s = abs_q.clone();
            for (k, plus) in signs.into_iter().enumerate() {
                s = if plus {
                    self.q_add(&s, at(k, k))
                } else {
                    self.q_sub(&s, at(k, k))
                };
            }
            self.q_div(&self.q_sqrt(&s), &two)
        };
        let a = part([true, true, true]);
        // In an exact half turn the antisymmetric part is zero, so it
        // cannot recover the quaternion's vector signs. Instead M + I
        // is twice the rank-one projector onto the axis. Check that
        // identity before changing the legacy result (also used on
        // inputs that are not certified rotations).
        if a.is_zero()
            && det.is_one()
            && m.iter()
                .all(|e| e.as_number().is_some_and(|n| n.is_exact()))
        {
            let entry = |i, j| {
                if i == j {
                    self.q_add(at(i, j), &self.one())
                } else {
                    at(i, j).clone()
                }
            };
            if let Some(k) =
                (0..3).find(|&k| entry(k, k).as_number().is_some_and(|n| n.is_positive()))
            {
                let pivot = entry(k, k);
                let column = [entry(0, k), entry(1, k), entry(2, k)];
                let projector = (0..3).all(|i| {
                    (0..3).all(|j| {
                        self.q_sub(
                            &self.q_mul(&pivot, &entry(i, j)),
                            &self.q_mul(&column[i], &column[j]),
                        )
                        .is_zero()
                    })
                });
                if projector {
                    let scale = self.q_sqrt(&self.q_mul(&two, &pivot));
                    let [b, c, d] = column.map(|x| self.q_div(&x, &scale));
                    return self.quat(a, b, c, d);
                }
            }
        }
        let b = part([true, false, false]);
        let c = part([false, true, false]);
        let d = part([false, false, true]);
        let sign = |p: (usize, usize), q: (usize, usize)| {
            self.q_f(Func::Sign, &[self.q_sub(at(p.0, p.1), at(q.0, q.1))])
        };
        let b = self.q_mul(&b, &sign((2, 1), (1, 2)));
        let c = self.q_mul(&c, &sign((0, 2), (2, 0)));
        let d = self.q_mul(&d, &sign((1, 0), (0, 1)));
        self.quat(a, b, c, d)
    }
    fn quaternion_to_axis_angle(&self, q: &Quaternion) -> Result<([Expr; 3], Expr)> {
        let mut q = q.clone();
        if ask(&q.a, Fact::Negative) == Some(true) {
            q = self.quat_scale(&q, self.int(-1))?;
        }
        let q = self.quaternion_normalize(&q)?;
        let angle =
            self.q_trigsimp(&self.q_imul(2, &self.q_f(Func::Acos, std::slice::from_ref(&q.a))))?;
        // Since quaternion is normalised, q.a is less than 1.
        let s = self.q_sqrt(&self.q_sub(&self.one(), &self.q_mul(&q.a, &q.a)));
        let x = self.q_trigsimp(&self.q_div(&q.b, &s))?;
        let y = self.q_trigsimp(&self.q_div(&q.c, &s))?;
        let z = self.q_trigsimp(&self.q_div(&q.d, &s))?;
        Ok(([x, y, z], angle))
    }
    fn quaternion_to_rotation_matrix(
        &self,
        q: &Quaternion,
        v: Option<&[Expr; 3]>,
        homogeneous: bool,
    ) -> Result<Vec<Vec<Expr>>> {
        let s = self.q_pow(&self.quaternion_norm(q)?, -2);
        let sq = |x: &Expr| self.q_pow(x, 2);
        let (a2, b2, c2, d2) = (sq(&q.a), sq(&q.b), sq(&q.c), sq(&q.d));
        let two_s = self.q_imul(2, &s);
        let (m00, m11, m22);
        if homogeneous {
            // s*(a**2 ± b**2 ± c**2 ± d**2)
            m00 = self.q_mul(
                &s,
                &self.q_sub(&self.q_sub(&self.q_add(&a2, &b2), &c2), &d2),
            );
            m11 = self.q_mul(
                &s,
                &self.q_sub(&self.q_add(&self.q_sub(&a2, &b2), &c2), &d2),
            );
            m22 = self.q_mul(
                &s,
                &self.q_add(&self.q_sub(&self.q_sub(&a2, &b2), &c2), &d2),
            );
        } else {
            // 1 - 2*s*(x**2 + y**2)
            let diag = |x: &Expr, y: &Expr| {
                self.q_sub(&self.one(), &self.q_mul(&two_s, &self.q_add(x, y)))
            };
            m00 = diag(&c2, &d2);
            m11 = diag(&b2, &d2);
            m22 = diag(&b2, &c2);
        }
        // 2*s*(x*y ± z*w)
        let off = |x: &Expr, y: &Expr, z: &Expr, w: &Expr, plus: bool| {
            let (p, r) = (self.q_mul(x, y), self.q_mul(z, w));
            let t = if plus {
                self.q_add(&p, &r)
            } else {
                self.q_sub(&p, &r)
            };
            self.q_mul(&two_s, &t)
        };
        let m01 = off(&q.b, &q.c, &q.d, &q.a, false);
        let m02 = off(&q.b, &q.d, &q.c, &q.a, true);
        let m10 = off(&q.b, &q.c, &q.d, &q.a, true);
        let m12 = off(&q.c, &q.d, &q.b, &q.a, false);
        let m20 = off(&q.b, &q.d, &q.c, &q.a, false);
        let m21 = off(&q.c, &q.d, &q.b, &q.a, true);
        let Some([x, y, z]) = v else {
            return Ok(vec![
                vec![m00, m01, m02],
                vec![m10, m11, m12],
                vec![m20, m21, m22],
            ]);
        };
        // x - x*m00 - y*m01 - z*m02
        let shift = |p: &Expr, r: [&Expr; 3]| {
            let t = self.q_sub(p, &self.q_mul(x, r[0]));
            let t = self.q_sub(&t, &self.q_mul(y, r[1]));
            self.q_sub(&t, &self.q_mul(z, r[2]))
        };
        let m03 = shift(x, [&m00, &m01, &m02]);
        let m13 = shift(y, [&m10, &m11, &m12]);
        let m23 = shift(z, [&m20, &m21, &m22]);
        let (zero, one) = (self.zero(), self.one());
        Ok(vec![
            vec![m00, m01, m02, m03],
            vec![m10, m11, m12, m13],
            vec![m20, m21, m22, m23],
            vec![zero.clone(), zero.clone(), zero, one],
        ])
    }
    fn quaternion_rotate_point(&self, pin: &[Expr; 3], r: &Rotation) -> Result<[Expr; 3]> {
        let q = match r {
            Rotation::AxisAngle(v, angle) => self.quaternion_from_axis_angle(v, angle)?,
            Rotation::Quat(r) => self.quaternion_normalize(r)?,
        };
        let p = self.quat(self.zero(), pin[0].clone(), pin[1].clone(), pin[2].clone())?;
        let qp = self.quat_mul(&q, &p)?;
        let conj = self.quaternion_conjugate(&q)?;
        let out = self.quaternion_mul(&Operand::Quat(qp), &Operand::Quat(conj))?;
        let Operand::Quat(out) = out else {
            unreachable!("a product of quaternions is a quaternion")
        };
        Ok([out.b, out.c, out.d])
    }
}
