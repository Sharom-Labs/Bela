//! Randomness host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        fn random_override(
            &self,
            source: &Value,
            name: &str,
            args: Vec<Value>,
        ) -> Result<Option<Value>, NativeError> {
            if matches!(source, Value::Random(_)) {
                return Ok(None);
            }
            let method = match source {
                Value::Builtin("_sympy_random") => super::random::overridden_global(
                    self.py
                        .import("sympy_bela._random")
                        .map_err(py_err)?
                        .as_any(),
                    "rng",
                    name,
                )?,
                Value::Builtin("_stdlib_random") => super::random::overridden_global(
                    self.py.import("random").map_err(py_err)?.as_any(),
                    "_inst",
                    name,
                )?,
                _ => super::random::overridden(&self.obj(source)?, name)?,
            };
            let Some(method) = method else {
                return Ok(None);
            };
            let args = args
                .into_iter()
                .map(|a| self.obj(&a))
                .collect::<Result<Vec<_>, _>>()?;
            let args = pyo3::types::PyTuple::new(self.py, args).map_err(py_err)?;
            let value = method.call1(args).map_err(py_err)?;
            Ok(Some(super::free_groups::raw(value)))
        }
        fn random_sample_override(
            &self,
            source: &Value,
            n: usize,
            k: &Value,
        ) -> Result<Option<Value>, NativeError> {
            if matches!(source, Value::Random(_)) {
                return Ok(None);
            }
            let Some(method) = super::random::overridden(&self.obj(source)?, "sample")? else {
                return Ok(None);
            };
            let population = self
                .py
                .import("builtins")
                .and_then(|m| m.getattr("range"))
                .and_then(|r| r.call1((n,)))
                .map_err(py_err)?;
            let value = method.call1((population, self.obj(k)?)).map_err(py_err)?;
            Ok(Some(super::free_groups::raw(value)))
        }

        fn random_new(&self, seed: &Value) -> Result<Value, NativeError> {
            super::random::new(&self.obj(seed)?)
        }

        fn random_set_state(
            &self,
            source: &Value,
            state: &dyn std::any::Any,
        ) -> Result<(), NativeError> {
            if matches!(source, Value::Random(_)) {
                return bela_native::random::replace_state(source, state);
            }
            let object = match source {
                Value::Builtin("_stdlib_random") => self
                    .py
                    .import("random")
                    .and_then(|m| m.getattr("_inst"))
                    .map_err(py_err)?,
                Value::Builtin("_sympy_random") => self
                    .py
                    .import("sympy_bela._random")
                    .and_then(|m| m.getattr("rng"))
                    .map_err(py_err)?,
                _ => self.obj(source)?,
            };
            if let Ok(stream) = object.cast::<super::random::RandomStream>() {
                return bela_native::random::replace_state(
                    &Value::Random(stream.get().stream.clone()),
                    state,
                );
            }
            let state = bela_native::random::state(state)?;
            let (words, index, gaussian) = state.state();
            let mut words: Vec<usize> = words.iter().map(|w| *w as usize).collect();
            words.push(index);
            let words = pyo3::types::PyTuple::new(self.py, words).map_err(py_err)?;
            object
                .call_method1("setstate", ((3, words, gaussian),))
                .map_err(py_err)?;
            Ok(())
        }

        fn random_source(
            &self,
            value: &Value,
        ) -> Result<bela_native::runtime_random::Source<'_>, NativeError> {
            if matches!(value, Value::Random(_)) {
                return bela_native_ntheory_support::random::primitive_source(value);
            }
            let object = match value {
                Value::Builtin("_stdlib_random") => self
                    .py
                    .import("random")
                    .and_then(|m| m.getattr("_inst"))
                    .map_err(py_err)?,
                Value::Builtin("_sympy_random") => self
                    .py
                    .import("sympy_bela._random")
                    .and_then(|m| m.getattr("rng"))
                    .map_err(py_err)?,
                _ => self.obj(value)?,
            };
            super::random::source(object)
        }
    };
}

pub(in super::super) use methods_0;
