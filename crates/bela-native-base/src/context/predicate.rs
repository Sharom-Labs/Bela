//! Intrinsic predicate calls. Runtime adapters supply conversion, not a
//! fallback invocation of the default Python predicate implementation.
use super::{Ctx, SympifyOptions};
use crate::{Result, Value};
use bela_core::Error;
use bela_core::predicate::{Pred, PredRef, as_predicate};

pub fn call_predicate(
    context: &Ctx<'_>,
    function: &Value,
    arguments: &[Value],
    keywords: &[(String, Value)],
) -> Option<Result<Value>> {
    let Value::Expr(predicate) = function else {
        return None;
    };
    let head = as_predicate(predicate)?;
    if !matches!(head, PredRef::Builtin(_) | PredRef::Undefined(_)) {
        return None;
    }
    Some((|| {
        let binary = matches!(head, PredRef::Builtin(p) if p.is_binary());
        let is_true = matches!(head, PredRef::Builtin(Pred::IsTrue));
        let signature = if is_true {
            Some(("IsTruePredicate.__call__", "arg"))
        } else if matches!(head, PredRef::Undefined(_)) {
            Some(("UndefinedPredicate.__call__", "expr"))
        } else {
            None
        };
        let name = signature.map_or(
            if binary {
                "BinaryRelation.__call__"
            } else {
                "Predicate.__call__"
            },
            |(name, _)| name,
        );
        let mut args = arguments.to_vec();
        for (key, value) in keywords {
            if signature.is_some_and(|(_, parameter)| key == parameter) {
                if !args.is_empty() {
                    return Err(Error::Type(format!(
                        "{name}() got multiple values for argument '{key}'"
                    ))
                    .into());
                }
                args.push(value.clone());
            } else {
                return Err(Error::Type(format!(
                    "{name}() got an unexpected keyword argument '{key}'"
                ))
                .into());
            }
        }
        if binary && args.len() != 2 {
            return Err(Error::InvalidArgument(format!(
                "Binary relation takes two arguments, but got {}.",
                args.len()
            ))
            .into());
        }
        if let Some((name, parameter)) = signature
            && args.len() != 1
        {
            let message = if args.is_empty() {
                format!("{name}() missing 1 required positional argument: '{parameter}'")
            } else {
                format!(
                    "{name}() takes 2 positional arguments but {} were given",
                    args.len() + 1
                )
            };
            return Err(Error::Type(message).into());
        }
        let core = predicate.context();
        let context = Ctx::new(&core, context.host);
        let args = args
            .iter()
            .map(|value| {
                let value = context
                    .host
                    .sympify_with(
                        &core,
                        value,
                        &SympifyOptions {
                            strict: true,
                            ..Default::default()
                        },
                    )
                    .map_err(|error| match error {
                        crate::NativeError::Core(error @ Error::Sympify(_)) => {
                            crate::NativeError::Sympify {
                                value: value.clone(),
                                message: error.to_string(),
                            }
                        }
                        error => error,
                    })?;
                context.sympify_expr(&value)
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(if is_true {
            core.is_true_pred(&args[0])
        } else {
            core.applied(predicate, &args)
        }))
    })())
}
