//! Euler angles: `from_euler` and `to_euler`. The axis sequence is
//! validated by the caller (`_is_extrinsic`), which passes the axes as
//! indices (0 for x, 1 for y, 2 for z) and whether the rotations are
//! extrinsic.
#[allow(unused_imports)]
use crate::prelude::*;

use super::Quaternion;
use crate::Result;
use crate::expr::{Expr, Func, Special};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuaternionEulerContext {
    /// `Quaternion.from_euler(angles, seq)` before its final `trigsimp`:
    /// `qk*qj*qi` (extrinsic) or `qi*qj*qk` (intrinsic).
    fn quaternion_from_euler(
        &self,
        angles: &[Expr; 3],
        axes: [usize; 3],
        extrinsic: bool,
    ) -> Result<Quaternion>;
    /// `q.to_euler(seq, angle_addition, avoid_square_root)` for a nonzero
    /// quaternion.
    fn quaternion_to_euler(
        &self,
        q: &Quaternion,
        axes: [usize; 3],
        extrinsic: bool,
        angle_addition: bool,
        avoid_square_root: bool,
    ) -> Result<[Expr; 3]>;
}

impl QuaternionEulerContext for crate::Context {
    fn quaternion_from_euler(
        &self,
        angles: &[Expr; 3],
        axes: [usize; 3],
        extrinsic: bool,
    ) -> Result<Quaternion> {
        let basis = |n: usize| -> [Expr; 3] {
            std::array::from_fn(|m| if m == n { self.one() } else { self.zero() })
        };
        let qi = self.quaternion_from_axis_angle(&basis(axes[0]), &angles[0])?;
        let qj = self.quaternion_from_axis_angle(&basis(axes[1]), &angles[1])?;
        let qk = self.quaternion_from_axis_angle(&basis(axes[2]), &angles[2])?;
        if extrinsic {
            self.quat_mul(&self.quat_mul(&qk, &qj)?, &qi)
        } else {
            self.quat_mul(&self.quat_mul(&qi, &qj)?, &qk)
        }
    }
    fn quaternion_to_euler(
        &self,
        q: &Quaternion,
        axes: [usize; 3],
        extrinsic: bool,
        angle_addition: bool,
        avoid_square_root: bool,
    ) -> Result<[Expr; 3]> {
        // the indices of the elementary basis vectors, from 1
        let (mut i, j, mut k) = (axes[0] as i64 + 1, axes[1] as i64 + 1, axes[2] as i64 + 1);
        if !extrinsic {
            std::mem::swap(&mut i, &mut k);
        }
        let symmetric = i == k;
        if symmetric {
            k = 6 - i - j;
        }
        // the parity of the permutation
        let sign = ((i - j) * (j - k) * (k - i)).div_euclid(2);
        let elements = q.args();
        let sign_e = self.int(sign);
        let mut a = elements[0].clone();
        let mut b = elements[i as usize].clone();
        let mut c = elements[j as usize].clone();
        let mut d = self.q_mul(&elements[k as usize], &sign_e);
        if !symmetric {
            (a, b, c, d) = (
                self.q_sub(&a, &c),
                self.q_add(&b, &d),
                self.q_add(&c, &a),
                self.q_sub(&d, &b),
            );
        }
        let sq = |x: &Expr| self.q_mul(x, x);
        let atan2 = |y: &Expr, x: &Expr| self.q_f(Func::Atan2, &[y.clone(), x.clone()]);
        let pi = self.special(Special::Pi);
        let zero = self.zero();
        let mut angles: [Expr; 3] = [zero.clone(), zero.clone(), zero.clone()];
        if avoid_square_root {
            let n = self.quaternion_norm(q)?;
            if symmetric {
                let n2 = self.q_pow(&n, 2);
                // (a*a + b*b - c*c - d*d) / n2
                let t = self.q_sub(&self.q_sub(&self.q_add(&sq(&a), &sq(&b)), &sq(&c)), &sq(&d));
                angles[1] = self.q_f(Func::Acos, &[self.q_div(&t, &n2)]);
            } else {
                let n2 = self.q_imul(2, &self.q_pow(&n, 2));
                // (c*c + d*d - a*a - b*b) / n2
                let t = self.q_sub(&self.q_sub(&self.q_add(&sq(&c), &sq(&d)), &sq(&a)), &sq(&b));
                angles[1] = self.q_f(Func::Asin, &[self.q_div(&t, &n2)]);
            }
        } else {
            let cd = self.q_sqrt(&self.q_add(&sq(&c), &sq(&d)));
            let ab = self.q_sqrt(&self.q_add(&sq(&a), &sq(&b)));
            angles[1] = self.q_imul(2, &atan2(&cd, &ab));
            if !symmetric {
                angles[1] = self.q_sub(&angles[1], &self.q_div(&pi, &self.int(2)));
            }
        }
        // the singularities in numerical cases
        let is_zero = |x: &Expr| self.is_eq(x, &zero) == Some(true);
        let mut case = 0;
        if is_zero(&c) && is_zero(&d) {
            case = 1;
        }
        if is_zero(&a) && is_zero(&b) {
            case = 2;
        }
        if case == 0 {
            if angle_addition {
                angles[0] = self.q_add(&atan2(&b, &a), &atan2(&d, &c));
                angles[2] = self.q_sub(&atan2(&b, &a), &atan2(&d, &c));
            } else {
                // atan2(b*c + a*d, a*c - b*d), atan2(b*c - a*d, a*c + b*d)
                let (bc, ad) = (self.q_mul(&b, &c), self.q_mul(&a, &d));
                let (ac, bd) = (self.q_mul(&a, &c), self.q_mul(&b, &d));
                angles[0] = atan2(&self.q_add(&bc, &ad), &self.q_sub(&ac, &bd));
                angles[2] = atan2(&self.q_sub(&bc, &ad), &self.q_add(&ac, &bd));
            }
        } else {
            // any degenerate case
            let (fixed, free) = if extrinsic { (0, 2) } else { (2, 0) };
            angles[fixed] = zero.clone();
            if case == 1 {
                angles[free] = self.q_imul(2, &atan2(&b, &a));
            } else {
                let t = self.q_imul(2, &atan2(&d, &c));
                angles[free] = self.q_mul(&t, &self.int(if extrinsic { -1 } else { 1 }));
            }
        }
        // for Tait-Bryan angles
        if !symmetric {
            angles[0] = self.q_mul(&angles[0], &sign_e);
        }
        if extrinsic {
            angles.reverse();
        }
        Ok(angles)
    }
}
