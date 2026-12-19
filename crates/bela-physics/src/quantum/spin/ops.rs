//! The spin operators (`SpinOpBase` and its subclasses).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Axis, hbar, m_values};
use crate::error::Error;
use crate::matrix_data::Matrix;
use crate::quantum::qexpr::is_not_implemented;
use crate::quantum::registry::{Opts, QArg, QRole, is};
use crate::{Compound, Expr, Func, Node, Result};

fn ex(r: Result<Expr>) -> Option<Result<QArg>> {
    Some(r.map(QArg::Expr))
}

/// `self._coord` of a spin operator.
pub(crate) fn coord(role: QRole) -> Option<&'static str> {
    Some(match role {
        QRole::JplusOp => "+",
        QRole::JminusOp => "-",
        QRole::JxOp => "x",
        QRole::JyOp => "y",
        QRole::JzOp => "z",
        QRole::J2Op => "2",
        _ => return None,
    })
}

/// `self.basis` of a spin operator (`J2Op` has none).
fn basis(role: QRole) -> Option<Axis> {
    match role {
        QRole::JplusOp | QRole::JminusOp | QRole::JzOp => Some(Axis::Z),
        QRole::JxOp => Some(Axis::X),
        QRole::JyOp => Some(Axis::Y),
        _ => None,
    }
}

/// The spin operator class of `e` (`JxOp`, ...).
pub(crate) fn spin_role(i: &crate::quantum::QInfo) -> Option<QRole> {
    i.roles.iter().copied().find(|r| coord(*r).is_some())
}

pub(crate) fn axis_name(a: Axis) -> &'static str {
    match a {
        Axis::X => "Jx",
        Axis::Y => "Jy",
        Axis::Z => "Jz",
    }
}

/// The class of an opaque node.
pub(crate) fn class_of_node(e: &Expr) -> crate::opaque::OpaqueClass {
    match e.node() {
        Node::Opaque(c, _) => c.clone(),
        _ => unreachable!("a quantum object"),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumSpinOpsContextInternal {
    fn spin_op(&self, role: QRole, name: &Expr) -> Result<Expr>;
    /// `JplusOp(name)._apply_operator_JzKet(ket)` (`up`) or `JminusOp`'s.
    fn ladder_apply(&self, ket: &Expr, up: bool) -> Result<Expr>;
    /// `SpinOpBase._represent_base(basis, **options)`.
    fn spin_represent_base(&self, e: &Expr, opts: &Opts) -> Result<Expr>;
    /// `self.matrix_element(j, m, jp, mp)`.
    fn spin_matrix_element(
        &self,
        e: &Expr,
        j: &Expr,
        m: &Expr,
        jp: &Expr,
        mp: &Expr,
    ) -> Result<Expr>;
    fn kd(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `JplusOp`'s ... `J2Op`'s `matrix_element(j, m, jp, mp)`.
    fn spin_element(&self, role: QRole, j: &Expr, m: &Expr, jp: &Expr, mp: &Expr) -> Result<Expr>;
    /// `SpinOpBase._apply_op(ket, orig_basis)`.
    fn spin_apply_op(
        &self,
        e: &Expr,
        role: QRole,
        ket: &Expr,
        orig: Axis,
        opts: &Opts,
    ) -> Result<QArg>;
    /// `SpinOpBase._apply_operator_Sum(s)`.
    fn spin_apply_sum(&self, e: &Expr, s: &Expr, opts: &Opts) -> Result<QArg>;
    /// The built-in methods of the spin operators.
    fn spin_op_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
    /// `e.rewrite(name, **hints)` with the quantum classes'
    /// `_eval_rewrite_as_<name>` rules, innermost first.
    fn q_rewrite(&self, e: &Expr, name: &str, opts: &Opts) -> Result<Expr>;
}

impl QuantumSpinOpsContextInternal for crate::Context {
    fn spin_op(&self, role: QRole, name: &Expr) -> Result<Expr> {
        self.q_role_new(role, vec![name.clone()])
    }
    fn ladder_apply(&self, ket: &Expr, up: bool) -> Result<Expr> {
        let a = ket.args();
        let (j, m) = (&a[0], &a[1]);
        if let (Some(mn), Some(_)) = (m.as_number(), j.as_number()) {
            let _ = mn;
            let stop = if up {
                self.is_ge(m, j)
            } else {
                self.is_le(m, &self.neg_(j))
            };
            if stop == Some(true) {
                return Ok(self.zero());
            }
        }
        let one = self.one();
        let m2 = if up {
            self.add_(vec![m.clone(), one.clone()])
        } else {
            self.sub_(m, &one)
        };
        let root = self.sqrt(&self.sub_(
            &self.mul_(vec![j.clone(), self.add_(vec![j.clone(), one.clone()])]),
            &self.mul_(vec![m.clone(), m2.clone()]),
        ))?;
        let mut kargs = vec![j.clone(), m2];
        kargs.extend(a[2..].iter().cloned());
        let class = if is(ket, QRole::CoupledSpinState) {
            QRole::JzKetCoupled
        } else {
            QRole::JzKet
        };
        let k = self.q_role_new(class, kargs)?;
        Ok(self.mul_(vec![self.mul_(vec![hbar(self)?, root]), k]))
    }
    fn spin_represent_base(&self, e: &Expr, opts: &Opts) -> Result<Expr> {
        let j = super::opt_expr(opts, "j", self.rational(1, 2)?);
        let (size, mvals) = m_values(self, &j)?;
        let mut data = Vec::with_capacity(size * size);
        for p in 0..size {
            for q in 0..size {
                let me = self.spin_matrix_element(e, &j, &mvals[p], &j, &mvals[q])?;
                data.push(me);
            }
        }
        Ok(self.mat(&Matrix::new(size, size, data)))
    }
    fn spin_matrix_element(
        &self,
        e: &Expr,
        j: &Expr,
        m: &Expr,
        jp: &Expr,
        mp: &Expr,
    ) -> Result<Expr> {
        let a = [j, m, jp, mp].map(|x| QArg::Expr(x.clone()));
        match self.q_method(e, "matrix_element", &a, &Opts::new()) {
            Some(Ok(QArg::Expr(x))) => Ok(x),
            Some(Err(err)) => Err(err),
            _ => Err(Error::NotImplemented(
                "matrix_elements is not defined".into(),
            )),
        }
    }
    fn kd(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.func(Func::KroneckerDelta, &[a.clone(), b.clone()])
    }
    fn spin_element(&self, role: QRole, j: &Expr, m: &Expr, jp: &Expr, mp: &Expr) -> Result<Expr> {
        let one = self.one();
        let h = hbar(self)?;
        let (result, delta) = match role {
            QRole::JplusOp | QRole::JminusOp => {
                let up = role == QRole::JplusOp;
                let mp1 = if up {
                    self.add_(vec![mp.clone(), one.clone()])
                } else {
                    self.sub_(mp, &one)
                };
                let r = self.mul_(vec![
                    h,
                    self.sqrt(&self.sub_(
                        &self.mul_(vec![j.clone(), self.add_(vec![j.clone(), one.clone()])]),
                        &self.mul_(vec![mp.clone(), mp1.clone()]),
                    ))?,
                ]);
                (r, self.kd(m, &mp1)?)
            }
            QRole::JzOp => (self.mul_(vec![h, mp.clone()]), self.kd(m, mp)?),
            _ => (
                self.mul_(vec![
                    self.pow_(&h, &self.integer(2)),
                    j.clone(),
                    self.add_(vec![j.clone(), one.clone()]),
                ]),
                self.kd(m, mp)?,
            ),
        };
        let r = self.mul_(vec![result, delta]);
        Ok(self.mul_(vec![r, self.kd(j, jp)?]))
    }
    fn spin_apply_op(
        &self,
        e: &Expr,
        role: QRole,
        ket: &Expr,
        orig: Axis,
        opts: &Opts,
    ) -> Result<QArg> {
        let b = basis(role)
            .ok_or_else(|| Error::Attribute("'J2Op' object has no attribute 'basis'".into()))?;
        let state = self.q_rewrite(ket, axis_name(b), &Opts::new())?;
        let ret = if is(&state, QRole::State) {
            let m = self.q_label(&state)?[1].clone();
            self.mul_(vec![self.mul_(vec![hbar(self)?, m]), state.clone()])
        } else if matches!(state.node(), Node::Compound(Compound::Sum, _)) {
            match self.spin_apply_sum(e, &state, opts)? {
                QArg::Expr(x) => x,
                other => return Ok(other),
            }
        } else {
            self.qapply(&self.mul_(vec![e.clone(), state.clone()]), opts)?
        };
        if ret == self.mul_(vec![e.clone(), state]) {
            return Err(Error::NotImplemented(String::new()));
        }
        Ok(QArg::Expr(self.q_rewrite(
            &ret,
            axis_name(orig),
            &Opts::new(),
        )?))
    }
    fn spin_apply_sum(&self, e: &Expr, s: &Expr, opts: &Opts) -> Result<QArg> {
        let f = &s.args()[0];
        let prod = self.mul_(vec![e.clone(), f.clone()]);
        let new = self.qapply(&prod, opts)?;
        if new == prod {
            return Err(Error::NotImplemented(String::new()));
        }
        let mut a = vec![new];
        a.extend(s.args()[1..].iter().cloned());
        Ok(QArg::Expr(self.rebuild(s.node(), a)?))
    }
    fn spin_op_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let name_arg = || e.args()[0].clone();
        let arg0 = || args.first().and_then(QArg::expr).cloned();
        let i = self.one();
        let im = self.imaginary_unit();
        let h = || hbar(self);
        let comm = |coef: Vec<Expr>, r: QRole| -> Option<Result<QArg>> {
            ex((|| {
                let mut v = coef;
                v.push(h()?);
                v.push(self.spin_op(r, &name_arg())?);
                Ok(self.mul_(v))
            })())
        };
        let _ = i;
        match (role, name) {
            (QRole::JplusOp, "_eval_commutator_JminusOp") => {
                comm(vec![self.integer(2)], QRole::JzOp)
            }
            (QRole::JxOp, "_eval_commutator_JyOp") => comm(vec![im.clone()], QRole::JzOp),
            (QRole::JxOp, "_eval_commutator_JzOp") => comm(vec![self.neg_(&im)], QRole::JyOp),
            (QRole::JyOp, "_eval_commutator_JzOp") => comm(vec![im.clone()], QRole::JxOp),
            (QRole::JyOp, "_eval_commutator_JxOp") => comm(vec![self.neg_(&im)], QRole::J2Op),
            (QRole::JzOp, "_eval_commutator_JxOp") => comm(vec![im.clone()], QRole::JyOp),
            (QRole::JzOp, "_eval_commutator_JyOp") => comm(vec![self.neg_(&im)], QRole::JxOp),
            (QRole::JzOp, "_eval_commutator_JplusOp") => comm(vec![], QRole::JplusOp),
            (QRole::JzOp, "_eval_commutator_JminusOp") => {
                comm(vec![self.integer(-1)], QRole::JminusOp)
            }
            (
                QRole::J2Op,
                "_eval_commutator_JxOp"
                | "_eval_commutator_JyOp"
                | "_eval_commutator_JzOp"
                | "_eval_commutator_JplusOp"
                | "_eval_commutator_JminusOp",
            ) => ex(Ok(self.zero())),
            (QRole::JplusOp, "_apply_operator_JzKet" | "_apply_operator_JzKetCoupled") => {
                ex(self.ladder_apply(&arg0()?, true))
            }
            (QRole::JminusOp, "_apply_operator_JzKet" | "_apply_operator_JzKetCoupled") => {
                ex(self.ladder_apply(&arg0()?, false))
            }
            (
                QRole::JxOp | QRole::JyOp,
                "_apply_operator_JzKet" | "_apply_operator_JzKetCoupled",
            ) => ex((|| {
                let ket = arg0().unwrap();
                let jp = self.ladder_apply(&ket, true)?;
                let jm = self.ladder_apply(&ket, false)?;
                Ok(if role == QRole::JxOp {
                    self.div_(&self.add_(vec![jp, jm]), &self.integer(2))
                } else {
                    self.div_(
                        &self.sub_(&jp, &jm),
                        &self.mul_(vec![self.integer(2), im.clone()]),
                    )
                })
            })()),
            (
                QRole::J2Op,
                "_apply_operator_JxKet"
                | "_apply_operator_JyKet"
                | "_apply_operator_JzKet"
                | "_apply_operator_JxKetCoupled"
                | "_apply_operator_JyKetCoupled"
                | "_apply_operator_JzKetCoupled",
            ) => ex((|| {
                let ket = arg0().unwrap();
                let j = ket.args()[0].clone();
                Ok(self.mul_(vec![
                    self.pow_(&h()?, &self.integer(2)),
                    j.clone(),
                    self.add_(vec![j, self.one()]),
                    ket,
                ]))
            })()),
            (
                QRole::SpinOpBase,
                "_apply_operator_JxKet"
                | "_apply_operator_JyKet"
                | "_apply_operator_JzKet"
                | "_apply_operator_JxKetCoupled"
                | "_apply_operator_JyKetCoupled"
                | "_apply_operator_JzKetCoupled",
            ) => {
                let orig = Axis::from_name(&name["_apply_operator_".len()..][..2])?;
                let sr = crate::quantum::info(e).and_then(|i| spin_role(&i))?;
                Some(self.spin_apply_op(e, sr, &arg0()?, orig, opts))
            }
            (QRole::SpinOpBase, "_apply_operator_TensorProduct") => Some((|| {
                let sr = crate::quantum::info(e).and_then(|i| spin_role(&i));
                if !matches!(sr, Some(QRole::JxOp | QRole::JyOp | QRole::JzOp)) {
                    return Err(Error::NotImplemented(String::new()));
                }
                let tp = arg0().unwrap();
                let class = class_of_node(&tp);
                let ta = tp.args();
                let mut result = vec![];
                for n in 0..ta.len() {
                    let mut a = ta[..n].to_vec();
                    let applied = self.q_method(
                        e,
                        "_apply_operator",
                        &[QArg::Expr(ta[n].clone())],
                        &Opts::new(),
                    );
                    match applied {
                        Some(Ok(QArg::Expr(x))) => a.push(x),
                        Some(Err(err)) => return Err(err),
                        _ => return Err(Error::NotImplemented(String::new())),
                    }
                    a.extend(ta[n + 1..].iter().cloned());
                    result.push(self.q_new(&class, a)?);
                }
                Ok(QArg::Expr(self.expand(&self.add_(result))?))
            })()),
            (QRole::SpinOpBase, "_apply_operator_Sum") => {
                Some(self.spin_apply_sum(e, &arg0()?, opts))
            }
            (QRole::SpinOpBase, "_eval_hilbert_space") => None,
            (QRole::JplusOp | QRole::JminusOp | QRole::JzOp | QRole::J2Op, "matrix_element") => {
                let a: Vec<Expr> = args.iter().filter_map(QArg::sympified).collect();
                if a.len() != 4 {
                    return None;
                }
                ex(self.spin_element(role, &a[0], &a[1], &a[2], &a[3]))
            }
            (QRole::SpinOpBase, "_represent_default_basis") => {
                self.q_method(e, "_represent_JzOp", &[QArg::None], opts)
            }
            (QRole::JplusOp | QRole::JminusOp | QRole::JzOp | QRole::J2Op, "_represent_JzOp") => {
                ex(self.spin_represent_base(e, opts))
            }
            (QRole::JxOp | QRole::JyOp, "_represent_JzOp") => ex((|| {
                let jp =
                    self.spin_represent_base(&self.spin_op(QRole::JplusOp, &name_arg())?, opts)?;
                let jm =
                    self.spin_represent_base(&self.spin_op(QRole::JminusOp, &name_arg())?, opts)?;
                if role == QRole::JxOp {
                    let s = self.rep_add(&jp, &jm)?;
                    self.rep_mul(&s, &self.rational(1, 2)?)
                } else {
                    let s = self.rep_add(&jp, &self.rep_mul(&jm, &self.integer(-1))?)?;
                    let d = self.pow_(
                        &self.mul_(vec![self.integer(2), im.clone()]),
                        &self.integer(-1),
                    );
                    self.rep_mul(&s, &d)
                }
            })()),
            (QRole::JplusOp | QRole::JminusOp, "_eval_rewrite_as_xyz") => ex((|| {
                let n = arg0().unwrap_or_else(name_arg);
                let y = self.mul_(vec![im.clone(), self.spin_op(QRole::JyOp, &n)?]);
                let x = self.spin_op(QRole::JxOp, &n)?;
                Ok(if role == QRole::JplusOp {
                    self.add_(vec![x, y])
                } else {
                    self.sub_(&x, &y)
                })
            })()),
            (QRole::JxOp | QRole::JyOp, "_eval_rewrite_as_plusminus") => ex((|| {
                let n = arg0().unwrap_or_else(name_arg);
                let p = self.spin_op(QRole::JplusOp, &n)?;
                let m = self.spin_op(QRole::JminusOp, &n)?;
                Ok(if role == QRole::JxOp {
                    self.div_(&self.add_(vec![p, m]), &self.integer(2))
                } else {
                    self.div_(
                        &self.sub_(&p, &m),
                        &self.mul_(vec![self.integer(2), im.clone()]),
                    )
                })
            })()),
            (QRole::J2Op, "_eval_rewrite_as_xyz") => ex((|| {
                let n = arg0().unwrap_or_else(name_arg);
                let sq =
                    |r| -> Result<Expr> { Ok(self.pow_(&self.spin_op(r, &n)?, &self.integer(2))) };
                Ok(self.add_(vec![sq(QRole::JxOp)?, sq(QRole::JyOp)?, sq(QRole::JzOp)?]))
            })()),
            (QRole::J2Op, "_eval_rewrite_as_plusminus") => ex((|| {
                let n = arg0().unwrap_or_else(name_arg);
                let p = self.spin_op(QRole::JplusOp, &n)?;
                let m = self.spin_op(QRole::JminusOp, &n)?;
                let z2 = self.pow_(&self.spin_op(QRole::JzOp, &n)?, &self.integer(2));
                let pm = self.add_(vec![
                    self.mul_(vec![p.clone(), m.clone()]),
                    self.mul_(vec![m, p]),
                ]);
                Ok(self.add_(vec![z2, self.mul_(vec![self.rational(1, 2)?, pm])]))
            })()),
            _ => None,
        }
    }
    fn q_rewrite(&self, e: &Expr, name: &str, opts: &Opts) -> Result<Expr> {
        let own = crate::order::sympy_args(e);
        if own.is_empty() {
            return Ok(e.clone());
        }
        let args = own
            .iter()
            .map(|a| self.q_rewrite(a, name, opts))
            .collect::<Result<Vec<_>>>()?;
        let method = format!("_eval_rewrite_as_{name}");
        if is(e, QRole::TensorProduct) {
            // `TensorProduct._eval_rewrite`
            let tp = self.q_role_new(QRole::TensorProduct, args)?;
            return self.q_expand_hints(&tp, &["tensorproduct"]);
        }
        if crate::quantum::info(e).is_some() {
            let qa: Vec<QArg> = args.iter().cloned().map(QArg::Expr).collect();
            match self.q_method(e, &method, &qa, opts) {
                Some(Ok(QArg::Expr(x))) => return Ok(x),
                Some(Err(err)) if !is_not_implemented(&err) => return Err(err),
                Some(Err(err)) => return Err(err),
                _ => {}
            }
        }
        if args == own {
            return Ok(e.clone());
        }
        match e.node() {
            Node::Opaque(c, _) => self.q_new(c, args),
            _ => self.rebuild(e.node(), args),
        }
    }
}
