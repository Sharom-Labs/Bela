//! PrimeIdeal's source view; captured arithmetic and ordinary methods are shared.
use crate::native::convert::retained_value;
use num_bigint::BigInt;
use pyo3::basic::CompareOp;
use pyo3::prelude::*;
use std::sync::Arc;
use bela_native::ops::slim_po4_nf_primes as shared;

type Obj<'py> = Bound<'py, PyAny>;
type R<'py> = PyResult<Obj<'py>>;
#[pyclass(name = "PrimeIdeal", module = "sympy_bela.polys.numberfields.primes")]
pub struct PrimeIdeal {
    pub(crate) state: Arc<shared::PrimeRecord>,
}
impl PrimeIdeal {
    fn wire<'py>(
        &self,
        py: Python<'py>,
        op: &'static bela_native::Op,
        values: Vec<bela_native::Value>,
    ) -> R<'py> {
        let value = crate::native::with_ctx(py, |c| {
            let mut arguments = vec![shared::PRIME.value(self.state.clone())];
            arguments.extend(values);
            op.run(
                c,
                &bela_native::bind(
                    op,
                    arguments,
                    std::iter::empty::<(&str, bela_native::Value)>(),
                )?,
            )
        })?;
        crate::native::convert::to_py(py, value, None)
    }
    fn submodule<'py>(&self, py: Python<'py>) -> R<'py> {
        let value = crate::native::with_ctx(py, |c| shared::submodule(c, &self.state))?;
        crate::native::convert::to_py(py, value, None)
    }
}
#[pymethods]
impl PrimeIdeal {
    #[new]
    #[pyo3(signature = (ZK, p, alpha, f, e=None))]
    #[allow(non_snake_case)]
    fn py_new(
        ZK: &Obj<'_>,
        p: BigInt,
        alpha: &Obj<'_>,
        f: usize,
        e: Option<usize>,
    ) -> PyResult<Self> {
        let value = crate::native::with_ctx(ZK.py(), |c| {
            let values = [
                retained_value(ZK),
                bela_native::Value::Int(p.into()),
                retained_value(alpha),
                bela_native::Value::int_u64(f as u64),
                e.map_or(bela_native::Value::None, |e| {
                    bela_native::Value::int_u64(e as u64)
                }),
            ];
            shared::NEW.run(
                c,
                &bela_native::bind(
                    &shared::NEW,
                    values.to_vec(),
                    std::iter::empty::<(&str, bela_native::Value)>(),
                )?,
            )
        })?;
        Ok(Self {
            state: shared::PRIME
                .retain(&value)
                .expect("prime constructor result"),
        })
    }
    #[getter(ZK)]
    fn zk<'py>(&self, py: Python<'py>) -> R<'py> {
        crate::native::convert::to_py(py, self.state.zk.clone(), None)
    }
    #[getter]
    fn p(&self) -> BigInt {
        self.state.inner.p.clone()
    }
    #[getter]
    fn alpha<'py>(&self, py: Python<'py>) -> R<'py> {
        let value = crate::native::with_ctx(py, |c| {
            bela_native::ops::slim_po4_nf_modules::wrap_element(
                c,
                self.state.inner.alpha.clone(),
                &self.state.zk,
            )
        })?;
        crate::native::convert::to_py(py, value, None)
    }
    #[getter]
    fn f(&self) -> usize {
        self.state.inner.f
    }
    #[getter]
    fn e(&self) -> usize {
        self.state.inner.e
    }
    #[getter]
    fn is_inert(&self) -> bool {
        self.state.inner.is_inert()
    }
    #[pyo3(signature = (field_gen=None, just_gens=false))]
    fn repr(
        &self,
        py: Python<'_>,
        field_gen: Option<&Obj<'_>>,
        just_gens: bool,
    ) -> PyResult<String> {
        self.wire(
            py,
            &shared::REPR,
            vec![
                field_gen.map_or(bela_native::Value::None, retained_value),
                bela_native::Value::Bool(just_gens),
            ],
        )?
        .extract()
    }
    fn as_submodule<'py>(&self, py: Python<'py>) -> R<'py> {
        self.wire(py, &shared::AS_SUBMODULE, vec![])
    }
    fn test_factor<'py>(&self, py: Python<'py>) -> R<'py> {
        self.wire(py, &shared::TEST_FACTOR, vec![])
    }
    #[allow(non_snake_case)]
    fn valuation(&self, I: &Obj<'_>) -> PyResult<usize> {
        self.wire(I.py(), &shared::VALUATION, vec![retained_value(I)])?
            .extract()
    }
    fn reduce_element<'py>(&self, elt: &Obj<'py>) -> R<'py> {
        self.wire(elt.py(), &shared::REDUCE_ELEMENT, vec![retained_value(elt)])
    }
    #[allow(non_snake_case)]
    fn reduce_ANP<'py>(&self, py: Python<'py>, a: &Obj<'py>) -> R<'py> {
        self.wire(py, &shared::REDUCE_ANP, vec![retained_value(a)])
    }
    fn reduce_alg_num<'py>(&self, py: Python<'py>, a: &Obj<'py>) -> R<'py> {
        self.wire(py, &shared::REDUCE_ALG_NUM, vec![retained_value(a)])
    }
    fn __str__(&self, py: Python<'_>) -> PyResult<String> {
        crate::native::with_ctx(py, |c| shared::string(c, &self.state))
    }
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        crate::native::with_ctx(py, |c| {
            shared::representation(c, &self.state, &bela_native::Value::None, false)
        })
    }
    fn __richcmp__(&self, py: Python<'_>, other: &Obj<'_>, op: CompareOp) -> PyResult<Py<PyAny>> {
        if !other.is_instance_of::<PrimeIdeal>() || !matches!(op, CompareOp::Eq | CompareOp::Ne) {
            return Ok(py.NotImplemented());
        }
        let other = other.call_method0("as_submodule")?;
        let equal = self.submodule(py)?.eq(other)?;
        Ok(pyo3::types::PyBool::new(
            py,
            if matches!(op, CompareOp::Eq) {
                equal
            } else {
                !equal
            },
        )
        .to_owned()
        .into_any()
        .unbind())
    }
    fn __add__<'py>(&self, py: Python<'py>, other: &Obj<'py>) -> R<'py> {
        self.submodule(py)?.add(other)
    }
    fn __radd__<'py>(&self, py: Python<'py>, other: &Obj<'py>) -> R<'py> {
        self.submodule(py)?.add(other)
    }
    fn __mul__<'py>(&self, py: Python<'py>, other: &Obj<'py>) -> R<'py> {
        let other = if other.is_instance_of::<PrimeIdeal>() {
            other.call_method0("as_submodule")?
        } else {
            other.clone()
        };
        self.submodule(py)?.mul(other)
    }
    fn __rmul__<'py>(&self, py: Python<'py>, other: &Obj<'py>) -> R<'py> {
        self.__mul__(py, other)
    }
    fn __pow__<'py>(slf: &Bound<'py, Self>, e: i64, _modulo: &Obj<'py>) -> R<'py> {
        let py = slf.py();
        match e {
            0 => slf.borrow().zk(py),
            1 => Ok(slf.clone().into_any()),
            e if e > 1 => slf.borrow().submodule(py)?.pow(e, py.None()),
            _ => Ok(py.NotImplemented().into_bound(py)),
        }
    }
}
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PrimeIdeal>()?;
    let class = m.py().get_type::<PrimeIdeal>();
    crate::native::_native_install(&class, "PrimeIdeal")?;
    class.setattr(
        "__doc__",
        shared::NEW.documentation(crate::sympy_docs::sympy_doc),
    )?;
    crate::native::add_functions(
        m,
        &[
            "_check_formal_conditions_for_maximal_order",
            "prime_valuation",
            "_two_elt_rep",
            "prime_decomp",
        ],
    )
}
