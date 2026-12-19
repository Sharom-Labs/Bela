//! Grover's algorithm (`grover.py`): the oracle gate `OracleGate` (over
//! an `OracleGateFunction`, an atom holding a Python callable), the `WGate`
//! (`2|phi><phi| - 1`), `superposition_basis`, `grover_iteration` and
//! `apply_grover`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::registry::{Opts, QArg, QRole, builtin, host, is};
use super::super::{QErrorKind, q_error};
use crate::display::to_str;
use crate::error::Error;
use crate::matrix_data::Matrix;
use crate::{Expr, Func, Node, Result, Special};

fn integer_of(e: &Expr) -> Option<i64> {
    e.as_number().and_then(|n| n.as_integer()?.to_i64())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumGateGroverContext {
    /// `superposition_basis(nqubits)`: the equal superposition of the
    /// computational basis.
    fn superposition_basis(&self, nqubits: i64) -> Result<Expr>;
    /// `grover_iteration(qstate, oracle)`: `WGate(n)*oracle*qstate`.
    fn grover_iteration(&self, qstate: &Expr, oracle: &Expr) -> Result<Expr>;
    /// `apply_grover(oracle, nqubits, iterations)` with the oracle gate
    /// `v` built: `iterations` (by default `floor(sqrt(2**n)*pi/4)`)
    /// Grover iterations of the equal superposition.
    fn apply_grover(&self, v: &Expr, nqubits: i64, iterations: Option<&Expr>) -> Result<Expr>;
}

impl QuantumGateGroverContext for crate::Context {
    fn superposition_basis(&self, nqubits: i64) -> Result<Expr> {
        let size = 1i64
            .checked_shl(
                u32::try_from(nqubits).map_err(|_| Error::InvalidArgument("nqubits".into()))?,
            )
            .ok_or_else(|| Error::Unsupported("too many qubits".into()))?;
        let amp = self.div_(&self.one(), &self.sqrt(&self.integer(size))?);
        let mut terms = Vec::with_capacity(size as usize);
        for n in 0..size {
            terms.push(self.mul_(vec![amp.clone(), self.int_qubit(n, nqubits)?]));
        }
        Ok(self.add_(terms))
    }
    fn grover_iteration(&self, qstate: &Expr, oracle: &Expr) -> Result<Expr> {
        let n = self.gate_nqubits(oracle)?;
        let w = self.q_role_new(QRole::WGate, vec![n])?;
        Ok(self.mul_(vec![self.mul_(vec![w, oracle.clone()]), qstate.clone()]))
    }
    fn apply_grover(&self, v: &Expr, nqubits: i64, iterations: Option<&Expr>) -> Result<Expr> {
        if nqubits <= 0 {
            return Err(q_error(
                QErrorKind::QuantumError,
                format!("Grover's algorithm needs nqubits > 0, received {nqubits} qubits"),
            ));
        }
        let iterations = match iterations {
            Some(k) => k.clone(),
            None => {
                let r = self.sqrt(&self.integer(1i64 << nqubits))?;
                let q = self.div_(&self.special(Special::Pi), &self.integer(4));
                self.func(Func::Floor, &[self.mul_(vec![r, q])])?
            }
        };
        let k = integer_of(&iterations)
            .ok_or_else(|| Error::Type("'iterations' must be an integer".into()))?;
        let mut iterated = self.superposition_basis(nqubits)?;
        for _ in 0..k.max(0) {
            iterated = self.grover_iteration(&iterated, v)?;
            iterated = self.qapply(&iterated, &Opts::new())?;
        }
        Ok(iterated)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumGateGroverContextInternal {
    /// `IntQubit(n, nqubits=nqubits)`.
    fn int_qubit(&self, n: i64, nqubits: i64) -> Result<Expr>;
    /// `OracleGate._eval_args(args)` and `WGate._eval_args(args)`.
    fn grover_gate_args(&self, role: QRole, args: &[Expr]) -> Result<Vec<Expr>>;
    /// `oracle.search_function(qubits)`, as Python's truth value.
    fn oracle_search(&self, e: &Expr, qubits: &Expr) -> Result<bool>;
    /// The number of qubits of a gate (`len(targets)`) and of a state.
    fn grover_check(&self, e: &Expr, qubits: &Expr, gate: &str) -> Result<i64>;
    /// `OracleGate._apply_operator_Qubit(qubits)`: the sign of the qubits
    /// the search function accepts flipped.
    fn oracle_apply(&self, e: &Expr, qubits: &Expr) -> Result<Expr>;
    /// `WGate._apply_operator_Qubit(qubits)`: `2|phi><phi|q> - |q>`.
    fn wgate_apply(&self, e: &Expr, qubits: &Expr) -> Result<Expr>;
    /// `OracleGate._represent_ZGate(basis)`: the identity with -1 where
    /// the search function accepts the basis state.
    fn oracle_represent(&self, e: &Expr) -> Result<Expr>;
    /// The built-in methods of `OracleGate` and `WGate`.
    fn grover_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
    ) -> Option<Result<QArg>>;
}

impl QuantumGateGroverContextInternal for crate::Context {
    fn int_qubit(&self, n: i64, nqubits: i64) -> Result<Expr> {
        let class = builtin(QRole::IntQubit)
            .ok_or_else(|| Error::NotImplemented("IntQubit is not loaded".into()))?;
        let opts: Opts = vec![("nqubits".into(), QArg::Int(nqubits))];
        self.qubit_new(&class, &[QArg::Int(n)], &opts)
    }
    fn grover_gate_args(&self, role: QRole, args: &[Expr]) -> Result<Vec<Expr>> {
        let n = |x: &Expr| -> Result<Expr> {
            if integer_of(x).is_none() {
                return Err(Error::Type(format!("Integer expected, got: {}", to_str(x))));
            }
            Ok(x.clone())
        };
        if role == QRole::OracleGate {
            if args.len() != 2 {
                return Err(q_error(
                    QErrorKind::QuantumError,
                    "Insufficient/excessive arguments to Oracle.  Please supply the number of qubits and an unknown function.",
                ));
            }
            let k = n(&args[0])?;
            if !is(&args[1], QRole::OracleGateFunction) {
                // `OracleGateFunction(function)` of a SymPy object.
                return Err(Error::Type(format!(
                    "Callable expected, got: {}",
                    to_str(&args[1])
                )));
            }
            return Ok(vec![k, args[1].clone()]);
        }
        if args.len() != 1 {
            return Err(q_error(
                QErrorKind::QuantumError,
                "Insufficient/excessive arguments to W gate.  Please supply the number of qubits to operate on.",
            ));
        }
        Ok(vec![n(&args[0])?])
    }
    fn oracle_search(&self, e: &Expr, qubits: &Expr) -> Result<bool> {
        let h = host().ok_or_else(|| Error::NotImplemented("no Python host".into()))?;
        let f = QArg::Expr(e.args()[1].clone());
        Ok(
            match h.call(&f, "__call__", &[QArg::Expr(qubits.clone())], &Opts::new())? {
                QArg::Expr(x) => !matches!(x.node(), Node::Special(Special::False)) && !x.is_zero(),
                other => other.truthy(),
            },
        )
    }
    fn grover_check(&self, e: &Expr, qubits: &Expr, gate: &str) -> Result<i64> {
        let n = integer_of(&e.args()[0]).unwrap_or(0);
        let m = self.q_label(qubits)?.len() as i64;
        if m != n {
            return Err(q_error(
                QErrorKind::QuantumError,
                format!("{gate} operates on {n} qubits, got: {m}"),
            ));
        }
        Ok(n)
    }
    fn oracle_apply(&self, e: &Expr, qubits: &Expr) -> Result<Expr> {
        self.grover_check(e, qubits, "OracleGate")?;
        if self.oracle_search(e, qubits)? {
            Ok(self.neg_(qubits))
        } else {
            Ok(qubits.clone())
        }
    }
    fn wgate_apply(&self, e: &Expr, qubits: &Expr) -> Result<Expr> {
        let n = self.grover_check(e, qubits, "WGate")?;
        let basis = self.superposition_basis(n)?;
        let c = self.div_(&self.integer(2), &self.sqrt(&self.integer(1i64 << n))?);
        Ok(self.sub_(&self.mul_(vec![c, basis]), qubits))
    }
    fn oracle_represent(&self, e: &Expr) -> Result<Expr> {
        let n = integer_of(&e.args()[0]).unwrap_or(0);
        let size = 1usize << n;
        let mut m = Matrix::new(size, size, vec![self.zero(); size * size]);
        for i in 0..size {
            let q = self.int_qubit(i as i64, n)?;
            m.data[i * size + i] = if self.oracle_search(e, &q)? {
                self.integer(-1)
            } else {
                self.one()
            };
        }
        Ok(self.mat(&m))
    }
    fn grover_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
    ) -> Option<Result<QArg>> {
        let other = || args.first().and_then(QArg::expr).cloned();
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        let n = || integer_of(e.args().first()?);
        let range = |rev: bool| {
            let mut v: Vec<QArg> = (0..n()?).map(|i| QArg::Expr(self.integer(i))).collect();
            if rev {
                v.reverse();
            }
            Some(Ok(QArg::List(v)))
        };
        match (role, name) {
            (QRole::OracleGate, "targets") => range(false),
            (QRole::WGate, "targets") => range(true),
            (QRole::OracleGate, "search_function") => ex(Ok(e.args().get(1)?.clone())),
            (QRole::OracleGate, "_apply_operator_Qubit" | "_apply_operator_IntQubit") => {
                ex(self.oracle_apply(e, &other()?))
            }
            (QRole::WGate, "_apply_operator_Qubit" | "_apply_operator_IntQubit") => {
                ex(self.wgate_apply(e, &other()?))
            }
            (QRole::OracleGate, "_represent_ZGate") => ex(self.oracle_represent(e)),
            _ => None,
        }
    }
}
