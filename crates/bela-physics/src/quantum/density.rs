//! Density operators (`density.py`): `Density`, its expansion into outer
//! products and traces, `entropy` and `fidelity`; and the partial traces
//! of qubit outer products (`Qubit._eval_trace`, `matrix_to_density`).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::JordanContext as _;
use bela_matrix::prelude::VectorsContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::registry::{Opts, QArg, QRole, is, opt};
use super::represent::as_matrix;
use crate::error::Error;
use crate::matrix_data::Matrix;
use crate::order::{args_cnc, sympy_args};
use crate::{Compound, Expr, Func, Node, Result};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumDensityContext {
    /// `Density.doit()`: the sum of outer products.
    fn density_doit(&self, e: &Expr) -> Result<Expr>;
    /// `Density.apply_op(op)`.
    fn density_apply_op(&self, e: &Expr, op: &Expr) -> Result<Expr>;
    /// `matrix_to_density(mat)`.
    fn matrix_to_density(&self, m: &Expr) -> Result<Expr>;
    /// `entropy(density)` of a density operator or a matrix.
    fn density_entropy(&self, d: &Expr) -> Result<Expr>;
    /// `fidelity(state1, state2)`.
    fn density_fidelity(&self, s1: &Expr, s2: &Expr) -> Result<Expr>;
}

impl QuantumDensityContext for crate::Context {
    fn density_doit(&self, e: &Expr) -> Result<Expr> {
        let mut terms = vec![];
        for pair in e.args() {
            let (state, prob) = (&pair.args()[0], &pair.args()[1]);
            let state = self.expand(state)?;
            if matches!(state.node(), Node::Add(_)) {
                let a = sympy_args(&state);
                for x in &a {
                    for y in &a {
                        terms.push(self.mul_(vec![prob.clone(), self.density_outer(x, y)?]));
                    }
                }
            } else {
                terms.push(self.mul_(vec![prob.clone(), self.density_outer(&state, &state)?]));
            }
        }
        Ok(self.add_(terms))
    }
    fn density_apply_op(&self, e: &Expr, op: &Expr) -> Result<Expr> {
        let args = e
            .args()
            .iter()
            .map(|p| {
                let a = p.args();
                self.tuple(&[self.mul_(vec![op.clone(), a[0].clone()]), a[1].clone()])
            })
            .collect::<Result<Vec<_>>>()?;
        self.q_role_new(QRole::Density, args)
    }
    fn matrix_to_density(&self, m: &Expr) -> Result<Expr> {
        let mat = as_matrix(m).ok_or_else(|| Error::Type("Expected a matrix".into()))?;
        let eigen = self.matrix_eigenvects(&mat).map_err(Error::from)?;
        let mut args = vec![];
        for (val, _, vecs) in eigen {
            if val.is_zero() {
                continue;
            }
            // Degenerate eigenspaces need an orthonormal basis, not merely
            // individually normalized nullspace vectors.
            let units = self
                .matrix_orthogonalize(&vecs, true, true)
                .map_err(Error::from)?;
            for unit in units {
                let q = self.matrix_to_qubit(&self.mat(&unit))?;
                args.push(self.tuple(&[q, val.clone()])?);
            }
        }
        if args.is_empty() {
            return Ok(self.zero());
        }
        self.q_role_new(QRole::Density, args)
    }
    fn density_entropy(&self, d: &Expr) -> Result<Expr> {
        let m = if is(d, QRole::Density) {
            self.represent(d, &Opts::new())?
        } else {
            d.clone()
        };
        let mat = as_matrix(&m).ok_or_else(|| {
            Error::InvalidArgument("numpy.ndarray, scipy.sparse or SymPy matrix expected".into())
        })?;
        let vals = match self
            .matrix_eigenvals(&mat, false, true, false, Default::default())
            .map_err(Error::from)?
        {
            bela_matrix::Eigenvals::Dict(d) => d,
            bela_matrix::Eigenvals::List(l) => l.into_iter().map(|v| (v, 1)).collect(),
        };
        let mut s = self.zero();
        for (e, _) in vals {
            let t = self.mul_(vec![e.clone(), self.func(Func::Log, &[e])?]);
            s = self.add_(vec![s, t]);
        }
        self.expand(&self.mul_(vec![self.integer(-1), s]))
    }
    fn density_fidelity(&self, s1: &Expr, s2: &Expr) -> Result<Expr> {
        let rep = |s: &Expr| -> Result<Expr> {
            if is(s, QRole::Density) {
                self.represent(s, &Opts::new())
            } else {
                Ok(s.clone())
            }
        };
        let (a, b) = (rep(s1)?, rep(s2)?);
        let (Some(ma), Some(mb)) = (as_matrix(&a), as_matrix(&b)) else {
            return Err(Error::InvalidArgument(
                "state1 and state2 must be of type Density or Matrix".into(),
            ));
        };
        if (ma.rows, ma.cols) != (mb.rows, mb.cols) && ma.is_square() {
            return Err(Error::InvalidArgument(
                "The dimensions of both args should be equal and the matrix obtained should be a square matrix".into(),
            ));
        }
        let half = self.rational(1, 2)?;
        let sqrt_of = |m: &Matrix| -> Result<Expr> {
            match self.matrix_pow_expr(m, &half, None).map_err(Error::from)? {
                bela_matrix::MatrixPow::Matrix(r) => Ok(self.mat(&r)),
                bela_matrix::MatrixPow::Unevaluated(e) => Ok(e),
            }
        };
        let sqrt1 = sqrt_of(&ma)?;
        let s1 = as_matrix(&sqrt1).ok_or_else(|| Error::Type("Expected a matrix".into()))?;
        let prod = self.matrix_mul(&self.matrix_mul(&s1, &mb), &s1);
        let t = self.q_role_new(QRole::Tr, vec![sqrt_of(&prod)?])?;
        self.doit(&t)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumDensityContextInternal {
    /// `Density._eval_args(args)`: each a `(state, prob)` pair.
    fn density_args(&self, args: &[Expr]) -> Result<()>;
    /// `Density._generate_outer_prod(arg1, arg2)`.
    fn density_outer(&self, a1: &Expr, a2: &Expr) -> Result<Expr>;
    /// The `indices` option as integers.
    fn trace_indices(&self, opts: &Opts) -> Result<Vec<i64>>;
    /// `Qubit._reduced_density(matrix, qubit)`.
    fn reduced_density(&self, m: &Expr, qubit: i64) -> Result<Matrix>;
    /// `Qubit._eval_trace(bra, indices=...)`: the partial trace of the
    /// outer product `|self><bra|` over the qubits `indices`.
    fn qubit_eval_trace(&self, ket: &Expr, bra: &Expr, opts: &Opts) -> Result<Expr>;
    /// `Density._eval_trace(indices=...)`.
    fn density_trace(&self, e: &Expr, opts: &Opts) -> Result<Expr>;
    /// The built-in methods of `Density`.
    fn density_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
}

impl QuantumDensityContextInternal for crate::Context {
    fn density_args(&self, args: &[Expr]) -> Result<()> {
        for a in args {
            let pair = matches!(a.node(), Node::Compound(Compound::Tuple, x) if x.len() == 2);
            if !pair {
                return Err(Error::InvalidArgument(
                    "Each argument should be of form [state,prob] or ( state, prob )".into(),
                ));
            }
        }
        Ok(())
    }
    fn density_outer(&self, a1: &Expr, a2: &Expr) -> Result<Expr> {
        let (c1, nc1) = args_cnc(a1);
        let (c2, nc2) = args_cnc(a2);
        if nc1.is_empty() || nc2.is_empty() {
            return Err(Error::InvalidArgument(
                "Atleast one-pair of Non-commutative instance required for outer product.".into(),
            ));
        }
        let op = self.mul_(vec![self.mul_(nc1), self.q_dagger(&self.mul_(nc2))?]);
        Ok(self.mul_(vec![self.mul_(c1), self.mul_(c2), op]))
    }
    fn trace_indices(&self, opts: &Opts) -> Result<Vec<i64>> {
        let items: Vec<Expr> = match opt(opts, "indices") {
            Some(QArg::Expr(t)) => match t.node() {
                Node::Compound(Compound::Tuple, a) => a.to_vec(),
                _ => vec![t.clone()],
            },
            Some(QArg::List(v)) => v.iter().filter_map(QArg::sympified).collect(),
            Some(QArg::Int(i)) => vec![self.integer(*i)],
            _ => vec![],
        };
        items
            .iter()
            .map(|x| {
                super::qubit::int_of(x)
                    .ok_or_else(|| Error::Type("int() argument must be a number".into()))
            })
            .collect()
    }
    fn reduced_density(&self, m: &Expr, qubit: i64) -> Result<Matrix> {
        let old = self.represent(m, &Opts::new())?;
        let old = as_matrix(&old).ok_or_else(|| Error::Type("Expected a matrix".into()))?;
        let new_size = old.cols / 2;
        let mut new = Matrix::zeros(self, new_size, new_size);
        let f = |j: usize, k: usize| -> usize {
            let q = qubit as usize;
            ((j >> q) << (1 + q)) + (j & ((1 << q) - 1)) + (k << q)
        };
        for i in 0..new_size {
            for j in 0..new_size {
                for k in 0..2 {
                    let (col, row) = (f(j, k), f(i, k));
                    let v = self.add_(vec![new.get(i, j).clone(), old.get(row, col).clone()]);
                    new.data[i * new_size + j] = v;
                }
            }
        }
        Ok(new)
    }
    fn qubit_eval_trace(&self, ket: &Expr, bra: &Expr, opts: &Opts) -> Result<Expr> {
        let mut idx = self.trace_indices(opts)?;
        let n = self.q_label(ket)?.len();
        if idx.is_empty() {
            idx = (0..n as i64).collect();
        }
        idx.sort();
        let mut m = self.mul_(vec![ket.clone(), bra.clone()]);
        for i in idx.iter().rev() {
            m = self.mat(&self.reduced_density(&m, *i)?);
        }
        if idx.len() == n {
            let mm = as_matrix(&m).ok_or_else(|| Error::Type("Expected a matrix".into()))?;
            return Ok(mm.data[0].clone());
        }
        self.matrix_to_density(&m)
    }
    fn density_trace(&self, e: &Expr, opts: &Opts) -> Result<Expr> {
        let indices = match opt(opts, "indices") {
            Some(QArg::Expr(t)) => t.clone(),
            Some(q @ QArg::List(_)) => super::qexpr::qsympify(q.clone())?,
            _ => self.tuple(&[])?,
        };
        let t = self.q_role_new(QRole::Tr, vec![self.density_doit(e)?, indices])?;
        self.doit(&t)
    }
    fn density_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        if role != QRole::Density {
            return None;
        }
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        let nth = |k: usize| -> Result<Expr> {
            let i = args
                .first()
                .and_then(|a| match a {
                    QArg::Int(i) => Some(*i),
                    QArg::Expr(x) => super::qubit::int_of(x),
                    _ => None,
                })
                .ok_or_else(|| Error::Type("index must be an integer".into()))?;
            let n = e.args().len() as i64;
            let i = if i < 0 { i + n } else { i };
            let pair = e
                .args()
                .get(i as usize)
                .filter(|_| i >= 0)
                .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
            Ok(pair.args()[k].clone())
        };
        match name {
            "states" | "probs" => {
                let k = usize::from(name == "probs");
                let items: Vec<Expr> = e.args().iter().map(|p| p.args()[k].clone()).collect();
                ex(self.tuple(&items))
            }
            "get_state" => ex(nth(0)),
            "get_prob" => ex(nth(1)),
            "apply_op" => ex(self.density_apply_op(e, args.first()?.expr()?)),
            "doit" => ex(self.density_doit(e)),
            "_represent" => ex((|| {
                let d = self.density_doit(e)?;
                self.represent(&d, opts)
            })()),
            "_eval_trace" => ex(self.density_trace(e, opts)),
            "entropy" => ex(self.density_entropy(e)),
            _ => None,
        }
    }
}
