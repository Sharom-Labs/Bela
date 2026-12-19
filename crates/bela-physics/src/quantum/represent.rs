//! `represent` (`represent.py`) and the matrix utilities it uses
//! (`matrixutils.py`): quantum expressions as matrices in a basis.
//! Matrices are `ImmutableDenseMatrix` nodes here; the Python function
//! returns a mutable `Matrix` as SymPy's does.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::qexpr::is_not_implemented;
use super::registry::{Opts, QArg, QRole, info, is, opt, pop_opt, set_opt};
use crate::error::Error;
use crate::matrix_data::Matrix;
use crate::order::sympy_args;
use crate::{Expr, Func, Node, Result};
use bela_core::matrix_node as immutable;

thread_local! {
    /// Whether the representation being computed used an immutable
    /// matrix (a `UGate`'s, or one a user's `_represent_*` method
    /// returned): SymPy's matrix operations give the class of the
    /// highest-priority operand, so the result is then immutable too.
    static IMMUTABLE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Whether the scoped state is at its default (a parallel region started
/// otherwise runs serially, see `crate::par`).
pub(crate) fn at_default() -> bool {
    IMMUTABLE.get().is_none()
}

/// Tracks whether the representation being computed used an immutable
/// matrix. When dropped (also by an error or a panic) the enclosing
/// tracking, if any, resumes and learns what this one noted.
struct Tracking {
    outer: Option<bool>,
}

impl Tracking {
    fn enter() -> Tracking {
        crate::install();
        Tracking {
            outer: IMMUTABLE.replace(Some(false)),
        }
    }
    fn immutable(&self) -> bool {
        IMMUTABLE.get() == Some(true)
    }
}

impl Drop for Tracking {
    fn drop(&mut self) {
        IMMUTABLE.set(self.outer.map(|outer| outer || self.immutable()));
    }
}

/// Note that the representation being computed used the immutable
/// matrix `m` (anything else is ignored, as is a note nobody tracks).
pub fn note_immutable(m: &Expr) {
    if IMMUTABLE.get() == Some(false)
        && bela_matrices::expressions::class(m).is_some()
        && as_matrix(m).is_some()
    {
        IMMUTABLE.set(Some(true));
    }
}

/// The matrix of a matrix node.
pub(crate) fn as_matrix(e: &Expr) -> Option<Matrix> {
    if bela_matrices::expressions::class(e).is_some() {
        immutable::to_matrix(e).ok()
    } else {
        None
    }
}

/// Whether `e` is a dense matrix (`Matrix` or `ImmutableMatrix`).
pub(crate) fn is_dense_matrix(e: &Expr) -> bool {
    matches!(
        bela_matrices::expressions::class(e),
        Some(bela_matrices::expressions::MatClass::ImmutableDenseMatrix)
    )
}

fn shape_error(what: &str, a: &Matrix, b: &Matrix) -> Error {
    Error::Shape(format!(
        "Matrix size mismatch: ({}, {}) {what} ({}, {}).",
        a.rows, a.cols, b.rows, b.cols
    ))
}

/// Whether an error is Python's `TypeError`.
fn is_type_error(e: &Error) -> bool {
    match e {
        Error::Type(_) => true,
        Error::Foreign(f) => f.kind() == crate::error::foreign::ExceptionKind::Type,
        _ => false,
    }
}

#[cfg(test)]
mod matrix_tensor_tests {
    use super::*;
    use crate::Context;

    #[test]
    fn empty_tensor_product_reports_index_error_without_panicking() {
        let c = Context::new();
        assert!(matches!(
            c.matrix_tensor_product(&[]),
            Err(Error::Index(ref message)) if message == "tuple index out of range"
        ));
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumRepresentContext {
    /// `matrix_tensor_product(*matrices)` (`_sympy_tensor_product`).
    fn matrix_tensor_product(&self, ms: &[Expr]) -> Result<Expr>;
    /// `represent(expr, **options)`, and whether a matrix result is
    /// SymPy's `ImmutableMatrix` (rather than a mutable `Matrix`).
    fn represent_tracked(&self, expr: &Expr, opts: &Opts) -> Result<(Expr, bool)>;
    /// `represent(expr, **options)`.
    fn represent(&self, expr: &Expr, opts: &Opts) -> Result<Expr>;
    /// `integrate_result(orig_expr, result, **options)`.
    fn integrate_result(&self, orig: &Expr, result: Expr, opts: &Opts) -> Result<Expr>;
    /// `get_basis(expr, basis=..., replace_none=...)`.
    fn get_basis(&self, expr: &Expr, opts: &Opts) -> Result<Option<QArg>>;
    /// `enumerate_states(state, start, num)` (`start` an index) or
    /// `enumerate_states(state, index_list)`; `[]` when the state can't be
    /// enumerated.
    fn enumerate_states(
        &self,
        state: &Expr,
        start: Option<i64>,
        indices: &[i64],
        num: usize,
    ) -> Result<Vec<Expr>>;
    /// `rep_innerproduct(expr, **options)`.
    fn rep_innerproduct(&self, expr: &Expr, opts: &Opts) -> Result<Expr>;
    /// `rep_expectation(expr, **options)`.
    fn rep_expectation(&self, expr: &Expr, opts: &Opts) -> Result<Expr>;
}

impl QuantumRepresentContext for crate::Context {
    fn matrix_tensor_product(&self, ms: &[Expr]) -> Result<Expr> {
        if ms.is_empty() {
            return Err(Error::Index("tuple index out of range".into()));
        }
        let mats = ms
            .iter()
            .map(|m| {
                if let Some(matrix) = as_matrix(m) {
                    return Ok(matrix);
                }
                // Source uses repr(matrices), not the invalid member.
                // A Python tuple keeps each Float's top-level precision.
                let body = ms
                    .iter()
                    .map(|e| {
                        if let Node::Opaque(class, _) = e.node()
                            && let Some(text) = class.def().python_repr(e)
                        {
                            return text;
                        }
                        crate::display::to_str_checked(e)
                    })
                    .collect::<Result<Vec<_>>>()?
                    .join(", ");
                let comma = if ms.len() == 1 { "," } else { "" };
                Err(Error::Type(format!(
                    "Sequence of Matrices expected, got: ({body}{comma})"
                )))
            })
            .collect::<Result<Vec<_>>>()?;
        let mut start = mats.last().cloned().unwrap();
        for current in mats[..mats.len() - 1].iter().rev() {
            let (r, c) = (current.rows, current.cols);
            let (sr, sc) = (start.rows, start.cols);
            let mut data = Vec::with_capacity(r * c * sr * sc);
            for i in 0..r {
                for k in 0..sr {
                    for j in 0..c {
                        for l in 0..sc {
                            data.push(
                                self.mul_(vec![current.get(i, j).clone(), start.get(k, l).clone()]),
                            );
                        }
                    }
                }
            }
            start = Matrix::new(r * sr, c * sc, data);
        }
        Ok(self.mat(&start))
    }
    fn represent_tracked(&self, expr: &Expr, opts: &Opts) -> Result<(Expr, bool)> {
        let tracking = Tracking::enter();
        let r = self.represent(expr, opts)?;
        Ok((r, tracking.immutable()))
    }
    fn represent(&self, expr: &Expr, opts: &Opts) -> Result<Expr> {
        let mut opts = opts.clone();
        let format = match opt(&opts, "format") {
            Some(QArg::Str(s)) => s.clone(),
            _ => "sympy".into(),
        };
        if format != "sympy" {
            return Err(Error::NotImplemented(format!(
                "represent with format={format}"
            )));
        }
        if is(expr, QRole::QExpr) && !is(expr, QRole::OuterProduct) {
            set_opt(&mut opts, "replace_none", QArg::Bool(false));
            if let Some(b) = self.get_basis(expr, &opts)? {
                set_opt(&mut opts, "basis", b);
            }
            return match self.q_represent_method(expr, &opts) {
                Err(err) if is_not_implemented(&err) => {
                    set_opt(&mut opts, "replace_none", QArg::Bool(true));
                    if is(expr, QRole::KetBase) || is(expr, QRole::BraBase) {
                        match self.rep_innerproduct(expr, &opts) {
                            Err(e2) if is_not_implemented(&e2) => {
                                Err(Error::NotImplementedObject(Box::new(err)))
                            }
                            r => r,
                        }
                    } else if is(expr, QRole::Operator) {
                        match self.rep_expectation(expr, &opts) {
                            Err(e2) if is_not_implemented(&e2) => {
                                Err(Error::NotImplementedObject(Box::new(err)))
                            }
                            r => r,
                        }
                    } else {
                        Err(Error::NotImplementedObject(Box::new(err)))
                    }
                }
                r => r,
            };
        }
        match expr.node() {
            Node::Add(_) => {
                let a = sympy_args(expr);
                let mut result = self.represent(&a[0], &opts)?;
                for x in &a[1..] {
                    let r = self.represent(x, &opts)?;
                    result = self.rep_add(&result, &r)?;
                }
                return Ok(result);
            }
            Node::Pow([b, x]) => {
                let b = self.represent(b, &opts)?;
                return self.rep_pow(&b, x);
            }
            Node::Func(Func::Adjoint, a) => {
                let r = self.represent(&a[0], &opts)?;
                return self.rep_dagger(&r);
            }
            _ => {}
        }
        if is(expr, QRole::TensorProduct) {
            let args = expr
                .args()
                .iter()
                .map(|a| self.represent(a, &opts))
                .collect::<Result<Vec<_>>>()?;
            return self.q_role_new(QRole::TensorProduct, args);
        }
        if is(expr, QRole::Commutator) || is(expr, QRole::AntiCommutator) {
            let (a, b) = (&expr.args()[0], &expr.args()[1]);
            let ab = self.mul_(vec![a.clone(), b.clone()]);
            let ba = self.mul_(vec![b.clone(), a.clone()]);
            let e = if is(expr, QRole::Commutator) {
                self.sub_(&ab, &ba)
            } else {
                self.add_(vec![ab, ba])
            };
            return self.represent(&e, &opts);
        }
        let is_mul = matches!(expr.node(), Node::Mul(_));
        if !(is_mul || is(expr, QRole::OuterProduct) || is(expr, QRole::InnerProduct)) {
            return Ok(expr.clone());
        }
        let mut index = match opt(&opts, "index") {
            Some(QArg::Int(i)) => i + 1,
            _ => 1,
        };
        let mut unities: Vec<QArg> = match opt(&opts, "unities") {
            Some(QArg::List(v)) => v.clone(),
            _ => vec![],
        };
        let args = if is_mul {
            sympy_args(expr)
        } else {
            expr.args().to_vec()
        };
        set_opt(&mut opts, "index", QArg::Int(index));
        set_opt(&mut opts, "unities", QArg::List(unities.clone()));
        let mut result = self.represent(args.last().unwrap(), &opts)?;
        let mut last = args.last().unwrap().clone();
        for arg in args[..args.len() - 1].iter().rev() {
            if is(&last, QRole::Operator) {
                index += 1;
                unities.push(QArg::Int(index));
            } else if is(&last, QRole::BraBase) && is(arg, QRole::KetBase) {
                index += 1;
            } else if is(&last, QRole::KetBase)
                && (is(arg, QRole::Operator) || is(arg, QRole::BraBase))
            {
                unities.push(QArg::Int(index));
            }
            set_opt(&mut opts, "index", QArg::Int(index));
            set_opt(&mut opts, "unities", QArg::List(unities.clone()));
            let next = self.represent(arg, &opts)?;
            result = self.rep_mul(&next, &result)?;
            last = arg.clone();
        }
        let result = self.flatten_scalar(result);
        self.integrate_result(expr, result, &opts)
    }
    fn integrate_result(&self, orig: &Expr, result: Expr, opts: &Opts) -> Result<Expr> {
        // `if not isinstance(result, Expr)`: the representations are
        // mutable matrices in SymPy, not expressions.
        if as_matrix(&result).is_some() {
            return Ok(result);
        }
        let mut opts = opts.clone();
        set_opt(&mut opts, "replace_none", QArg::Bool(true));
        let basis = match opt(&opts, "basis").cloned() {
            None => {
                let arg = orig.args().last().cloned().unwrap_or_else(|| orig.clone());
                let mut o = opts.clone();
                pop_opt(&mut o, "basis");
                self.get_basis(&arg, &o)?
            }
            Some(QArg::Expr(b)) if is(&b, QRole::StateBase) => Some(QArg::Expr(b)),
            Some(_) => self.get_basis(orig, &opts)?,
        };
        let Some(QArg::Expr(basis)) = basis else {
            return Ok(result);
        };
        let unities: Vec<i64> = match pop_opt(&mut opts, "unities") {
            Some(QArg::List(v)) => v
                .iter()
                .filter_map(|x| match x {
                    QArg::Int(i) => Some(*i),
                    _ => None,
                })
                .collect(),
            _ => vec![],
        };
        if unities.is_empty() {
            return Ok(result);
        }
        let kets = self.enumerate_states(&basis, None, &unities, unities.len())?;
        let mut result = result;
        for k in &kets {
            let coord = self.q_label(k)?[0].clone();
            if self.free_symbols(&result).contains(&coord) {
                let op = match self.state_to_operators(&QArg::Expr(basis.clone()))? {
                    QArg::Expr(op) => op,
                    _ => return Err(Error::Attribute("hilbert_space".into())),
                };
                let space = self.q_hilbert_space(&op)?;
                let interval = &space.args()[0];
                let (start, end) = (interval.args()[0].clone(), interval.args()[1].clone());
                result = self.integrate_limits(&result, &[self.tuple(&[coord, start, end])?])?;
            }
        }
        Ok(result)
    }
    fn get_basis(&self, expr: &Expr, opts: &Opts) -> Result<Option<QArg>> {
        let basis = opt(opts, "basis").cloned().unwrap_or(QArg::None);
        let replace_none = !matches!(opt(opts, "replace_none"), Some(QArg::Bool(false)));
        match &basis {
            QArg::None if !replace_none => Ok(None),
            QArg::None => {
                if let Some(i) = info(expr) {
                    if i.is(QRole::KetBase) {
                        return self.make_default(&i.class).map(Some);
                    }
                    if i.is(QRole::BraBase) {
                        let d = self.q_dual_class(&i)?;
                        return self.make_default(&d).map(Some);
                    }
                    if i.is(QRole::Operator) {
                        return self.operators_to_state(&QArg::Expr(expr.clone()));
                    }
                }
                Ok(None)
            }
            QArg::Expr(b) if is(b, QRole::Operator) => self.operator_basis(&basis),
            QArg::Class(c)
                if super::registry::class_info(c).is_some_and(|i| i.is(QRole::Operator)) =>
            {
                self.operator_basis(&basis)
            }
            QArg::Expr(b) if is(b, QRole::StateBase) => Ok(Some(basis.clone())),
            QArg::Class(c)
                if super::registry::class_info(c).is_some_and(|i| i.is(QRole::StateBase)) =>
            {
                self.make_default(c).map(Some)
            }
            _ => Ok(None),
        }
    }
    fn enumerate_states(
        &self,
        state: &Expr,
        start: Option<i64>,
        indices: &[i64],
        num: usize,
    ) -> Result<Vec<Expr>> {
        if !is(state, QRole::StateBase) {
            return Err(Error::Type("First argument is not a state!".into()));
        }
        let mut opts = Opts::new();
        match start {
            Some(s) => set_opt(&mut opts, "start_index", QArg::Int(s)),
            None => set_opt(
                &mut opts,
                "index_list",
                QArg::List(indices.iter().map(|i| QArg::Int(*i)).collect()),
            ),
        }
        match self.q_method(state, "_enumerate_state", &[QArg::Int(num as i64)], &opts) {
            Some(Ok(QArg::List(v))) => {
                Ok(v.into_iter().filter_map(|x| x.expr().cloned()).collect())
            }
            Some(Ok(_)) => Ok(vec![]),
            Some(Err(err)) if is_not_implemented(&err) => Ok(vec![]),
            Some(Err(err)) => Err(err),
            None => Ok(vec![]),
        }
    }
    fn rep_innerproduct(&self, expr: &Expr, opts: &Opts) -> Result<Expr> {
        if !(is(expr, QRole::KetBase) || is(expr, QRole::BraBase)) {
            return Err(Error::Type("expr passed is not a Bra or Ket".into()));
        }
        let basis = match self.get_basis(expr, opts)? {
            Some(QArg::Expr(b)) if is(&b, QRole::StateBase) => b,
            _ => {
                return Err(Error::NotImplemented(
                    "Can't form this representation!".into(),
                ));
            }
        };
        let index = match opt(opts, "index") {
            Some(QArg::Int(i)) => *i,
            _ => 1,
        };
        let kets = self.enumerate_states(&basis, Some(index), &[], 2)?;
        let get = |k: usize| {
            kets.get(k)
                .cloned()
                .ok_or_else(|| Error::Index("list index out of range".into()))
        };
        let (bra, ket) = if is(expr, QRole::BraBase) {
            let k0 = get(0)?;
            let ket = if self.q_dual(&k0)? == *expr {
                get(1)?
            } else {
                k0
            };
            (expr.clone(), ket)
        } else {
            let k0 = get(0)?;
            let bra = if k0 == *expr {
                self.q_dual(&get(1)?)?
            } else {
                self.q_dual(&k0)?
            };
            (bra, expr.clone())
        };
        let prod = self.q_role_new(QRole::InnerProduct, vec![bra, ket])?;
        self.doit(&prod)
    }
    fn rep_expectation(&self, expr: &Expr, opts: &Opts) -> Result<Expr> {
        let index = match opt(opts, "index") {
            Some(QArg::Int(i)) => *i,
            _ => 1,
        };
        if !is(expr, QRole::Operator) {
            return Err(Error::Type(
                "The passed expression is not an operator".into(),
            ));
        }
        let basis = match self.get_basis(expr, opts)? {
            Some(QArg::Expr(b)) if is(&b, QRole::StateBase) => b,
            _ => {
                return Err(Error::NotImplemented(
                    "Could not get basis kets for this operator".into(),
                ));
            }
        };
        let kets = self.enumerate_states(&basis, Some(index), &[], 2)?;
        let get = |k: usize| {
            kets.get(k)
                .cloned()
                .ok_or_else(|| Error::Index("list index out of range".into()))
        };
        let bra = self.q_dual(&get(1)?)?;
        let ket = get(0)?;
        self.qapply(&self.mul_(vec![bra, expr.clone(), ket]), &Opts::new())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumRepresentContextInternal {
    fn mat(&self, m: &Matrix) -> Expr;
    /// `a + b` of scalars or matrices.
    fn rep_add(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `a * b` of scalars or matrices.
    fn rep_mul(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `m ** exp`.
    fn rep_pow(&self, m: &Expr, exp: &Expr) -> Result<Expr>;
    /// `Dagger(m)` of a scalar or a matrix (its conjugate transpose).
    fn rep_dagger(&self, m: &Expr) -> Result<Expr>;
    /// `flatten_scalar(e)`: a 1x1 matrix as its entry.
    fn flatten_scalar(&self, e: Expr) -> Expr;
    /// `expr._represent(**options)`.
    fn q_represent_method(&self, e: &Expr, opts: &Opts) -> Result<Expr>;
    /// The built-in `_represent` methods.
    fn represent_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        opts: &Opts,
    ) -> Option<Result<QArg>>;
    /// `_make_default(cls)`: a default instance, else the class.
    fn make_default(&self, class: &crate::opaque::OpaqueClass) -> Result<QArg>;
    fn operator_basis(&self, basis: &QArg) -> Result<Option<QArg>>;
    /// `operators_to_state(op)`, `None` for no state.
    fn operators_to_state(&self, op: &QArg) -> Result<Option<QArg>>;
    /// `_enumerate_continuous_1D(state, num_states, **options)`.
    fn enumerate_continuous_1d(&self, state: &Expr, num: i64, opts: &Opts) -> Result<Vec<Expr>>;
}

impl QuantumRepresentContextInternal for crate::Context {
    fn mat(&self, m: &Matrix) -> Expr {
        immutable::from_matrix(self, m)
    }
    fn rep_add(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        match (as_matrix(a), as_matrix(b)) {
            (Some(x), Some(y)) => {
                if (x.rows, x.cols) != (y.rows, y.cols) {
                    return Err(shape_error("+", &x, &y));
                }
                Ok(self.mat(&self.matrix_add(&x, &y)))
            }
            (None, None) => Ok(self.add_(vec![a.clone(), b.clone()])),
            _ => Err(Error::Type(format!(
                "cannot add {} and {}",
                super::qexpr::class_name(a),
                super::qexpr::class_name(b)
            ))),
        }
    }
    fn rep_mul(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        match (as_matrix(a), as_matrix(b)) {
            (Some(x), Some(y)) => {
                if x.cols != y.rows {
                    return Err(shape_error("*", &x, &y));
                }
                Ok(self.mat(&self.matrix_mul(&x, &y)))
            }
            (Some(x), None) => Ok(self.mat(&self.matrix_scalar_mul(&x, b, false))),
            (None, Some(y)) => Ok(self.mat(&self.matrix_scalar_mul(&y, a, true))),
            (None, None) => Ok(self.mul_(vec![a.clone(), b.clone()])),
        }
    }
    fn rep_pow(&self, m: &Expr, exp: &Expr) -> Result<Expr> {
        match (as_matrix(m), exp.as_number()) {
            (Some(x), Some(crate::number::Number::Integer(n))) => {
                let r = self
                    .matrix_pow(&x, n, bela_matrix::PowMethod::Auto)
                    .map_err(Error::from)?;
                Ok(self.mat(&r))
            }
            (Some(_), _) => Err(Error::NotImplemented(
                "Matrix powers with symbolic exponents".into(),
            )),
            _ => Ok(self.pow_(m, exp)),
        }
    }
    fn rep_dagger(&self, m: &Expr) -> Result<Expr> {
        match as_matrix(m) {
            Some(x) => {
                let t = x.transpose();
                let data = t.data.iter().map(|e| self.conjugate_(e)).collect();
                Ok(self.mat(&Matrix::new(t.rows, t.cols, data)))
            }
            None => self.q_dagger(m),
        }
    }
    fn flatten_scalar(&self, e: Expr) -> Expr {
        match as_matrix(&e) {
            Some(m) if m.rows == 1 && m.cols == 1 => m.data[0].clone(),
            _ => e,
        }
    }
    fn q_represent_method(&self, e: &Expr, opts: &Opts) -> Result<Expr> {
        match self.q_method(e, "_represent", &[], opts) {
            Some(r) => match r? {
                QArg::Expr(x) => Ok(x),
                _ => Err(Error::Type("_represent must return an expression".into())),
            },
            None => Err(Error::NotImplemented("_represent".into())),
        }
    }
    fn represent_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        match (role, name) {
            (QRole::BraBase, "_represent") => Some((|| {
                let d = self.q_dual(e)?;
                let r = self.q_represent_method(&d, opts)?;
                Ok(QArg::Expr(self.rep_dagger(&r)?))
            })()),
            (QRole::QExpr, "_represent") => Some((|| {
                let mut opts = opts.clone();
                let basis = pop_opt(&mut opts, "basis").unwrap_or(QArg::None);
                let r = if matches!(basis, QArg::None) {
                    self.q_method(e, "_represent_default_basis", &[], &opts)
                        .unwrap_or_else(|| Err(Error::NotImplemented("_represent".into())))?
                } else {
                    self.q_dispatch(e, "_represent", &basis, &opts)?
                };
                match r {
                    QArg::Expr(_) => Ok(r),
                    _ => Err(Error::Type(
                        "Expected sympy/numpy/scipy.sparse matrix, got: None".into(),
                    )),
                }
            })()),
            (QRole::QExpr, "_represent_default_basis") => Some(Err(Error::NotImplemented(
                "This object does not have a default basis".into(),
            ))),
            (QRole::IdentityOperator, "_represent_default_basis") => Some((|| {
                let n = e
                    .args()
                    .first()
                    .cloned()
                    .unwrap_or_else(|| self.special(crate::Special::Infinity));
                let infinite =
                    n.is_zero() || matches!(n.node(), Node::Special(crate::Special::Infinity));
                if infinite {
                    return Err(Error::NotImplemented(
                        "Cannot represent infinite dimensional identity operator as a matrix"
                            .into(),
                    ));
                }
                if let Some(QArg::Str(f)) = opt(opts, "format")
                    && f != "sympy"
                {
                    return Err(Error::NotImplemented(format!(
                        "Representation in format {f} not implemented."
                    )));
                }
                let size = n
                    .as_number()
                    .and_then(|x| x.as_integer())
                    .and_then(|i| i.to_i64())
                    .ok_or_else(|| Error::Type("eye needs an integer size".into()))?;
                Ok(QArg::Expr(self.mat(&Matrix::eye(self, size as usize))))
            })()),
            _ => None,
        }
    }
    fn make_default(&self, class: &crate::opaque::OpaqueClass) -> Result<QArg> {
        let r = match super::registry::class_info(class) {
            Some(i) if i.defines("__new__") => match super::registry::host() {
                Some(h) => h.construct(class, &[]),
                None => Err(Error::Type("no host".into())),
            },
            _ => self.q_new(class, vec![]),
        };
        match r {
            Ok(x) => Ok(QArg::Expr(x)),
            Err(err) if is_type_error(&err) => Ok(QArg::Class(class.clone())),
            Err(err) => Err(err),
        }
    }
    fn operator_basis(&self, basis: &QArg) -> Result<Option<QArg>> {
        match self.operators_to_state(basis)? {
            None => Ok(None),
            Some(QArg::Expr(s)) if is(&s, QRole::StateBase) => Ok(Some(QArg::Expr(s))),
            Some(QArg::Class(c)) => self.make_default(&c).map(Some),
            other => Ok(other),
        }
    }
    fn operators_to_state(&self, op: &QArg) -> Result<Option<QArg>> {
        self.operators_to_state_opt(op)
    }
    fn enumerate_continuous_1d(&self, state: &Expr, num: i64, opts: &Opts) -> Result<Vec<Expr>> {
        let class = match state.node() {
            Node::Opaque(c, _) => c.clone(),
            _ => return Err(Error::Type("not a state".into())),
        };
        let mut index_list: Vec<i64> = match opt(opts, "index_list") {
            Some(QArg::List(v)) => v
                .iter()
                .filter_map(|x| match x {
                    QArg::Int(i) => Some(*i),
                    QArg::Expr(e) => e.as_number().and_then(|n| n.as_integer()?.to_i64()),
                    _ => None,
                })
                .collect(),
            _ => vec![],
        };
        if index_list.is_empty() {
            let start = match opt(opts, "start_index") {
                Some(QArg::Int(i)) => *i,
                _ => 1,
            };
            index_list = (start..start + num).collect();
        }
        let label = crate::display::to_str(&state.args()[0]);
        index_list
            .iter()
            .map(|ind| self.q_new(&class, vec![self.symbol(&format!("{label}_{ind}"))]))
            .collect()
    }
}
