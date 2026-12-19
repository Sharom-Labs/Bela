//! `sympy.core.traversal`: walking expression trees (and nested
//! iterables) in preorder or postorder.

use crate::attr::AttrExt as _;
use crate::native::convert::dialect_object;
use pyo3::exceptions::PyStopIteration;
use pyo3::prelude::*;

/// The children of `node` in a traversal: the arguments of a Basic (in
/// `ordered` order with `keys`: True for the default keys, else the keys
/// to sort by), the items of another iterable.
fn children<'py>(
    node: &Bound<'py, PyAny>,
    keys: Option<&Bound<'py, PyAny>>,
) -> PyResult<Vec<Bound<'py, PyAny>>> {
    let py = node.py();
    let node = crate::native::convert::retained_value(node);
    let keys = keys
        .map(crate::native::convert::retained_value)
        .unwrap_or(bela_native::Value::None);
    let values = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_co2_traversal::children(c, &node, &keys)
    })?;
    values
        .into_iter()
        .map(|value| crate::native::value_to_py(py, value, None))
        .collect()
}

/// SymPy's `preorder_traversal`: an iterator over the nodes of an
/// expression (and of nested iterables), each before its arguments;
/// `skip()` leaves out the arguments of the node just returned. `keys`
/// orders the arguments (`True` for the default order).
#[pyclass(
    module = "sympy_bela.core.traversal",
    name = "preorder_traversal",
    unsendable
)]
pub(crate) struct PreorderTraversal {
    /// The nodes still to visit, the next last.
    stack: Vec<Py<PyAny>>,
    /// The node returned last, whose arguments come next unless skipped.
    pending: Option<Py<PyAny>>,
    keys: Option<Py<PyAny>>,
    skip_flag: bool,
}

#[pymethods]
impl PreorderTraversal {
    #[new]
    #[pyo3(signature = (node, keys=None))]
    fn new(node: &Bound<'_, PyAny>, keys: Option<Py<PyAny>>) -> PyResult<Self> {
        Ok(PreorderTraversal {
            stack: vec![dialect_object(node)?.unbind()],
            pending: None,
            keys,
            skip_flag: false,
        })
    }

    /// Don't visit the arguments of the node returned last.
    fn skip(&mut self) {
        self.skip_flag = true;
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        bela_native::ops::slim_co2_traversal::preorder_step(&mut PreorderCodec {
            state: self,
            py,
        })?
        .ok_or_else(|| PyStopIteration::new_err(()))
    }
}

/// `expr.args` as a list.
fn args_of<'py>(e: &Bound<'py, PyAny>) -> PyResult<Vec<Bound<'py, PyAny>>> {
    e.getattr(pyo3::intern!(e.py(), "args"))?
        .try_iter()?
        .collect()
}

// SymPy's `iterargs`: `expr` and its arguments breadth-first, as an
// iterator.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__traversal__iterargs!()]
#[pyfunction]
fn iterargs<'py>(expr: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    crate::native::slim_co2::operation(expr.py(), "iterargs", [expr.clone()], None)
}

// SymPy's `iterfreeargs`: `expr` and its arguments breadth-first, the
// bound objects of an expression replaced by its canonical variables
// (and what contains them left out), as an iterator.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__traversal__iterfreeargs!()]
#[pyfunction]
#[pyo3(signature = (expr, _first=true))]
fn iterfreeargs<'py>(expr: &Bound<'py, PyAny>, _first: bool) -> PyResult<Bound<'py, PyAny>> {
    crate::native::slim_co2::operation(
        expr.py(),
        "iterfreeargs",
        [
            expr.clone(),
            _first.into_pyobject(expr.py())?.to_owned().into_any(),
        ],
        None,
    )
}

/// `func(expr, *args, **kwargs)`, failing as Python does when `args` is
/// not iterable or `kwargs` not a mapping.
fn call_star<'py>(
    func: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    args: &Bound<'py, PyAny>,
    kwargs: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = expr.py();
    let items = args.try_iter().map_err(|_| {
        pyo3::exceptions::PyTypeError::new_err(format!(
            "Value after * must be an iterable, not {}",
            super::type_name(args)
        ))
    })?;
    let mut all = vec![expr.clone()];
    for a in items {
        all.push(a?);
    }
    let kw = if let Ok(d) = kwargs.cast::<pyo3::types::PyDict>() {
        d.clone()
    } else if kwargs.has_attr("keys")? {
        let d = pyo3::types::PyDict::new(py);
        d.call_method1("update", (kwargs,))?;
        d
    } else if bela_core::cpython::minor() >= 15 {
        // CPython 3.15 dropped the function's name.
        return Err(pyo3::exceptions::PyTypeError::new_err(format!(
            "Value after ** must be a mapping, not {}",
            super::type_name(kwargs)
        )));
    } else {
        return Err(pyo3::exceptions::PyTypeError::new_err(format!(
            "{} argument after ** must be a mapping, not {}",
            super::function_str(func),
            super::type_name(kwargs)
        )));
    };
    func.call(pyo3::types::PyTuple::new(py, all)?, Some(&kw))
}

fn use_at<'py>(
    expr: &Bound<'py, PyAny>,
    level: i64,
    func: &Bound<'py, PyAny>,
    args: &Bound<'py, PyAny>,
    kwargs: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    bela_native::ops::slim_co2_traversal::use_tree(
        &mut UseCodec { func, args, kwargs },
        expr,
        level,
    )
}

// SymPy's `use(expr, func, level=0, args=(), kwargs={})`: `func(e,
// *args, **kwargs)` applied to the subexpressions `level` deep.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__traversal__use!()]
#[pyfunction]
#[pyo3(name = "use", signature = (expr, func, level=0, args=super::Arg::Omitted, kwargs=super::Arg::Omitted), text_signature = "(expr, func, level=0, args=(), kwargs={})")]
fn use_<'py>(
    expr: &Bound<'py, PyAny>,
    func: &Bound<'py, PyAny>,
    level: i64,
    args: super::Arg<'py>,
    kwargs: super::Arg<'py>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = expr.py();
    let args = args.or_else(|| pyo3::types::PyTuple::empty(py).into_any());
    let kwargs = kwargs.or_else(|| pyo3::types::PyDict::new(py).into_any());
    let expr = super::sympify::sympify_value(expr)?;
    use_at(&expr, level, func, &args, &kwargs)
}

/// The iterator of SymPy's `walk(e, *target)` (`sympy_bela.core.traversal.
/// walk`): the arguments of the types `target` in preorder, descending
/// only through those.
#[pyclass(module = "sympy_bela._sympy_bela.core.traversal", name = "_Walk", unsendable)]
struct Walk {
    /// The nodes still to visit, the next last.
    stack: Vec<Py<PyAny>>,
    target: Py<pyo3::types::PyTuple>,
}

#[pymethods]
impl Walk {
    #[new]
    #[pyo3(signature = (e, *target))]
    fn new(e: &Bound<'_, PyAny>, target: Py<pyo3::types::PyTuple>) -> PyResult<Self> {
        Ok(Walk {
            stack: vec![dialect_object(e)?.unbind()],
            target,
        })
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        bela_native::ops::slim_co2_traversal::walk_step(&mut WalkCodec { state: self, py })?
            .ok_or_else(|| PyStopIteration::new_err(()))
    }
}

// SymPy's `bottom_up(rv, F, atoms=False, nonbasic=False)`: `F` applied
// to every expression of the tree from the bottom up; to atoms too with
// `atoms`, to non-Basic objects too (when it can) with `nonbasic`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__traversal__bottom_up!()]
#[pyfunction]
#[pyo3(signature = (rv, F, atoms=false, nonbasic=false))]
#[allow(non_snake_case)]
pub(crate) fn bottom_up<'py>(
    rv: &Bound<'py, PyAny>,
    F: &Bound<'py, PyAny>,
    atoms: bool,
    nonbasic: bool,
) -> PyResult<Bound<'py, PyAny>> {
    crate::native::slim_co2::operation(
        rv.py(),
        "bottom_up",
        [
            rv.clone(),
            F.clone(),
            atoms.into_pyobject(rv.py())?.to_owned().into_any(),
            nonbasic.into_pyobject(rv.py())?.to_owned().into_any(),
        ],
        None,
    )
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PreorderTraversal>()?;
    m.add(
        "postorder_traversal",
        crate::native::function(m.as_any(), "_adapter.ar3.postorder_traversal")?,
    )?;
    m.add_function(wrap_pyfunction!(iterargs, m)?)?;
    m.add_function(wrap_pyfunction!(iterfreeargs, m)?)?;
    m.add_function(wrap_pyfunction!(use_, m)?)?;
    m.add_class::<Walk>()?;
    m.add_function(wrap_pyfunction!(bottom_up, m)?)?;
    Ok(())
}

// These codecs retain the exact PyO3 class layout, borrow checks and objects.
struct PreorderCodec<'a, 'py> {
    state: &'a mut PreorderTraversal,
    py: Python<'py>,
}
impl bela_native::ops::slim_co2_traversal::PreorderState for PreorderCodec<'_, '_> {
    type Node = Py<PyAny>;
    type Error = PyErr;
    fn take_pending(&mut self) -> PyResult<Option<Self::Node>> {
        Ok(self.state.pending.take())
    }
    fn take_skip(&mut self) -> PyResult<bool> {
        let skipped = self.state.skip_flag;
        if skipped {
            self.state.skip_flag = false;
        }
        Ok(skipped)
    }
    fn expand(&mut self, node: Self::Node) -> PyResult<()> {
        let keys = self.state.keys.as_ref().map(|k| k.bind(self.py));
        let kids = children(node.bind(self.py), keys)?;
        self.state
            .stack
            .extend(kids.into_iter().rev().map(Bound::unbind));
        Ok(())
    }
    fn pop(&mut self) -> PyResult<Option<Self::Node>> {
        Ok(self.state.stack.pop())
    }
    fn remember(&mut self, node: &Self::Node) -> PyResult<()> {
        self.state.pending = Some(node.clone_ref(self.py));
        Ok(())
    }
}
struct WalkCodec<'a, 'py> {
    state: &'a mut Walk,
    py: Python<'py>,
}
impl bela_native::ops::slim_co2_traversal::WalkState for WalkCodec<'_, '_> {
    type Node = Py<PyAny>;
    type Error = PyErr;
    fn pop(&mut self) -> PyResult<Option<Self::Node>> {
        Ok(self.state.stack.pop())
    }
    fn matches(&mut self, node: &Self::Node) -> PyResult<bool> {
        node.bind(self.py)
            .is_instance(self.state.target.bind(self.py))
    }
    fn expand(&mut self, node: &Self::Node) -> PyResult<()> {
        let kids = args_of(node.bind(self.py))?;
        self.state
            .stack
            .extend(kids.into_iter().rev().map(Bound::unbind));
        Ok(())
    }
}

struct UseCodec<'a, 'py> {
    func: &'a Bound<'py, PyAny>,
    args: &'a Bound<'py, PyAny>,
    kwargs: &'a Bound<'py, PyAny>,
}
impl<'py> bela_native::ops::slim_co2_traversal::UseState for UseCodec<'_, 'py> {
    type Node = Bound<'py, PyAny>;
    type Error = PyErr;
    fn apply(&mut self, node: &Self::Node) -> PyResult<Self::Node> {
        call_star(self.func, node, self.args, self.kwargs)
    }
    fn is_atom(&mut self, node: &Self::Node) -> PyResult<bool> {
        node.getattr(pyo3::intern!(node.py(), "is_Atom"))?
            .is_truthy()
    }
    fn unchanged(&mut self, node: &Self::Node) -> Self::Node {
        node.clone()
    }
    fn children(&mut self, node: &Self::Node) -> PyResult<Vec<Self::Node>> {
        args_of(node)
    }
    fn rebuild(&mut self, node: &Self::Node, args: Vec<Self::Node>) -> PyResult<Self::Node> {
        node.get_type()
            .call1(pyo3::types::PyTuple::new(node.py(), args)?)
    }
}
