//! The quantum Fourier transform (`qft.py`): `RkGate`, `QFT` and `IQFT`,
//! their decompositions into elementary gates and their matrices.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::display::to_str;
use crate::error::Error;
use crate::matrix_data::Matrix;
use crate::quantum::qubit::int_of;
use crate::quantum::registry::{Opts, QArg, QInfo, QRole, opt};
use crate::quantum::{QErrorKind, q_error};
use crate::{Context, Expr, Func, Result, Special};

fn args_text(c: &Context, args: &[Expr]) -> String {
    c.tuple(args).map(|t| to_str(&t)).unwrap_or_default()
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumGateQftContextInternal {
    /// `RkGate(*args)`: `ZGate`, `PhaseGate` or `TGate` for `k` 1, 2, 3.
    fn rk_gate_new(&self, info: &QInfo, args: &[Expr]) -> Result<Expr>;
    /// `Fourier._eval_args(args)`.
    fn fourier_args(&self, args: &[Expr]) -> Result<()>;
    fn label_int(&self, e: &Expr, k: usize) -> Result<i64>;
    /// `RkGate.get_target_matrix(format)`.
    fn rk_matrix(&self, e: &Expr, format: &QArg) -> Result<Expr>;
    /// `Fourier.omega` of a `QFT` (`sign` 1), an `IQFT` (-1) or neither.
    fn fourier_omega(&self, e: &Expr, sign: Option<i64>) -> Result<Expr>;
    fn fourier_size(&self, e: &Expr) -> Result<i64>;
    /// `Fourier._represent_ZGate(basis, **options)`.
    fn fourier_represent(&self, e: &Expr, sign: Option<i64>, opts: &Opts) -> Result<Expr>;
    /// `CGate((c,), RkGate(level, k))`.
    fn controlled_rk(&self, c: i64, level: i64, k: i64) -> Result<Expr>;
    fn swap(&self, a: i64, b: i64) -> Result<Expr>;
    /// `QFT.decompose()`.
    fn qft_decompose(&self, e: &Expr) -> Result<Expr>;
    /// `IQFT.decompose()`.
    fn iqft_decompose(&self, e: &Expr) -> Result<Expr>;
    /// The built-in methods of the Fourier gates.
    fn qft_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
    /// The `omega` sign of the nearest Fourier class of `e`.
    fn fourier_sign(&self, e: &Expr) -> Option<i64>;
    /// `QFT._eval_inverse()` / `IQFT._eval_inverse()`.
    fn fourier_inverse(&self, e: &Expr, role: QRole) -> Result<Expr>;
}

impl QuantumGateQftContextInternal for crate::Context {
    fn rk_gate_new(&self, info: &QInfo, args: &[Expr]) -> Result<Expr> {
        if args.len() != 2 {
            return Err(q_error(
                QErrorKind::QuantumError,
                format!(
                    "Rk gates only take two arguments, got: {}",
                    args_text(self, args)
                ),
            ));
        }
        let (target, k) = (&args[0], &args[1]);
        let simple = match int_of(k) {
            Some(1) => Some(QRole::ZGate),
            Some(2) => Some(QRole::PhaseGate),
            Some(3) => Some(QRole::TGate),
            _ => None,
        };
        if let Some(r) = simple {
            return self.q_role_new(r, vec![target.clone()]);
        }
        self.q_raw(&info.class, args.to_vec())
    }
    fn fourier_args(&self, args: &[Expr]) -> Result<()> {
        if args.len() != 2 {
            return Err(q_error(
                QErrorKind::QuantumError,
                format!(
                    "QFT/IQFT only takes two arguments, got: {}",
                    args_text(self, args)
                ),
            ));
        }
        let ge = self
            .is_ge(&args[0], &args[1])
            .ok_or_else(|| Error::Type("cannot determine truth value of Relational".into()))?;
        if ge {
            return Err(q_error(
                QErrorKind::QuantumError,
                "Start must be smaller than finish",
            ));
        }
        Ok(())
    }
    fn label_int(&self, e: &Expr, k: usize) -> Result<i64> {
        let x = e
            .args()
            .get(k)
            .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
        int_of(x).ok_or_else(|| Error::Type(format!("integer expected, got {}", to_str(x))))
    }
    fn rk_matrix(&self, e: &Expr, format: &QArg) -> Result<Expr> {
        if !matches!(format, QArg::Str(s) if s == "sympy") {
            let f = match format {
                QArg::Str(s) => format!("'{s}'"),
                _ => "None".into(),
            };
            return Err(Error::NotImplemented(format!(
                "Invalid format for the R_k gate: {f}"
            )));
        }
        let k = &e.args()[1];
        let sign = self.func(Func::Sign, std::slice::from_ref(k))?;
        let abs = self.func(Func::Abs, std::slice::from_ref(k))?;
        let num = self.mul_(vec![
            sign,
            self.integer(2),
            self.special(Special::Pi),
            self.imaginary_unit(),
        ]);
        let arg = self.div_(&num, &self.pow_(&self.integer(2), &abs));
        let ex = self.func(Func::Exp, &[arg])?;
        Ok(self.mat(&Matrix::new(
            2,
            2,
            vec![self.one(), self.zero(), self.zero(), ex],
        )))
    }
    fn fourier_omega(&self, e: &Expr, sign: Option<i64>) -> Result<Expr> {
        let Some(sign) = sign else {
            return Ok(self.symbol("omega"));
        };
        let size = self.fourier_size(e)?;
        let arg = self.div_(
            &self.mul_(vec![
                self.integer(2 * sign),
                self.special(Special::Pi),
                self.imaginary_unit(),
            ]),
            &self.integer(size),
        );
        self.func(Func::Exp, &[arg])
    }
    fn fourier_size(&self, e: &Expr) -> Result<i64> {
        let (a, b) = (self.label_int(e, 0)?, self.label_int(e, 1)?);
        Ok(1i64 << (b - a))
    }
    fn fourier_represent(&self, e: &Expr, sign: Option<i64>, opts: &Opts) -> Result<Expr> {
        let nqubits = match opt(opts, "nqubits") {
            Some(QArg::Int(n)) => *n,
            Some(QArg::Expr(n)) => int_of(n).unwrap_or(0),
            _ => 0,
        };
        if nqubits == 0 {
            return Err(q_error(
                QErrorKind::QuantumError,
                "The number of qubits must be given as nqubits.",
            ));
        }
        let min = self.label_int(e, 1)?;
        if nqubits < min {
            return Err(q_error(
                QErrorKind::QuantumError,
                format!("The number of qubits {nqubits} is too small for the gate."),
            ));
        }
        let size = self.fourier_size(e)?;
        let omega = self.fourier_omega(e, sign)?;
        let root = self.sqrt(&self.integer(size))?;
        let mut data = Vec::with_capacity((size * size) as usize);
        for j in 0..size {
            for i in 0..size {
                let p = self.pow_(&omega, &self.integer(i * j % size));
                data.push(self.div_(&p, &root));
            }
        }
        let mut m = self.mat(&Matrix::new(size as usize, size as usize, data));
        let start = self.label_int(e, 0)?;
        if start != 0 {
            let eye = self.mat(&Matrix::eye(self, 1usize << start));
            m = self.matrix_tensor_product(&[eye, m])?;
        }
        if min < nqubits {
            let eye = self.mat(&Matrix::eye(self, 1usize << (nqubits - min)));
            m = self.matrix_tensor_product(&[m, eye])?;
        }
        Ok(m)
    }
    fn controlled_rk(&self, c: i64, level: i64, k: i64) -> Result<Expr> {
        let rk = self.q_role_new(QRole::RkGate, vec![self.integer(level), self.integer(k)])?;
        let controls = self.integer(c);
        self.q_role_new(QRole::CGate, vec![controls, rk])
    }
    fn swap(&self, a: i64, b: i64) -> Result<Expr> {
        self.q_role_new(QRole::SwapGate, vec![self.integer(a), self.integer(b)])
    }
    fn qft_decompose(&self, e: &Expr) -> Result<Expr> {
        let (start, finish) = (self.label_int(e, 0)?, self.label_int(e, 1)?);
        let mut circuit = self.one();
        for level in (start..finish).rev() {
            let h = self.q_role_new(QRole::HadamardGate, vec![self.integer(level)])?;
            circuit = self.mul_(vec![h, circuit]);
            for i in 0..(level - start) {
                let g = self.controlled_rk(level - i - 1, level, i + 2)?;
                circuit = self.mul_(vec![g, circuit]);
            }
        }
        for i in 0..(finish - start) / 2 {
            circuit = self.mul_(vec![self.swap(i + start, finish - i - 1)?, circuit]);
        }
        Ok(circuit)
    }
    fn iqft_decompose(&self, e: &Expr) -> Result<Expr> {
        let (start, finish) = (self.label_int(e, 0)?, self.label_int(e, 1)?);
        let mut circuit = self.one();
        for i in 0..(finish - start) / 2 {
            circuit = self.mul_(vec![self.swap(i + start, finish - i - 1)?, circuit]);
        }
        for level in start..finish {
            for i in (0..(level - start)).rev() {
                let g = self.controlled_rk(level - i - 1, level, -i - 2)?;
                circuit = self.mul_(vec![g, circuit]);
            }
            let h = self.q_role_new(QRole::HadamardGate, vec![self.integer(level)])?;
            circuit = self.mul_(vec![h, circuit]);
        }
        Ok(circuit)
    }
    fn qft_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        let a = e.args();
        let sign = match role {
            QRole::QFT => Some(1),
            QRole::IQFT => Some(-1),
            _ => None,
        };
        match (role, name) {
            (QRole::RkGate, "k") => ex(Ok(a.get(1)?.clone())),
            (QRole::RkGate, "targets") => {
                Some(Ok(QArg::List(vec![QArg::Expr(a.first()?.clone())])))
            }
            (QRole::RkGate, "get_target_matrix") => {
                ex(self.rk_matrix(e, &super::matrices::format_of(args, opts)))
            }
            (QRole::Fourier, "targets") => Some((|| {
                let (s, f) = (self.label_int(e, 0)?, self.label_int(e, 1)?);
                Ok(QArg::List((s..f).map(QArg::Int).collect()))
            })()),
            (QRole::Fourier, "min_qubits") => ex(Ok(a.get(1)?.clone())),
            (QRole::Fourier, "size") => ex(self.fourier_size(e).map(|s| self.integer(s))),
            (QRole::QFT | QRole::IQFT | QRole::Fourier, "omega") => ex(self.fourier_omega(e, sign)),
            (QRole::Fourier, "_represent_default_basis") => Some(self.represent_zgate_of(e, opts)),
            (QRole::QFT | QRole::IQFT | QRole::Fourier, "_represent_ZGate") => {
                let sign = self.fourier_sign(e);
                ex(self.fourier_represent(e, sign, opts))
            }
            (QRole::QFT, "decompose") => ex(self.qft_decompose(e)),
            (QRole::IQFT, "decompose") => ex(self.iqft_decompose(e)),
            (QRole::QFT, "_apply_operator_Qubit") => {
                let q = args.first()?.expr()?.clone();
                ex((|| {
                    let d = self.qft_decompose(e)?;
                    self.qapply(&self.mul_(vec![d, q]), opts)
                })())
            }
            _ => None,
        }
    }
    fn fourier_sign(&self, e: &Expr) -> Option<i64> {
        let i = crate::quantum::registry::info(e)?;
        for r in &i.roles {
            match r {
                QRole::QFT => return Some(1),
                QRole::IQFT => return Some(-1),
                QRole::Fourier => return None,
                _ => {}
            }
        }
        None
    }
    fn fourier_inverse(&self, e: &Expr, role: QRole) -> Result<Expr> {
        let other = if role == QRole::QFT {
            QRole::IQFT
        } else {
            QRole::QFT
        };
        self.q_role_new(other, e.args().to_vec())
    }
}
