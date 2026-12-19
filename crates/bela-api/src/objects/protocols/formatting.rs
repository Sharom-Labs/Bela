//! Shared binding for primitive __format__ methods.
use crate::objects::Value;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Result};

pub(in crate::objects) fn spec<'a>(
    kind: &str,
    args: &'a [Value],
    kw: &[(String, Value)],
) -> Result<&'a str> {
    if !kw.is_empty() {
        return Err(Error::Type(format!(
            "{kind}.__format__() takes no keyword arguments"
        )));
    }
    if args.len() != 1 {
        return Err(Error::Type(format!(
            "{kind}.__format__() takes exactly one argument ({} given)",
            args.len()
        )));
    }
    let Value::Str(spec) = &args[0] else {
        return Err(Error::Type(format!(
            "__format__() argument must be str, not {}",
            if matches!(args[0], Value::None) {
                "None".into()
            } else {
                args[0].type_name()?
            }
        )));
    };
    Ok(spec)
}
