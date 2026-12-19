use super::*;

// ---- Hosted stores (A2.6): whole Python operations -------------------------

#[derive(Debug)]
pub(super) struct HostedList(pub(super) Pinned);
impl list::HostList for HostedList {
    fn len(&self) -> Result<usize> {
        leased(|py| self.0.bind(py).len())
    }
    fn get_item(&self, index: i64) -> Result<Value> {
        leased(|py| self.0.bind(py).get_item(index).map(raw))
    }
    fn set_item(&self, index: i64, value: Value) -> Result<()> {
        leased(|py| self.0.bind(py).set_item(index, py_value(py, value)?))
    }
    fn append(&self, value: Value) -> Result<()> {
        leased(|py| {
            self.0
                .bind(py)
                .call_method1("append", (py_value(py, value)?,))
                .map(drop)
        })
    }
    fn insert(&self, index: i64, value: Value) -> Result<()> {
        leased(|py| {
            self.0
                .bind(py)
                .call_method1("insert", (index, py_value(py, value)?))
                .map(drop)
        })
    }
    fn pop(&self, index: i64) -> Result<Value> {
        leased(|py| self.0.bind(py).call_method1("pop", (index,)).map(raw))
    }
    fn remove(&self, value: &Value) -> Result<()> {
        leased(|py| {
            self.0
                .bind(py)
                .call_method1("remove", (py_value(py, value.clone())?,))
                .map(drop)
        })
    }
    fn clear(&self) -> Result<()> {
        leased(|py| self.0.bind(py).call_method0("clear").map(drop))
    }
    fn items(&self) -> Result<Vec<Value>> {
        leased(|py| {
            self.0
                .bind(py)
                .try_iter()?
                .map(|item| item.map(raw))
                .collect()
        })
    }
    fn value_items(&self) -> Result<Vec<Value>> {
        leased(|py| {
            self.0
                .bind(py)
                .try_iter()?
                .map(|item| data_value(&item?, 0))
                .collect()
        })
    }
    fn repr(&self) -> Result<String> {
        leased(|py| self.0.bind(py).repr().map(|s| s.to_string()))
    }
    fn iterator(&self) -> Result<Value> {
        leased(|py| Ok(runtime_iterator(self.0.bind(py).try_iter()?.into_any())))
    }
    fn object(&self) -> Result<Value> {
        leased(|py| Ok(raw(self.0.bind(py))))
    }
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value> {
        leased(|py| {
            let args = args
                .into_iter()
                .map(|a| py_value(py, a))
                .collect::<PyResult<Vec<_>>>()?;
            out(self
                .0
                .bind(py)
                .call_method1(method, pyo3::types::PyTuple::new(py, args)?)?)
        })
    }
}

#[derive(Debug)]
pub(super) struct HostedMap(pub(super) Pinned);
impl dict::HostMap for HostedMap {
    fn get_native_item(&self, key: &Value) -> Result<Value> {
        leased(|py| out(self.0.bind(py).get_item(py_value(py, key.clone())?)?))
    }
    fn get_optional(&self, key: &Value) -> Result<Option<Value>> {
        leased(|py| {
            self.0
                .bind(py)
                .cast::<PyDict>()?
                .get_item(py_value(py, key.clone())?)
                .map(|value| value.map(raw))
        })
    }
    fn len(&self) -> Result<usize> {
        leased(|py| self.0.bind(py).len())
    }
    fn get_item(&self, key: &Value) -> Result<Value> {
        leased(|py| {
            self.0
                .bind(py)
                .get_item(py_value(py, key.clone())?)
                .map(raw)
        })
    }
    fn contains(&self, key: &Value) -> Result<bool> {
        leased(|py| self.0.bind(py).contains(py_value(py, key.clone())?))
    }
    fn set_item(&self, key: Value, value: Value) -> Result<()> {
        leased(|py| {
            self.0
                .bind(py)
                .set_item(py_value(py, key)?, py_value(py, value)?)
        })
    }
    fn del_item(&self, key: &Value) -> Result<()> {
        leased(|py| self.0.bind(py).del_item(py_value(py, key.clone())?))
    }
    fn get(&self, key: &Value, default: Value) -> Result<Value> {
        leased(|py| {
            self.0
                .bind(py)
                .call_method1("get", (py_value(py, key.clone())?, py_value(py, default)?))
                .map(raw)
        })
    }
    fn pop(&self, key: &Value, default: Option<Value>) -> Result<Value> {
        leased(|py| {
            let key = py_value(py, key.clone())?;
            let object = self.0.bind(py);
            match default {
                Some(d) => object.call_method1("pop", (key, py_value(py, d)?)),
                None => object.call_method1("pop", (key,)),
            }
            .map(raw)
        })
    }
    fn popitem(&self, last: bool) -> Result<(Value, Value)> {
        leased(|py| {
            let object = self.0.bind(py);
            let pair = if object.is_exact_instance_of::<PyDict>() {
                object.call_method0("popitem")?
            } else {
                object.call_method1("popitem", (last,))?
            };
            Ok((raw(pair.get_item(0)?), raw(pair.get_item(1)?)))
        })
    }
    fn move_to_end(&self, key: &Value, last: bool) -> Result<()> {
        leased(|py| {
            self.0
                .bind(py)
                .call_method1("move_to_end", (py_value(py, key.clone())?, last))
                .map(drop)
        })
    }
    fn clear(&self) -> Result<()> {
        leased(|py| self.0.bind(py).call_method0("clear").map(drop))
    }
    fn items(&self) -> Result<Vec<(Value, Value)>> {
        leased(|py| {
            let items = self.0.bind(py).call_method0("items")?;
            items
                .try_iter()?
                .map(|pair| {
                    let pair = pair?;
                    Ok((raw(pair.get_item(0)?), raw(pair.get_item(1)?)))
                })
                .collect()
        })
    }
    fn value_items(&self) -> Result<Vec<(Value, Value)>> {
        leased(|py| {
            self.0
                .bind(py)
                .call_method0("items")?
                .try_iter()?
                .map(|pair| {
                    let pair = pair?;
                    Ok((
                        data_value(&pair.get_item(0)?, 0)?,
                        data_value(&pair.get_item(1)?, 0)?,
                    ))
                })
                .collect()
        })
    }
    fn repr(&self) -> Result<String> {
        leased(|py| self.0.bind(py).repr().map(|s| s.to_string()))
    }
    fn iterator(&self, method: &str) -> Result<Value> {
        leased(|py| {
            let view = self.0.bind(py).call_method0(method)?;
            Ok(runtime_iterator(view.try_iter()?.into_any()))
        })
    }
    fn object(&self) -> Result<Value> {
        leased(|py| Ok(raw(self.0.bind(py))))
    }
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value> {
        leased(|py| {
            let args = args
                .into_iter()
                .map(|a| py_value(py, a))
                .collect::<PyResult<Vec<_>>>()?;
            out(self
                .0
                .bind(py)
                .call_method1(method, pyo3::types::PyTuple::new(py, args)?)?)
        })
    }
    fn default_factory(&self) -> Result<Value> {
        leased(|py| out(self.0.bind(py).getattr("default_factory")?))
    }
    fn set_default_factory(&self, factory: Value) -> Result<()> {
        leased(|py| {
            self.0
                .bind(py)
                .setattr("default_factory", py_value(py, factory)?)
        })
    }
}

#[derive(Debug)]
pub(super) struct HostedSet(pub(super) Pinned);
impl bela_native::object::set::HostSet for HostedSet {
    fn len(&self) -> Result<usize> {
        leased(|py| self.0.bind(py).len())
    }
    fn contains(&self, v: &Value) -> Result<bool> {
        leased(|py| self.0.bind(py).contains(py_value(py, v.clone())?))
    }
    fn items(&self) -> Result<Vec<Value>> {
        leased(|py| {
            self.0
                .bind(py)
                .try_iter()?
                .map(|item| item.map(raw))
                .collect()
        })
    }
    fn repr(&self) -> Result<String> {
        leased(|py| self.0.bind(py).repr().map(|s| s.to_string()))
    }
    fn iterator(&self) -> Result<Value> {
        leased(|py| Ok(runtime_iterator(self.0.bind(py).try_iter()?.into_any())))
    }
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value> {
        leased(|py| {
            let args = args
                .into_iter()
                .map(|a| py_value(py, a))
                .collect::<PyResult<Vec<_>>>()?;
            out(self
                .0
                .bind(py)
                .call_method1(method, pyo3::types::PyTuple::new(py, args)?)?)
        })
    }
    fn object(&self) -> Result<Value> {
        leased(|py| Ok(raw(self.0.bind(py))))
    }
}

/// The builtin part of a `dict`/`list` subclass view: each operation is the
/// genuine builtin method called on the view (`dict.__getitem__(v, k)`), so
/// the subclass's overrides never run, as for inherited builtin behaviour.
#[derive(Debug)]
pub(super) struct BuiltinPart(pub(super) Pinned, pub(super) bool);
impl BuiltinPart {
    fn call<'py>(
        &self,
        py: Python<'py>,
        name: &str,
        args: Vec<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let base = if self.1 {
            py.get_type::<PyList>()
        } else {
            py.get_type::<PyDict>()
        };
        let mut all = vec![self.0.bind(py)];
        all.extend(args);
        base.getattr(name)?
            .call1(pyo3::types::PyTuple::new(py, all)?)
    }
    fn run(&self, name: &str, args: Vec<Value>) -> Result<Value> {
        leased(|py| {
            let args = args
                .into_iter()
                .map(|a| py_value(py, a))
                .collect::<PyResult<Vec<_>>>()?;
            out(self.call(py, name, args)?)
        })
    }
}
impl dict::HostMap for BuiltinPart {
    fn get_native_item(&self, key: &Value) -> Result<Value> {
        leased(|py| out(self.call(py, "__getitem__", vec![py_value(py, key.clone())?])?))
    }
    fn get_optional(&self, key: &Value) -> Result<Option<Value>> {
        leased(|py| {
            self.0
                .bind(py)
                .cast::<PyDict>()?
                .get_item(py_value(py, key.clone())?)
                .map(|value| value.map(raw))
        })
    }
    fn len(&self) -> Result<usize> {
        leased(|py| self.call(py, "__len__", vec![])?.extract())
    }
    fn get_item(&self, key: &Value) -> Result<Value> {
        self.run("__getitem__", vec![key.clone()])
    }
    fn contains(&self, key: &Value) -> Result<bool> {
        leased(|py| {
            self.call(py, "__contains__", vec![py_value(py, key.clone())?])?
                .extract()
        })
    }
    fn set_item(&self, key: Value, value: Value) -> Result<()> {
        self.run("__setitem__", vec![key, value]).map(drop)
    }
    fn del_item(&self, key: &Value) -> Result<()> {
        self.run("__delitem__", vec![key.clone()]).map(drop)
    }
    fn get(&self, key: &Value, default: Value) -> Result<Value> {
        self.run("get", vec![key.clone(), default])
    }
    fn pop(&self, key: &Value, default: Option<Value>) -> Result<Value> {
        let mut args = vec![key.clone()];
        args.extend(default);
        self.run("pop", args)
    }
    fn popitem(&self, _last: bool) -> Result<(Value, Value)> {
        leased(|py| {
            let pair = self.call(py, "popitem", vec![])?;
            Ok((raw(pair.get_item(0)?), raw(pair.get_item(1)?)))
        })
    }
    fn move_to_end(&self, _key: &Value, _last: bool) -> Result<()> {
        Err(
            bela_core::Error::Attribute("'dict' object has no attribute 'move_to_end'".into())
                .into(),
        )
    }
    fn clear(&self) -> Result<()> {
        self.run("clear", vec![]).map(drop)
    }
    fn items(&self) -> Result<Vec<(Value, Value)>> {
        leased(|py| {
            self.call(py, "items", vec![])?
                .try_iter()?
                .map(|pair| {
                    let pair = pair?;
                    Ok((raw(pair.get_item(0)?), raw(pair.get_item(1)?)))
                })
                .collect()
        })
    }
    fn repr(&self) -> Result<String> {
        leased(|py| self.call(py, "__repr__", vec![])?.extract())
    }
    fn iterator(&self, method: &str) -> Result<Value> {
        leased(|py| {
            Ok(runtime_iterator(
                self.call(py, method, vec![])?.try_iter()?.into_any(),
            ))
        })
    }
    fn object(&self) -> Result<Value> {
        leased(|py| Ok(raw(self.0.bind(py))))
    }
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value> {
        self.run(method, args)
    }
}
impl list::HostList for BuiltinPart {
    fn len(&self) -> Result<usize> {
        leased(|py| self.call(py, "__len__", vec![])?.extract())
    }
    fn get_item(&self, index: i64) -> Result<Value> {
        self.run("__getitem__", vec![Value::int(index)])
    }
    fn set_item(&self, index: i64, value: Value) -> Result<()> {
        self.run("__setitem__", vec![Value::int(index), value])
            .map(drop)
    }
    fn append(&self, value: Value) -> Result<()> {
        self.run("append", vec![value]).map(drop)
    }
    fn insert(&self, index: i64, value: Value) -> Result<()> {
        self.run("insert", vec![Value::int(index), value]).map(drop)
    }
    fn pop(&self, index: i64) -> Result<Value> {
        self.run("pop", vec![Value::int(index)])
    }
    fn remove(&self, value: &Value) -> Result<()> {
        self.run("remove", vec![value.clone()]).map(drop)
    }
    fn clear(&self) -> Result<()> {
        self.run("clear", vec![]).map(drop)
    }
    fn items(&self) -> Result<Vec<Value>> {
        leased(|py| {
            let it = self.call(py, "__iter__", vec![])?;
            it.try_iter()?.map(|x| x.map(raw)).collect()
        })
    }
    fn repr(&self) -> Result<String> {
        leased(|py| self.call(py, "__repr__", vec![])?.extract())
    }
    fn iterator(&self) -> Result<Value> {
        leased(|py| {
            Ok(runtime_iterator(
                self.call(py, "__iter__", vec![])?.into_any(),
            ))
        })
    }
    fn object(&self) -> Result<Value> {
        leased(|py| Ok(raw(self.0.bind(py))))
    }
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value> {
        self.run(method, args)
    }
}
