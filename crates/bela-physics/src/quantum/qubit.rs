//! Qubits (`qubit.py`): `Qubit`, `QubitBra`, `IntQubit`, `IntQubitBra`,
//! their construction, inner products and representation, and the
//! conversions between qubits and matrices.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::qexpr::class_name;
use super::registry::{Opts, QArg, QInfo, QRole, class_info, is, opt};
use super::{QErrorKind, q_error};
use crate::display::to_str;
use crate::error::Error;
use crate::matrix_data::Matrix;
use crate::opaque::OpaqueClass;
use crate::{Expr, Node, Result};

/// The value of an integer expression.
pub fn int_of(e: &Expr) -> Option<i64> {
    e.as_number()
        .and_then(|n| n.as_integer())
        .and_then(|i| i.to_i64())
}

/// An integer argument (`int` or `Integer`).
fn qarg_int(a: &QArg) -> Option<i64> {
    match a {
        QArg::Int(i) => Some(*i),
        QArg::Expr(e) => int_of(e),
        _ => None,
    }
}

/// Python's `int.bit_length()` (mpmath's `bitcount`) of `|n|`.
fn bitcount(n: i64) -> u32 {
    64 - n.unsigned_abs().leading_zeros()
}

/// The Python type of an argument, as `type(a)` prints.
fn py_type(a: &QArg) -> String {
    let name = match a {
        QArg::None => "NoneType".to_string(),
        QArg::Str(_) => "str".into(),
        QArg::Int(_) => "int".into(),
        QArg::Float(_) => "float".into(),
        QArg::Bool(_) => "bool".into(),
        QArg::List(_) => "tuple".into(),
        QArg::Set(_) => "set".into(),
        QArg::Class(_) => "type".into(),
        QArg::Object(_) | QArg::Foreign(_) => "object".into(),
        QArg::Expr(e) => return format!("<class '{}'>", sympy_class_path(e)),
    };
    format!("<class '{name}'>")
}

fn sympy_class_path(e: &Expr) -> String {
    let name = class_name(e);
    let module = match e.node() {
        Node::Symbol(_) => "sympy.core.symbol",
        Node::Number(_) => "sympy.core.numbers",
        _ => "sympy.core",
    };
    format!("{module}.{name}")
}

/// A float zero (falsy as `0` is).
fn is_float_zero(e: &Expr) -> bool {
    matches!(e.as_number(), Some(n @ crate::number::Number::Float(_)) if n.is_zero())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait QuantumQubitContext {
    /// `Qubit(*args, **kwargs)` (`QExpr.__new__` with the qubit
    /// `_eval_args`).
    fn qubit_new(&self, class: &OpaqueClass, args: &[QArg], opts: &Opts) -> Result<Expr>;
    /// `qubits.flip(*bits)`.
    fn qubit_flip(&self, q: &Expr, bits: &[Expr]) -> Result<Expr>;
    /// `IntQubitState.as_int()`.
    fn qubit_as_int(&self, q: &Expr) -> Result<Expr>;
    /// `matrix_to_qubit(matrix)`.
    fn matrix_to_qubit(&self, m: &Expr) -> Result<Expr>;
    /// `measure_all(qubit, format, normalize)`: `[(state, probability)]`.
    fn measure_all(&self, q: &Expr, format: &QArg, normalize: bool) -> Result<Vec<(Expr, Expr)>>;
    /// `measure_partial(qubit, bits, format, normalize)`.
    fn measure_partial(
        &self,
        q: &Expr,
        bits: &[i64],
        format: &QArg,
        normalize: bool,
    ) -> Result<Vec<(Expr, Expr)>>;
    /// `measure_partial_oneshot(qubit, bits, format)`, `r` the random number.
    fn measure_partial_oneshot(
        &self,
        q: &Expr,
        bits: &[i64],
        format: &QArg,
        r: &Expr,
    ) -> Result<Option<Expr>>;
    /// `measure_all_oneshot(qubit, format)`, `r` the random number.
    fn measure_all_oneshot(&self, q: &Expr, format: &QArg, r: &Expr) -> Result<Expr>;
}

impl QuantumQubitContext for crate::Context {
    fn qubit_new(&self, class: &OpaqueClass, args: &[QArg], opts: &Opts) -> Result<Expr> {
        let info = class_info(class).ok_or_else(|| Error::Type("not a qubit class".into()))?;
        let mut vals = self.qubit_eval_args(&info, args, opts)?;
        if vals.is_empty() {
            let d = self.q_default_args(&info)?;
            let d: Vec<QArg> = d.into_iter().map(QArg::Expr).collect();
            vals = self.qubit_eval_args(&info, &d, &Opts::new())?;
        }
        self.q_raw(class, vals)
    }
    fn qubit_flip(&self, q: &Expr, bits: &[Expr]) -> Result<Expr> {
        let mut vals = self.q_label(q)?;
        let n = vals.len() as i64;
        for b in bits {
            let b = int_of(b).ok_or_else(|| Error::Type("int() argument".into()))?;
            let mut i = n - b - 1;
            if i < 0 {
                i += n;
            }
            if i < 0 || i >= n {
                return Err(Error::Index("list index out of range".into()));
            }
            let i = i as usize;
            vals[i] = if vals[i] == self.one() {
                self.zero()
            } else {
                self.one()
            };
        }
        let Node::Opaque(class, _) = q.node() else {
            return Err(Error::Type("not a qubit".into()));
        };
        self.q_construct(class, vals)
    }
    fn qubit_as_int(&self, q: &Expr) -> Result<Expr> {
        let mut number = self.zero();
        let mut n = self.one();
        for v in self.q_label(q)?.iter().rev() {
            number = self.add_(vec![number, self.mul_(vec![n.clone(), v.clone()])]);
            n = self.mul_(vec![n, self.integer(2)]);
        }
        Ok(number)
    }
    fn matrix_to_qubit(&self, m: &Expr) -> Result<Expr> {
        let mat = super::represent::as_matrix(m)
            .ok_or_else(|| Error::Type("Expected a matrix".into()))?;
        let (len, ket, role) = if mat.rows == 1 {
            (mat.cols, false, QRole::QubitBra)
        } else if mat.cols == 1 {
            (mat.rows, true, QRole::Qubit)
        } else {
            return Err(q_error(
                QErrorKind::QuantumError,
                format!("Matrix must be a row/column vector, got {}", to_str(m)),
            ));
        };
        if !(len as u64).is_power_of_two() {
            return Err(q_error(
                QErrorKind::QuantumError,
                format!(
                    "Matrix must be a row/column vector of size 2**nqubits, got: {}",
                    to_str(m)
                ),
            ));
        }
        let nqubits = len.trailing_zeros() as usize;
        let mut result = self.zero();
        for i in 0..len {
            let element = if ket { mat.get(i, 0) } else { mat.get(0, i) };
            if element.is_zero() || is_float_zero(element) {
                continue;
            }
            let bits: Vec<Expr> = (0..nqubits)
                .rev()
                .map(|x| self.integer(((i >> x) & 1) as i64))
                .collect();
            let q = self.q_role_new(role, bits)?;
            result = self.add_(vec![result, self.mul_(vec![element.clone(), q])]);
        }
        if matches!(result.node(), Node::Mul(_) | Node::Add(_) | Node::Pow(_)) {
            result = self.expand(&result)?;
        }
        Ok(result)
    }
    fn measure_all(&self, q: &Expr, format: &QArg, normalize: bool) -> Result<Vec<(Expr, Expr)>> {
        let mut m = self.qubit_matrix(q, format)?;
        Self::sympy_format_only(format)?;
        if normalize {
            m = self.vector_normalized(&m)?;
        }
        let size = m.rows.max(m.cols);
        let nqubits = ((size as f64).ln() / 2f64.ln()) as i64;
        let mut out = vec![];
        for i in 0..size {
            let v = &m.data[i];
            if v.is_zero() || is_float_zero(v) {
                continue;
            }
            let prob = self.mul_(vec![v.clone(), self.conjugate_(v)]);
            out.push((self.basis_qubit(i as i64, nqubits)?, prob));
        }
        Ok(out)
    }
    fn measure_partial(
        &self,
        q: &Expr,
        bits: &[i64],
        format: &QArg,
        normalize: bool,
    ) -> Result<Vec<(Expr, Expr)>> {
        let mut m = self.qubit_matrix(q, format)?;
        Self::sympy_format_only(format)?;
        if normalize {
            m = self.vector_normalized(&m)?;
        }
        let mut out = vec![];
        for outcome in self.possible_outcomes(&m, bits)? {
            let prob = self.add_(vec![self.zero(), self.outcome_prob(&outcome)]);
            if prob.is_zero() {
                continue;
            }
            let next = if normalize {
                self.vector_normalized(&outcome)?
            } else {
                outcome
            };
            out.push((self.matrix_to_qubit(&self.mat(&next))?, prob));
        }
        Ok(out)
    }
    fn measure_partial_oneshot(
        &self,
        q: &Expr,
        bits: &[i64],
        format: &QArg,
        r: &Expr,
    ) -> Result<Option<Expr>> {
        let m = self.qubit_matrix(q, format)?;
        Self::sympy_format_only(format)?;
        let m = self.vector_normalized(&m)?;
        let mut total = self.zero();
        for outcome in self.possible_outcomes(&m, bits)? {
            total = self.add_(vec![total, self.outcome_prob(&outcome)]);
            if self.prob_cmp(&total, r, false)? {
                let n = self.vector_normalized(&outcome)?;
                return self.matrix_to_qubit(&self.mat(&n)).map(Some);
            }
        }
        Ok(None)
    }
    fn measure_all_oneshot(&self, q: &Expr, format: &QArg, r: &Expr) -> Result<Expr> {
        let m = self.qubit_matrix(q, &QArg::Str("sympy".into()))?;
        Self::sympy_format_only(format)?;
        let m = self.vector_normalized(&m)?;
        let mut total = self.zero();
        let mut result = 0i64;
        for i in &m.data {
            total = self.add_(vec![total, self.mul_(vec![i.clone(), self.conjugate_(i)])]);
            if self.prob_cmp(&total, r, true)? {
                break;
            }
            result += 1;
        }
        let size = m.rows.max(m.cols);
        let nqubits = ((size as f64).log2() + 0.1) as i64;
        self.basis_qubit(result, nqubits)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait QuantumQubitContextInternal {
    /// `cls(*args)` through the class's own constructor when a user class
    /// defines `__new__`.
    fn q_construct(&self, class: &OpaqueClass, args: Vec<Expr>) -> Result<Expr>;
    /// `QubitState._eval_args(args)`.
    fn qubit_state_args(&self, args: &[QArg]) -> Result<Vec<Expr>>;
    /// `IntQubitState._eval_args_with_nqubits(number, nqubits)`.
    fn int_qubit_bits(&self, number: i64, nqubits: i64) -> Result<Vec<Expr>>;
    /// `IntQubitState._eval_args(args, nqubits=None)`.
    fn int_qubit_args(&self, args: &[QArg], nqubits: Option<&QArg>) -> Result<Vec<Expr>>;
    /// `cls._eval_args(args, **kwargs)` of a qubit class.
    fn qubit_eval_args(&self, info: &QInfo, args: &[QArg], opts: &Opts) -> Result<Vec<Expr>>;
    /// `C(2)**n`.
    fn qubit_space(&self, n: &Expr) -> Result<Expr>;
    /// The qubit values of a qubit state.
    fn qubit_values(&self, q: &Expr) -> Result<Vec<i64>>;
    /// `qubits[bit]` (`qubit_values[int(dimension - bit - 1)]`, Python
    /// indexing).
    fn qubit_getitem(&self, q: &Expr, bit: &Expr) -> Result<Expr>;
    /// `Qubit._represent_ZGate(basis, **options)`: the column vector of the
    /// state in the computational basis.
    fn qubit_represent(&self, q: &Expr, opts: &Opts) -> Result<Expr>;
    /// `Qubit._eval_innerproduct_QubitBra(bra)`.
    fn qubit_innerproduct(&self, ket: &Expr, bra: &Expr) -> Result<Expr>;
    /// The built-in methods of the qubit classes.
    fn qubit_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>>;
    /// The Hilbert space of a qubit state, `C(2)**len(args)`.
    fn qubit_hilbert_space(&self, e: &Expr) -> Result<Expr>;
    /// `m.normalized()` of a vector.
    fn vector_normalized(&self, m: &Matrix) -> Result<Matrix>;
    /// The representation of a qubit expression as a matrix.
    fn qubit_matrix(&self, q: &Expr, format: &QArg) -> Result<Matrix>;
    fn sympy_format_only(format: &QArg) -> Result<()>;
    /// `Qubit(IntQubit(i, nqubits=n))`.
    fn basis_qubit(&self, i: i64, nqubits: i64) -> Result<Expr>;
    /// `_get_possible_outcomes(m, bits)`.
    fn possible_outcomes(&self, m: &Matrix, bits: &[i64]) -> Result<Vec<Matrix>>;
    /// `(outcome.H*outcome)[0]`.
    fn outcome_prob(&self, o: &Matrix) -> Expr;
    /// `total >= r` (or `>`) of a probability and a float.
    fn prob_cmp(&self, total: &Expr, r: &Expr, strict: bool) -> Result<bool>;
}

impl QuantumQubitContextInternal for crate::Context {
    fn q_construct(&self, class: &OpaqueClass, args: Vec<Expr>) -> Result<Expr> {
        match class_info(class) {
            Some(i) if i.defines("__new__") => match super::registry::host() {
                Some(h) => h.construct(class, &args),
                None => self.q_new(class, args),
            },
            _ => self.q_new(class, args),
        }
    }
    fn qubit_state_args(&self, args: &[QArg]) -> Result<Vec<Expr>> {
        if let [QArg::Expr(q)] = args
            && is(q, QRole::QubitState)
        {
            return self.q_label(q);
        }
        let vals: Vec<Expr> = match args {
            [QArg::Str(s)] => s
                .chars()
                .map(|c| if c == '0' { self.zero() } else { self.one() })
                .collect(),
            _ => args
                .iter()
                .map(|a| match a {
                    QArg::Str(s) if s == "0" => Ok(self.zero()),
                    QArg::Str(s) if s == "1" => Ok(self.one()),
                    QArg::Str(s) => Err(Error::InvalidArgument(format!("SympifyError: {s}"))),
                    QArg::Int(i) => Ok(self.integer(*i)),
                    QArg::Bool(b) => Ok(self.boolean(*b)),
                    QArg::Expr(e) => Ok(e.clone()),
                    QArg::List(v) => {
                        let items = v
                            .iter()
                            .cloned()
                            .map(super::qexpr::qsympify)
                            .collect::<Result<Vec<_>>>()?;
                        self.tuple(&items)
                    }
                    _ => Err(Error::InvalidArgument("SympifyError".into())),
                })
                .collect::<Result<Vec<_>>>()?,
        };
        for v in &vals {
            if !(*v == self.zero() || *v == self.one()) {
                return Err(Error::InvalidArgument(format!(
                    "Qubit values must be 0 or 1, got: {}",
                    to_str(v)
                )));
            }
        }
        Ok(vals)
    }
    fn int_qubit_bits(&self, number: i64, nqubits: i64) -> Result<Vec<Expr>> {
        let need = bitcount(number) as i64;
        if nqubits < need {
            return Err(Error::InvalidArgument(format!(
                "cannot represent {number} with {nqubits} bits"
            )));
        }
        let bits: Vec<QArg> = (0..nqubits)
            .rev()
            .map(|i| QArg::Int((number >> i.min(63)) & 1))
            .collect();
        self.qubit_state_args(&bits)
    }
    fn int_qubit_args(&self, args: &[QArg], nqubits: Option<&QArg>) -> Result<Vec<Expr>> {
        if let [QArg::Expr(q)] = args
            && is(q, QRole::QubitState)
        {
            return self.qubit_state_args(args);
        }
        let ints: Option<Vec<i64>> = args.iter().map(qarg_int).collect();
        let Some(ints) = ints else {
            let types: Vec<String> = args.iter().map(py_type).collect();
            let t = if types.len() == 1 {
                format!("({},)", types[0])
            } else {
                format!("({})", types.join(", "))
            };
            return Err(Error::InvalidArgument(format!(
                "values must be integers, got ({t})"
            )));
        };
        if let Some(n) = nqubits.filter(|n| !matches!(n, QArg::None)) {
            let Some(n) = qarg_int(n) else {
                return Err(Error::InvalidArgument(format!(
                    "nqubits must be an integer, got ({})",
                    py_type(n)
                )));
            };
            if ints.len() != 1 {
                let shown: Vec<String> = ints.iter().map(|i| i.to_string()).collect();
                let t = if shown.len() == 1 {
                    format!("({},)", shown[0])
                } else {
                    format!("({})", shown.join(", "))
                };
                return Err(Error::InvalidArgument(format!(
                    "too many positional arguments ({t}). should be (number, nqubits=n)"
                )));
            }
            return self.int_qubit_bits(ints[0], n);
        }
        if ints.len() == 1 && ints[0] > 1 {
            let n = ints[0];
            let bits: Vec<QArg> = (0..bitcount(n) as i64)
                .rev()
                .map(|i| QArg::Int((n >> i) & 1))
                .collect();
            return self.qubit_state_args(&bits);
        }
        if ints.len() == 2 && ints[1] > 1 {
            return self.int_qubit_bits(ints[0], ints[1]);
        }
        self.qubit_state_args(args)
    }
    fn qubit_eval_args(&self, info: &QInfo, args: &[QArg], opts: &Opts) -> Result<Vec<Expr>> {
        let int = info.is(QRole::IntQubitState);
        for (k, _) in opts {
            if !(int && k == "nqubits") {
                let owner = if int { "IntQubitState" } else { "QubitState" };
                return Err(Error::Type(format!(
                    "{owner}._eval_args() got an unexpected keyword argument '{k}'"
                )));
            }
        }
        if int {
            self.int_qubit_args(args, opt(opts, "nqubits"))
        } else {
            self.qubit_state_args(args)
        }
    }
    fn qubit_space(&self, n: &Expr) -> Result<Expr> {
        let c2 = self.q_role_new(QRole::ComplexSpace, vec![self.integer(2)])?;
        self.hilbert_pow(&c2, n)
    }
    fn qubit_values(&self, q: &Expr) -> Result<Vec<i64>> {
        self.q_label(q)?
            .iter()
            .map(|v| int_of(v).ok_or_else(|| Error::Type("int() argument must be a number".into())))
            .collect()
    }
    fn qubit_getitem(&self, q: &Expr, bit: &Expr) -> Result<Expr> {
        let vals = self.q_label(q)?;
        let n = vals.len() as i64;
        let b = int_of(bit).ok_or_else(|| {
            Error::Type(format!("Cannot convert symbols to int: {}", to_str(bit)))
        })?;
        let mut i = n - b - 1;
        if i < 0 {
            i += n;
        }
        if i < 0 || i >= n {
            return Err(Error::Index("tuple index out of range".into()));
        }
        Ok(vals[i as usize].clone())
    }
    fn qubit_represent(&self, q: &Expr, opts: &Opts) -> Result<Expr> {
        let format = match opt(opts, "format") {
            Some(QArg::Str(s)) => s.clone(),
            _ => "sympy".into(),
        };
        if format != "sympy" {
            return Err(Error::NotImplemented(format!(
                "represent with format={format}"
            )));
        }
        let vals = self.qubit_values(q)?;
        let mut state: i64 = 0;
        let mut n: i64 = 1;
        for v in vals.iter().rev() {
            state += n * v;
            n *= 2;
        }
        let size = 1usize << vals.len();
        let mut data = vec![self.zero(); size];
        data[state as usize] = self.one();
        Ok(self.mat(&Matrix::new(size, 1, data)))
    }
    fn qubit_innerproduct(&self, ket: &Expr, bra: &Expr) -> Result<Expr> {
        Ok(if self.q_label(ket)? == self.q_label(bra)? {
            self.one()
        } else {
            self.zero()
        })
    }
    fn qubit_native(
        &self,
        role: QRole,
        e: &Expr,
        name: &str,
        args: &[QArg],
        opts: &Opts,
    ) -> Option<Result<QArg>> {
        let ex = |r: Result<Expr>| Some(r.map(QArg::Expr));
        let arg0 = || args.first().and_then(QArg::expr).cloned();
        match (role, name) {
            (QRole::QubitState, "nqubits" | "dimension" | "__len__") => {
                Some(self.q_label(e).map(|l| QArg::Int(l.len() as i64)))
            }
            (QRole::QubitState, "qubit_values") => Some(
                self.q_label(e)
                    .map(|l| QArg::List(l.into_iter().map(QArg::Expr).collect())),
            ),
            (QRole::QubitState, "__getitem__") => {
                let bit = args.first()?.sympified()?;
                ex(self.qubit_getitem(e, &bit))
            }
            (QRole::QubitState, "flip") => {
                let bits: Vec<Expr> = args.iter().filter_map(QArg::sympified).collect();
                ex(self.qubit_flip(e, &bits))
            }
            (QRole::IntQubitState, "as_int") => ex(self.qubit_as_int(e)),
            (QRole::Qubit, "_eval_innerproduct_QubitBra")
            | (QRole::IntQubit, "_eval_innerproduct_IntQubitBra") => {
                ex(self.qubit_innerproduct(e, &arg0()?))
            }
            (QRole::Qubit, "_represent_default_basis") => Some(self.represent_zgate_of(e, opts)),
            (QRole::Qubit, "_represent_ZGate") => ex(self.qubit_represent(e, opts)),
            (QRole::Qubit, "_eval_trace") => {
                let bra = arg0()?;
                ex(self.qubit_eval_trace(e, &bra, opts))
            }
            _ => None,
        }
    }
    fn qubit_hilbert_space(&self, e: &Expr) -> Result<Expr> {
        self.qubit_space(&self.integer(e.args().len() as i64))
    }
    fn vector_normalized(&self, m: &Matrix) -> Result<Matrix> {
        if m.rows != 1 && m.cols != 1 {
            return Err(Error::Shape(
                "A Matrix must be a vector to normalize.".into(),
            ));
        }
        let norm = self.matrix_norm(m, None).map_err(Error::from)?;
        if crate::assume::ask(&norm, crate::assume::Fact::Zero) == Some(true) {
            return Ok(Matrix::zeros(self, m.rows, m.cols));
        }
        let data = m.data.iter().map(|x| self.div_(x, &norm)).collect();
        Ok(Matrix::new(m.rows, m.cols, data))
    }
    fn qubit_matrix(&self, q: &Expr, format: &QArg) -> Result<Matrix> {
        let o: Opts = vec![("format".into(), format.clone())];
        let r = self.represent(q, &o)?;
        super::represent::as_matrix(&r)
            .ok_or_else(|| Error::Type(format!("Expected a matrix, got {}", to_str(&r))))
    }
    fn sympy_format_only(format: &QArg) -> Result<()> {
        match format {
            QArg::Str(s) if s != "sympy" => Err(Error::NotImplemented(
                "This function cannot handle non-SymPy matrix formats yet".into(),
            )),
            _ => Ok(()),
        }
    }
    fn basis_qubit(&self, i: i64, nqubits: i64) -> Result<Expr> {
        let bits = self.int_qubit_bits(i, nqubits)?;
        self.q_role_new(QRole::Qubit, bits)
    }
    fn possible_outcomes(&self, m: &Matrix, bits: &[i64]) -> Result<Vec<Matrix>> {
        let size = m.rows.max(m.cols);
        if !size.is_power_of_two() || m.data.len() != size {
            return Err(Error::InvalidArgument(
                "measurement needs a qubit state vector".into(),
            ));
        }
        let nqubits = i64::from(size.trailing_zeros());
        if bits.len() >= usize::BITS as usize || bits.iter().any(|&b| b < 0 || b >= nqubits) {
            return Err(Error::Index("qubit measurement bit out of range".into()));
        }
        let masks: Vec<_> = bits.iter().map(|&b| 1usize << b).collect();
        // Each observed bit has its own weight. Adding j+1 conflated
        // outcomes 011 and 100. Only form a state for a nonempty outcome.
        let mut outcomes = std::collections::BTreeMap::new();
        for (i, v) in m.data.iter().enumerate() {
            if v.is_zero() || is_float_zero(v) {
                continue;
            }
            let observed = masks
                .iter()
                .enumerate()
                .fold(0, |key, (j, mask)| key | (usize::from(i & mask != 0) << j));
            let out = outcomes
                .entry(observed)
                .or_insert_with(|| Matrix::zeros(self, size, 1));
            out.data[i] = v.clone();
        }
        Ok(outcomes.into_values().collect())
    }

    fn outcome_prob(&self, o: &Matrix) -> Expr {
        let h = Matrix::new(
            1,
            o.rows,
            o.data.iter().map(|x| self.conjugate_(x)).collect(),
        );
        self.matrix_mul(&h, o).data[0].clone()
    }
    fn prob_cmp(&self, total: &Expr, r: &Expr, strict: bool) -> Result<bool> {
        let v = if strict {
            self.is_gt(total, r)
        } else {
            self.is_ge(total, r)
        };
        v.ok_or_else(|| Error::Type("cannot determine truth value of Relational".into()))
    }
}
