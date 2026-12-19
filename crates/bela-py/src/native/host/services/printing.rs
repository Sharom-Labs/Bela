//! Printing host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        fn pretty_picture(
            &self,
            value: &Value,
        ) -> Result<bela_native::owned_transport::Owned, NativeError> {
            crate::printing::pict_from_py(&self.obj(value)?)
                .map(bela_native::owned_transport::Owned::new)
                .map_err(py_err)
        }

        fn type_repr(&self, v: &Value) -> String {
            inspection::type_repr(self, v)
        }

        fn to_str(&self, v: &Value) -> Result<String, NativeError> {
            conversion::to_str(self, v)
        }

        fn display_object(&self, v: &Value) -> Result<String, NativeError> {
            Ok(format!("{}", self.obj(v)?))
        }

        fn repr(&self, v: &Value) -> Result<String, NativeError> {
            conversion::repr(self, v)
        }

        fn unicode_storage(&self, v: &Value) -> Result<Option<String>, NativeError> {
            let obj = self.obj(v)?;
            match obj.cast::<pyo3::types::PyString>() {
                Ok(s) => s.to_str().map(|s| Some(s.to_owned())).map_err(py_err),
                Err(_) => Ok(None),
            }
        }
        fn str_arg(&self, v: &Value) -> Option<String> {
            conversion::str_arg(self, v)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn format_object(&self, v: &Value) -> Result<String, NativeError> {
            let object = self.obj(v)?;
            self.py
                .import("builtins")
                .and_then(|b| b.getattr("format")?.call1((object, "")))
                .and_then(|s| s.extract::<String>())
                .map_err(py_err)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn default_fraction_printer(
            &self,
            printer: &Value,
            value: &Value,
        ) -> Result<bool, NativeError> {
            polys::default_fraction_printer(self, printer, value)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        fn terminal_width(&self) -> Result<i64, NativeError> {
            runtime::terminal_width(self)
        }

        fn global_wrap_line(&self) -> Result<Option<bool>, NativeError> {
            runtime::global_wrap_line(self)
        }

        fn doprint(
            &self,
            ctx: &Context,
            printer: &str,
            settings: &[(String, Value)],
            expr: &Value,
            assign_to: Option<&Value>,
        ) -> Result<Value, NativeError> {
            runtime::doprint(self, ctx, printer, settings, expr, assign_to)
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        fn print_line(&self, text: &str) -> Result<(), NativeError> {
            runtime::print_line(self, text)
        }
    };
}

pub(in super::super) use methods_4;
