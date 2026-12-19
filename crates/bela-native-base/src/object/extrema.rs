//! Native language builtins max/min, including lazy key callbacks and defaults.
use super::{base, iter};
use crate::{Ctx, Result, Value};
use bela_core::Error;

pub fn call(c: &Ctx<'_>, name: &str, args: &[Value], kwargs: &[(String, Value)]) -> Result<Value> {
    if args.is_empty() {
        return Err(Error::Type(format!("{name} expected at least 1 argument, got 0")).into());
    }
    let mut key = Value::None;
    let mut default = None;
    for (keyword, value) in kwargs {
        match keyword.as_str() {
            "key" => key = value.clone(),
            "default" => default = Some(value.clone()),
            _ => {
                return Err(Error::Type(format!(
                    "'{keyword}' is an invalid keyword argument for {name}()"
                ))
                .into());
            }
        }
    }
    if args.len() > 1 && default.is_some() {
        return Err(Error::Type(format!(
            "Cannot specify a default for {name}() with multiple positional arguments"
        ))
        .into());
    }
    let sequence = if args.len() == 1 {
        args[0].clone()
    } else {
        Value::Tuple(args.to_vec())
    };
    let iterator = iter::of(c, &sequence)?;
    let mut best: Option<(Value, Value)> = None;
    while let Some(item) = c.host.next_object(&iterator)? {
        let score = if key.is_none() {
            item.clone()
        } else {
            base::construct(c, &key, vec![item.clone()], vec![])?
        };
        let replace = match &best {
            None => true,
            Some((_, previous)) => c.truthy(&c.host.rich_compare(
                if name == "max" { ">" } else { "<" },
                &score,
                previous,
            )?)?,
        };
        if replace {
            best = Some((item, score));
        }
    }
    match best {
        Some((item, _)) => Ok(item),
        None => default.ok_or_else(|| {
            let message = if c.host.cpython_minor() >= 14 {
                format!("{name}() iterable argument is empty")
            } else {
                format!("{name}() arg is an empty sequence")
            };
            Error::InvalidArgument(message).into()
        }),
    }
}

#[cfg(test)]
#[path = "extrema/tests.rs"]
mod tests;
