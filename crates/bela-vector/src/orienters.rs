//! Orienters, the rotations that orient a new coordinate system relative
//! to its parent: about an axis (`AxisOrienter(angle, axis)`), by three
//! body- or space-fixed angles (`BodyOrienter(a1, a2, a3, Str(order))`,
//! `SpaceOrienter`), or by a quaternion (`QuaternionOrienter(q0, ..)`).
//! Their rotation matrices are computed from the arguments.
use crate::prelude::FunctionsContext;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::RootContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::{class, is_vector, type_error};
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node};
use crate::matrix_data::Matrix;

/// The rotation orders `ThreeAngleOrienter` accepts, as digits.
const APPROVED_ORDERS: [&str; 13] = [
    "123", "231", "312", "132", "213", "321", "121", "131", "212", "232", "313", "323", "",
];

/// Whether `e` is an orienter.
pub fn is_orienter(e: &Expr) -> bool {
    matches!(
        class(e),
        Some(
            Compound::AxisOrienter
                | Compound::BodyOrienter
                | Compound::SpaceOrienter
                | Compound::QuaternionOrienter
        )
    )
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait OrientersContext {
    /// `AxisOrienter(angle, axis)`.
    fn axis_orienter(&self, angle: &Expr, axis: &Expr) -> Result<Expr>;
    /// `BodyOrienter(...)` (`body`) or `SpaceOrienter(...)`, with the
    /// rotation order given as `'123'` or `'XYZ'`.
    fn three_angle_orienter(&self, body: bool, angles: [Expr; 3], order: &str) -> Result<Expr>;
    /// `QuaternionOrienter(q0, q1, q2, q3)`.
    fn quaternion_orienter(&self, q: [Expr; 4]) -> Expr;
    /// `orienter.rotation_matrix()`, or for an `AxisOrienter`
    /// `rotation_matrix(system)`.
    fn orienter_matrix(&self, o: &Expr, system: Option<&Expr>) -> Result<Matrix>;
}

impl OrientersContext for crate::Context {
    fn axis_orienter(&self, angle: &Expr, axis: &Expr) -> Result<Expr> {
        if !is_vector(axis) {
            return Err(type_error("axis should be a Vector"));
        }
        Ok(self.vnode(Compound::AxisOrienter, vec![angle.clone(), axis.clone()]))
    }
    fn three_angle_orienter(&self, body: bool, angles: [Expr; 3], order: &str) -> Result<Expr> {
        let order = order.to_uppercase();
        if order.chars().count() != 3 {
            return Err(type_error("rot_order should be a str of length 3"));
        }
        let order: String = order
            .chars()
            .map(|c| match c {
                'X' => '1',
                'Y' => '2',
                'Z' => '3',
                c => c,
            })
            .collect();
        if !APPROVED_ORDERS.contains(&order.as_str()) {
            return Err(type_error("Invalid rot_type parameter"));
        }
        let k = if body {
            Compound::BodyOrienter
        } else {
            Compound::SpaceOrienter
        };
        let [a, b, c] = angles;
        Ok(self.vnode(k, vec![a, b, c, self.str_atom(&order)]))
    }
    fn quaternion_orienter(&self, q: [Expr; 4]) -> Expr {
        self.vnode(Compound::QuaternionOrienter, q.to_vec())
    }
    fn orienter_matrix(&self, o: &Expr, system: Option<&Expr>) -> Result<Matrix> {
        let a = o.args();
        match class(o) {
            Some(Compound::AxisOrienter) => {
                let Some(system) = system else {
                    return Err(type_error(
                        "rotation_matrix() missing 1 required positional argument: 'system'",
                    ));
                };
                self.axis_rotation(&a[0], &a[1], system)
            }
            Some(k @ (Compound::BodyOrienter | Compound::SpaceOrienter)) => {
                let order: Vec<u32> = match a[3].node() {
                    Node::Str(s) => s.chars().filter_map(|c| c.to_digit(10)).collect(),
                    _ => Vec::new(),
                };
                let rots: Vec<Matrix> = order
                    .iter()
                    .zip(&a[..3])
                    .map(|(axis, angle)| self.rot(*axis, angle))
                    .collect();
                let m = match (k, rots.as_slice()) {
                    (Compound::BodyOrienter, [r1, r2, r3]) => {
                        self.matrix_multiply(&self.matrix_multiply(r1, r2, None), r3, None)
                    }
                    (_, [r1, r2, r3]) => {
                        self.matrix_multiply(&self.matrix_multiply(r3, r2, None), r1, None)
                    }
                    _ => Matrix::eye(self, 3),
                };
                Ok(m.transpose())
            }
            Some(Compound::QuaternionOrienter) => Ok(self.quaternion_rotation(a).transpose()),
            _ => Err(type_error(format!("{o} is not an Orienter"))),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait OrientersContextInternal {
    /// `rot_axisN(angle).T` (`_rot` of `orienters.py`).
    fn rot(&self, axis: u32, angle: &Expr) -> Matrix;
    /// The rotation about `axis` (expressed in `system`) by `theta`.
    fn axis_rotation(&self, theta: &Expr, axis: &Expr, system: &Expr) -> Result<Matrix>;
    /// The matrix of `QuaternionOrienter` before its transpose.
    fn quaternion_rotation(&self, q: &[Expr]) -> Matrix;
}

impl OrientersContextInternal for crate::Context {
    fn rot(&self, axis: u32, angle: &Expr) -> Matrix {
        let (c, s) = (
            self.func_(Func::Cos, vec![angle.clone()]),
            self.func_(Func::Sin, vec![angle.clone()]),
        );
        let (z, o, ns) = (self.zero(), self.one(), self.neg_(&s));
        let m = match axis {
            1 => vec![o, z.clone(), z.clone(), z.clone(), c.clone(), s, z, ns, c],
            2 => vec![c.clone(), z.clone(), ns, z.clone(), o, z.clone(), s, z, c],
            _ => vec![c.clone(), s, z.clone(), ns, c, z.clone(), z.clone(), z, o],
        };
        Matrix::new(3, 3, m).transpose()
    }
    fn axis_rotation(&self, theta: &Expr, axis: &Expr, system: &Expr) -> Result<Matrix> {
        let axis = self.express(axis, system, None, false)?;
        let axis = self.vec_normalize(&axis)?;
        let axis = self.to_matrix(&axis, system)?;
        let outer = self.matrix_multiply(&axis, &axis.transpose(), None);
        let eye = Matrix::eye(self, 3);
        let cos = self.func_(Func::Cos, vec![theta.clone()]);
        let sin = self.func_(Func::Sin, vec![theta.clone()]);
        let [a0, a1, a2] = [0, 1, 2].map(|i| axis.data[i].clone());
        let z = self.zero();
        let skew = Matrix::new(
            3,
            3,
            vec![
                z.clone(),
                self.neg_(&a2),
                a1.clone(),
                a2,
                z.clone(),
                self.neg_(&a0),
                self.neg_(&a1),
                a0,
                z,
            ],
        );
        let m = self.matrix_add(
            &self.matrix_add(
                &self.matrix_scalar_mul(&self.matrix_sub(&eye, &outer), &cos, false),
                &self.matrix_scalar_mul(&skew, &sin, false),
            ),
            &outer,
        );
        Ok(m.transpose())
    }
    fn quaternion_rotation(&self, q: &[Expr]) -> Matrix {
        let sq = |e: &Expr| self.pow_(e, &self.int(2));
        let m = |a: &Expr, b: &Expr| self.mul_(vec![a.clone(), b.clone()]);
        let two = |e: Expr| self.mul_(vec![self.int(2), e]);
        let (q0, q1, q2, q3) = (&q[0], &q[1], &q[2], &q[3]);
        let n = |e: Expr| self.neg_(&e);
        Matrix::new(
            3,
            3,
            vec![
                self.add_(vec![sq(q0), sq(q1), n(sq(q2)), n(sq(q3))]),
                two(self.sub_(&m(q1, q2), &m(q0, q3))),
                two(self.add_(vec![m(q0, q2), m(q1, q3)])),
                two(self.add_(vec![m(q1, q2), m(q0, q3)])),
                self.add_(vec![sq(q0), n(sq(q1)), sq(q2), n(sq(q3))]),
                two(self.sub_(&m(q2, q3), &m(q0, q1))),
                two(self.sub_(&m(q1, q3), &m(q0, q2))),
                two(self.add_(vec![m(q0, q1), m(q2, q3)])),
                self.add_(vec![sq(q0), n(sq(q1)), n(sq(q2)), sq(q3)]),
            ],
        )
    }
}
