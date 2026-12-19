//! Conversion host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        /// Retain unsympified argument data in an expression without choosing
        /// mathematical policy. The runtime uses its existing raw-object codec.
        fn raw_expression(&self, ctx: &Context, value: &Value) -> Result<Expr> {
            crate::raw_value::hold(ctx, value)
        }

        /// SymPy's `sympify(v)`: an expression, or (for a host object SymPy
        /// sympifies to a non-`Basic`, such as a mutable matrix) the object.
        fn sympify(&self, ctx: &Context, v: &Value) -> Result<Value> {
            native_sympify(ctx, v).map(Value::Expr)
        }

        /// The text `sympify(v)` parses: `v` is a string that SymPy's
        /// `sympify` hands to `parse_expr` (no conversion registered for it).
        fn sympify_text(&self, v: &Value) -> Option<String> {
            match v {
                Value::Str(s) => Some(s.to_string()),
                _ => None,
            }
        }

        /// SymPy's `sympify(v, ...)` with options, for a value the shared
        /// string parser did not convert. Natively: `strict` takes numbers,
        /// expressions and registered tuple/domain-element conversions; a string
        /// is parsed with the standard options
        /// (others are unsupported); a tuple or `True`/`False` result is the
        /// Python value SymPy returns.
        fn sympify_with(&self, ctx: &Context, v: &Value, opts: &SympifyOptions) -> Result<Value> {
            if opts.strict {
                if matches!(v, Value::Bool(_) | Value::Tuple(_)) || matches!(v, Value::Payload(p) if p.descriptor().spec().fallible_conversion) {
                    return self.sympify(ctx, v);
                }
                return match native_convert(ctx, v) {
                    Some(e) => Ok(Value::Expr(e)),
                    None => Err(NativeError::Core(Error::Sympify(format!(
                        "SympifyError: {}",
                        self.repr(v)?
                    )))),
                };
            }
            if let Some(value) = super::conversion::sympify_list(self, ctx, v, opts, 0)? {
                return Ok(value);
            }
            match v {
                Value::None => Ok(Value::None),
                Value::Str(s) => {
                    let evaluate = opts
                        .evaluate
                        .unwrap_or_else(bela_core::parameters::evaluate);
                    if !opts.locals.is_none() || opts.rational || !opts.convert_xor || !evaluate {
                        return Err(NativeError::Core(Error::Unsupported(
                            "sympify of a string with options other than the defaults".into(),
                        )));
                    }
                    super::conversion::string_value(ctx, s)
                }
                v => self.sympify(ctx, v),
            }
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        /// Optional strict value-codec conversion, without invoking sympify
        /// or treating ordinary non-expression data as an exception.
        fn try_convert(&self, ctx: &Context, value: &Value) -> Result<Option<Expr>> {
            Ok(native_convert(ctx, value))
        }

        /// The strict conversion of an already-sympified argument (a number
        /// or a SymPy object; a string is not parsed).
        fn convert(&self, ctx: &Context, v: &Value) -> Result<Expr> {
            if let Value::Expr(e) = v { return ctx.import(e).map_err(NativeError::from); }
            if crate::owner::native_result(v) || matches!(v, Value::Payload(p) if p.descriptor().spec().fallible_conversion) {
                return native_sympify(ctx, v);
            }
            native_convert(ctx, v).ok_or_else(|| {
                NativeError::Core(Error::Type(format!(
                    "cannot convert {} to an sympy_bela expression",
                    self.type_name(v)
                )))
            })
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        /// Run `f` with the host's interpreter lock released (a long engine
        /// computation that calls no host service).
        fn detach(&self, f: &mut (dyn FnMut() + Send)) {
            f()
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        /// SymPy's `_sympify(v)` (`strict`) or `sympify(v)`, or None where it
        /// raises `SympifyError`.
        fn try_sympify(&self, ctx: &Context, v: &Value, strict: bool) -> Result<Option<Value>> {
            if strict {
                if crate::owner::native_result(v) || matches!(v, Value::Payload(p) if p.descriptor().spec().fallible_conversion) {
                    return native_sympify(ctx, v).map(Value::Expr).map(Some);
                }
                return Ok(native_convert(ctx, v).map(Value::Expr));
            }
            match native_sympify(ctx, v) {
                Ok(e) => Ok(Some(Value::Expr(e))),
                Err(NativeError::Parse(_))
                | Err(NativeError::Core(
                    Error::Sympify(_) | Error::SympifyType(_) | Error::SympifyParse { .. },
                )) => Ok(None),
                Err(e) => Err(e),
            }
        }
    };
}

pub(in super::super) use methods_3;
