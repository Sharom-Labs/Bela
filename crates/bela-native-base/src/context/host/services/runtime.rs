//! Runtime host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        /// Poll the embedding runtime's pending interrupts in long-running kernels.
        fn check_runtime_signals(&self) -> Result<()> {
            Ok(())
        }

        /// Current runtime module data (constants, not default mathematical calls).
        /// A standalone native context supplies its canonical owned value.
        /// Runtime namespace reflection, including its own __dir__ protocol.
        /// A native context has no imported frontend module namespace.
        fn module_names(&self, _module: &str) -> Result<Vec<String>> {
            Ok(vec![])
        }

        fn module_value(&self, module: &str, name: &str, native: Value) -> Result<Value> {
            Ok(crate::runtime_module::get(module, name).unwrap_or(native))
        }

        /// Read a module namespace variable (not a module attribute hook).
        fn module_namespace_value(&self, module: &str, name: &str, native: Value) -> Result<Value> {
            self.module_value(module, name, native)
        }

        /// Store a live module variable without evaluating its value.
        fn store_module_value(&self, module: &str, name: &str, value: Value) -> Result<()> {
            crate::runtime_module::set(module, name, value);
            Ok(())
        }

        /// Primitive runtime truth of a module variable, evaluated at use time.
        fn module_truth_source(
            &self,
            module: &str,
            name: &str,
            default: bool,
        ) -> Result<Arc<dyn Fn() -> bela_core::Result<bool> + Send + Sync>> {
            let module = module.to_owned();
            let name = name.to_owned();
            Ok(Arc::new(move || {
                let host = crate::NativeHost;
                let value = host
                    .module_value(&module, &name, Value::Bool(default))
                    .map_err(NativeError::into_core)?;
                host.truthy(&value).map_err(NativeError::into_core)
            }))
        }

        /// A module's current operation binding, solely for genuine replacement
        /// detection. Default mathematical calls still run common Rust kernels.
        fn module_operation(&self, _module: &str, name: &'static str) -> Result<Value> {
            Ok(Value::Builtin(name))
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        /// Version-dependent stdlib behavior. Standalone C defaults to 3.14.
        fn cpython_minor(&self) -> u8 {
            bela_core::cpython::minor()
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {};
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        /// The host's own caches, emptied by `clear_cache()` after the
        /// engine's memos.
        fn clear_cache(&self) -> Result<()> {
            Ok(())
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        /// Truth of a canonical value class's live attribute. Native value
        /// attributes are already class metadata; runtime hosts can avoid
        /// allocating an instance solely to read its type.
        fn truthy_class_attribute(&self, v: &Value, name: &str) -> Result<bool> {
            self.truthy(&self.get_attr(v, name)?)
        }

        /// `type(v).__name__`.
        fn type_name(&self, v: &Value) -> String {
            if let crate::payload::Attempt::Handled(Value::Str(result)) =
                crate::context::host::value_service(self.as_host(), v, "type_name", &[])
                    .expect("infallible owner name")
            {
                return result.to_string();
            }

            match v.builtin_type_name() {
                Some(n) => n.into(),
                None => match v {
                    Value::Expr(e) => bela_core::order::class_name(e).to_string(),

                    _ => "object".into(),
                },
            }
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        /// SymPy's `global_assumptions` (the asks of some matrix expression
        /// methods read them); natively none.
        fn global_assumptions(&self) -> Result<Vec<Expr>> {
            Ok(vec![])
        }
    };
}

pub(in super::super) use methods_5;
