//! Python callable view of an immutable native rewrite rule.
use pyo3::prelude::*;
use bela_native::ops::slim_lv1_unify::Rule;

#[pyclass(frozen, module = "sympy_bela.unify.rewrite")]
pub struct RewriteRule {
    rule: Rule,
}
#[pymethods]
impl RewriteRule {
    #[pyo3(signature = (expr, assumptions=None))]
    fn __call__<'py>(
        &self,
        expr: &Bound<'py, PyAny>,
        assumptions: Option<Py<PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let raw = crate::native::convert::retained_value;
        let value = raw(expr);
        let assumptions = assumptions.as_ref().map(|v| raw(v.bind(expr.py())));
        let result =
            crate::native::with_ctx(expr.py(), |c| Ok(self.rule.apply(c, &value, assumptions)))?;
        crate::native::value_to_py(expr.py(), result, None)
    }
}

#[pyfunction]
#[pyo3(
    signature = (source, target, variables=crate::core::Arg::Omitted, condition=None, assume=None),
    text_signature = "(source, target, variables=(), condition=None, assume=None)"
)]
fn rewriterule(
    source: &Bound<'_, PyAny>,
    target: &Bound<'_, PyAny>,
    variables: crate::core::Arg<'_>,
    condition: Option<Py<PyAny>>,
    assume: Option<Py<PyAny>>,
) -> PyResult<RewriteRule> {
    let py = source.py();
    let raw = crate::native::convert::retained_value;
    let variables = variables.given().as_ref().map(raw);
    let condition = condition.as_ref().map(|v| raw(v.bind(py)));
    let assume = assume.as_ref().map(|v| raw(v.bind(py)));
    let (source, target) = (raw(source), raw(target));
    crate::native::with_ctx(py, |c| {
        Rule::new(c, source, target, variables, condition, assume).map(|rule| RewriteRule { rule })
    })
}
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(rewriterule, m)?)
}
