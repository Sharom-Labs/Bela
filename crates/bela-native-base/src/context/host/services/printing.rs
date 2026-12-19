//! Printing host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        /// Decode an existing picture or a literal string without invoking a printer.
        fn pretty_picture(&self, value: &Value) -> Result<crate::owned_transport::Owned> {
            (crate::runtime_services::picture().decode)(self.as_host(), value)
        }

        /// Whether a host printer uses the unmodified built-in dense-fraction
        /// string rules. False for subclasses or instance/class callbacks.
        fn default_fraction_printer(&self, _printer: &Value, _value: &Value) -> Result<bool> {
            Ok(false)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        /// `repr(type(v))`.
        fn type_repr(&self, v: &Value) -> String {
            if let crate::payload::Attempt::Handled(Value::Str(result)) =
                crate::context::host::value_service(self.as_host(), v, "type_repr", &[])
                    .expect("infallible owner name")
            {
                return result.to_string();
            }

            match v {
                Value::Expr(_) => {
                    let name = self.type_name(v);
                    let module = match name.as_str() {
                        "Symbol" | "Dummy" | "Wild" => "sympy.core.symbol",
                        _ => "sympy",
                    };
                    format!("<class '{module}.{name}'>")
                }
                _ => format!("<class '{}'>", self.type_name(v)),
            }
        }

        /// `str(v)`.
        fn to_str(&self, v: &Value) -> Result<String> {
            v.py_str()
        }

        /// Late-bound string uppercasing, retaining a runtime callback's exact
        /// result. Native strings implement the same primitive without a host.
        fn uppercase_object(&self, value: &Value) -> Result<Value> {
            if !self.exports_containers()
                && let Value::Str(text) = value
            {
                return Ok(Value::str(&text.to_uppercase()));
            }
            self.call_method_preserving(value, "upper", vec![], vec![])
        }

        /// The former runtime adapter's Rust Display codec. Unlike str or
        /// an f-string, a hosted failure is reported to the unraisable hook
        /// and rendered as an unprintable object. No mathematical policy.
        fn display_object(&self, v: &Value) -> Result<String> {
            self.to_str(v)
        }

        /// `repr(v)`.
        fn repr(&self, v: &Value) -> Result<String> {
            v.py_repr()
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        /// `format(v, "")`, as a source f-string does (contract A6.2).
        fn format_object(&self, v: &Value) -> Result<String> {
            v.py_str()
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        /// Unicode storage without subclass callbacks, preserving decoding errors.
        fn unicode_storage(&self, v: &Value) -> Result<Option<String>> {
            Ok(match v {
                Value::Str(s) => Some(s.to_string()),
                _ => self.str_arg(v),
            })
        }
        /// The text of a host `str` object (None if `v` is not one).
        fn str_arg(&self, _v: &Value) -> Option<String> {
            None
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        /// SymPy's `printer(settings).doprint(expr)` (with `assign_to` for a
        /// code printer), `printer` being SymPy's qualified name of the
        /// printer class. Natively the engine's printers.
        fn doprint(
            &self,
            ctx: &Context,
            printer: &str,
            settings: &[(String, Value)],
            expr: &Value,
            assign_to: Option<&Value>,
        ) -> Result<Value> {
            crate::printing_service::doprint(self, ctx, printer, settings, expr, assign_to)
        }

        /// `shutil.get_terminal_size(fallback=(0, 0)).columns`: the pretty
        /// printer's width when `num_columns` is None (0 is 80 columns).
        /// Natively 0, as without a terminal.
        fn terminal_width(&self) -> Result<i64> {
            Ok(0)
        }

        /// `stringpict._GLOBAL_WRAP_LINE` (`init_printing(wrap_line=...)`),
        /// which overrides the `wrap_line` setting; natively unset.
        fn global_wrap_line(&self) -> Result<Option<bool>> {
            Ok(None)
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        /// `print(text)`: natively to standard output.
        fn print_line(&self, text: &str) -> Result<()> {
            println!("{text}");
            Ok(())
        }
    };
}

pub(in super::super) use methods_5;
