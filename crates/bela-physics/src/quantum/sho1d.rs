//! The 1D simple harmonic oscillator (`sho1d.py`): the ladder operators
//! `RaisingOp` and `LoweringOp`, `NumberOp`, `Hamiltonian` and the
//! number eigenstates `SHOKet` and `SHOBra`, of mass `m` and angular
//! frequency `omega`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{Opts, QArg, QRole, opt};
use super::spin::hbar;
use crate::error::Error;
use crate::matrix_data::Matrix;
use crate::{Expr, Func, Result};

/// Whether a class is one of the SHO operators or states (on
/// `ComplexSpace(oo)`).
pub(crate) fn is_sho(r: QRole) -> bool {
    matches!(r, QRole::SHOOp | QRole::SHOState)
}

/// The numpy dtype of `represent(e, format='numpy')`: an SHO operator or
/// state fills `matrix_zeros`'s `float64` matrix, anything else gives
/// `complex` entries.
pub fn numpy_dtype(e: &Expr) -> &'static str {
    match super::registry::info(e) {
        Some(i) if i.roles.iter().any(|r| is_sho(*r)) && !i.is(QRole::Hamiltonian) => "float64",
        _ => "complex",
    }
}

/// `options.get('ndim', 4)`.
fn ndim(opts: &Opts) -> Result<usize> {
    let n = match opt(opts, "ndim") {
        None => 4,
        Some(QArg::Int(i)) => *i,
        Some(QArg::Expr(x)) => x
            .as_number()
            .and_then(|n| n.as_integer()?.to_i64())
            .ok_or_else(|| Error::Type("ndim must be an integer".into()))?,
        Some(_) => return Err(Error::Type("ndim must be an integer".into())),
    };
    usize::try_from(n).map_err(|_| Error::InvalidArgument("negative dimension".into()))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumSho1dContextInternal {
    fn sho_symbols(&self) -> (Expr, Expr);
    /// The SHO operator of `role` with the label `name`.
    fn sho_op(&self, role: QRole, name: &str) -> Result<Expr>;
    /// `X` and `Px` of `cartesian`.
    fn sho_x_px(&self) -> Result<(Expr, Expr)>;
    /// `Px**2 + (m*omega*X)**2`.
    fn sho_xp_square(&self) -> Result<Expr>;
    /// `ad*a`.
    fn sho_ad_a(&self) -> Result<Expr>;
    /// `_eval_rewrite_as_<name>` of an SHO operator.
    fn sho_rewrite(&self, role: QRole, name: &str) -> Option<Result<Expr>>;
    /// `_apply_operator_SHOKet(ket)` of an SHO operator.
    fn sho_apply(&self, role: QRole, ket: &Expr) -> Result<Expr>;
    /// `_represent_NumberOp(basis, **options)` of an SHO operator: its
    /// `ndim` x `ndim` matrix in the number basis.
    fn sho_op_matrix(&self, role: QRole, opts: &Opts) -> Result<Expr>;
    /// `_represent_NumberOp(basis, **options)` of an SHO state: the unit
    /// column (ket) or row (bra) vector of its number.
    fn sho_state_vector(&self, role: QRole, e: &Expr, opts: &Opts) -> Result<Expr>;
    /// The built-in methods of the SHO classes.
    fn sho_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
    /// `RaisingOp._eval_adjoint()` (a `LoweringOp`) and the converse.
    fn sho_adjoint(&self, role: QRole, e: &Expr) -> Option<Result<Expr>>;
    /// `SHOOp._eval_args(args)`: one argument.
    fn sho_check_args(&self, args: &[Expr]) -> Result<()>;
}

impl QuantumSho1dContextInternal for crate::Context {
    fn sho_symbols(&self) -> (Expr, Expr) {
        (self.symbol("m"), self.symbol("omega"))
    }
    fn sho_op(&self, role: QRole, name: &str) -> Result<Expr> {
        self.q_role_new(role, vec![self.symbol(name)])
    }
    fn sho_x_px(&self) -> Result<(Expr, Expr)> {
        Ok((
            self.q_role_new(QRole::XOp, vec![self.symbol("X")])?,
            self.q_role_new(QRole::PxOp, vec![self.symbol("Px")])?,
        ))
    }
    fn sho_xp_square(&self) -> Result<Expr> {
        let (m, omega) = self.sho_symbols();
        let (x, px) = self.sho_x_px()?;
        let two = self.integer(2);
        Ok(self.add_(vec![
            self.pow_(&px, &two),
            self.pow_(&self.mul_(vec![m, omega, x]), &two),
        ]))
    }
    fn sho_ad_a(&self) -> Result<Expr> {
        Ok(self.mul_(vec![
            self.sho_op(QRole::RaisingOp, "a")?,
            self.sho_op(QRole::LoweringOp, "a")?,
        ]))
    }
    fn sho_rewrite(&self, role: QRole, name: &str) -> Option<Result<Expr>> {
        let half = || self.rational(1, 2);
        let hw = || -> Result<Expr> { Ok(self.mul_(vec![hbar(self)?, self.sho_symbols().1])) };
        Some((|| match (role, name) {
            // `(1/sqrt(2*hbar*m*omega))*(sign*I*Px + m*omega*X)`
            (QRole::RaisingOp | QRole::LoweringOp, "xp") => {
                let (m, omega) = self.sho_symbols();
                let (x, px) = self.sho_x_px()?;
                let root = self.sqrt(&self.mul_(vec![
                    self.integer(2),
                    hbar(self)?,
                    m.clone(),
                    omega.clone(),
                ]))?;
                let c = self.div_(&self.one(), &root);
                let i = if role == QRole::RaisingOp {
                    self.mul_(vec![self.integer(-1), self.imaginary_unit()])
                } else {
                    self.imaginary_unit()
                };
                let s = self.add_(vec![self.mul_(vec![i, px]), self.mul_(vec![m, omega, x])]);
                Ok(self.mul_(vec![c, s]))
            }
            (QRole::NumberOp, "a") => self.sho_ad_a(),
            // `(1/(2*m*hbar*omega))*(Px**2 + (m*omega*X)**2) - 1/2`
            (QRole::NumberOp, "xp") => {
                let (m, omega) = self.sho_symbols();
                let d = self.mul_(vec![self.integer(2), m, hbar(self)?, omega]);
                let c = self.div_(&self.one(), &d);
                Ok(self.sub_(&self.mul_(vec![c, self.sho_xp_square()?]), &half()?))
            }
            // `H/(hbar*omega) - 1/2`
            (QRole::NumberOp, "H") => {
                let h = self.sho_op(QRole::Hamiltonian, "H")?;
                Ok(self.sub_(&self.div_(&h, &hw()?), &half()?))
            }
            // `hbar*omega*(ad*a + 1/2)`
            (QRole::Hamiltonian, "a") => {
                Ok(self.mul_(vec![hw()?, self.add_(vec![self.sho_ad_a()?, half()?])]))
            }
            // `(1/(2*m))*(Px**2 + (m*omega*X)**2)`
            (QRole::Hamiltonian, "xp") => {
                let (m, _) = self.sho_symbols();
                let c = self.div_(&self.one(), &self.mul_(vec![self.integer(2), m]));
                Ok(self.mul_(vec![c, self.sho_xp_square()?]))
            }
            // `hbar*omega*(N + 1/2)`
            (QRole::Hamiltonian, "N") => {
                let n = self.sho_op(QRole::NumberOp, "N")?;
                Ok(self.mul_(vec![hw()?, self.add_(vec![n, half()?])]))
            }
            _ => Err(Error::NotImplemented(String::new())),
        })())
        .filter(|r| !matches!(r, Err(Error::NotImplemented(m)) if m.is_empty()))
    }
    fn sho_apply(&self, role: QRole, ket: &Expr) -> Result<Expr> {
        let n = ket.args()[0].clone();
        let ket_of = |k: Expr| self.q_role_new(QRole::SHOKet, vec![k]);
        Ok(match role {
            QRole::RaisingOp => {
                let temp = self.add_(vec![n, self.one()]);
                self.mul_(vec![self.sqrt(&temp)?, ket_of(temp)?])
            }
            QRole::LoweringOp => {
                // `ket.n is S.Zero`
                if n.as_number()
                    .and_then(|x| x.as_integer())
                    .is_some_and(|i| i.is_zero())
                {
                    return Ok(self.zero());
                }
                let temp = self.sub_(&n, &self.one());
                self.mul_(vec![self.sqrt(&n)?, ket_of(temp)?])
            }
            QRole::NumberOp => self.mul_(vec![n, ket.clone()]),
            _ => {
                let (_, omega) = self.sho_symbols();
                let c = self.mul_(vec![
                    hbar(self)?,
                    omega,
                    self.add_(vec![n, self.rational(1, 2)?]),
                ]);
                self.mul_(vec![c, ket.clone()])
            }
        })
    }
    fn sho_op_matrix(&self, role: QRole, opts: &Opts) -> Result<Expr> {
        let n = ndim(opts)?;
        let mut m = Matrix::new(n, n, vec![self.zero(); n * n]);
        for i in 0..n {
            match role {
                QRole::RaisingOp if i + 1 < n => {
                    m.data[(i + 1) * n + i] = self.sqrt(&self.integer(i as i64 + 1))?;
                }
                QRole::LoweringOp if i + 1 < n => {
                    m.data[i * n + i + 1] = self.sqrt(&self.integer(i as i64 + 1))?;
                }
                QRole::NumberOp => m.data[i * n + i] = self.integer(i as i64),
                QRole::Hamiltonian => {
                    m.data[i * n + i] =
                        self.add_(vec![self.integer(i as i64), self.rational(1, 2)?]);
                }
                _ => {}
            }
        }
        let r = self.mat(&m);
        if role == QRole::Hamiltonian {
            let (_, omega) = self.sho_symbols();
            return Ok(self.mul_(vec![hbar(self)?, omega, r]));
        }
        Ok(r)
    }
    fn sho_state_vector(&self, role: QRole, e: &Expr, opts: &Opts) -> Result<Expr> {
        let d = ndim(opts)?;
        let n = &e.args()[0];
        let Some(k) = n.as_number().and_then(|x| x.as_integer()?.to_i64()) else {
            return Err(Error::InvalidArgument("Not Numerical State".into()));
        };
        if k >= d as i64 {
            return Err(Error::InvalidArgument("N-Dimension too small".into()));
        }
        let (rows, cols) = if role == QRole::SHOKet {
            (d, 1)
        } else {
            (1, d)
        };
        let mut m = Matrix::new(rows, cols, vec![self.zero(); d]);
        m.data[k as usize] = self.one();
        Ok(self.mat(&m))
    }
    fn sho_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let other = || args.first().and_then(QArg::expr).cloned();
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        let op = matches!(
            role,
            QRole::RaisingOp | QRole::LoweringOp | QRole::NumberOp | QRole::Hamiltonian
        );
        if op && let Some(rest) = name.strip_prefix("_eval_rewrite_as_") {
            return self.sho_rewrite(role, rest).map(|r| r.map(QArg::Expr));
        }
        match (role, name) {
            (_, "_apply_operator_SHOKet") if op => {
                let ket = other()?;
                ex(self.sho_apply(role, &ket))
            }
            (_, "_represent_default_basis" | "_represent_NumberOp") if op => {
                ex(self.sho_op_matrix(role, opts))
            }
            (_, "_represent_XOp") if op => Some(Err(Error::NotImplemented(
                "Position representation is not implemented".into(),
            ))),
            (QRole::RaisingOp, "_eval_commutator_LoweringOp") => ex(Ok(self.integer(-1))),
            (QRole::RaisingOp, "_eval_commutator_NumberOp") => {
                ex(Ok(self.mul_(vec![self.integer(-1), e.clone()])))
            }
            (QRole::LoweringOp, "_eval_commutator_RaisingOp") => ex(Ok(self.one())),
            (QRole::LoweringOp, "_eval_commutator_NumberOp") => ex(Ok(e.clone())),
            (QRole::NumberOp, "_eval_commutator_Hamiltonian") => ex(Ok(self.zero())),
            (QRole::NumberOp, "_eval_commutator_RaisingOp") => ex(Ok(other()?)),
            (QRole::NumberOp, "_eval_commutator_LoweringOp") => {
                ex(Ok(self.mul_(vec![self.integer(-1), other()?])))
            }
            (QRole::Hamiltonian, "_eval_commutator_NumberOp") => ex(Ok(self.zero())),
            (QRole::SHOKet, "_eval_innerproduct_SHOBra") => {
                let bra = other()?;
                ex(self.func(
                    Func::KroneckerDelta,
                    &[e.args()[0].clone(), bra.args()[0].clone()],
                ))
            }
            (QRole::SHOKet | QRole::SHOBra, "_represent_default_basis" | "_represent_NumberOp") => {
                ex(self.sho_state_vector(role, e, opts))
            }
            _ => None,
        }
    }
    fn sho_adjoint(&self, role: QRole, e: &Expr) -> Option<Result<Expr>> {
        let to = match role {
            QRole::RaisingOp => QRole::LoweringOp,
            QRole::LoweringOp => QRole::RaisingOp,
            _ => return None,
        };
        Some(self.q_role_new(to, e.args().to_vec()))
    }
    fn sho_check_args(&self, args: &[Expr]) -> Result<()> {
        if args.len() == 1 {
            Ok(())
        } else {
            Err(Error::InvalidArgument("Too many arguments".into()))
        }
    }
}
