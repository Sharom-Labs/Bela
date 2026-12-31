//! `bela={"minimize": "operations"}` of `jacobian` and `hessian`.
use crate::context::{Ctx, Items};
use crate::error::Result;
use crate::value::Value;
use bela_core::Error;

/// Whether the form with the fewest operations is asked for.
pub(super) fn operations(ctx: &Ctx<'_>, options: &Value) -> Result<bool> {
    if options.is_none() {
        return Ok(false);
    }
    let Some(Items::Mapping(options)) = ctx.host.items(options)? else {
        return Err(Error::Type("bela must be a mapping of options".into()).into());
    };
    let mut asked = false;
    for (name, value) in options {
        match ctx.string_value(&name).as_deref() {
            Some("minimize") => {}
            Some(name) => {
                let message = format!("unknown bela option: {name} (allowed: minimize)");
                return Err(Error::Type(message).into());
            }
            None => return Err(Error::Type("bela option names must be strings".into()).into()),
        }
        if ctx.string_value(&value).as_deref() != Some("operations") {
            return Err(Error::InvalidArgument(format!(
                "bela option 'minimize' must be 'operations', not {}",
                ctx.host.repr(&value)?
            ))
            .into());
        }
        asked = true;
    }
    if asked {
        crate::object::memo::register_clearer(bela_codegen::cse::forget);
    }
    Ok(asked)
}
