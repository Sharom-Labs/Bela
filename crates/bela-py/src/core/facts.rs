//! `sympy.core.facts`: the rule compiler (`FactRules`, `Prover`,
//! `deduce_alpha_implications`, `apply_beta_to_alpha_route`, ...) and the
//! inference of a `FactKB` over compiled rules, all in
//! `old_facts_payload::old_facts` (staged for bela-assumptions). The formulas
//! cross as the `Logic` objects of `sympy_bela.core.logic` (a fact is a `str`).

use crate::attr::AttrExt as _;
use std::collections::{BTreeMap, BTreeSet};

use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyList, PySet, PyString, PyTuple, PyType};
use bela_assumptions::old_facts::Logic;
use bela_assumptions::old_facts::Pair;
use bela_assumptions::old_facts::{self as f};

use crate::err;

/// The `sympy_bela.core.logic` classes.
struct LogicClasses {
    and: Py<PyAny>,
    or: Py<PyAny>,
    not: Py<PyAny>,
}

fn classes(py: Python<'_>) -> PyResult<&LogicClasses> {
    static CELL: PyOnceLock<LogicClasses> = PyOnceLock::new();
    CELL.get_or_try_init(py, || {
        let m = py.import("sympy_bela.core.logic")?;
        Ok(LogicClasses {
            and: m.getattr("And")?.unbind(),
            or: m.getattr("Or")?.unbind(),
            not: m.getattr("Not")?.unbind(),
        })
    })
}

/// A `Logic` object (or fact name, or bool) as a formula.
fn to_logic(o: &Bound<'_, PyAny>) -> PyResult<Logic> {
    let py = o.py();
    if let Ok(s) = o.cast::<PyString>() {
        return Ok(Logic::Atom(s.to_str()?.to_string()));
    }
    if let Ok(b) = o.cast::<PyBool>() {
        return Ok(Logic::Bool(b.is_true()));
    }
    let c = classes(py)?;
    let args = || -> PyResult<Vec<Logic>> {
        o.getattr("args")?
            .try_iter()?
            .map(|a| to_logic(&a?))
            .collect()
    };
    if o.is_instance(c.not.bind(py))? {
        let arg = o.getattr("args")?.get_item(0)?;
        return match to_logic(&arg)? {
            Logic::Atom(s) => Ok(Logic::Not(s)),
            l => Ok(l.not()),
        };
    }
    if o.is_instance(c.and.bind(py))? {
        return Ok(Logic::and(args()?));
    }
    if o.is_instance(c.or.bind(py))? {
        return Ok(Logic::or(args()?));
    }
    Err(PyTypeError::new_err(format!(
        "not a fact or logic formula: {}",
        o.repr()?
    )))
}

/// A formula as a `Logic` object (a fact as its name).
fn from_logic<'py>(py: Python<'py>, l: &Logic) -> PyResult<Bound<'py, PyAny>> {
    let c = classes(py)?;
    let args = |a: &[Logic]| -> PyResult<Bound<'py, PyTuple>> {
        let v = a
            .iter()
            .map(|x| from_logic(py, x))
            .collect::<PyResult<Vec<_>>>()?;
        PyTuple::new(py, v)
    };
    match l {
        Logic::Bool(b) => Ok(PyBool::new(py, *b).to_owned().into_any()),
        Logic::Atom(s) => Ok(PyString::new(py, s).into_any()),
        Logic::Not(s) => c.not.bind(py).call1((s.as_str(),)),
        Logic::And(a) => c.and.bind(py).call1(args(a)?),
        Logic::Or(a) => c.or.bind(py).call1(args(a)?),
    }
}

/// `collections.defaultdict(factory)`.
fn defaultdict<'py>(py: Python<'py>, factory: &str) -> PyResult<Bound<'py, PyAny>> {
    let builtins = py.import("builtins")?;
    py.import("collections")?
        .getattr("defaultdict")?
        .call1((builtins.getattr(factory)?,))
}

fn pair_obj<'py>(py: Python<'py>, (k, v): &Pair) -> PyResult<Bound<'py, PyTuple>> {
    PyTuple::new(
        py,
        [
            PyString::new(py, k).into_any(),
            PyBool::new(py, *v).to_owned().into_any(),
        ],
    )
}

fn pair_of(o: &Bound<'_, PyAny>) -> PyResult<Pair> {
    let (k, v): (String, Bound<'_, PyAny>) = o.extract()?;
    Ok((k, v.is_truthy()?))
}

// `transitive_closure(implications)`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__facts__transitive_closure!()]
#[pyfunction]
fn transitive_closure<'py>(implications: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PySet>> {
    crate::native::slim_co2::operation(
        implications.py(),
        "transitive_closure",
        [implications.clone()],
        None,
    )?
    .cast_into()
    .map_err(Into::into)
}

// `deduce_alpha_implications(implications)`: `{a: {b, c, ...}}`, all the
// implications that follow from the `(a, b)` pairs.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__facts__deduce_alpha_implications!()]
#[pyfunction]
fn deduce_alpha_implications<'py>(implications: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    crate::native::slim_co2::operation(
        implications.py(),
        "deduce_alpha_implications",
        [implications.clone()],
        None,
    )
}

// `apply_beta_to_alpha_route(alpha_implications, beta_rules)`:
// `{x: ({implications}, [beta rule indices])}`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__facts__apply_beta_to_alpha_route!()]
#[pyfunction]
fn apply_beta_to_alpha_route<'py>(
    alpha_implications: &Bound<'py, PyDict>,
    beta_rules: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyDict>> {
    crate::native::slim_co2::operation(
        alpha_implications.py(),
        "apply_beta_to_alpha_route",
        [alpha_implications.clone().into_any(), beta_rules.clone()],
        None,
    )?
    .cast_into()
    .map_err(Into::into)
}

// `rules_2prereq(rules)`: from `{(a, value): {(b, value), ...}}` the
// prerequisites `{b: {a, ...}}`.
// Python docstring: SymPy's (see crate::sympy_docs).
#[doc = bela_docs::sympy__core__facts__rules_2prereq!()]
#[pyfunction]
fn rules_2prereq<'py>(rules: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    crate::native::slim_co2::operation(
        rules.py(),
        "rules_2prereq",
        [rules.clone().into_any()],
        None,
    )
}

fn prereq_obj<'py>(
    py: Python<'py>,
    prereq: &BTreeMap<String, BTreeSet<String>>,
) -> PyResult<Bound<'py, PyAny>> {
    let out = defaultdict(py, "set")?;
    for (k, pre) in prereq {
        out.set_item(k, PySet::new(py, pre)?)?;
    }
    Ok(out)
}

/// `_base_fact(atom)`: the fact of a literal, without its `Not`.
#[pyfunction]
fn _base_fact<'py>(atom: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    crate::native::slim_co2::operation(atom.py(), "_base_fact", [atom.clone()], None)
}

/// `_as_pair(atom)`: `(fact, value)` of a literal.
#[pyfunction]
fn _as_pair<'py>(atom: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyTuple>> {
    crate::native::slim_co2::operation(atom.py(), "_as_pair", [atom.clone()], None)?
        .cast_into()
        .map_err(Into::into)
}

/// SymPy's `Prover`: the alpha (`a -> b`) and beta (`&(a, b) -> c`) rules
/// that follow from the processed premises.
#[pyclass(module = "sympy_bela.core.facts", name = "Prover")]
#[derive(Default)]
struct Prover(f::Prover);

fn rule_list<'py>(py: Python<'py>, rules: &[(Logic, Logic)]) -> PyResult<Bound<'py, PyList>> {
    let items = rules
        .iter()
        .map(|(a, b)| PyTuple::new(py, [from_logic(py, a)?, from_logic(py, b)?]))
        .collect::<PyResult<Vec<_>>>()?;
    PyList::new(py, items)
}

#[pymethods]
impl Prover {
    #[new]
    fn new() -> Self {
        Prover::default()
    }

    /// `process_rule(a, b)`: process the rule `a -> b`.
    fn process_rule(&mut self, a: &Bound<'_, PyAny>, b: &Bound<'_, PyAny>) -> PyResult<()> {
        self.0.process_rule(to_logic(a)?, to_logic(b)?);
        Ok(())
    }

    /// The proved rules `(premise, conclusion)`.
    #[getter]
    fn proved_rules<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        rule_list(py, &self.0.proved_rules)
    }

    /// The proved rules split into alpha and beta chains.
    fn split_alpha_beta<'py>(
        &self,
        py: Python<'py>,
    ) -> PyResult<(Bound<'py, PyList>, Bound<'py, PyList>)> {
        let (a, b) = self.0.split_alpha_beta();
        Ok((rule_list(py, &a)?, rule_list(py, &b)?))
    }

    #[getter]
    fn rules_alpha<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        rule_list(py, &self.0.split_alpha_beta().0)
    }

    #[getter]
    fn rules_beta<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        rule_list(py, &self.0.split_alpha_beta().1)
    }
}

/// SymPy's `FactRules`: rules compiled into tables for forward chaining
/// (`full_implications`, `beta_rules`, `beta_triggers`) and backward
/// chaining (`prereq`).
#[pyclass(module = "sympy_bela.core.facts", name = "FactRules", subclass)]
pub(crate) struct FactRules(f::FactRules);

/// Project immutable C-owned tables into the original, readonly PyO3 carrier.
/// No native class installation or changes to public descriptor metadata.
pub(crate) fn compiled_rules_view<'py>(
    py: Python<'py>,
    rules: &f::FactRules,
) -> PyResult<Bound<'py, PyAny>> {
    Ok(Bound::new(py, FactRules(rules.clone()))?.into_any())
}

#[pymethods]
impl FactRules {
    #[new]
    fn new(rules: &Bound<'_, PyAny>) -> PyResult<Self> {
        let rules: Vec<String> = if let Ok(s) = rules.cast::<PyString>() {
            s.to_str()?.lines().map(str::to_string).collect()
        } else {
            rules
                .try_iter()?
                .map(|r| r?.extract::<String>())
                .collect::<PyResult<_>>()?
        };
        f::FactRules::new(&rules).map(FactRules).map_err(err)
    }

    /// The rules `({conditions}, implied)`, conditions and implications as
    /// `(fact, value)` pairs.
    #[getter]
    fn beta_rules<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let items = self
            .0
            .beta_rules
            .iter()
            .map(|(cond, imp)| {
                let cond = cond
                    .iter()
                    .map(|p| pair_obj(py, p))
                    .collect::<PyResult<Vec<_>>>()?;
                Ok((PySet::new(py, cond)?, pair_obj(py, imp)?))
            })
            .collect::<PyResult<Vec<_>>>()?;
        PyList::new(py, items)
    }

    /// The names of the facts the rules define.
    #[getter]
    fn defined_facts<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PySet>> {
        PySet::new(py, &self.0.defined_facts)
    }

    /// `{(fact, value): {(fact, value), ...}}`: all the implications of
    /// each fact's value.
    #[getter]
    fn full_implications<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let out = defaultdict(py, "set")?;
        for (k, imp) in &self.0.full_implications {
            let imp = imp
                .iter()
                .map(|p| pair_obj(py, p))
                .collect::<PyResult<Vec<_>>>()?;
            out.set_item(pair_obj(py, k)?, PySet::new(py, imp)?)?;
        }
        Ok(out)
    }

    /// `{(fact, value): [beta rule indices]}`: the beta rules each fact's
    /// value may trigger.
    #[getter]
    fn beta_triggers<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let out = defaultdict(py, "set")?;
        for (k, t) in &self.0.beta_triggers {
            out.set_item(pair_obj(py, k)?, PyList::new(py, t)?)?;
        }
        Ok(out)
    }

    /// `{fact: {fact, ...}}`: the facts that could determine each fact.
    #[getter]
    fn prereq<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        prereq_obj(py, &self.0.prereq)
    }

    /// The lines of the plain Python representation of the tables.
    fn print_rules<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        PyList::new(py, self.0.print_rules())?
            .try_iter()
            .map(Bound::into_any)
    }

    /// The plain Python representation of the tables.
    fn _to_python(&self) -> String {
        self.0.print_rules().join("\n")
    }

    /// The rules of the tables of their plain Python representation (a
    /// dict of `defined_facts`, `full_implications`, `prereq`,
    /// `beta_rules` and `beta_triggers`).
    #[classmethod]
    fn _from_python(cls: &Bound<'_, PyType>, data: &Bound<'_, PyAny>) -> PyResult<Self> {
        let _ = cls;
        let mut r = f::FactRules::default();
        for item in data
            .get_item("full_implications")?
            .call_method0("items")?
            .try_iter()?
        {
            let (k, v): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
            let imp = v
                .try_iter()?
                .map(|p| pair_of(&p?))
                .collect::<PyResult<_>>()?;
            r.full_implications.insert(pair_of(&k)?, imp);
        }
        for item in data
            .get_item("beta_triggers")?
            .call_method0("items")?
            .try_iter()?
        {
            let (k, v): (Bound<'_, PyAny>, Vec<usize>) = item?.extract()?;
            r.beta_triggers.insert(pair_of(&k)?, v);
        }
        for item in data.get_item("prereq")?.call_method0("items")?.try_iter()? {
            let (k, v): (String, Bound<'_, PyAny>) = item?.extract()?;
            let pre = v
                .try_iter()?
                .map(|p| p?.extract())
                .collect::<PyResult<_>>()?;
            r.prereq.insert(k, pre);
        }
        for item in data.get_item("beta_rules")?.try_iter()? {
            let (cond, imp): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
            let cond = cond
                .try_iter()?
                .map(|p| pair_of(&p?))
                .collect::<PyResult<_>>()?;
            r.beta_rules.push((cond, pair_of(&imp)?));
        }
        for fact in data.get_item("defined_facts")?.try_iter()? {
            r.defined_facts.insert(fact?.extract()?);
        }
        if r.beta_triggers
            .values()
            .flatten()
            .any(|&i| i >= r.beta_rules.len())
        {
            return Err(PyValueError::new_err("beta trigger out of range"));
        }
        Ok(FactRules(r))
    }

    /// `FactKB.deduce_all_facts`: tell the dict `kb` the facts (a mapping
    /// or `(fact, value)` pairs) and all they imply.
    fn _deduce(&self, kb: &Bound<'_, PyDict>, facts: &Bound<'_, PyAny>) -> PyResult<()> {
        deduce(&self.0, kb, facts)
    }
}

fn opt_bool(v: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
    if v.is_none() {
        Ok(None)
    } else {
        v.is_truthy().map(Some)
    }
}

fn deduce(rules: &f::FactRules, kb: &Bound<'_, PyDict>, facts: &Bound<'_, PyAny>) -> PyResult<()> {
    let py = kb.py();
    let items = if facts.has_attr("items")? {
        facts.call_method0("items")?
    } else {
        facts.clone()
    };
    let facts = items
        .try_iter()?
        .map(|item| {
            let (k, v): (String, Bound<'_, PyAny>) = item?.extract()?;
            Ok((k, opt_bool(&v)?))
        })
        .collect::<PyResult<Vec<_>>>()?;
    // The facts it holds, then the told ones in order.
    let mut store: Vec<(String, Option<bool>)> = kb
        .iter()
        .map(|(k, v)| Ok((k.extract::<String>()?, opt_bool(&v)?)))
        .collect::<PyResult<_>>()?;
    let res = rules.deduce_all_facts(&mut store, facts);
    for (k, v) in &store {
        let changed = match kb.get_item(k)? {
            Some(cur) => opt_bool(&cur)? != *v,
            None => true,
        };
        if changed {
            kb.set_item(k, v)?;
        }
    }
    match res {
        Ok(()) => Ok(()),
        Err(e) => {
            let cls = py
                .import("sympy_bela.core.facts")?
                .getattr("InconsistentAssumptions")?;
            Err(PyErr::from_value(cls.call1((kb, e.fact, e.value))?))
        }
    }
}

/// The compiled rules of the engine's assumptions, from its pre-generated
/// tables (`_load_pre_generated_assumption_rules`).
#[pyfunction]
fn _load_pre_generated_assumption_rules() -> FactRules {
    FactRules(f::assumption_rules().clone())
}

/// The assumption rules compiled afresh (`_generate_assumption_rules`).
#[pyfunction]
fn _generate_assumption_rules() -> PyResult<FactRules> {
    f::FactRules::new(f::ASSUMPTION_RULES)
        .map(FactRules)
        .map_err(err)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<FactRules>()?;
    m.add_class::<Prover>()?;
    m.add_function(wrap_pyfunction!(transitive_closure, m)?)?;
    m.add_function(wrap_pyfunction!(deduce_alpha_implications, m)?)?;
    m.add_function(wrap_pyfunction!(apply_beta_to_alpha_route, m)?)?;
    m.add_function(wrap_pyfunction!(rules_2prereq, m)?)?;
    m.add_function(wrap_pyfunction!(_base_fact, m)?)?;
    m.add_function(wrap_pyfunction!(_as_pair, m)?)?;
    m.add_function(wrap_pyfunction!(_load_pre_generated_assumption_rules, m)?)?;
    m.add_function(wrap_pyfunction!(_generate_assumption_rules, m)?)?;
    Ok(())
}
