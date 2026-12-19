//! The direction cosine matrices of `ReferenceFrame`'s orientations
//! (`orient_axis`, `orient_body_fixed`, `orient_space_fixed`,
//! `orient_quaternion`) and the angular velocities they imply, built with
//! the operations of SymPy's methods (so the same expressions result).
//! Matrices are `ImmutableDenseMatrix` expressions.
use crate::expr::Func;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Result};
use bela_core::matrix_node as immutable;
use bela_matrices::expressions::ops::Op;
use bela_matrices::expressions::ops::{self};

/// `a op b` of two matrices (or a matrix and a scalar), as the Python
/// operator computes it.
fn bin(op: Op, a: &Expr, b: &Expr) -> Result<Expr> {
    ops::binary(op, a, b)?.ok_or_else(|| Error::Unsupported("matrix operation not defined".into()))
}

fn entries(m: &Expr) -> Result<Vec<Expr>> {
    Ok(immutable::to_matrix(m)?.data)
}

/// The rotation orders `orient_body_fixed` accepts, as axis digits.
pub const ROTATION_ORDERS: [&str; 13] = [
    "123", "231", "312", "132", "213", "321", "121", "131", "212", "232", "313", "323", "",
];

/// A rotation order with `X`, `Y` and `Z` (either case) as `1`, `2` and
/// `3`, when it is one SymPy accepts.
pub fn rotation_order(order: &str) -> Option<Vec<usize>> {
    let digits: String = order
        .chars()
        .map(|c| match c {
            'X' | 'x' => '1',
            'Y' | 'y' => '2',
            'Z' | 'z' => '3',
            c => c,
        })
        .collect();
    ROTATION_ORDERS
        .contains(&digits.as_str())
        .then(|| digits.bytes().map(|b| usize::from(b - b'0')).collect())
}

/// A scalar operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arith {
    Add,
    Sub,
    Mul,
    Pow,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait VectorOrientContext {
    /// `ReferenceFrame._rot(axis, angle)`: the matrix of a rotation about
    /// axis 1, 2 or 3.
    fn pv_rot(&self, axis: usize, angle: &Expr) -> Result<Expr>;
    /// The `parent.dcm(child)` of `orient_axis` about the unit column `u`
    /// (in the parent) by `theta`: `(I - u*u.T)*cos(theta) + [u]x*sin(theta)
    /// + u*u.T`.
    fn pv_axis_dcm(&self, u: &[Expr], theta: &Expr) -> Result<Expr>;
    /// `orient_body_fixed` (or, with `space`, `orient_space_fixed`) by
    /// `angles` about `axes`: `parent.dcm(child)` and the angular velocity
    /// of the child in the parent as components along the child's axes.
    fn pv_consecutive(
        &self,
        angles: &[Expr],
        axes: &[usize],
        space: bool,
        t: &Expr,
    ) -> Result<(Expr, Vec<Expr>)>;
    /// `orient_quaternion(parent, q)`: `parent.dcm(child)` and the angular
    /// velocity of the child in the parent along the child's axes, the
    /// scalar arithmetic done by `op` (Python's operators: they build
    /// unevaluated sums and products under `evaluate(False)`).
    fn pv_quaternion<E: From<Error>>(
        &self,
        q: &[Expr],
        t: &Expr,
        op: impl Fn(Arith, &Expr, &Expr) -> std::result::Result<Expr, E>,
    ) -> std::result::Result<(Expr, Vec<Expr>), E>;
    /// `a op b` as Python's operator evaluates it.
    fn py_arith(&self, op: Arith, a: &Expr, b: &Expr) -> Result<Expr>;
}

impl VectorOrientContext for crate::Context {
    fn pv_rot(&self, axis: usize, angle: &Expr) -> Result<Expr> {
        let c = self.func(Func::Cos, std::slice::from_ref(angle))?;
        let s = self.func(Func::Sin, std::slice::from_ref(angle))?;
        let ms = self.py_neg(&s)?;
        let (o, z) = (self.integer(1), self.integer(0));
        let rows = match axis {
            1 => [o, z.clone(), z.clone(), z.clone(), c.clone(), ms, z, s, c],
            2 => [c.clone(), z.clone(), s, z.clone(), o, z.clone(), ms, z, c],
            3 => [c.clone(), ms, z.clone(), s, c, z.clone(), z.clone(), z, o],
            _ => return Err(Error::InvalidArgument(format!("invalid axis {axis}"))),
        };
        immutable::new(self, 3, 3, rows.to_vec())
    }
    fn pv_axis_dcm(&self, u: &[Expr], theta: &Expr) -> Result<Expr> {
        let col = immutable::new(self, 3, 1, u.to_vec())?;
        let tensor = bin(Op::Mul, &col, &immutable::new(self, 1, 3, u.to_vec())?)?;
        let eye = immutable::new(
            self,
            3,
            3,
            (0..9)
                .map(|k| self.integer(i64::from(k % 4 == 0)))
                .collect(),
        )?;
        let c = self.func(Func::Cos, std::slice::from_ref(theta))?;
        let s = self.func(Func::Sin, std::slice::from_ref(theta))?;
        let z = self.integer(0);
        #[rustfmt::skip]
        let skew = immutable::new(self, 3, 3, vec![
            z.clone(), self.py_neg(&u[2])?, u[1].clone(),
            u[2].clone(), z.clone(), self.py_neg(&u[0])?,
            self.py_neg(&u[1])?, u[0].clone(), z,
        ])?;
        let a = bin(Op::Mul, &bin(Op::Sub, &eye, &tensor)?, &c)?;
        let a = bin(Op::Add, &a, &bin(Op::Mul, &skew, &s)?)?;
        bin(Op::Add, &a, &tensor)
    }
    fn pv_consecutive(
        &self,
        angles: &[Expr],
        axes: &[usize],
        space: bool,
        t: &Expr,
    ) -> Result<(Expr, Vec<Expr>)> {
        let m = angles
            .iter()
            .zip(axes)
            .map(|(a, &i)| self.pv_rot(i, a))
            .collect::<Result<Vec<_>>>()?;
        let dcm = if space {
            bin(Op::Mul, &bin(Op::Mul, &m[2], &m[1])?, &m[0])?
        } else {
            bin(Op::Mul, &bin(Op::Mul, &m[0], &m[1])?, &m[2])?
        };
        let rates = angles
            .iter()
            .zip(axes)
            .map(|(a, &i)| {
                let d = self.diff1(a, t)?;
                let col = (1..=3).map(|j| if j == i { d.clone() } else { self.integer(0) });
                immutable::new(self, 3, 1, col.collect())
            })
            .collect::<Result<Vec<_>>>()?;
        let tr = |k: usize| -> Result<Expr> {
            let e = entries(&m[k])?;
            immutable::new(
                self,
                3,
                3,
                (0..9).map(|j| e[(j % 3) * 3 + j / 3].clone()).collect(),
            )
        };
        let (first, mid, last) = if space { (0, 1, 2) } else { (2, 1, 0) };
        let inner = bin(
            Op::Add,
            &rates[mid],
            &bin(Op::Mul, &tr(mid)?, &rates[last])?,
        )?;
        let col = bin(Op::Add, &rates[first], &bin(Op::Mul, &tr(first)?, &inner)?)?;
        Ok((dcm, entries(&col)?))
    }
    fn pv_quaternion<E: From<Error>>(
        &self,
        q: &[Expr],
        t: &Expr,
        op: impl Fn(Arith, &Expr, &Expr) -> std::result::Result<Expr, E>,
    ) -> std::result::Result<(Expr, Vec<Expr>), E> {
        let two = self.integer(2);
        let sq = q
            .iter()
            .map(|x| op(Arith::Pow, x, &two))
            .collect::<std::result::Result<Vec<_>, E>>()?;
        let m = |a: usize, b: usize| op(Arith::Mul, &q[a], &q[b]);
        let twice = |e: Expr| op(Arith::Mul, &e, &two);
        let add = |a: Expr, b: Expr| op(Arith::Add, &a, &b);
        let sub = |a: Expr, b: Expr| op(Arith::Sub, &a, &b);
        let sum4 = |signs: [bool; 3]| -> std::result::Result<Expr, E> {
            let mut e = sq[0].clone();
            for (k, plus) in signs.iter().enumerate() {
                e = if *plus {
                    add(e, sq[k + 1].clone())?
                } else {
                    sub(e, sq[k + 1].clone())?
                };
            }
            Ok(e)
        };
        #[rustfmt::skip]
        let rows = vec![
            sum4([true, false, false])?,
            twice(sub(m(1, 2)?, m(0, 3)?)?)?,
            twice(add(m(0, 2)?, m(1, 3)?)?)?,
            twice(add(m(1, 2)?, m(0, 3)?)?)?,
            sum4([false, true, false])?,
            twice(sub(m(2, 3)?, m(0, 1)?)?)?,
            twice(sub(m(1, 3)?, m(0, 2)?)?)?,
            twice(add(m(0, 1)?, m(2, 3)?)?)?,
            sum4([false, false, true])?,
        ];
        let dcm = immutable::new(self, 3, 3, rows)?;
        let d = q
            .iter()
            .map(|x| self.diff1(x, t))
            .collect::<Result<Vec<_>>>()?;
        let mut w = Vec::with_capacity(3);
        for (i, j, k) in [(1, 2, 3), (2, 3, 1), (3, 1, 2)] {
            let e = op(Arith::Mul, &d[i], &q[0])?;
            let e = add(e, op(Arith::Mul, &d[j], &q[k])?)?;
            let e = sub(e, op(Arith::Mul, &d[k], &q[j])?)?;
            let e = sub(e, op(Arith::Mul, &d[0], &q[i])?)?;
            w.push(twice(e)?);
        }
        Ok((dcm, w))
    }
    fn py_arith(&self, op: Arith, a: &Expr, b: &Expr) -> Result<Expr> {
        match op {
            Arith::Add => self.py_add(a, b),
            Arith::Sub => self.py_sub(a, b),
            Arith::Mul => self.py_mul(a, b),
            Arith::Pow => self.py_pow(a, b),
        }
    }
}
