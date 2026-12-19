//! expr adapter support.
#[allow(unused_imports)]
use bela_vector::prelude::*;

use crate::*;

/// The native root of bela's SymPy-style classes: an immutable handle on an
/// expression. The Python classes (`Basic`, `Add`, `Symbol`, ...) subclass
/// it, and expressions coming out of Rust are instances of the registered
/// class for their SymPy class name (see `_register`).
#[pyclass(frozen, subclass, name = "Base", module = "sympy_bela._sympy_bela")]
pub(crate) struct PyExpr {
    pub(crate) inner: wrappers::LazyExpr,
    /// The wrapper cache's epoch when this was made (see `wrappers`), or
    /// when the registry last handed it out as its singleton.
    pub(crate) epoch: std::sync::atomic::AtomicU32,
    /// The `clear_cache()` count when this was made (see
    /// `wrappers::constructed`).
    pub(crate) born: u32,
    /// The `args` tuple, once asked for: SymPy stores it, so
    /// `e.args is e.args` and its items stay the same objects (see
    /// `wrappers::args_of`). For a symbol or a `Str`, whose `args` are
    /// always `()`, its `name` string instead (see `wrappers::name_of`).
    pub(crate) args: std::sync::OnceLock<Py<PyAny>>,
    /// The `_argset` frozenset of an `And`/`Or`, once asked for (see
    /// `wrappers::argset_of`).
    pub(crate) argset: std::sync::OnceLock<Py<PyAny>>,
    /// Whether this object is counted as a holder of its node's Python
    /// state (see `node_state::attach`).
    pub(crate) counted: std::sync::atomic::AtomicBool,
}

thread_local! {
    /// The expression the next `Base.__new__` call wraps. Set just before
    /// `Out` calls the base constructor on a registered subclass.
    pub(crate) static PENDING: std::cell::RefCell<Option<wrappers::LazyExpr>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn kind_name(e: &Expr) -> &'static str {
    match e.node() {
        Node::Number(Number::Integer(_)) => "Integer",
        Node::Number(Number::Rational(_)) => "Rational",
        Node::Number(Number::Float(_)) => "Float",
        Node::Symbol(_) => "Symbol",
        Node::Special(s) => s.class_name(),
        Node::Add(_) => "Add",
        Node::Mul(_) => "Mul",
        Node::Pow(_) => "Pow",
        Node::Func(..) => "Function",
        Node::Apply(..) => "UserFunction",
        Node::Opaque(..) => "UserClass",
        Node::Str(_) => "Str",
        _ => "Unknown",
    }
}

/// Keep hashes identical for equal objects from the two views.
pub(crate) fn expression_hash(expr: &Expr) -> isize {
    if let Some(hash) = bela_native::value_hash::numeric::key_hash(expr) {
        return hash as isize;
    }
    // CRootOf and RootSum hash by PurePoly.
    if let Some(c) = bela_polytools::pure_canonical(expr) {
        return c.structural_hash() as isize;
    }
    expr.structural_hash() as isize
}

pub(crate) fn expression_str(py: Python<'_>, expr: &Expr) -> PyResult<String> {
    let _digits = printing::digits::scope(py)?;
    let s = bela_core::display::to_str_checked(expr);
    take_callback_error()?;
    s.map_err(err)
}

#[pymethods]
impl PyExpr {
    /// `self.args[i]`, an AttributeError if there is none.
    fn arg<'py>(&self, py: Python<'py>, i: usize) -> PyResult<Bound<'py, PyAny>> {
        let args = wrappers::args_of(py, self)?;
        if i >= args.len() {
            return Err(pyo3::exceptions::PyAttributeError::new_err(format!(
                "no argument {i}"
            )));
        }
        args.get_item(i)
    }

    /// Only for use by `Out`: expressions are built by their classes, as
    /// in `Add(x, y)`.
    #[new]
    fn new() -> PyResult<PyExpr> {
        PENDING
            .with(|p| p.borrow_mut().take())
            .map(PyExpr::of_lazy)
            .ok_or_else(|| {
                PyTypeError::new_err("expressions are built by their classes, as in Add(x, y)")
            })
    }

    fn __add__<'py>(slf: &Bound<'py, Self>, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        binop(&operand(slf), o, false, "add", op_add)
    }
    fn __radd__<'py>(slf: &Bound<'py, Self>, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        binop(&operand(slf), o, true, "add", op_add)
    }
    fn __sub__<'py>(slf: &Bound<'py, Self>, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        binop(&operand(slf), o, false, "sub", op_sub)
    }
    fn __rsub__<'py>(slf: &Bound<'py, Self>, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        binop(&operand(slf), o, true, "sub", op_sub)
    }
    fn __mul__<'py>(slf: &Bound<'py, Self>, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        binop(&operand(slf), o, false, "mul", op_mul)
    }
    fn __rmul__<'py>(slf: &Bound<'py, Self>, o: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        binop(&operand(slf), o, true, "mul", op_mul)
    }
    fn __truediv__<'py>(
        slf: &Bound<'py, Self>,
        o: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        binop(&operand(slf), o, false, "truediv", op_div)
    }
    fn __rtruediv__<'py>(
        slf: &Bound<'py, Self>,
        o: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        binop(&operand(slf), o, true, "truediv", op_div)
    }
    fn __pow__<'py>(
        slf: &Bound<'py, Self>,
        o: &Bound<'py, PyAny>,
        modulo: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        if let Some(m) = modulo.filter(|m| !m.is_none()) {
            // Expr.__pow__(other, mod)
            return core::expr::ops::pow_mod(slf.as_any(), o, m);
        }
        binop(&operand(slf), o, false, "pow", op_pow)
    }
    fn __rpow__<'py>(
        slf: &Bound<'py, Self>,
        o: &Bound<'py, PyAny>,
        modulo: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        if modulo.is_some_and(|m| !m.is_none()) {
            return Err(PyTypeError::new_err(
                "pow() with a modulus is not supported",
            ));
        }
        binop(&operand(slf), o, true, "pow", op_pow)
    }
    fn __neg__(slf: &Bound<'_, Self>) -> PyResult<Out> {
        let e = &slf.get().inner;
        if matches!(e.node(), Node::Opaque(c, _) if !c.is_expr()) || is_native_non_expr(e) {
            return Err(PyTypeError::new_err(format!(
                "bad operand type for unary -: '{}'",
                slf.get_type().name()?
            )));
        }
        if bela_matrices::is_matrix(e) {
            return bela_matrices::expressions::ops::neg(e)
                .map(Out)
                .map_err(err);
        }
        if bela_vector::family(e).is_some() {
            return ctx().vec_py_neg(e).map(Out).map_err(err);
        }
        op_neg(ctx(), e).map(Out).map_err(err)
    }
    fn __pos__(&self) -> Out {
        Out(self.inner.clone())
    }

    fn __richcmp__<'py>(
        slf: &Bound<'py, Self>,
        o: &Bound<'py, PyAny>,
        op: CompareOp,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = o.py();
        // `Expr`'s orderings build relationals (`Expr.__lt__`), here rather
        // than in methods of `Expr`'s dictionary, so that the classes keep
        // this native comparison slot and `==` calls it directly.
        let order = match op {
            CompareOp::Lt => Some("<"),
            CompareOp::Le => Some("<="),
            CompareOp::Gt => Some(">"),
            CompareOp::Ge => Some(">="),
            CompareOp::Eq | CompareOp::Ne => None,
        };
        if let Some(order) = order
            && let Ok(expr) = core::classes::expr(py)
            && slf.is_instance(&expr)?
        {
            return core::expr::ops::ordering(slf.as_any(), o, order);
        }
        let this = slf.get();
        // Do not let conversion of a Python NaN into the symbolic atom
        // make the literal compare equal. Two expressions are structural.
        if matches!(op, CompareOp::Eq | CompareOp::Ne)
            && bela_native::value_hash::numeric::is_nan(&this.inner)
            && !crate::is_expression(o)
        {
            return Ok(pyo3::types::PyBool::new(py, matches!(op, CompareOp::Ne))
                .to_owned()
                .into_any());
        }
        // Integer == int, the common case, without building an Integer.
        if let (Some(Number::Integer(i)), CompareOp::Eq | CompareOp::Ne) =
            (this.inner.as_number(), op)
            && let Some(v) = core::exact_word(o)
        {
            let eq = *i == Integer::from(v);
            let r = if matches!(op, CompareOp::Eq) { eq } else { !eq };
            return Ok(pyo3::types::PyBool::new(py, r).to_owned().into_any());
        }
        let other = if o.is_instance_of::<pyo3::types::PyBool>() {
            let b = o.extract::<bool>()?;
            if matches!(this.inner.node(), Node::Special(s) if s.is_boolean()) {
                // S.true == True
                Some(ctx().boolean(b))
            } else {
                // bool compares as an int, as in Integer.__eq__ (S(0) == False).
                Some(ctx().integer(Integer::from(b as i64)))
            }
        } else {
            convert(o)?
        };
        let other = match other {
            Some(o) => o,
            None if matches!(op, CompareOp::Eq | CompareOp::Ne)
                && matches!(
                    this.inner.node(),
                    Node::Special(Special::Infinity | Special::NegativeInfinity)
                ) =>
            {
                // Infinity.__eq__: `other == float('inf')` (an mpmath inf)
                let inf = if matches!(this.inner.node(), Node::Special(Special::Infinity)) {
                    f64::INFINITY
                } else {
                    f64::NEG_INFINITY
                };
                let eq = o.eq(inf)?;
                let r = if matches!(op, CompareOp::Eq) { eq } else { !eq };
                return Ok(pyo3::types::PyBool::new(py, r).to_owned().into_any());
            }
            None if matches!(op, CompareOp::Eq | CompareOp::Ne)
                && (matches!(this.inner.node(), Node::Number(_))
                    || matches!(this.inner.node(), Node::Special(s) if s.f64_value().is_some())) =>
            {
                // `Rational.__eq__`, `Float.__eq__`, `NumberSymbol.__eq__`:
                // `_sympify(other)` (mpmath, numpy, Decimal, ...).
                match core::sympify::sympify_strict(o) {
                    Ok(v) => match v.cast::<PyExpr>() {
                        Ok(e) => e.get().inner.clone(),
                        Err(_) => return Ok(py.NotImplemented().into_bound(py)),
                    },
                    Err(e) if core::sympify::is_sympify_error(py, &e)? => {
                        return Ok(py.NotImplemented().into_bound(py));
                    }
                    Err(e) => return Err(e),
                }
            }
            None if matches!(op, CompareOp::Eq | CompareOp::Ne) => {
                // As SymPy's Basic._do_eq_sympify: a user converter or a
                // `_sympy_` method may make an expression of it.
                let conv = core::sympify::_do_eq_sympify(o)?;
                match conv.as_ref().map(|c| c.cast::<PyExpr>()) {
                    Some(Ok(e)) => e.get().inner.clone(),
                    // As SymPy's Basic.__eq__: let the other operand decide.
                    _ => return Ok(py.NotImplemented().into_bound(py)),
                }
            }
            None => return Ok(py.NotImplemented().into_bound(py)),
        };
        let eq = other == *this.inner || bela_polytools::pure_eq(&other, &this.inner);
        let r = match op {
            CompareOp::Eq => eq,
            CompareOp::Ne => !eq,
            _ => return Ok(py.NotImplemented().into_bound(py)),
        };
        Ok(pyo3::types::PyBool::new(py, r).to_owned().into_any())
    }

    fn __hash__(&self) -> isize {
        expression_hash(&self.inner)
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.__str__(py)
    }

    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        expression_str(py, &self.inner)
    }

    /// The compatibility text slots use the shared engine printer, with
    /// the stock atom path only when the runtime metadata proves it safe.
    fn _compat_text<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        if let Some(text) = crate::native::atom_display::text(slf) {
            return Ok(text.into_any());
        }
        let py = slf.py();
        let settings = pyo3::types::PyDict::new(py);
        settings.set_item(pyo3::intern!(py, "order"), py.None())?;
        py.import(pyo3::intern!(py, "sympy_bela.printing.str"))?
            .getattr(pyo3::intern!(py, "sstr"))?
            .call((slf,), Some(&settings))
    }

    /// The node kind: "Integer", "Rational", "Float", "Symbol", "Add", "Mul",
    /// "Pow", "Function", or a constant's class name.
    #[getter]
    fn _kind(&self) -> &'static str {
        kind_name(&self.inner)
    }

    /// SymPy's raw `_args` slot (read by MatchPy's `op_iter`): the
    /// class's `args`.
    #[getter]
    fn _args<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        slf.getattr(pyo3::intern!(slf.py(), "args"))
    }

    /// `Basic.__new__`'s source write `obj._args = args` (G24): accepted
    /// when it holds the node's arguments (see `core::basic::source_slots`).
    #[setter(_args)]
    fn set_args_slot(slf: &Bound<'_, Self>, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let args = wrappers::args_of(slf.py(), slf.get())?;
        core::basic::source_slots::set_args(slf.as_any(), &args, value)
    }

    /// SymPy's `_mhash` slot: None until a hash is cached.
    #[getter]
    fn _mhash<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        core::basic::source_slots::mhash(slf.as_any())
    }

    #[setter(_mhash)]
    fn set_mhash_slot(slf: &Bound<'_, Self>, value: &Bound<'_, PyAny>) -> PyResult<()> {
        core::basic::source_slots::set_mhash(slf.as_any(), value)
    }

    /// SymPy's `_assumptions` slot, for `Basic.__new__`'s source write
    /// (G24).
    #[getter]
    fn _assumptions<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        core::basic::source_slots::assumptions(slf.as_any())
    }

    #[setter(_assumptions)]
    fn set_assumptions_slot(slf: &Bound<'_, Self>, value: &Bound<'_, PyAny>) -> PyResult<()> {
        core::basic::source_slots::set_assumptions(slf.as_any(), value)
    }

    #[getter]
    fn args<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        wrappers::args_of(py, self)
    }

    /// `self.args[0]` (for classes that don't override `args`): the
    /// getter of properties such as `Quantity.name`. An object with fewer
    /// arguments has no such attribute.
    #[getter]
    fn _arg0<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.arg(py, 0)
    }

    /// `self.args[1]`, as [`Self::_arg0`].
    #[getter]
    fn _arg1<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.arg(py, 1)
    }

    /// The kept `args` tuple, for the garbage collector (an argument's
    /// object may refer back to this one, as through its `__dict__`).
    /// Also the Python state of nodes it is the holder of (see
    /// `node_state`).
    fn __traverse__(&self, visit: pyo3::PyVisit<'_>) -> Result<(), pyo3::PyTraverseError> {
        visit.call(self.args.get())?;
        visit.call(self.argset.get())?;
        if let Some(e) = self.inner.get() {
            opaque::traverse_owned_class(e, &visit)?;
        }
        node_state::traverse(self, &visit)
    }

    // No `__getattr__`: `e.is_<fact>` are properties every class has (see
    // `core::basic::class_facts`), and a class with the generic attribute
    // lookup gets CPython's specialized (inline-cached) attribute access.

    /// A symbol's deduced assumptions as a dict, like SymPy's
    /// `assumptions0`; empty for other expressions.
    #[getter]
    fn assumptions0<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        if let Node::Symbol(s) = self.inner.node() {
            if s.custom_assumptions().is_empty() {
                for (f, v) in s.assumptions() {
                    d.set_item(f.name(), *v)?;
                }
            } else {
                // all of them sorted by name, as SymPy's
                let mut all: Vec<(&str, bool)> = s
                    .assumptions()
                    .iter()
                    .map(|(f, v)| (f.name(), *v))
                    .collect();
                all.extend(s.custom_assumptions().iter().map(|(k, v)| (&**k, *v)));
                all.sort();
                for (k, v) in all {
                    d.set_item(k, v)?;
                }
            }
        }
        Ok(d)
    }

    /// A symbol's assumptions as given when it was created, like SymPy's
    /// `_assumptions_orig`; empty for other expressions.
    #[getter]
    fn _assumptions_orig<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        if let Node::Symbol(s) = self.inner.node() {
            for (f, v) in s.given() {
                d.set_item(f.name(), *v)?;
            }
            for (k, v) in s.custom_assumptions() {
                d.set_item(&**k, *v)?;
            }
        }
        Ok(d)
    }

    /// The head of an applied user function, else None.
    #[getter]
    fn _head(&self) -> Option<PyHead> {
        match self.inner.node() {
            Node::Apply(h, _) => Some(PyHead { inner: h.clone() }),
            _ => None,
        }
    }

    /// Whether this is an unevaluated sum or product with its arguments in
    /// the order given.
    #[getter]
    fn _is_ordered(&self) -> bool {
        self.inner.is_ordered()
    }

    /// A dummy symbol's index, else None.
    #[getter]
    fn _dummy_index(&self) -> Option<num_bigint::BigInt> {
        match self.inner.node() {
            Node::Symbol(s) => s.dummy_index().map(|i| i.to_big()),
            _ => None,
        }
    }

    /// Symbol or function name, else None.
    #[getter]
    fn _name<'py>(&self, py: Python<'py>) -> Option<Bound<'py, PyAny>> {
        wrappers::name_of(py, self)
    }

    /// Constructor initialization may repeat an atom's existing name. This
    /// is a no-op, not mutation of the interned node or its equality/hash key.
    #[setter(_name)]
    fn set_name_slot(&self, py: Python<'_>, value: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        let readonly = || {
            pyo3::exceptions::PyAttributeError::new_err(
                "attribute '_name' of 'sympy_bela._sympy_bela.Base' objects is not writable",
            )
        };
        let requested = value.and_then(|v| v.extract::<&str>().ok());
        if let Some(requested) = requested {
            // The cached name is also the safe path for a lazy __xnew__
            // symbol whose other hashable attributes are not yet assigned.
            if let Some(name) = self.args.get()
                && let Ok(name) = name.bind(py).extract::<&str>()
            {
                return if name == requested {
                    Ok(())
                } else {
                    Err(readonly())
                };
            }
            let current = match self.inner.node() {
                Node::Symbol(s) => Some(s.name()),
                Node::Str(s) => Some(s.as_ref()),
                _ => None,
            };
            if current == Some(requested) {
                return Ok(());
            }
        }
        Err(readonly())
    }

    /// Numerator of an Integer or Rational, else None. An instance of a
    /// user subclass (built by `Expr.__new__(cls)`) has the `p` it was
    /// given, as SymPy's `p` slot.
    #[getter]
    fn _p<'py>(slf: &Bound<'py, Self>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let py = slf.py();
        match slf.get().inner.as_number() {
            Some(Number::Integer(i)) => integer_to_py(py, i).map(Some),
            Some(Number::Rational(r)) => integer_to_py(py, r.numer()).map(Some),
            _ => opaque_slot(slf, "p"),
        }
    }

    #[setter(_p)]
    fn set_p_slot(slf: &Bound<'_, Self>, value: Option<Bound<'_, PyAny>>) -> PyResult<()> {
        set_opaque_slot(slf, "p", value)
    }

    /// A Float's mpmath value `(sign, man, exp, bc)`, else None.
    #[getter]
    fn _float_mpf<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        match self.inner.as_number() {
            Some(Number::Float(f)) => {
                let m = f.mpf();
                Ok(Some(
                    (m.sign, m.man.clone(), m.exp.to_big(), m.bc)
                        .into_pyobject(py)?
                        .into_any(),
                ))
            }
            _ => Ok(None),
        }
    }

    /// A Float's binary precision, else None.
    #[getter]
    fn _float_prec(&self) -> Option<i64> {
        match self.inner.as_number() {
            Some(Number::Float(f)) => Some(f.prec()),
            _ => None,
        }
    }

    /// `evalf(n, subs, maxn, chop, strict)`; `chop` is a bool or a
    /// tolerance.
    #[pyo3(signature = (n, subs, maxn, chop, strict))]
    fn _evalf(
        &self,
        n: i64,
        subs: Option<Vec<(PyRef<'_, PyExpr>, PyRef<'_, PyExpr>)>>,
        maxn: i64,
        chop: Option<f64>,
        strict: bool,
    ) -> PyResult<Out> {
        let subs = subs.map(|v| {
            v.iter()
                .map(|(a, b)| (a.inner.clone(), b.inner.clone()))
                .collect()
        });
        evalf_node(&self.inner, n, subs, maxn, chop, strict, false)
    }

    /// `canonical`, `reversed`, `reversedsign` and `negated` of a
    /// relational.
    #[getter]
    fn _canonical(&self) -> PyResult<Out> {
        if !matches!(self.inner.node(), Node::Compound(k, _) if k.is_relational()) {
            return Err(pyo3::exceptions::PyAttributeError::new_err("canonical"));
        }
        ctx().rel_canonical(&self.inner).map(Out).map_err(err)
    }

    #[getter]
    fn _reversed(&self) -> PyResult<Out> {
        ctx()
            .rel_reversed(&self.inner)
            .map(Out)
            .ok_or_else(|| pyo3::exceptions::PyAttributeError::new_err("reversed"))
    }

    #[getter]
    fn _reversedsign(&self) -> PyResult<Out> {
        ctx()
            .rel_reversedsign(&self.inner)
            .map(Out)
            .ok_or_else(|| pyo3::exceptions::PyAttributeError::new_err("reversedsign"))
    }

    #[getter]
    fn _weak(&self) -> PyResult<Out> {
        match ctx().relational_weak(&self.inner) {
            Some(r) => r.map(Out).map_err(err),
            None => Err(pyo3::exceptions::PyAttributeError::new_err("weak")),
        }
    }

    #[getter]
    fn _strict(&self) -> PyResult<Out> {
        match ctx().relational_strict(&self.inner) {
            Some(r) => r.map(Out).map_err(err),
            None => Err(pyo3::exceptions::PyAttributeError::new_err("strict")),
        }
    }

    #[getter]
    fn _negated(&self) -> PyResult<Out> {
        ctx()
            .rel_negated(&self.inner)
            .map(Out)
            .ok_or_else(|| pyo3::exceptions::PyAttributeError::new_err("negated"))
    }

    /// `Add.primitive()`: `(content, primitive)` with Rational content.
    fn _add_primitive(&self) -> (Out, Out) {
        let c = ctx();
        let (n, p) = c.primitive(&self.inner);
        (Out(c.number(n)), Out(p))
    }

    /// `extract_additively(c)` for a number `c`.
    fn _extract_additively_number(&self, c: &Bound<'_, PyAny>) -> PyResult<Option<Out>> {
        let c = require(c)?;
        Ok(ctx().extract_additively(&self.inner, &c).map(Out))
    }

    /// `_keep_coeff(self, factors, clear, sign)`.
    #[pyo3(signature = (factors, clear=true, sign=false))]
    fn _keep_coeff(&self, factors: &Bound<'_, PyAny>, clear: bool, sign: bool) -> PyResult<Out> {
        let f = require(factors)?;
        Ok(Out(ctx().keep_coeff_with(&self.inner, &f, clear, sign)))
    }

    /// `_eval_evalf(prec)`.
    fn _eval_evalf(&self, prec: i64) -> PyResult<Option<Out>> {
        let result = ctx().eval_evalf_at(&self.inner, prec);
        take_callback_error()?;
        Ok(result.map(Out))
    }

    /// `_as_mpf_val(prec)` of a number or constant, else None.
    fn _as_mpf_val<'py>(&self, py: Python<'py>, prec: i64) -> PyResult<Option<Bound<'py, PyAny>>> {
        match ctx().as_mpf_val(&self.inner, prec) {
            Some(m) => Ok(Some(
                (m.sign, m.man, m.exp.to_big(), m.bc)
                    .into_pyobject(py)?
                    .into_any(),
            )),
            None => Ok(None),
        }
    }

    /// Denominator of an Integer or Rational, else None.
    #[getter]
    fn _q<'py>(slf: &Bound<'py, Self>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let py = slf.py();
        match slf.get().inner.as_number() {
            Some(Number::Integer(_)) => integer_to_py(py, &Integer::ONE).map(Some),
            Some(Number::Rational(r)) => integer_to_py(py, r.denom()).map(Some),
            _ => opaque_slot(slf, "q"),
        }
    }

    #[setter(_q)]
    fn set_q_slot(slf: &Bound<'_, Self>, value: Option<Bound<'_, PyAny>>) -> PyResult<()> {
        set_opaque_slot(slf, "q", value)
    }

    /// `e.expand()`, with SymPy's default hints.
    fn expand(&self, py: Python<'_>) -> PyResult<Out> {
        let e = self.inner.clone();
        py.detach(|| e.context().expand(&e)).map(Out).map_err(err)
    }

    /// The terms of a sum in printing order, as `e.as_ordered_terms()`;
    /// `order` names a monomial order (`'lex'`, `'rev-grlex'`, ...).
    #[pyo3(signature = (order=None))]
    fn as_ordered_terms(&self, order: Option<&str>) -> PyResult<Vec<Out>> {
        use bela_core::order::{MonomialOrder, ordered_terms_with};
        let order = match order {
            None => None,
            Some(name) => {
                let (rev, name) = match name.strip_prefix("rev-") {
                    Some(n) => (true, n),
                    None => (false, name),
                };
                let o = MonomialOrder::from_name(name).ok_or_else(|| {
                    pyo3::exceptions::PyValueError::new_err(format!(
                        "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got '{name}'"
                    ))
                })?;
                Some((o, rev))
            }
        };
        Ok(ordered_terms_with(&self.inner, order)
            .into_iter()
            .map(Out)
            .collect())
    }

    /// `e.is_number`: true if `e` has no free symbols.
    #[getter]
    fn is_number(&self) -> bool {
        bela_core::assume::is_number(&self.inner)
    }
}

/// `float` and `complex` of the native value. Not Python methods of
/// `Basic`: as in SymPy, only `Expr` converts.
impl PyExpr {
    pub(crate) fn float_value(&self) -> PyResult<f64> {
        if let Some(n) = self.inner.as_number() {
            return Ok(n.to_f64());
        }
        if let Some(v) = bela_core::opaque::number_float(&self.inner) {
            return v.map_err(crate::err);
        }
        if let Node::Special(Special::NaN) = self.inner.node() {
            return Ok(f64::NAN);
        }
        let v = self.complex_value()?;
        if v.im != 0.0 {
            return Err(PyTypeError::new_err("Cannot convert complex to float"));
        }
        Ok(v.re)
    }

    pub(crate) fn complex_value(&self) -> PyResult<num_complex::Complex64> {
        use num_complex::Complex64;
        let e = &self.inner;
        match e.node() {
            Node::Special(Special::Infinity) => return Ok(Complex64::new(f64::INFINITY, 0.0)),
            Node::Special(Special::NegativeInfinity) => {
                return Ok(Complex64::new(f64::NEG_INFINITY, 0.0));
            }
            _ => {}
        }
        if !e.is_constant() {
            return Err(PyTypeError::new_err("Cannot convert expression to float"));
        }
        bela_core::numeric::complex_value(e)
            .ok_or_else(|| PyTypeError::new_err("Cannot convert expression to float"))
    }
}
