//! Read-only Poly storage projection; class checking remains adapter glue.
use super::PyCapability;
use pyo3::prelude::*;
use bela_native::Value;
use bela_native::ops::slim_po4_poly_input::{POLY, SNAPSHOT};
use bela_native::payload::Attempt;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub(super) static DENSE_VIEW: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_matrix_output::DENSE_VIEW,
    decode: |host, _, like, arguments| {
        let __n16_source_12 = &arguments[0];
        let Some(rep) = bela_native_polys::models::transport::matrix_rep(&__n16_source_12) else {
            unreachable!("dense view storage")
        };
        let bela_polys::matrices::Rep::Dense(matrix) = &**rep else {
            unreachable!("dense view storage")
        };
        crate::polys::matrices::rep::ddm_obj(host.python(), matrix, Some(like))
            .map(|view| Attempt::Handled(crate::native::convert::retained_value(&view)))
            .map_err(crate::native::host::py_err)
    },
};
pub(super) static DOMAIN_VIEW: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_matrix_output::DOMAIN_VIEW,
    decode: |host, _, like, arguments| {
        let __n16_source_26 = &arguments[0];
        let Some(rep) = bela_native_polys::models::transport::matrix_rep(&__n16_source_26) else {
            unreachable!("domain matrix view storage")
        };
        crate::polys::matrices::rep::dm_obj(host.python(), &rep, Some(like))
            .map(|view| Attempt::Handled(crate::native::convert::retained_value(&view)))
            .map_err(crate::native::host::py_err)
    },
};

pub(super) static MATRIX_FIELD: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_matrix_input::FIELD,
    decode: |_, _, object, arguments| {
        let Value::Str(name) = &arguments[0] else {
            unreachable!("matrix field name")
        };
        object
            .getattr(name.as_ref())
            .map(|field| Attempt::Handled(crate::native::convert::retained_value(&field)))
            .map_err(crate::native::host::py_err)
    },
};
// Canonical integer/expression storage needs only wire unboxing, never a
// domain conversion. Transfer this transient snapshot once rather than box
// every scalar as Value and rebuild the same rows in the owner. Dynamic
// coefficients and all other domains retain the owner's conversion protocol.
fn stored_coefficient(
    context: &bela_core::Context,
    entry: &Bound<'_, PyAny>,
    domain: &bela_polys::domain::Dom,
) -> Result<Option<bela_polys::domain::Coef>, bela_native::NativeError> {
    use bela_polys::domain::{Coef, Dom};
    use bela_polytools::prelude::DomainsContext;
    if matches!(domain, Dom::ZZ) && entry.cast_exact::<pyo3::types::PyInt>().is_ok() {
        return Ok(Some(Coef::Int(
            crate::core::exact_integer(entry)
                .map_err(crate::native::host::py_err)?
                .expect("integer storage")
                .to_big(),
        )));
    }
    if matches!(domain, Dom::EXRAW(_)) && entry.cast::<crate::PyExpr>().is_ok() {
        let expression = crate::require(entry).map_err(crate::native::host::py_err)?;
        return Ok(Some(Coef::Ex(context.expr_ex_elem(expression))));
    }
    Ok(None)
}
fn dense_storage(
    context: &bela_core::Context,
    object: &Bound<'_, PyAny>,
    domain: &bela_polys::domain::Dom,
    rows: usize,
    cols: usize,
) -> Result<Option<bela_polys::matrices::Rep>, bela_native::NativeError> {
    use pyo3::types::PyList;
    use bela_polys::matrices::{DMat, Rep};
    let Ok(storage) = object.cast::<PyList>() else {
        return Ok(None);
    };
    let mut data = Vec::with_capacity(storage.len());
    for row in storage.iter() {
        let Ok(row) = row.cast::<PyList>() else {
            return Ok(None);
        };
        let mut entries = Vec::with_capacity(row.len());
        for entry in row.iter() {
            let Some(entry) = stored_coefficient(context, &entry, domain)? else {
                return Ok(None);
            };
            entries.push(entry);
        }
        data.push(entries);
    }
    Ok(Some(Rep::Dense(DMat::new(
        data,
        rows,
        cols,
        domain.clone(),
    ))))
}
fn sparse_storage(
    context: &bela_core::Context,
    object: &Bound<'_, PyAny>,
    domain: &bela_polys::domain::Dom,
    rows: usize,
    cols: usize,
) -> Result<Option<bela_polys::matrices::Rep>, bela_native::NativeError> {
    use pyo3::types::{PyDict, PyInt};
    use std::collections::BTreeMap;
    use bela_polys::matrices::{Rep, SMat};
    let Ok(storage) = object.cast::<PyDict>() else {
        return Ok(None);
    };
    let mut data = BTreeMap::new();
    for (i, row) in storage.iter() {
        if i.cast_exact::<PyInt>().is_err() {
            return Ok(None);
        }
        let Ok(i) = i.extract::<usize>() else {
            return Ok(None);
        };
        let Ok(row) = row.cast::<PyDict>() else {
            return Ok(None);
        };
        let mut entries = BTreeMap::new();
        for (j, entry) in row.iter() {
            if j.cast_exact::<PyInt>().is_err() {
                return Ok(None);
            }
            let Ok(j) = j.extract::<usize>() else {
                return Ok(None);
            };
            let Some(entry) = stored_coefficient(context, &entry, domain)? else {
                return Ok(None);
            };
            entries.insert(j, entry);
        }
        data.insert(i, entries);
    }
    Ok(Some(Rep::Sparse(SMat::new(
        data,
        rows,
        cols,
        domain.clone(),
    ))))
}

pub(super) static DENSE_INPUT: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_matrix_input::DENSE_INPUT,
    decode: |host, context, object, _| {
        // Preserve the legacy storage decoder's domain-before-shape order.
        // This is wire metadata only; coefficient coercion stays in the owner.
        let domain = object
            .getattr("domain")
            .and_then(|value| crate::polys::domains::dom_of(&value))
            .map_err(crate::native::host::py_err)?;
        let (rows, cols) = object
            .getattr("shape")
            .and_then(|value| value.extract::<(usize, usize)>())
            .map_err(crate::native::host::py_err)?;
        if let Some(storage) = dense_storage(context, object, &domain, rows, cols)? {
            return Ok(Attempt::Handled(Value::MatrixRep(std::sync::Arc::new(
                storage,
            ))));
        }
        let storage = match (DENSE_STORAGE.decode)(
            host,
            context,
            object,
            &[Value::Domain(domain.clone())],
        )? {
            Attempt::Handled(value) => value,
            _ => Value::None,
        };
        Ok(Attempt::Handled(Value::Tuple(vec![
            Value::Domain(domain),
            Value::int_u64(rows as u64),
            Value::int_u64(cols as u64),
            storage,
        ])))
    },
};

fn closed_scalar(
    entry: &Bound<'_, PyAny>,
    exraw: bool,
) -> Result<Option<Value>, bela_native::NativeError> {
    if entry.cast_exact::<pyo3::types::PyInt>().is_ok() {
        return Ok(Some(Value::Int(
            crate::core::exact_integer(entry)
                .map_err(crate::native::host::py_err)?
                .expect("exact integer"),
        )));
    }
    if exraw && entry.cast::<crate::PyExpr>().is_ok() {
        return Ok(Some(Value::Expr(
            crate::require(entry).map_err(crate::native::host::py_err)?,
        )));
    }
    Ok(None)
}
fn closed_sparse(
    object: &Bound<'_, PyAny>,
    domain: &bela_polys::domain::Dom,
) -> Result<Value, bela_native::NativeError> {
    use pyo3::types::PyDict;
    let Ok(rows) = object.cast::<PyDict>() else {
        return Ok(Value::None);
    };
    let exraw = matches!(domain, bela_polys::domain::Dom::EXRAW(_));
    let mut storage = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter() {
        let Some(i) = closed_scalar(&i, false)? else {
            return Ok(Value::None);
        };
        let Ok(row) = row.cast::<PyDict>() else {
            return Ok(Value::None);
        };
        let mut entries = Vec::with_capacity(row.len());
        for (j, entry) in row.iter() {
            let Some(j) = closed_scalar(&j, false)? else {
                return Ok(Value::None);
            };
            let Some(entry) = closed_scalar(&entry, exraw)? else {
                return Ok(Value::None);
            };
            entries.push((j, entry));
        }
        storage.push((i, Value::Dict(entries)));
    }
    Ok(Value::Dict(storage))
}
pub(super) static SPARSE_INPUT: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_matrix_input::SPARSE_INPUT,
    decode: |_, context, object, _| {
        let domain = object
            .getattr("domain")
            .and_then(|value| crate::polys::domains::dom_of(&value))
            .map_err(crate::native::host::py_err)?;
        let (rows, cols) = object
            .getattr("shape")
            .and_then(|value| value.extract::<(usize, usize)>())
            .map_err(crate::native::host::py_err)?;
        if let Some(storage) = sparse_storage(context, object, &domain, rows, cols)? {
            return Ok(Attempt::Handled(Value::MatrixRep(std::sync::Arc::new(
                storage,
            ))));
        }
        let storage = closed_sparse(object, &domain)?;
        Ok(Attempt::Handled(Value::Tuple(vec![
            Value::Domain(domain),
            Value::int_u64(rows as u64),
            Value::int_u64(cols as u64),
            storage,
        ])))
    },
};

pub(super) static DENSE_STORAGE: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_matrix_input::DENSE_STORAGE,
    decode: |_, _, object, arguments| {
        use pyo3::types::{PyInt, PyList};
        let Ok(rows) = object.cast::<PyList>() else {
            return Ok(Attempt::Declined);
        };
        let exraw = match &(arguments.first()) {
            Some(Value::Payload(__n16_payload_0))
                if bela_native_polys::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| {
                        matches!(__n16_data, bela_polys::domain::Dom::EXRAW(_))
                    }) =>
            {
                let bela_polys::domain::Dom::EXRAW(_) =
                    bela_native_polys::models::transport::DOMAIN
                        .borrow(&__n16_payload_0)
                        .expect("checked descriptor")
                else {
                    unreachable!("checked owner pattern")
                };
                true
            }
            _ => false,
        };
        let mut snapshot = Vec::with_capacity(rows.len());
        for row in rows.iter() {
            let Ok(row) = row.cast::<PyList>() else {
                return Ok(Attempt::Declined);
            };
            let mut entries = Vec::with_capacity(row.len());
            for entry in row.iter() {
                if entry.cast_exact::<PyInt>().is_ok() {
                    let integer = crate::core::exact_integer(&entry)
                        .map_err(crate::native::host::py_err)?
                        .expect("exact Python integer");
                    entries.push(Value::Int(integer));
                } else if exraw && entry.cast::<crate::PyExpr>().is_ok() {
                    entries.push(Value::Expr(
                        crate::require(&entry).map_err(crate::native::host::py_err)?,
                    ));
                } else {
                    // No callbacks have run. Leave dynamic coefficients to the
                    // owner's live iterator protocol, including mutation order.
                    return Ok(Attempt::Declined);
                }
            }
            snapshot.push(Value::List(entries));
        }
        Ok(Attempt::Handled(Value::List(snapshot)))
    },
};

pub(super) static MATMUL_BUILTINS: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_dense::MATMUL_BUILTINS,
    decode: |host, _, _, _| {
        static OPS: pyo3::sync::PyOnceLock<Vec<Py<PyAny>>> = pyo3::sync::PyOnceLock::new();
        let py = host.python();
        let ops = OPS
            .get_or_try_init(py, || -> PyResult<Vec<Py<PyAny>>> {
                let builtins = py.import("builtins")?;
                Ok(vec![
                    builtins.getattr("zip")?.unbind(),
                    builtins.getattr("map")?.unbind(),
                    builtins.getattr("sum")?.unbind(),
                    py.import("operator")?.getattr("mul")?.unbind(),
                    py.get_type::<pyo3::types::PyTuple>().into_any().unbind(),
                ])
            })
            .map_err(crate::native::host::py_err)?;
        Ok(Attempt::Handled(Value::Tuple(
            ops.iter()
                .map(|op| crate::native::convert::retained_value(op.bind(py)))
                .collect(),
        )))
    },
};

pub(super) static MODULE: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::MODULE,
    decode: |host, _, name, _| {
        let name = name
            .extract::<String>()
            .map_err(crate::native::host::py_err)?;
        let name = crate::naming::sympy_module_path(&name);
        let module = host
            .python()
            .import(name.as_ref())
            .map_err(crate::native::host::py_err)?;
        Ok(Attempt::Handled(crate::native::convert::retained_value(
            &module.into_any(),
        )))
    },
};

pub(super) static TYPE_LABEL: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::TYPE_LABEL,
    decode: |_, _, object, _| {
        let label = object
            .get_type()
            .qualname()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|_| "<failed to extract type name>".into());
        Ok(Attempt::Handled(Value::str(&label)))
    },
};

pub(super) static PRIME: super::PyCodec = super::PyCodec {
    descriptor: bela_native::ops::slim_po4_nf_primes::PRIME.descriptor(),
    encode: |host, _, value| {
        let state = bela_native::ops::slim_po4_nf_primes::PRIME
            .retain(&value)
            .expect("prime codec");
        pyo3::Bound::new(
            host.python(),
            crate::polys::numberfields::primes::PrimeIdeal { state },
        )
        .map(|value| value.into_any().unbind())
    },
};
pub(super) static PRIME_VIEW: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_nf_primes::SNAPSHOT,
    decode: |_, _, object, _| {
        object
            .cast::<crate::polys::numberfields::primes::PrimeIdeal>()
            .map(|value| {
                Attempt::Handled(
                    bela_native::ops::slim_po4_nf_primes::PRIME
                        .value(value.borrow().state.clone()),
                )
            })
            .map_err(|error| crate::native::host::py_err(error.into()))
    },
};
pub(super) static OBJECTS: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::OBJECTS,
    decode: |_, _, object, arguments| {
        object
            .extract::<Vec<Bound<'_, PyAny>>>()
            .map(|values| {
                Attempt::Handled(Value::List(
                    values
                        .iter()
                        .map(crate::native::convert::retained_value)
                        .collect(),
                ))
            })
            .map_err(|error| {
                let error = if let Some(Value::Str(parameter)) = arguments.first()
                    && !parameter.is_empty()
                {
                    pyo3::impl_::extract_argument::argument_extraction_error(
                        object.py(),
                        parameter,
                        error,
                    )
                } else {
                    error
                };
                crate::native::host::py_err(error)
            })
    },
};

pub(super) static OF_TYPE: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::OF_TYPE,
    decode: |_, _, object, arguments| {
        let Some(domain) = arguments
            .first()
            .and_then(bela_native_polys::models::transport::domain)
        else {
            return Ok(Attempt::Declined);
        };
        Ok(Attempt::Handled(Value::Bool(
            crate::polys::domains::convert::of_type(object, domain),
        )))
    },
};

pub(super) static PUBLISH: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::PUBLISH,
    decode: |_, _, object, _| {
        Ok(Attempt::Handled(crate::native::convert::retained_value(
            object,
        )))
    },
};

pub(super) static PAIR: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::PAIR,
    decode: |_, _, object, _| {
        object
            .extract::<(Bound<'_, PyAny>, Bound<'_, PyAny>)>()
            .map(|(a, b)| {
                Attempt::Handled(Value::Tuple(vec![
                    crate::native::convert::retained_value(&a),
                    crate::native::convert::retained_value(&b),
                ]))
            })
            .map_err(crate::native::host::py_err)
    },
};

pub(super) static PAIRS: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::PAIRS,
    decode: |_, _, object, _| {
        object
            .extract::<Vec<(Bound<'_, PyAny>, Bound<'_, PyAny>)>>()
            .map(|values| {
                Attempt::Handled(Value::List(
                    values
                        .into_iter()
                        .map(|(a, b)| {
                            Value::Tuple(vec![
                                crate::native::convert::retained_value(&a),
                                crate::native::convert::retained_value(&b),
                            ])
                        })
                        .collect(),
                ))
            })
            .map_err(crate::native::host::py_err)
    },
};

pub(super) static SHAPE: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::SHAPE,
    decode: |_, _, object, _| {
        object
            .extract::<(usize, usize)>()
            .map(|(rows, cols)| {
                Attempt::Handled(Value::Tuple(vec![
                    Value::int_u64(rows as u64),
                    Value::int_u64(cols as u64),
                ]))
            })
            .map_err(crate::native::host::py_err)
    },
};

pub(super) static INTEGER: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::INTEGER,
    decode: |_, _, object, arguments| {
        object
            .extract::<num_bigint::BigInt>()
            .map(|value| Attempt::Handled(Value::Int(value.into())))
            .map_err(|error| {
                let error = if let Some(Value::Str(parameter)) = arguments.first()
                    && !parameter.is_empty()
                {
                    pyo3::impl_::extract_argument::argument_extraction_error(
                        object.py(),
                        parameter,
                        error,
                    )
                } else {
                    error
                };
                crate::native::host::py_err(error)
            })
    },
};

pub(super) static UNSIGNED: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::UNSIGNED,
    decode: |_, _, object, arguments| {
        object
            .extract::<usize>()
            .map(|value| Attempt::Handled(Value::int_u64(value as u64)))
            .map_err(|error| {
                let error = if let Some(Value::Str(parameter)) = arguments.first()
                    && !parameter.is_empty()
                {
                    pyo3::impl_::extract_argument::argument_extraction_error(
                        object.py(),
                        parameter,
                        error,
                    )
                } else {
                    error
                };
                crate::native::host::py_err(error)
            })
    },
};
pub(super) static UNSIGNED_VECTOR: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::UNSIGNED_VECTOR,
    decode: |_, _, object, _| {
        object
            .extract::<Vec<usize>>()
            .map(|values| {
                Attempt::Handled(Value::List(
                    values
                        .into_iter()
                        .map(|v| Value::int_u64(v as u64))
                        .collect(),
                ))
            })
            .map_err(crate::native::host::py_err)
    },
};

pub(super) static BASIC: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::BASIC,
    decode: |_, _, object, _| {
        Ok(Attempt::Handled(Value::Bool(
            object.is_instance_of::<crate::PyExpr>(),
        )))
    },
};
pub(super) static SIGNED: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::SIGNED,
    decode: |_, _, object, _| {
        object
            .extract::<i64>()
            .map(|value| Attempt::Handled(Value::int(value)))
            .map_err(crate::native::host::py_err)
    },
};

pub(super) static BOOL: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::BOOL,
    decode: |_, _, object, arguments| {
        object
            .extract::<bool>()
            .map(|value| Attempt::Handled(Value::Bool(value)))
            .map_err(|error| {
                let error = if let Some(Value::Str(parameter)) = arguments.first() {
                    pyo3::impl_::extract_argument::argument_extraction_error(
                        object.py(),
                        parameter,
                        error,
                    )
                } else {
                    error
                };
                crate::native::host::py_err(error)
            })
    },
};

pub(super) static VIEW_CLASS: PyCapability = PyCapability {
    capability: &bela_native::ops::slim_po4_source_types::VIEW_CLASS,
    decode: |host, _, _, arguments| {
        let Some(Value::Str(name)) = arguments.first() else {
            return Ok(Attempt::Declined);
        };
        let py = host.python();
        let class =
            match name.as_ref() {
                "list" => py.get_type::<pyo3::types::PyList>(),
                "tuple" => py.get_type::<pyo3::types::PyTuple>(),
                "dict" => py.get_type::<pyo3::types::PyDict>(),
                "object" => py.get_type::<PyAny>(),
                "DDM" => crate::polys::matrices::rep::ddm_class(py)
                    .map_err(crate::native::host::py_err)?,
                "DomainMatrix" => crate::polys::matrices::rep::dm_class(py)
                    .map_err(crate::native::host::py_err)?,
                _ => return Ok(Attempt::Declined),
            };
        Ok(Attempt::Handled(crate::native::convert::retained_value(
            class.as_any(),
        )))
    },
};

pub(super) static POLY_SNAPSHOT: PyCapability = PyCapability {
    capability: &SNAPSHOT,
    decode: |_, _, object, _| {
        object
            .cast::<crate::PyPoly>()
            .map(|poly| Attempt::Handled(POLY.value(std::sync::Arc::new(poly.get().inner.clone()))))
            .map_err(|error| crate::native::host::py_err(error.into()))
    },
};
