//! `QExpr`: constructing quantum objects (`_eval_args`, `default_args`),
//! their labels and Hilbert spaces, and method dispatch (a user's method
//! first, else the built-in one of the nearest class that defines it).
#[allow(unused_imports)]
use crate::prelude::*;

use super::registry::{Opts, QArg, QInfo, QRole, builtin, class_info, info, user_call};
use crate::error::Error;
use crate::opaque::OpaqueClass;
use crate::{Context, Expr, Result};

/// The class registered for a built-in role (the package must be loaded).
pub(crate) fn class_of(role: QRole) -> Result<OpaqueClass> {
    builtin(role).ok_or_else(|| {
        Error::NotImplemented(format!(
            "sympy.physics.quantum is not loaded ({})",
            role.name()
        ))
    })
}

/// The class name of `e` (`e.__class__.__name__`).
pub fn class_name(e: &Expr) -> String {
    match e.node() {
        crate::Node::Opaque(c, _) => c.name().to_string(),
        _ => crate::order::class_name(e).to_string(),
    }
}

fn not_implemented(msg: impl Into<String>) -> Error {
    Error::NotImplemented(msg.into())
}

pub(crate) fn is_not_implemented(e: &Error) -> bool {
    matches!(e, Error::NotImplemented(_) | Error::NotImplementedObject(_))
}

/// The single argument of a one-argument constructor.
fn one(args: &[Expr]) -> Result<&Expr> {
    match args {
        [a] => Ok(a),
        _ => Err(Error::Type(format!(
            "__new__() takes 2 positional arguments but {} were given",
            args.len() + 1
        ))),
    }
}

/// `_qsympify_sequence` of one returned item: strings to symbols,
/// sequences to tuples.
pub(crate) fn qsympify(a: QArg) -> Result<Expr> {
    let c = Context::global();
    match a {
        QArg::Expr(e) => Ok(e),
        QArg::Str(s) => Ok(c.symbol(&s)),
        QArg::Int(i) => Ok(c.integer(i)),
        QArg::Bool(b) => Ok(if b {
            c.special(crate::Special::True)
        } else {
            c.special(crate::Special::False)
        }),
        QArg::List(v) => {
            let items = v.into_iter().map(qsympify).collect::<Result<Vec<_>>>()?;
            c.tuple(&items)
        }
        _ => Err(Error::Type("expected expressions".into())),
    }
}

/// The expressions of a returned sequence (`_qsympify_sequence`).
pub(crate) fn exprs_of(r: QArg) -> Result<Vec<Expr>> {
    match r {
        QArg::List(v) => v.into_iter().map(qsympify).collect(),
        other => Ok(vec![qsympify(other)?]),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumQexprContext {
    /// `cls(*args)` of the built-in class of `role`.
    fn q_role_new(&self, role: QRole, args: Vec<Expr>) -> Result<Expr>;
    /// `cls(*args)`: the class's constructor, its arguments sympified as
    /// `_qsympify_sequence` does (strings to symbols, sequences to
    /// tuples).
    fn q_new(&self, class: &OpaqueClass, args: Vec<Expr>) -> Result<Expr>;
    /// `cls._eval_args(args)`.
    fn q_eval_args(&self, info: &QInfo, args: Vec<Expr>) -> Result<Vec<Expr>>;
    /// `cls.default_args()`, sympified.
    fn q_default_args(&self, info: &QInfo) -> Result<Vec<Expr>>;
    /// `cls.dual_class()`.
    fn q_dual_class(&self, info: &QInfo) -> Result<OpaqueClass>;
    /// `state.dual`: the dual class with the same arguments.
    fn q_dual(&self, e: &Expr) -> Result<Expr>;
    /// `e.label`.
    fn q_label(&self, e: &Expr) -> Result<Vec<Expr>>;
    /// `e.hilbert_space` (`cls._eval_hilbert_space(args)`).
    fn q_hilbert_space(&self, e: &Expr) -> Result<Expr>;
    /// `getattr(e, name)(*args, **opts)`: a user's method, else the
    /// built-in one of the nearest class defining it. `None` when no class
    /// defines it.
    fn q_method(&self, e: &Expr, name: &str, args: &[QArg], opts: &Opts) -> Option<Result<QArg>>;
    /// The built-in method `name` of the nearest class of `e` defining it
    /// (what a user's `super()` call reaches).
    fn q_native_method(
        &self,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
    /// `dispatch_method(self, basename, arg, **options)`.
    fn q_dispatch(&self, e: &Expr, base: &str, arg: &QArg, opts: &Opts) -> Result<QArg>;
}

impl QuantumQexprContext for crate::Context {
    fn q_role_new(&self, role: QRole, args: Vec<Expr>) -> Result<Expr> {
        self.q_new(&class_of(role)?, args)
    }
    fn q_new(&self, class: &OpaqueClass, args: Vec<Expr>) -> Result<Expr> {
        let Some(info) = class_info(class) else {
            return self.opaque(class, &args);
        };
        if let Some(r) = self.q_special_new(&info, &args)? {
            return Ok(r);
        }
        let mut args = self.q_eval_args(&info, args)?;
        if args.is_empty() {
            let d = self.q_default_args(&info)?;
            args = self.q_eval_args(&info, d)?;
        }
        self.q_raw(class, args)
    }
    fn q_eval_args(&self, info: &QInfo, args: Vec<Expr>) -> Result<Vec<Expr>> {
        let recv = QArg::Class(info.class.clone());
        let list = QArg::List(args.iter().cloned().map(QArg::Expr).collect());
        if let Some(r) = user_call(info, &recv, "_eval_args", &[list], &Opts::new()) {
            return exprs_of(r?);
        }
        if info.is(QRole::SHOOp) {
            self.sho_check_args(&args)?;
        }
        Ok(args)
    }
    fn q_default_args(&self, info: &QInfo) -> Result<Vec<Expr>> {
        let recv = QArg::Class(info.class.clone());
        if let Some(r) = user_call(info, &recv, "default_args", &[], &Opts::new()) {
            return exprs_of(r?);
        }
        for r in &info.roles {
            if let Some(names) = super::cartesian::default_labels(*r) {
                return Ok(names.iter().map(|n| self.symbol(n)).collect());
            }
            let names: &[&str] = match r {
                QRole::SigmaOpBase => return Ok(vec![self.boolean(false)]),
                QRole::BosonOp => return Ok(vec![self.symbol("a"), self.boolean(true)]),
                QRole::FermionOp => return Ok(vec![self.symbol("c"), self.boolean(true)]),
                QRole::Operator => &["O"],
                QRole::KetBase => &["psi"],
                QRole::TimeDepState => &["psi", "t"],
                QRole::IdentityOperator => return Ok(vec![self.special(crate::Special::Infinity)]),
                QRole::BraBase => {
                    let dual = self.q_dual_class(info)?;
                    let di = class_info(&dual).ok_or_else(|| not_implemented("dual_class"))?;
                    return self.q_default_args(&di);
                }
                _ => continue,
            };
            return Ok(names.iter().map(|n| self.symbol(n)).collect());
        }
        Err(not_implemented("No default arguments for this class!"))
    }
    fn q_dual_class(&self, info: &QInfo) -> Result<OpaqueClass> {
        let recv = QArg::Class(info.class.clone());
        if let Some(r) = user_call(info, &recv, "dual_class", &[], &Opts::new()) {
            return match r? {
                QArg::Class(c) => Ok(c),
                _ => Err(Error::Type("dual_class must return a class".into())),
            };
        }
        for r in &info.roles {
            if let Some(d) = super::spin::states::spin_dual(*r) {
                return class_of(d);
            }
            if let Some(d) = super::cartesian::cartesian_dual(*r) {
                return class_of(d);
            }
            let d = match r {
                QRole::BosonFockKet => QRole::BosonFockBra,
                QRole::BosonFockBra => QRole::BosonFockKet,
                QRole::SHOKet => QRole::SHOBra,
                QRole::SHOBra => QRole::SHOKet,
                QRole::PIABKet => QRole::PIABBra,
                QRole::PIABBra => QRole::PIABKet,
                QRole::BosonCoherentKet => QRole::BosonCoherentBra,
                QRole::BosonCoherentBra => QRole::BosonCoherentKet,
                QRole::SigmaZKet => QRole::SigmaZBra,
                QRole::SigmaZBra => QRole::SigmaZKet,
                QRole::Qubit => QRole::QubitBra,
                QRole::QubitBra => QRole::Qubit,
                QRole::IntQubit => QRole::IntQubitBra,
                QRole::IntQubitBra => QRole::IntQubit,
                QRole::FermionFockKet => QRole::FermionFockBra,
                QRole::FermionFockBra => QRole::FermionFockKet,
                QRole::Ket => QRole::Bra,
                QRole::Bra => QRole::Ket,
                QRole::TimeDepKet => QRole::TimeDepBra,
                QRole::TimeDepBra => QRole::TimeDepKet,
                QRole::OrthogonalKet => QRole::OrthogonalBra,
                QRole::OrthogonalBra => QRole::OrthogonalKet,
                QRole::KetBase => QRole::BraBase,
                QRole::BraBase => QRole::KetBase,
                QRole::StateBase => {
                    return Err(not_implemented(
                        "dual_class must be implemented in a subclass",
                    ));
                }
                _ => continue,
            };
            return class_of(d);
        }
        Err(not_implemented(
            "dual_class must be implemented in a subclass",
        ))
    }
    fn q_dual(&self, e: &Expr) -> Result<Expr> {
        let i = info(e).ok_or_else(|| Error::Type("not a quantum state".into()))?;
        let c = self.q_dual_class(&i)?;
        self.q_raw(&c, e.args().to_vec())
    }
    fn q_label(&self, e: &Expr) -> Result<Vec<Expr>> {
        let Some(i) = info(e) else {
            return Ok(e.args().to_vec());
        };
        if i.is(QRole::TimeDepState) {
            let a = e.args();
            return Ok(a[..a.len().saturating_sub(1)].to_vec());
        }
        if e.args().is_empty() {
            let d = self.q_default_args(&i)?;
            return self.q_eval_args(&i, d);
        }
        Ok(e.args().to_vec())
    }
    fn q_hilbert_space(&self, e: &Expr) -> Result<Expr> {
        let i = info(e).ok_or_else(|| Error::Attribute("hilbert_space".into()))?;
        let recv = QArg::Class(i.class.clone());
        let list = QArg::List(e.args().iter().cloned().map(QArg::Expr).collect());
        if let Some(r) = user_call(&i, &recv, "_eval_hilbert_space", &[list], &Opts::new()) {
            return r?
                .expr()
                .cloned()
                .ok_or_else(|| Error::Type("_eval_hilbert_space".into()));
        }
        if i.is(QRole::OuterProduct) {
            return self.q_hilbert_space(&e.args()[0]);
        }
        if i.is(QRole::QubitState) {
            return self.qubit_hilbert_space(e);
        }
        if i.is(QRole::BosonFockKet) || i.is(QRole::BosonFockBra) {
            return self.q_role_new(QRole::FockSpace, vec![]);
        }
        if i.is(QRole::SigmaZKet) {
            return self.q_role_new(QRole::ComplexSpace, vec![self.integer(2)]);
        }
        if let Some(r) = self.gate_hilbert_space(&i, e) {
            return r;
        }
        if i.roles
            .iter()
            .any(|r| super::cartesian::is_cartesian_op(*r) || super::piab::is_piab(*r))
        {
            return self.real_line_space();
        }
        if i.is(QRole::SpinOpBase)
            || i.is(QRole::Rotation)
            || i.roles.iter().any(|r| super::sho1d::is_sho(*r))
        {
            let oo = self.special(crate::Special::Infinity);
            return self.q_role_new(QRole::ComplexSpace, vec![oo]);
        }
        if i.is(QRole::CoupledSpinState) {
            return self.coupled_hilbert_space(e);
        }
        if i.is(QRole::SpinState) {
            let j = e.args()[0].clone();
            let d = self.add_(vec![self.mul_(vec![self.integer(2), j]), self.one()]);
            return self.q_role_new(QRole::ComplexSpace, vec![d]);
        }
        self.q_raw_role(QRole::HilbertSpace, vec![])
    }
    fn q_method(&self, e: &Expr, name: &str, args: &[QArg], opts: &Opts) -> Option<Result<QArg>> {
        let i = info(e)?;
        let recv = QArg::Expr(e.clone());
        if let Some(r) = user_call(&i, &recv, name, args, opts) {
            return Some(r);
        }
        for r in &i.roles {
            if let Some(v) = self.q_native(*r, e, name, args, opts) {
                return Some(v);
            }
        }
        None
    }
    fn q_native_method(
        &self,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let i = info(e)?;
        for r in &i.roles {
            if let Some(v) = self.q_native(*r, e, name, args, opts) {
                return Some(v);
            }
        }
        None
    }
    fn q_dispatch(&self, e: &Expr, base: &str, arg: &QArg, opts: &Opts) -> Result<QArg> {
        let arg_class = match arg {
            QArg::Expr(x) => class_name(x),
            QArg::Class(c) => c.name().to_string(),
            _ => "object".into(),
        };
        let method = format!("{base}_{arg_class}");
        if let Some(r) = self.q_method(e, &method, std::slice::from_ref(arg), opts) {
            let r = r?;
            if !matches!(r, QArg::None) {
                return Ok(r);
            }
        }
        let shown = match arg {
            QArg::Expr(x) => crate::display::to_str(x),
            QArg::Class(c) => format!("<class '{}'>", c.name()),
            _ => "?".into(),
        };
        Err(not_implemented(format!(
            "{}.{} cannot handle: {}",
            class_name(e),
            base,
            shown
        )))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumQexprContextInternal {
    /// `Expr.__new__(cls, *args)` (`_new_rawargs`): the node as given.
    fn q_raw(&self, class: &OpaqueClass, args: Vec<Expr>) -> Result<Expr>;
    /// The built-in class of `role` with exactly these arguments.
    fn q_raw_role(&self, role: QRole, args: Vec<Expr>) -> Result<Expr>;
    /// The classes with a `__new__` of their own.
    fn q_special_new(&self, info: &QInfo, args: &[Expr]) -> Result<Option<Expr>>;
    /// The built-in method `name` of the class `role` itself, if it
    /// defines one.
    fn q_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
    /// `OrthogonalKet._eval_innerproduct(bra)`.
    fn orthogonal_innerproduct(&self, ket: &Expr, bra: &Expr) -> Result<QArg>;
}

impl QuantumQexprContextInternal for crate::Context {
    fn q_raw(&self, class: &OpaqueClass, args: Vec<Expr>) -> Result<Expr> {
        self.opaque(class, &args)
    }
    fn q_raw_role(&self, role: QRole, args: Vec<Expr>) -> Result<Expr> {
        self.q_raw(&class_of(role)?, args)
    }
    fn q_special_new(&self, info: &QInfo, args: &[Expr]) -> Result<Option<Expr>> {
        let class = &info.class;
        if info.is(QRole::QubitState) && !info.defines("_eval_args") {
            let a: Vec<QArg> = args.iter().cloned().map(QArg::Expr).collect();
            return self.qubit_new(class, &a, &Opts::new()).map(Some);
        }
        if info.is(QRole::Gate) {
            return self.gate_new(info, args);
        }
        if info.is(QRole::SigmaZKet) || info.is(QRole::SigmaZBra) {
            return self.sigma_z_state_new(class, args).map(Some);
        }
        if info.is(QRole::Density) && !info.defines("_eval_args") {
            self.density_args(args)?;
            return self.q_raw(class, args.to_vec()).map(Some);
        }
        if info.is(QRole::CoupledSpinState) {
            let a: Vec<QArg> = args.iter().cloned().map(QArg::Expr).collect();
            return self.coupled_spin_state_new(class, &a).map(Some);
        }
        if info.is(QRole::SpinState) {
            return self.spin_state_new(class, args).map(Some);
        }
        if info.is(QRole::Rotation) {
            self.rotation_args(args)?;
            return self.q_raw(class, args.to_vec()).map(Some);
        }
        let r = match info.role() {
            QRole::HilbertSpace | QRole::FockSpace => self.q_raw(class, vec![])?,
            QRole::ComplexSpace => self.complex_space(class, one(args)?)?,
            QRole::L2 => self.l2_space(class, one(args)?)?,
            QRole::TensorProductHilbertSpace => self.tensor_product_space(class, args)?,
            QRole::DirectSumHilbertSpace => self.direct_sum_space(class, args)?,
            QRole::TensorPowerHilbertSpace => self.tensor_power_space(class, args)?,
            QRole::OuterProduct => self.outer_product(class, args)?,
            QRole::InnerProduct => self.inner_product(class, args)?,
            QRole::Commutator => self.commutator(class, args, false)?,
            QRole::AntiCommutator => self.commutator(class, args, true)?,
            QRole::TensorProduct => self.tensor_product_new(class, args.to_vec())?,
            QRole::FermionOp => self.fermion_op_new(class, args)?,
            QRole::BosonOp => self.boson_op_new(class, args)?,
            QRole::Tr => self.tr_new(class, args)?,
            // `Function.__new__`: no evaluation.
            QRole::Wavefunction => self.q_raw(class, args.to_vec())?,
            QRole::FermionFockKet | QRole::FermionFockBra => self.fermion_fock_new(class, args)?,
            QRole::WignerD => {
                if args.len() != 6 {
                    return Err(Error::InvalidArgument(format!(
                        "6 parameters expected, got {}",
                        crate::display::to_str(&self.tuple(args)?)
                    )));
                }
                self.q_raw(class, args.to_vec())?
            }
            _ => return Ok(None),
        };
        Ok(Some(r))
    }
    fn q_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        if let Some(r) = self.fermion_native(role, e, name, args, opts) {
            return Some(r);
        }
        if let Some(r) = self.boson_native(role, e, name, args, opts) {
            return Some(r);
        }
        if let Some(r) = self.pauli_native(role, e, name, args, opts) {
            return Some(r);
        }
        if let Some(r) = self.density_native(role, e, name, args, opts) {
            return Some(r);
        }
        if let Some(r) = self.qubit_native(role, e, name, args, opts) {
            return Some(r);
        }
        if let Some(r) = self.qft_native(role, e, name, args, opts) {
            return Some(r);
        }
        if let Some(r) = self.gate_native(role, e, name, args, opts) {
            return Some(r);
        }
        if let Some(r) = self.spin_native(role, e, name, args, opts) {
            return Some(r);
        }
        if let Some(r) = self.represent_native(role, e, name, opts) {
            return Some(r);
        }
        if let Some(r) = self.trace_native(role, e, name, args, opts) {
            return Some(r);
        }
        if let Some(r) = self.cartesian_native(role, e, name, args, opts) {
            return Some(r);
        }
        if let Some(r) = self.sho_native(role, e, name, args, opts) {
            return Some(r);
        }
        if let Some(r) = self.piab_native(role, e, name, args, opts) {
            return Some(r);
        }
        if let Some(r) = self.wavefunction_native(role, e, name) {
            return Some(r);
        }
        let arg = |i: usize| args.get(i).cloned().unwrap_or(QArg::None);
        let wrap = |r: Result<Expr>| Some(r.map(QArg::Expr));
        match (role, name) {
            (QRole::Operator, "_eval_commutator" | "_eval_anticommutator" | "_apply_operator") => {
                Some(self.q_dispatch(e, name, &arg(0), opts))
            }
            (QRole::Operator, "_apply_from_right_to") => Some(Ok(QArg::None)),
            (QRole::Tr, "permute") => {
                let pos = match arg(0) {
                    QArg::Int(i) => i,
                    QArg::Expr(x) => x.as_number().and_then(|n| n.as_integer()?.to_i64())?,
                    _ => return None,
                };
                wrap(self.tr_permute(e, pos))
            }
            (QRole::IdentityOperator, "_eval_commutator") => wrap(Ok(self.zero())),
            (QRole::IdentityOperator, "_eval_anticommutator") => {
                let o = arg(0).expr()?.clone();
                wrap(Ok(self.mul_(vec![self.integer(2), o])))
            }
            (QRole::IdentityOperator, "_apply_operator" | "_apply_from_right_to") => {
                Some(Ok(arg(0)))
            }
            (QRole::StateBase, "_apply_operator") => Some(Ok(QArg::None)),
            (QRole::StateBase, "_enumerate_state") => {
                Some(Err(not_implemented("Cannot enumerate this state!")))
            }
            // `BraBase._enumerate_state`: the duals of the dual's.
            (QRole::BraBase, "_enumerate_state") => Some((|| {
                let d = self.q_dual(e)?;
                match self.q_method(&d, name, args, opts) {
                    Some(r) => match r? {
                        QArg::List(v) => Ok(QArg::List(
                            v.into_iter()
                                .map(|x| match x {
                                    QArg::Expr(k) => self.q_dual(&k).map(QArg::Expr),
                                    other => Ok(other),
                                })
                                .collect::<Result<Vec<_>>>()?,
                        )),
                        other => Ok(other),
                    },
                    None => Err(not_implemented("Cannot enumerate this state!")),
                }
            })()),
            (QRole::KetBase, "_eval_innerproduct" | "_apply_from_right_to") => {
                Some(self.q_dispatch(e, name, &arg(0), opts))
            }
            (QRole::OrthogonalKet, "_eval_innerproduct") => {
                let bra = arg(0).expr()?.clone();
                Some(self.orthogonal_innerproduct(e, &bra))
            }
            (QRole::DifferentialOperator, "_apply_operator_Wavefunction") => {
                let f = arg(0).expr()?.clone();
                wrap(self.differential_apply_wavefunction(e, &f))
            }
            _ => None,
        }
    }
    fn orthogonal_innerproduct(&self, ket: &Expr, bra: &Expr) -> Result<QArg> {
        if ket.args().len() != bra.args().len() {
            return Err(Error::InvalidArgument(
                "Cannot multiply a ket that has a different number of labels.".into(),
            ));
        }
        for (a, b) in ket.args().iter().zip(bra.args()) {
            let diff = self.expand(&self.sub_(a, b))?;
            match crate::assume::ask(&diff, crate::assume::Fact::Zero) {
                Some(false) => return Ok(QArg::Expr(self.zero())),
                None => return Ok(QArg::None),
                Some(true) => {}
            }
        }
        Ok(QArg::Expr(self.one()))
    }
}
