//! The gates' target matrices (`matrixcache.py`) and their representation
//! in the computational basis (`represent_zbasis`, `_represent_ZGate`).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::display::to_str;
use crate::error::Error;
use crate::matrix_data::Matrix;
use crate::quantum::qubit::int_of;
use crate::quantum::registry::{Opts, QArg, QRole, is, opt};
use crate::quantum::{QErrorKind, q_error};
use crate::{Expr, Func, Result, Special};

/// The format option (`'sympy'` by default).
pub(crate) fn format_of(args: &[QArg], opts: &Opts) -> QArg {
    match args.first().or_else(|| opt(opts, "format")) {
        Some(f @ QArg::Str(_)) => f.clone(),
        _ => QArg::Str("sympy".into()),
    }
}

fn is_sympy(format: &QArg) -> bool {
    matches!(format, QArg::Str(s) if s == "sympy")
}

fn format_name(format: &QArg) -> String {
    match format {
        QArg::Str(s) => s.clone(),
        _ => "None".into(),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumGateMatricesContext {
    /// `sqrt2_inv`: `Pow(2, -1/2, evaluate=False)`.
    fn sqrt2_inv(&self) -> Result<Expr>;
    /// The matrix `name` of the cache in SymPy format.
    fn cached_matrix(&self, name: &str) -> Result<Matrix>;
    /// `matrix_cache.get_matrix(name, format)`.
    fn get_cached_matrix(&self, name: &str, format: &QArg) -> Result<Expr>;
    /// `represent_zbasis(controls, targets, target_matrix, nqubits, format)`.
    fn represent_zbasis(
        &self,
        controls: &[Expr],
        targets: &[Expr],
        target_matrix: &Expr,
        nqubits: &Expr,
        format: &QArg,
    ) -> Result<Expr>;
}

impl QuantumGateMatricesContext for crate::Context {
    fn sqrt2_inv(&self) -> Result<Expr> {
        self.pow_unevaluated(&self.integer(2), &self.rational(-1, 2)?)
    }
    fn cached_matrix(&self, name: &str) -> Result<Matrix> {
        let i = || self.imaginary_unit();
        let ni = || self.mul_(vec![self.integer(-1), self.imaginary_unit()]);
        let m = |d: Vec<Expr>| Matrix::new(2, 2, d);
        Ok(match name {
            "eye2" => self.int_matrix(2, &[1, 0, 0, 1]),
            "op11" => self.int_matrix(2, &[0, 0, 0, 1]),
            "op00" => self.int_matrix(2, &[1, 0, 0, 0]),
            "op10" => self.int_matrix(2, &[0, 0, 1, 0]),
            "op01" => self.int_matrix(2, &[0, 1, 0, 0]),
            "X" => self.int_matrix(2, &[0, 1, 1, 0]),
            "Y" => m(vec![self.zero(), ni(), i(), self.zero()]),
            "Z" => self.int_matrix(2, &[1, 0, 0, -1]),
            "S" => m(vec![self.one(), self.zero(), self.zero(), i()]),
            "T" => {
                let arg = self.div_(
                    &self.mul_(vec![i(), self.special(Special::Pi)]),
                    &self.integer(4),
                );
                let e = self.func(Func::Exp, &[arg])?;
                m(vec![self.one(), self.zero(), self.zero(), e])
            }
            "H" | "ZX" => {
                let h = self.int_matrix(2, &[1, 1, 1, -1]);
                self.matrix_scalar_mul(&h, &self.sqrt2_inv()?, true)
            }
            "Hsqrt2" => self.int_matrix(2, &[1, 1, 1, -1]),
            "SWAP" => self.int_matrix(4, &[1, 0, 0, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 1]),
            "ZY" => m(vec![i(), self.zero(), self.zero(), ni()]),
            _ => {
                return Err(Error::NotImplemented(format!(
                    "Matrix with name {name} and format sympy is not available."
                )));
            }
        })
    }
    fn get_cached_matrix(&self, name: &str, format: &QArg) -> Result<Expr> {
        if !is_sympy(format) {
            return Err(Error::NotImplemented(format!(
                "Matrix with name {name} and format {} is not available.",
                format_name(format)
            )));
        }
        Ok(self.mat(&self.cached_matrix(name)?))
    }
    fn represent_zbasis(
        &self,
        controls: &[Expr],
        targets: &[Expr],
        target_matrix: &Expr,
        nqubits: &Expr,
        format: &QArg,
    ) -> Result<Expr> {
        let ints = |v: &[Expr]| -> Result<Vec<i64>> {
            v.iter()
                .map(|x| {
                    int_of(x).ok_or_else(|| {
                        Error::Type(format!("Cannot convert symbols to int: {}", to_str(x)))
                    })
                })
                .collect()
        };
        let controls = ints(controls)?;
        let targets = ints(targets)?;
        let n = ints(std::slice::from_ref(nqubits))?[0];
        let op11 = self.get_cached_matrix("op11", format)?;
        let eye2 = self.get_cached_matrix("eye2", format)?;
        let eye = |k: i64| -> Result<Expr> { Ok(self.mat(&self.matrix_eye(1usize << k, format)?)) };
        if controls.is_empty() && targets.len() == 1 {
            let bit = targets[0];
            let mut product = vec![];
            if bit != n - 1 {
                product.push(eye(n - bit - 1)?);
            }
            product.push(target_matrix.clone());
            if bit != 0 {
                product.push(eye(bit)?);
            }
            return self.matrix_tensor_product(&product);
        }
        if targets.len() == 1 && !controls.is_empty() {
            let target = targets[0];
            let mut product: Vec<Expr> = vec![eye2.clone(); n as usize];
            let slot = |k: i64| -> Result<usize> {
                let i = n - 1 - k;
                let i = if i < 0 { i + n } else { i };
                if i < 0 || i >= n {
                    return Err(Error::Index("list assignment index out of range".into()));
                }
                Ok(i as usize)
            };
            for c in &controls {
                product[slot(*c)?] = op11.clone();
            }
            let tm = self.rep_sub(target_matrix, &eye2)?;
            product[slot(target)?] = tm;
            let t = self.matrix_tensor_product(&product)?;
            return self.rep_add(&eye(n)?, &t);
        }
        Err(Error::NotImplemented(
            "The representation of multi-target, multi-control gates is not implemented.".into(),
        ))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumGateMatricesContextInternal {
    fn int_matrix(&self, rows: usize, data: &[i64]) -> Matrix;
    /// `matrix_eye(n, format=format)`.
    fn matrix_eye(&self, n: usize, format: &QArg) -> Result<Matrix>;
    /// `get_target_matrix(format)` of the class `role` itself, if it
    /// defines one.
    fn gate_target_matrix_native(
        &self,
        role: QRole,
        e: &Expr,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
    /// The `nqubits` option.
    fn nqubits_opt(&self, opts: &Opts) -> Option<Expr>;
    /// `Gate._represent_ZGate(basis, **options)`.
    fn gate_represent_zgate(&self, e: &Expr, opts: &Opts) -> Result<Expr>;
    /// `a - b` of matrices.
    fn rep_sub(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `SwapGate._represent_ZGate(basis, **options)`.
    fn swap_represent_zgate(&self, e: &Expr, opts: &Opts) -> Result<Expr>;
}

impl QuantumGateMatricesContextInternal for crate::Context {
    fn int_matrix(&self, rows: usize, data: &[i64]) -> Matrix {
        let cols = data.len() / rows;
        Matrix::new(rows, cols, data.iter().map(|x| self.integer(*x)).collect())
    }
    fn matrix_eye(&self, n: usize, format: &QArg) -> Result<Matrix> {
        if !is_sympy(format) {
            return Err(Error::NotImplemented(format!(
                "Invalid format: '{}'",
                format_name(format)
            )));
        }
        Ok(Matrix::eye(self, n))
    }
    fn gate_target_matrix_native(
        &self,
        role: QRole,
        e: &Expr,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let format = format_of(args, opts);
        let cached = |name: &str| Some(self.get_cached_matrix(name, &format).map(QArg::Expr));
        match role {
            QRole::CGate => Some(
                self.gate_gate(e)
                    .and_then(|g| self.gate_target_matrix(&g, &format))
                    .map(QArg::Expr),
            ),
            QRole::UGate => {
                let m = e.args().get(1)?.clone();
                super::super::represent::note_immutable(&m);
                Some(Ok(QArg::Expr(m)))
            }
            QRole::IdentityGate => cached("eye2"),
            QRole::HadamardGate => Some(super::normalization_enabled().and_then(|normalized| {
                self.get_cached_matrix(if normalized { "H" } else { "Hsqrt2" }, &format)
                    .map(QArg::Expr)
            })),
            QRole::XGate => cached("X"),
            QRole::YGate => cached("Y"),
            QRole::ZGate => cached("Z"),
            QRole::PhaseGate => cached("S"),
            QRole::TGate => cached("T"),
            QRole::SwapGate => cached("SWAP"),
            QRole::Gate => Some(Err(Error::NotImplemented(
                "get_target_matrix is not implemented in Gate.".into(),
            ))),
            _ => None,
        }
    }
    fn nqubits_opt(&self, opts: &Opts) -> Option<Expr> {
        match opt(opts, "nqubits") {
            Some(QArg::Int(n)) => Some(self.integer(*n)),
            Some(QArg::Expr(n)) => Some(n.clone()),
            _ => None,
        }
    }
    fn gate_represent_zgate(&self, e: &Expr, opts: &Opts) -> Result<Expr> {
        let format = format_of(&[], opts);
        let nqubits = self.nqubits_opt(opts).unwrap_or_else(|| self.zero());
        if nqubits.is_zero() {
            return Err(q_error(
                QErrorKind::QuantumError,
                "The number of qubits must be given as nqubits.",
            ));
        }
        let min = self.gate_min_qubits(e)?;
        if self
            .is_lt(&nqubits, &min)
            .ok_or_else(|| Error::Type("cannot determine truth value of Relational".into()))?
        {
            return Err(q_error(
                QErrorKind::QuantumError,
                format!(
                    "The number of qubits {} is too small for the gate.",
                    to_str(&nqubits)
                ),
            ));
        }
        let target_matrix = self.gate_target_matrix(e, &format)?;
        let targets = self.gate_targets(e)?;
        let controls = if is(e, QRole::CGate) {
            self.gate_controls(e)?
        } else {
            vec![]
        };
        self.represent_zbasis(&controls, &targets, &target_matrix, &nqubits, &format)
    }
    fn rep_sub(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        let (Some(x), Some(y)) = (
            crate::quantum::represent::as_matrix(a),
            crate::quantum::represent::as_matrix(b),
        ) else {
            return Err(Error::Type("matrices expected".into()));
        };
        if (x.rows, x.cols) != (y.rows, y.cols) {
            return Err(Error::Shape(format!(
                "Matrix size mismatch: ({}, {}) - ({}, {}).",
                x.rows, x.cols, y.rows, y.cols
            )));
        }
        Ok(self.mat(&self.matrix_sub(&x, &y)))
    }
    fn swap_represent_zgate(&self, e: &Expr, opts: &Opts) -> Result<Expr> {
        let format = format_of(&[], opts);
        let targets = self.gate_targets(e)?;
        let ints: Vec<i64> = targets
            .iter()
            .map(|t| int_of(t).ok_or_else(|| Error::Type("int() argument".into())))
            .collect::<Result<_>>()?;
        let min_t = *ints.iter().min().unwrap();
        let max_t = *ints.iter().max().unwrap();
        let n = match self.nqubits_opt(opts) {
            Some(n) => n,
            None => self.gate_min_qubits(e)?,
        };
        let n = int_of(&n).ok_or_else(|| Error::Type("nqubits must be an integer".into()))?;
        let get = |name: &str| self.get_cached_matrix(name, &format);
        let (op01, op10, op11, op00, eye2) = (
            get("op01")?,
            get("op10")?,
            get("op11")?,
            get("op00")?,
            get("eye2")?,
        );
        let slot = |k: i64| -> Result<usize> {
            let i = n - k - 1;
            let i = if i < 0 { i + n } else { i };
            if i < 0 || i >= n {
                return Err(Error::Index("list assignment index out of range".into()));
            }
            Ok(i as usize)
        };
        let mut result: Option<Expr> = None;
        for (i, j) in [
            (&op01, &op10),
            (&op10, &op01),
            (&op00, &op00),
            (&op11, &op11),
        ] {
            let mut product = vec![eye2.clone(); n as usize];
            product[slot(min_t)?] = i.clone();
            product[slot(max_t)?] = j.clone();
            let new = self.matrix_tensor_product(&product)?;
            result = Some(match result {
                None => new,
                Some(r) => self.rep_add(&r, &new)?,
            });
        }
        Ok(result.unwrap())
    }
}
