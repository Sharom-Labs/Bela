//! Parsing and runtime-literal decoding, supplied by the parsing owner.
use crate::{NativeError, Result, Value};
use bela_core::{Context, Error, Expr};
use bela_parsing::sympy as parser;

pub fn parsing_error(error: parser::Fail) -> NativeError {
    match error {
        parser::Fail::Core(error) => NativeError::Core(error),
        parser::Fail::Unsupported(message) => NativeError::Core(Error::Unsupported(message)),
        other => NativeError::Parse(other.to_string()),
    }
}
fn expression(ctx: &Context, source: &str) -> Result<Expr> {
    parser::parse_expr(ctx, source).map_err(parsing_error)
}
fn string_value(ctx: &Context, source: &str) -> Result<Value> {
    fn value(ctx: &Context, parsed: parser::RuntimeValue) -> Result<Value> {
        use parser::RuntimeValue as R;
        let values = |xs: Vec<R>| {
            xs.into_iter()
                .map(|v| value(ctx, v))
                .collect::<Result<Vec<_>>>()
        };
        Ok(match parsed {
            R::Expr(e) => crate::context::conversion::python_value(e),
            R::Bool(b) => Value::Bool(b),
            R::None => Value::None,
            R::Str(s) => Value::str(&s),
            R::List(xs) => Value::List(values(xs)?),
            R::Tuple(xs) => Value::Tuple(values(xs)?),
            R::Set(xs) => {
                let c = crate::Ctx::new(ctx, &crate::NativeHost);
                Value::Shared(
                    crate::object::set::from_items(
                        &c,
                        crate::object::set::Flavor::Set,
                        values(xs)?,
                    )?
                    .object(),
                )
            }
            R::Dict(xs) => {
                let c = crate::Ctx::new(ctx, &crate::NativeHost);
                let state = crate::object::dict::new(crate::object::dict::Flavor::Dict);
                for (key, item) in xs {
                    crate::object::dict::set_item(&c, &state, value(ctx, key)?, value(ctx, item)?)?;
                }
                Value::Shared(state.object())
            }
        })
    }
    parser::parse_runtime_value(ctx, source)
        .map_err(|error| match error {
            parser::Fail::Core(error) => NativeError::Core(error),
            parser::Fail::Syntax(message) => NativeError::Core(Error::SympifyParse {
                source: source.into(),
                message,
                line: if source.trim().is_empty() { 0 } else { 1 },
            }),
            error => NativeError::Core(Error::Unsupported(format!(
                "native string sympification: {error}"
            ))),
        })
        .and_then(|parsed| value(ctx, parsed))
}
static PARSING: crate::runtime_services::Parsing = crate::runtime_services::Parsing {
    string_value,
    expression,
};
static PARSING_SERVICE: crate::registry::Service = crate::registry::Service {
    key: "runtime.parsing/v1",
    value: &PARSING,
};
static ERROR_CODEC: crate::error::OwnerErrorCodec = crate::error::OwnerErrorCodec {
    decode: |error| {
        parsing_error(
            *error
                .downcast::<parser::Fail>()
                .expect("parsing error schema"),
        )
    },
};
static ERROR_SERVICE: crate::registry::Service = crate::registry::Service {
    key: "parsing.error/v1",
    value: &ERROR_CODEC,
};
static EXTENSION: crate::registry::RuntimeExtensions = crate::registry::RuntimeExtensions {
    services: &[&PARSING_SERVICE, &ERROR_SERVICE],
    ..crate::registry::RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSION, }
