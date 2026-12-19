//! Angular momentum (`spin.py`): the spin operators, the rotation
//! operator and the Wigner D-function, and the spin eigenstates of `Jx`,
//! `Jy` and `Jz`.
//!
//! - [`ops`]: `JxOp`, `JyOp`, `JzOp`, `J2Op`, `JplusOp`, `JminusOp`.
//! - [`rotation`]: `Rotation` and `WignerD`.
//! - [`states`]: `JxKet`, ..., `JzBra`: construction, inner products,
//!   representations and rewriting between bases.
//! - [`coupled`]: `JxKetCoupled`, ..., `JzBraCoupled` (`CoupledSpinState`).
//! - [`couple`]: `couple` and `uncouple`.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod couple;
pub mod coupled;
pub mod ops;
pub mod print;
pub mod rotation;
pub mod states;

use super::registry::{Opts, QArg, QRole};
use crate::error::Error;
use crate::{Context, Expr, Result};

/// `m_values(j)`: `2*j + 1` and the `m` values `j, j - 1, ..., -j`.
pub fn m_values(c: &Context, j: &Expr) -> Result<(usize, Vec<Expr>)> {
    let size = c.add_(vec![c.mul_(vec![c.integer(2), j.clone()]), c.one()]);
    let n = size
        .as_number()
        .and_then(|x| match x {
            crate::number::Number::Integer(i) => i.to_i64(),
            _ => None,
        })
        .filter(|n| *n > 0)
        .ok_or_else(|| {
            Error::InvalidArgument(format!(
                "Only integer or half-integer values allowed for j, got: : {}",
                crate::display::to_str(j)
            ))
        })?;
    let vals = (0..n).map(|i| c.sub_(j, &c.integer(i))).collect();
    Ok((n as usize, vals))
}

/// `hbar`.
pub(crate) fn hbar(c: &Context) -> Result<Expr> {
    c.q_raw_role(QRole::HBar, vec![])
}

/// A float- or expression-valued option, sympified (`options.get(k, d)`).
pub(crate) fn opt_expr(opts: &Opts, key: &str, default: Expr) -> Expr {
    match super::registry::opt(opts, key) {
        Some(QArg::Expr(e)) => e.clone(),
        Some(QArg::Int(i)) => Context::global().integer(*i),
        _ => default,
    }
}

/// The basis names: `Jx`, `Jy`, `Jz`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub(crate) fn from_name(s: &str) -> Option<Axis> {
        match s {
            "Jx" => Some(Axis::X),
            "Jy" => Some(Axis::Y),
            "Jz" => Some(Axis::Z),
            _ => None,
        }
    }

    pub(crate) fn ket(self) -> QRole {
        match self {
            Axis::X => QRole::JxKet,
            Axis::Y => QRole::JyKet,
            Axis::Z => QRole::JzKet,
        }
    }

    pub(crate) fn bra(self) -> QRole {
        match self {
            Axis::X => QRole::JxBra,
            Axis::Y => QRole::JyBra,
            Axis::Z => QRole::JzBra,
        }
    }

    pub(crate) fn ket_coupled(self) -> QRole {
        match self {
            Axis::X => QRole::JxKetCoupled,
            Axis::Y => QRole::JyKetCoupled,
            Axis::Z => QRole::JzKetCoupled,
        }
    }

    pub(crate) fn bra_coupled(self) -> QRole {
        match self {
            Axis::X => QRole::JxBraCoupled,
            Axis::Y => QRole::JyBraCoupled,
            Axis::Z => QRole::JzBraCoupled,
        }
    }

    pub(crate) fn op(self) -> QRole {
        match self {
            Axis::X => QRole::JxOp,
            Axis::Y => QRole::JyOp,
            Axis::Z => QRole::JzOp,
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumSpinContextInternal {
    /// The built-in methods of the spin classes.
    fn spin_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
}

impl QuantumSpinContextInternal for crate::Context {
    fn spin_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        if let Some(r) = self.spin_op_native(role, e, name, args, opts) {
            return Some(r);
        }
        if let Some(r) = self.rotation_native(role, e, name, args, opts) {
            return Some(r);
        }
        self.spin_state_native(role, e, name, args, opts)
    }
}
