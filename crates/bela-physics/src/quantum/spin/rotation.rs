//! The rotation operator `Rotation` and the Wigner D-function `WignerD`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::m_values;
use crate::display::to_str;
use crate::error::Error;
use crate::matrix_data::Matrix;
use crate::quantum::registry::{Opts, QArg, QRole, opt};
use crate::{Compound, Expr, Func, Result, Special};

/// A SymPy integer as a Python `int` (`range(2*j + 1)`).
fn py_int(e: &Expr) -> Result<i64> {
    match e.as_number() {
        Some(crate::number::Number::Integer(i)) => i
            .to_i64()
            .ok_or_else(|| Error::Overflow("Python int too large".into())),
        _ => Err(Error::Type(format!(
            "'{}' object cannot be interpreted as an integer",
            crate::quantum::qexpr::class_name(e)
        ))),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumSpinRotationContext {
    /// `WignerD._eval_wignerd()`.
    fn wigner_d_eval(&self, e: &Expr) -> Result<Expr>;
}

impl QuantumSpinRotationContext for crate::Context {
    fn wigner_d_eval(&self, e: &Expr) -> Result<Expr> {
        let a = e.args();
        let (j, m, mp, alpha, beta, gamma) = (&a[0], &a[1], &a[2], &a[3], &a[4], &a[5]);
        if alpha.is_zero() && beta.is_zero() && gamma.is_zero() {
            return self.func(Func::KroneckerDelta, &[m.clone(), mp.clone()]);
        }
        if !crate::assume::is_number(j) {
            return Err(Error::InvalidArgument(format!(
                "j parameter must be numerical to evaluate, got {}",
                to_str(j)
            )));
        }
        let pi = self.special(Special::Pi);
        let half_pi = self.div_(&pi, &self.integer(2));
        let neg1 = self.integer(-1);
        let mut r = self.zero();
        if *beta == half_pi {
            let n = self.add_(vec![
                self.mul_(vec![self.integer(2), j.clone()]),
                self.one(),
            ]);
            let n = py_int(&n)?;
            let truth = |b: Option<bool>, l: &Expr, rr: &Expr| -> Result<bool> {
                b.ok_or_else(
                    || match self.relational(Compound::StrictGreaterThan, l, rr) {
                        Ok(rel) => Error::RelationalTruth(rel),
                        Err(e) => e,
                    },
                )
            };
            for k in 0..n {
                let ke = self.integer(k);
                let jmp = self.add_(vec![j.clone(), mp.clone()]);
                let jm = self.sub_(j, m);
                let d = self.sub_(mp, m);
                if truth(self.is_gt(&ke, &jmp), &ke, &jmp)?
                    || truth(self.is_gt(&ke, &jm), &ke, &jm)?
                    || truth(self.is_lt(&ke, &d), &ke, &d)?
                {
                    continue;
                }
                let t = self.mul_(vec![
                    self.pow_(&neg1, &ke),
                    self.func(Func::Binomial, &[jmp.clone(), ke.clone()])?,
                    self.func(
                        Func::Binomial,
                        &[
                            self.sub_(j, mp),
                            self.add_(vec![ke.clone(), self.sub_(m, mp)]),
                        ],
                    )?,
                ]);
                r = self.add_(vec![r, t]);
            }
            let f = |x: Expr| self.func(Func::Factorial, &[x]);
            let root = self.sqrt(&self.div_(
                &self.mul_(vec![
                    f(self.add_(vec![j.clone(), m.clone()]))?,
                    f(self.sub_(j, m))?,
                ]),
                &self.mul_(vec![
                    f(self.add_(vec![j.clone(), mp.clone()]))?,
                    f(self.sub_(j, mp))?,
                ]),
            ))?;
            let factor = self.mul_(vec![
                self.div_(
                    &self.pow_(&neg1, &self.sub_(m, mp)),
                    &self.pow_(&self.integer(2), j),
                ),
                root,
            ]);
            r = self.mul_(vec![r, factor]);
        } else {
            let (_, mvals) = m_values(self, j)?;
            let im = self.imaginary_unit();
            for mpp in &mvals {
                let d1 = self.wigner_d_eval(&self.wigner_d_new([
                    j.clone(),
                    m.clone(),
                    mpp.clone(),
                    self.zero(),
                    half_pi.clone(),
                    self.zero(),
                ])?)?;
                let ang = self.mul_(vec![self.neg_(mpp), beta.clone()]);
                let phase = self.add_(vec![
                    self.func(Func::Cos, std::slice::from_ref(&ang))?,
                    self.mul_(vec![im.clone(), self.func(Func::Sin, &[ang])?]),
                ]);
                let d2 = self.wigner_d_eval(&self.wigner_d_new([
                    j.clone(),
                    mpp.clone(),
                    self.neg_(mp),
                    self.zero(),
                    half_pi.clone(),
                    self.zero(),
                ])?)?;
                r = self.add_(vec![r, self.mul_(vec![self.mul_(vec![d1, phase]), d2])]);
            }
            let ex = self.sub_(
                &self.sub_(&self.mul_(vec![self.integer(2), j.clone()]), m),
                mp,
            );
            r = self.mul_(vec![
                r,
                self.pow_(&im, &ex),
                self.pow_(&neg1, &self.mul_(vec![self.integer(2), m.clone()])),
            ]);
            r = self.simplify(&r, crate::build::simplify_settings::SimplifyOpts::default())?;
        }
        let im = self.imaginary_unit();
        let e1 = self.func(
            Func::Exp,
            &[self.mul_(vec![self.neg_(&im), m.clone(), alpha.clone()])],
        )?;
        let e2 = self.func(
            Func::Exp,
            &[self.mul_(vec![self.neg_(&im), mp.clone(), gamma.clone()])],
        )?;
        Ok(self.mul_(vec![r, self.mul_(vec![e1, e2])]))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumSpinRotationContextInternal {
    /// `WignerD(j, m, mp, alpha, beta, gamma)`, unevaluated.
    fn wigner_d_new(&self, args: [Expr; 6]) -> Result<Expr>;
    /// `Rotation(alpha, beta, gamma)`'s `_eval_args`.
    fn rotation_args(&self, args: &[Expr]) -> Result<()>;
    fn rotation_d(&self, j: &Expr, m: &Expr, mp: &Expr, ang: &[Expr]) -> Result<Expr>;
    /// `Rotation._apply_operator_uncoupled(state, ket)`.
    fn rotation_apply(&self, e: &Expr, state: QRole, ket: &Expr, opts: &Opts) -> Result<Expr>;
    /// The built-in methods of `Rotation`.
    fn rotation_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
    /// `Rotation._eval_inverse()`.
    fn rotation_inverse(&self, e: &Expr) -> Result<Expr>;
}

impl QuantumSpinRotationContextInternal for crate::Context {
    fn wigner_d_new(&self, args: [Expr; 6]) -> Result<Expr> {
        self.q_raw_role(QRole::WignerD, args.to_vec())
    }
    fn rotation_args(&self, args: &[Expr]) -> Result<()> {
        if args.len() == 3 {
            return Ok(());
        }
        // `'... got: %s' % args`, in CPython 3.15's wording (see
        // `crate::cpython::type_message_for`).
        Err(match args {
            [a] => Error::InvalidArgument(format!("3 Euler angles required, got: {}", to_str(a))),
            [] => Error::Type("not enough arguments for format string (got 0)".into()),
            _ => Error::Type(format!(
                "not all arguments converted during string formatting (required 1, got {})",
                args.len()
            )),
        })
    }
    fn rotation_d(&self, j: &Expr, m: &Expr, mp: &Expr, ang: &[Expr]) -> Result<Expr> {
        self.wigner_d_new([
            j.clone(),
            m.clone(),
            mp.clone(),
            ang[0].clone(),
            ang[1].clone(),
            ang[2].clone(),
        ])
    }
    fn rotation_apply(&self, e: &Expr, state: QRole, ket: &Expr, opts: &Opts) -> Result<Expr> {
        let ang = e.args();
        let (j, m) = (&ket.args()[0], &ket.args()[1]);
        let extra = &ket.args()[2..];
        let make = |mp: &Expr| -> Result<Expr> {
            let mut a = vec![j.clone(), mp.clone()];
            a.extend(extra.iter().cloned());
            self.q_role_new(state, a)
        };
        if crate::assume::is_number(j) {
            let (_, mvals) = m_values(self, j)?;
            let mut s = vec![];
            for mp in &mvals {
                let z = self.wigner_d_eval(&self.rotation_d(j, m, mp, ang)?)?;
                s.push(self.mul_(vec![z, make(mp)?]));
            }
            return Ok(self.add_(s));
        }
        let dummy = !matches!(opt(opts, "dummy"), Some(QArg::Bool(false)));
        let mp = if dummy {
            self.dummy(Some("mp"), &[], None)?
        } else {
            self.symbol("mp")
        };
        let f = self.mul_(vec![self.rotation_d(j, m, &mp, ang)?, make(&mp)?]);
        let lim = self.tuple(&[mp, self.neg_(j), j.clone()])?;
        self.limits_new(Compound::Sum, &f, &[lim], 1)
    }
    fn rotation_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        if role != QRole::Rotation {
            return None;
        }
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        let ang = e.args();
        match name {
            "matrix_element" => {
                let a: Vec<Expr> = args.iter().filter_map(QArg::sympified).collect();
                if a.len() != 4 {
                    return None;
                }
                ex((|| {
                    let d = self.rotation_d(&a[2], &a[1], &a[3], ang)?;
                    Ok(self.mul_(vec![
                        d,
                        self.func(Func::KroneckerDelta, &[a[0].clone(), a[2].clone()])?,
                    ]))
                })())
            }
            "_represent_default_basis" => self.q_method(e, "_represent_JzOp", &[QArg::None], opts),
            "_represent_JzOp" => ex((|| {
                let j = super::opt_expr(opts, "j", self.rational(1, 2)?);
                let evaluate = match opt(opts, "doit") {
                    Some(QArg::Bool(b)) => *b,
                    Some(QArg::Expr(x)) => !x.is_zero(),
                    Some(QArg::Int(i)) => *i != 0,
                    _ => false,
                };
                let (size, mvals) = m_values(self, &j)?;
                let mut data = vec![];
                for p in 0..size {
                    for q in 0..size {
                        let me = self.spin_matrix_element(e, &j, &mvals[p], &j, &mvals[q])?;
                        data.push(if evaluate { self.doit(&me)? } else { me });
                    }
                }
                Ok(self.mat(&Matrix::new(size, size, data)))
            })()),
            "_apply_operator_JxKet"
            | "_apply_operator_JyKet"
            | "_apply_operator_JzKet"
            | "_apply_operator_JxKetCoupled"
            | "_apply_operator_JyKetCoupled"
            | "_apply_operator_JzKetCoupled" => {
                let ket = args.first()?.expr()?.clone();
                let axis = super::Axis::from_name(&name["_apply_operator_".len()..][..2])?;
                let state = if name.ends_with("Coupled") {
                    axis.ket_coupled()
                } else {
                    axis.ket()
                };
                ex(self.rotation_apply(e, state, &ket, opts))
            }
            _ => None,
        }
    }
    fn rotation_inverse(&self, e: &Expr) -> Result<Expr> {
        let a = e.args();
        self.q_role_new(
            QRole::Rotation,
            vec![self.neg_(&a[2]), self.neg_(&a[1]), self.neg_(&a[0])],
        )
    }
}
