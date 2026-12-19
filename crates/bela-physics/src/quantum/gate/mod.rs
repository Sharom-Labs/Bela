//! Gates acting on qubits (`gate.py`): the gate classes, their
//! construction, targets and controls, application to qubits,
//! commutation relations and printing names.
//!
//! - [`matrices`]: the target matrices and the representation in the
//!   computational basis.
//! - [`simp`]: `gate_sort` and `gate_simp`.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod circuitutils;
pub mod grover;
pub mod identitysearch;
pub mod matrices;
pub mod print;
pub mod qasm;
pub mod qft;
pub mod shor;
pub mod simp;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use super::qubit::int_of;
use super::registry::{Opts, QArg, QInfo, QRole, info, is, user_attr};
use super::{QErrorKind, q_error};
use crate::display::to_str;
use crate::error::Error;
use crate::{Compound, Expr, Node, Result};

/// `gate._normalized`: whether the Hadamard gate has its `1/sqrt(2)`.
static NORMALIZED: AtomicBool = AtomicBool::new(true);

/// Primitive runtime truth of the live normalization variable. This hook
/// supplies metadata/protocol truth only, never a frontend matrix algorithm.
pub type NormalizationSource = Arc<dyn Fn() -> Result<bool> + Send + Sync>;

static NORMALIZATION_SOURCE: RwLock<Option<NormalizationSource>> = RwLock::new(None);

/// Install the authority for the live normalization variable.
pub fn set_normalization_source(source: NormalizationSource) {
    let old = NORMALIZATION_SOURCE.write().unwrap().replace(source);
    drop(old);
}

/// Legacy typed boolean setter; a direct setting replaces an installed source.
pub fn set_normalized(normalize: bool) {
    NORMALIZED.store(normalize, Ordering::Relaxed);
    let old = NORMALIZATION_SOURCE.write().unwrap().take();
    drop(old);
}

/// Read normalization at use time, without holding a lock across runtime truth.
pub fn normalization_enabled() -> Result<bool> {
    let source = NORMALIZATION_SOURCE.read().unwrap().clone();
    match source {
        Some(source) => source(),
        None => Ok(NORMALIZED.load(Ordering::Relaxed)),
    }
}

/// The built-in gate names (`gate_name`, `gate_name_latex`) of a class.
fn builtin_names(r: QRole) -> Option<(&'static str, &'static str)> {
    Some(match r {
        QRole::Gate => ("G", "G"),
        QRole::CGate => ("C", "C"),
        QRole::UGate => ("U", "U"),
        QRole::IdentityGate => ("1", "1"),
        QRole::HadamardGate => ("H", "H"),
        QRole::XGate => ("X", "X"),
        QRole::YGate => ("Y", "Y"),
        QRole::ZGate => ("Z", "Z"),
        QRole::PhaseGate => ("S", "S"),
        QRole::TGate => ("T", "T"),
        QRole::CNotGate => ("CNOT", "\\text{CNOT}"),
        QRole::SwapGate => ("SWAP", "\\text{SWAP}"),
        QRole::RkGate => ("Rk", "R"),
        QRole::QFT => ("QFT", "QFT"),
        QRole::IQFT => ("IQFT", "{QFT^{-1}}"),
        QRole::OracleGate => ("V", "V"),
        QRole::WGate => ("W", "W"),
        _ => return None,
    })
}

/// `gate.gate_name` (`latex` false) or `gate.gate_name_latex`.
pub(crate) fn gate_name(i: &QInfo, latex: bool) -> String {
    let attr = if latex {
        "gate_name_latex"
    } else {
        "gate_name"
    };
    if let Some(Ok(QArg::Str(s))) = user_attr(i, &QArg::Class(i.class.clone()), attr) {
        return s;
    }
    for r in &i.roles {
        if let Some((s, l)) = builtin_names(*r) {
            return if latex { l } else { s }.to_string();
        }
    }
    "G".into()
}

/// `_max(*args)`: the greatest by `default_sort_key`, the first of equals.
pub(crate) fn sort_max(items: &[Expr]) -> Result<Expr> {
    let mut best: Option<(crate::order::Key, &Expr)> = None;
    for x in items {
        let k = crate::order::sort_key(x);
        match &best {
            Some((bk, _)) if k <= *bk => {}
            _ => best = Some((k, x)),
        }
    }
    best.map(|(_, x)| x.clone())
        .ok_or_else(|| Error::InvalidArgument("max() arg is an empty sequence".into()))
}

/// The items of a sequence expression (a `Tuple`), or the expression.
fn seq(e: &Expr) -> Vec<Expr> {
    match e.node() {
        Node::Compound(Compound::Tuple, a) => a.to_vec(),
        _ => vec![e.clone()],
    }
}

fn int_arg(e: &Expr, what: &str) -> Result<i64> {
    int_of(e).ok_or_else(|| Error::Type(format!("{what}: expected an integer, got {}", to_str(e))))
}

/// `_validate_targets_controls(tandc)`.
fn validate_targets_controls(tandc: &[Expr]) -> Result<()> {
    for bit in tandc {
        let ok = matches!(bit.node(), Node::Symbol(_))
            || bit.as_number().is_some_and(|n| n.as_integer().is_some());
        if !ok {
            return Err(Error::Type(format!(
                "Integer expected, got: {}",
                to_str(bit)
            )));
        }
    }
    for (k, a) in tandc.iter().enumerate() {
        if tandc[..k].contains(a) {
            return Err(q_error(
                QErrorKind::QuantumError,
                "Target/control qubits in a gate cannot be duplicated",
            ));
        }
    }
    Ok(())
}

/// Whether `e` is a gate.
pub(crate) fn is_gate(e: &Expr) -> bool {
    is(e, QRole::Gate)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumGateContext {
    /// `gate.targets`.
    fn gate_targets(&self, e: &Expr) -> Result<Vec<Expr>>;
    /// `gate.controls`.
    fn gate_controls(&self, e: &Expr) -> Result<Vec<Expr>>;
    /// `gate.gate` of a controlled gate.
    fn gate_gate(&self, e: &Expr) -> Result<Expr>;
    /// `gate.min_qubits`.
    fn gate_min_qubits(&self, e: &Expr) -> Result<Expr>;
    /// `gate.nqubits`.
    fn gate_nqubits(&self, e: &Expr) -> Result<Expr>;
}

impl QuantumGateContext for crate::Context {
    fn gate_targets(&self, e: &Expr) -> Result<Vec<Expr>> {
        self.prop_exprs(e, "targets")
    }
    fn gate_controls(&self, e: &Expr) -> Result<Vec<Expr>> {
        self.prop_exprs(e, "controls")
    }
    fn gate_gate(&self, e: &Expr) -> Result<Expr> {
        self.prop_expr(e, "gate")
    }
    fn gate_min_qubits(&self, e: &Expr) -> Result<Expr> {
        self.prop_expr(e, "min_qubits")
    }
    fn gate_nqubits(&self, e: &Expr) -> Result<Expr> {
        self.prop_expr(e, "nqubits")
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumGateContextInternal {
    /// `cls(*args)` of a gate class.
    fn gate_new(&self, info: &QInfo, args: &[Expr]) -> Result<Option<Expr>>;
    /// `cls._eval_args(args)` of a gate class.
    fn gate_eval_args(&self, info: &QInfo, args: &[Expr]) -> Result<Vec<Expr>>;
    /// `Gate._eval_args(args)`: the targets, validated.
    fn gate_targets_args(&self, args: &[Expr]) -> Result<Vec<Expr>>;
    /// A property of a gate, a user's own first.
    fn gate_prop(&self, e: &Expr, name: &str) -> Result<QArg>;
    fn prop_exprs(&self, e: &Expr, name: &str) -> Result<Vec<Expr>>;
    fn prop_expr(&self, e: &Expr, name: &str) -> Result<Expr>;
    /// `gate.get_target_matrix(format)`.
    fn gate_target_matrix(&self, e: &Expr, format: &QArg) -> Result<Expr>;
    /// `isinstance(gate, CGate)` and its controls are all
    /// `control_value` on `qubit`.
    fn gate_eval_controls(&self, e: &Expr, qubit: &Expr) -> Result<bool>;
    /// `qubits.__class__(*qubits.args)`.
    fn qubit_copy(&self, q: &Expr) -> Result<Expr>;
    /// The `nqubits < min_qubits` check of applying a gate.
    fn gate_check_qubits(&self, e: &Expr, q: &Expr) -> Result<()>;
    /// `Gate._apply_operator_Qubit(qubits)`.
    fn gate_apply_qubit(&self, e: &Expr, q: &Expr) -> Result<Expr>;
    /// `targets[0]` of a gate.
    fn target0(&self, e: &Expr) -> Result<Expr>;
    /// The gate of `role` on the first target of `e`.
    fn gate_on(&self, role: QRole, e: &Expr) -> Result<Expr>;
    /// `I*sqrt(2)`-style coefficients times a gate.
    fn coef_gate(&self, coef: Vec<Expr>, g: Expr) -> Expr;
    fn cnot_commutator(&self, mine: &Expr, theirs: &Expr, other: &Expr) -> Result<Expr>;
    /// `CGate.decompose()`.
    fn cgate_decompose(&self, e: &Expr) -> Result<QArg>;
    /// `CGate._eval_inverse()`: itself when its gate is Hermitian.
    fn cgate_inverse(&self, e: &Expr) -> Result<Option<Expr>>;
    /// `CGate._eval_power(exp)`.
    fn cgate_power(&self, e: &Expr, exp: &Expr) -> Option<Expr>;
    /// The built-in methods of the gate classes.
    fn gate_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
    /// `self._represent_ZGate(None, **options)` (`_represent_default_basis`
    /// of qubits and gates).
    fn represent_zgate_of(&self, e: &Expr, opts: &Opts) -> Result<QArg>;
    /// The Hilbert space of a gate (`_eval_hilbert_space(args)`), `None`
    /// for a class that isn't one.
    fn gate_hilbert_space(&self, i: &QInfo, e: &Expr) -> Option<Result<Expr>>;
}

impl QuantumGateContextInternal for crate::Context {
    fn gate_new(&self, info: &QInfo, args: &[Expr]) -> Result<Option<Expr>> {
        if info.defines("_eval_args") {
            return Ok(None);
        }
        if info.is(QRole::RkGate) && !info.defines("__new__") {
            return self.rk_gate_new(info, args).map(Some);
        }
        let mut a = self.gate_eval_args(info, args)?;
        if a.is_empty() {
            let d = self.q_default_args(info)?;
            a = self.gate_eval_args(info, &d)?;
        }
        self.q_raw(&info.class, a).map(Some)
    }
    fn gate_eval_args(&self, info: &QInfo, args: &[Expr]) -> Result<Vec<Expr>> {
        for r in &info.roles {
            match r {
                QRole::Fourier => {
                    self.fourier_args(args)?;
                    return self.gate_targets_args(args);
                }
                QRole::OracleGate | QRole::WGate => return self.grover_gate_args(*r, args),
                QRole::CNotGate | QRole::Gate => return self.gate_targets_args(args),
                QRole::CGate => {
                    let (Some(controls), Some(gate)) = (args.first(), args.get(1)) else {
                        return Err(Error::Index("tuple index out of range".into()));
                    };
                    let controls = seq(controls);
                    let mut all = controls.clone();
                    all.extend(self.gate_targets(gate)?);
                    validate_targets_controls(&all)?;
                    return Ok(vec![self.tuple(&controls)?, gate.clone()]);
                }
                QRole::UGate => {
                    let (Some(targets), Some(mat)) = (args.first(), args.get(1)) else {
                        return Err(Error::Index("tuple index out of range".into()));
                    };
                    let targets = self.gate_targets_args(&seq(targets))?;
                    validate_targets_controls(&targets)?;
                    let Some(m) = super::represent::as_matrix(mat) else {
                        return Err(Error::Type(format!(
                            "Matrix expected, got: {}",
                            to_str(mat)
                        )));
                    };
                    let dim = 1usize << targets.len();
                    let targets = self.tuple(&targets)?;
                    if m.rows != dim || m.cols != dim {
                        return Err(Error::Index(format!(
                            "Number of targets must match the matrix size: {} {}",
                            to_str(&targets),
                            to_str(mat)
                        )));
                    }
                    return Ok(vec![targets, mat.clone()]);
                }
                _ => {}
            }
        }
        Ok(args.to_vec())
    }
    fn gate_targets_args(&self, args: &[Expr]) -> Result<Vec<Expr>> {
        validate_targets_controls(args)?;
        Ok(args.to_vec())
    }
    fn gate_prop(&self, e: &Expr, name: &str) -> Result<QArg> {
        let i = info(e).ok_or_else(|| Error::Attribute(name.into()))?;
        if let Some(r) = user_attr(&i, &QArg::Expr(e.clone()), name) {
            return r;
        }
        match self.q_native_method(e, name, &[], &Opts::new()) {
            Some(r) => r,
            None => Err(Error::Attribute(format!(
                "'{}' object has no attribute '{name}'",
                i.name()
            ))),
        }
    }
    fn prop_exprs(&self, e: &Expr, name: &str) -> Result<Vec<Expr>> {
        match self.gate_prop(e, name)? {
            QArg::List(v) | QArg::Set(v) => v
                .into_iter()
                .map(|x| {
                    x.sympified()
                        .ok_or_else(|| Error::Type(format!("{name}: not an expression")))
                })
                .collect(),
            QArg::Expr(x) => Ok(seq(&x)),
            QArg::Int(n) => Ok(vec![self.integer(n)]),
            _ => Err(Error::Type(format!("{name}: not a sequence"))),
        }
    }
    fn prop_expr(&self, e: &Expr, name: &str) -> Result<Expr> {
        self.gate_prop(e, name)?
            .sympified()
            .ok_or_else(|| Error::Type(format!("{name}: not an expression")))
    }
    fn gate_target_matrix(&self, e: &Expr, format: &QArg) -> Result<Expr> {
        let o: Opts = vec![("format".into(), format.clone())];
        match self.q_method(e, "get_target_matrix", &[], &o) {
            Some(r) => r?
                .expr()
                .cloned()
                .ok_or_else(|| Error::Type("get_target_matrix must return a matrix".into())),
            None => Err(Error::Attribute("get_target_matrix".into())),
        }
    }
    fn gate_eval_controls(&self, e: &Expr, qubit: &Expr) -> Result<bool> {
        for c in self.gate_controls(e)? {
            if self.qubit_getitem(qubit, &c)? != self.one() {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn qubit_copy(&self, q: &Expr) -> Result<Expr> {
        let Some(i) = info(q) else {
            return Ok(q.clone());
        };
        if i.defines("__new__") || i.defines("_eval_args") {
            return self.q_construct(&i.class, q.args().to_vec());
        }
        Ok(q.clone())
    }
    fn gate_check_qubits(&self, e: &Expr, q: &Expr) -> Result<()> {
        let min = self.gate_min_qubits(e)?;
        let n = self.integer(self.q_label(q)?.len() as i64);
        let less = self
            .is_lt(&n, &min)
            .ok_or_else(|| Error::Type("cannot determine truth value of Relational".into()))?;
        if less {
            return Err(q_error(
                QErrorKind::QuantumError,
                format!(
                    "Gate needs a minimum of {} qubits to act on, got: {}",
                    to_str(&min),
                    to_str(&n)
                ),
            ));
        }
        Ok(())
    }
    fn gate_apply_qubit(&self, e: &Expr, q: &Expr) -> Result<Expr> {
        self.gate_check_qubits(e, q)?;
        if is(e, QRole::CGate) && !self.gate_eval_controls(e, q)? {
            return Ok(q.clone());
        }
        let targets = self.gate_targets(e)?;
        let m = self.gate_target_matrix(e, &QArg::Str("sympy".into()))?;
        let m = super::represent::as_matrix(&m)
            .ok_or_else(|| Error::Type("Expected a matrix".into()))?;
        let mut column_index: i64 = 0;
        let mut n: i64 = 1;
        for t in &targets {
            let v = self.qubit_getitem(q, t)?;
            column_index += n * int_arg(&v, "qubit")?;
            n <<= 1;
        }
        let col = column_index as usize;
        if col >= m.cols {
            return Err(Error::Index("Index out of range".into()));
        }
        let mut result = self.zero();
        for index in 0..m.rows {
            let mut new = self.qubit_copy(q)?;
            for (bit, t) in targets.iter().enumerate() {
                let want = self.integer(((index >> bit) & 1) as i64);
                if self.qubit_getitem(&new, t)? != want {
                    new = self.qubit_flip(&new, std::slice::from_ref(t))?;
                }
            }
            let term = self.mul_(vec![m.get(index, col).clone(), new]);
            result = self.add_(vec![result, term]);
        }
        Ok(result)
    }
    fn target0(&self, e: &Expr) -> Result<Expr> {
        self.gate_targets(e)?
            .into_iter()
            .next()
            .ok_or_else(|| Error::Index("tuple index out of range".into()))
    }
    fn gate_on(&self, role: QRole, e: &Expr) -> Result<Expr> {
        self.q_role_new(role, vec![self.target0(e)?])
    }
    fn coef_gate(&self, coef: Vec<Expr>, g: Expr) -> Expr {
        let mut f = coef;
        f.push(g);
        self.mul_(f)
    }
    fn cnot_commutator(&self, mine: &Expr, theirs: &Expr, other: &Expr) -> Result<Expr> {
        if mine == theirs {
            Ok(self.zero())
        } else {
            Err(Error::NotImplemented(format!(
                "Commutator not implemented: {}",
                to_str(other)
            )))
        }
    }
    fn cgate_decompose(&self, e: &Expr) -> Result<QArg> {
        let controls = self.gate_controls(e)?;
        if controls.len() != 1 {
            return Ok(QArg::Expr(e.clone()));
        }
        let c = controls[0].clone();
        let g = self.gate_gate(e)?;
        let t = self.target0(&g)?;
        let new = |r: QRole, a: Vec<Expr>| self.q_role_new(r, a);
        if is(&g, QRole::YGate) {
            let g1 = new(QRole::PhaseGate, vec![t.clone()])?;
            let g2 = new(QRole::CNotGate, vec![c, t.clone()])?;
            let g4 = new(QRole::ZGate, vec![t])?;
            return Ok(QArg::Expr(self.mul_(vec![g1.clone(), g2, g1, g4])));
        }
        if is(&g, QRole::ZGate) {
            let g1 = new(QRole::HadamardGate, vec![t.clone()])?;
            let g2 = new(QRole::CNotGate, vec![c, t])?;
            return Ok(QArg::Expr(self.mul_(vec![g1.clone(), g2, g1])));
        }
        Ok(QArg::None)
    }
    fn cgate_inverse(&self, e: &Expr) -> Result<Option<Expr>> {
        let g = self.gate_gate(e)?;
        Ok(is(&g, QRole::HermitianOperator).then(|| e.clone()))
    }
    fn cgate_power(&self, e: &Expr, exp: &Expr) -> Option<Expr> {
        let g = self.gate_gate(e).ok()?;
        if !is(&g, QRole::HermitianOperator) {
            return None;
        }
        if *exp == self.integer(-1) {
            return None;
        }
        if int_of(exp).is_some_and(|n| n % 2 == 0) {
            return Some(self.mul_(vec![e.clone(), self.pow_(e, &self.integer(-1))]));
        }
        Some(e.clone())
    }
    fn gate_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        let list = |r: Result<Vec<Expr>>| {
            Some(r.map(|v| QArg::List(v.into_iter().map(QArg::Expr).collect())))
        };
        let other = || args.first().and_then(QArg::expr).cloned();
        let a = e.args();
        let i2 = || self.mul_(vec![self.integer(2), self.imaginary_unit()]);
        let isqrt2 = || -> Result<Expr> {
            Ok(self.mul_(vec![self.imaginary_unit(), self.sqrt(&self.integer(2))?]))
        };
        if let Some(r) = self.grover_native(role, e, name, args) {
            return Some(r);
        }
        match (role, name) {
            // Properties.
            (QRole::CNotGate, "targets") => list(Ok(vec![a.get(1)?.clone()])),
            (QRole::CNotGate, "controls") => list(Ok(vec![a.first()?.clone()])),
            (QRole::CNotGate, "gate") => ex(self.q_role_new(QRole::XGate, vec![a.get(1)?.clone()])),
            (QRole::CNotGate, "min_qubits") => {
                ex(sort_max(a).map(|m| self.add_(vec![m, self.one()])))
            }
            (QRole::CGate, "targets") => {
                list(self.gate_gate(e).and_then(|g| self.gate_targets(&g)))
            }
            (QRole::CGate, "controls") => list(Ok(seq(a.first()?))),
            (QRole::CGate, "gate") => ex(Ok(a.get(1)?.clone())),
            (QRole::CGate, "min_qubits") => ex((|| {
                let mc = sort_max(&self.gate_controls(e)?)?;
                let mt = sort_max(&self.gate_targets(e)?)?;
                Ok(self.add_(vec![sort_max(&[mc, mt])?, self.one()]))
            })()),
            (QRole::CGate, "nqubits") => ex((|| {
                let n = self.gate_targets(e)?.len() + self.gate_controls(e)?.len();
                Ok(self.integer(n as i64))
            })()),
            (QRole::UGate, "targets") => list(Ok(seq(a.first()?))),
            (QRole::OneQubitGate, "nqubits") => ex(Ok(self.one())),
            (QRole::TwoQubitGate, "nqubits") => ex(Ok(self.integer(2))),
            (QRole::Gate, "targets") => list(self.q_label(e)),
            (QRole::Gate, "nqubits") => {
                ex(self.gate_targets(e).map(|t| self.integer(t.len() as i64)))
            }
            (QRole::Gate, "min_qubits") => ex((|| {
                Ok(self.add_(vec![sort_max(&self.gate_targets(e)?)?, self.one()]))
            })()),
            (QRole::CGate, "eval_controls") => {
                Some(self.gate_eval_controls(e, &other()?).map(QArg::Bool))
            }
            (QRole::CGate, "decompose") => Some(self.cgate_decompose(e)),
            (QRole::SwapGate, "decompose") => ex((|| {
                let t = self.gate_targets(e)?;
                let (i, j) = (t[0].clone(), t[1].clone());
                let g1 = self.q_role_new(QRole::CNotGate, vec![i.clone(), j.clone()])?;
                let g2 = self.q_role_new(QRole::CNotGate, vec![j, i])?;
                Ok(self.mul_(vec![g1.clone(), g2, g1]))
            })()),
            // Matrices and representation.
            (_, "get_target_matrix") => self.gate_target_matrix_native(role, e, args, opts),
            (QRole::Gate, "_represent_default_basis") => Some(self.represent_zgate_of(e, opts)),
            (QRole::Gate, "_represent_ZGate") => ex(self.gate_represent_zgate(e, opts)),
            (QRole::SwapGate, "_represent_ZGate") => ex(self.swap_represent_zgate(e, opts)),
            // Application.
            (QRole::Gate, "_apply_operator_IntQubit" | "_apply_operator_Qubit") => {
                ex(self.gate_apply_qubit(e, &other()?))
            }
            (QRole::IdentityGate, "_apply_operator_Qubit") => {
                let q = other()?;
                ex(self.gate_check_qubits(e, &q).map(|_| q))
            }
            // Commutation relations.
            (QRole::OneQubitGate, "_eval_commutator" | "_eval_anticommutator") => {
                let o = other()?;
                let anti = name == "_eval_anticommutator";
                if let (Some(oi), Some(si)) = (info(&o), info(e))
                    && oi.is(QRole::OneQubitGate)
                {
                    let r = (|| {
                        let differ = self.gate_targets(e)? != self.gate_targets(&o)?;
                        Ok(if differ || si.class == oi.class {
                            Some(if anti {
                                self.mul_(vec![self.integer(2), e.clone(), o.clone()])
                            } else {
                                self.zero()
                            })
                        } else {
                            None
                        })
                    })();
                    match r {
                        Ok(Some(x)) => return Some(Ok(QArg::Expr(x))),
                        Ok(None) => {}
                        Err(err) => return Some(Err(err)),
                    }
                }
                Some(self.q_dispatch(e, name, &QArg::Expr(o), opts))
            }
            (QRole::IdentityGate, "_eval_commutator") => ex(Ok(self.zero())),
            (QRole::IdentityGate, "_eval_anticommutator") => {
                ex(Ok(self.mul_(vec![self.integer(2), other()?])))
            }
            (QRole::HadamardGate, "_eval_commutator_XGate") => ex((|| {
                Ok(self.coef_gate(vec![isqrt2()?], self.gate_on(QRole::YGate, e)?))
            })()),
            (QRole::HadamardGate, "_eval_commutator_YGate") => ex((|| {
                let d = self.sub_(
                    &self.gate_on(QRole::ZGate, e)?,
                    &self.gate_on(QRole::XGate, e)?,
                );
                Ok(self.mul_(vec![isqrt2()?, d]))
            })()),
            (QRole::HadamardGate, "_eval_commutator_ZGate") => ex((|| {
                Ok(self.coef_gate(
                    vec![self.integer(-1), isqrt2()?],
                    self.gate_on(QRole::YGate, e)?,
                ))
            })()),
            (QRole::HadamardGate, "_eval_anticommutator_XGate" | "_eval_anticommutator_ZGate") => {
                ex((|| {
                    Ok(self.coef_gate(
                        vec![self.sqrt(&self.integer(2))?],
                        self.gate_on(QRole::IdentityGate, e)?,
                    ))
                })())
            }
            (QRole::HadamardGate, "_eval_anticommutator_YGate")
            | (QRole::XGate, "_eval_anticommutator_YGate" | "_eval_anticommutator_ZGate")
            | (QRole::YGate, "_eval_anticommutator_ZGate")
            | (QRole::ZGate, "_eval_anticommutator_YGate")
            | (QRole::PhaseGate, "_eval_commutator_ZGate" | "_eval_commutator_TGate")
            | (QRole::TGate, "_eval_commutator_ZGate" | "_eval_commutator_PhaseGate") => {
                ex(Ok(self.zero()))
            }
            (QRole::XGate, "_eval_commutator_YGate") => ex((|| {
                Ok(self.coef_gate(vec![i2()], self.gate_on(QRole::ZGate, e)?))
            })()),
            (QRole::YGate, "_eval_commutator_ZGate") => ex((|| {
                Ok(self.coef_gate(vec![i2()], self.gate_on(QRole::XGate, e)?))
            })()),
            (QRole::ZGate, "_eval_commutator_XGate") => ex((|| {
                Ok(self.coef_gate(vec![i2()], self.gate_on(QRole::YGate, e)?))
            })()),
            (QRole::XGate, "_eval_anticommutator_XGate")
            | (QRole::YGate, "_eval_anticommutator_YGate") => ex((|| {
                Ok(self.coef_gate(vec![self.integer(2)], self.gate_on(QRole::IdentityGate, e)?))
            })()),
            (
                QRole::CNotGate,
                "_eval_commutator_ZGate" | "_eval_commutator_TGate" | "_eval_commutator_PhaseGate",
            ) => {
                let o = other()?;
                ex((|| {
                    let c = self.gate_controls(e)?[0].clone();
                    let t = self.target0(&o)?;
                    self.cnot_commutator(&c, &t, &o)
                })())
            }
            (QRole::CNotGate, "_eval_commutator_XGate") => {
                let o = other()?;
                ex((|| {
                    self.cnot_commutator(&self.target0(e)?, &self.target0(&o)?, &o)
                })())
            }
            (QRole::CNotGate, "_eval_commutator_CNotGate") => {
                let o = other()?;
                ex((|| {
                    let c = self.gate_controls(e)?[0].clone();
                    let oc = self.gate_controls(&o)?[0].clone();
                    self.cnot_commutator(&c, &oc, &o)
                })())
            }
            _ => None,
        }
    }
    fn represent_zgate_of(&self, e: &Expr, opts: &Opts) -> Result<QArg> {
        match self.q_method(e, "_represent_ZGate", &[QArg::None], opts) {
            Some(r) => r,
            None => Err(Error::Attribute("_represent_ZGate".into())),
        }
    }
    fn gate_hilbert_space(&self, i: &QInfo, e: &Expr) -> Option<Result<Expr>> {
        let a = e.args();
        let plus1 = |x: Result<Expr>| x.map(|m| self.add_(vec![m, self.one()]));
        for r in &i.roles {
            let n = match r {
                QRole::CNotGate | QRole::Gate => plus1(sort_max(a)),
                QRole::CGate => (|| {
                    let c = plus1(sort_max(&seq(a
                        .first()
                        .ok_or_else(|| Error::Index("args".into()))?)))?;
                    let g =
                        self.gate_min_qubits(a.get(1).ok_or_else(|| Error::Index("args".into()))?)?;
                    sort_max(&[c, g])
                })(),
                QRole::UGate => plus1(sort_max(&seq(&a[0]))),
                QRole::OracleGate => Ok(a[0].clone()),
                _ => continue,
            };
            return Some(n.and_then(|n| self.qubit_space(&n)));
        }
        None
    }
}
