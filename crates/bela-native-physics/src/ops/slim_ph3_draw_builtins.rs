// Literal builtin protocols used by continuum schematic policy.
use super::slim_ph3_objects::{Arguments, Object};
use crate::{Ctx, Result, Value};
use num_traits::Signed;
use bela_core::Error;

pub(super) struct Builtin<'c> {
    c: &'c Ctx<'c>,
    live: Option<Object<'c>>,
    kind: Kind,
}
enum Kind {
    Min,
    Max,
    Abs,
    Format,
}
pub(super) fn builtin<'c>(c: &'c Ctx<'c>, name: &str) -> Result<Builtin<'c>> {
    let kind = match name {
        "min" => Kind::Min,
        "max" => Kind::Max,
        "abs" => Kind::Abs,
        "format" => Kind::Format,
        _ => return Err(Error::Unsupported(format!("continuum builtin {name}")).into()),
    };
    let live = if c.host.exports_containers() {
        Some(super::slim_ph3_objects::global(c, "builtins", name)?)
    } else {
        None
    };
    Ok(Builtin { c, live, kind })
}
impl<'c> Builtin<'c> {
    pub(super) fn call1(&self, args: impl Arguments) -> Result<Object<'c>> {
        let args = args.values(self.c)?;
        if let Some(live) = &self.live {
            return live.call1(args);
        }
        let c = self.c;
        let result = match self.kind {
            Kind::Min | Kind::Max => {
                if args.len() != 2 {
                    return Err(Error::Type("schematic min/max needs two arguments".into()).into());
                }
                let ordering = if matches!(self.kind, Kind::Min) {
                    "<"
                } else {
                    ">"
                };
                if c.host
                    .truthy(&c.host.rich_compare(ordering, &args[1], &args[0])?)?
                {
                    args[1].clone()
                } else {
                    args[0].clone()
                }
            }
            Kind::Format => {
                if args.len() != 1 {
                    return Err(Error::Type("schematic format needs one argument".into()).into());
                }
                Value::str(&c.host.format_object(&args[0])?)
            }
            Kind::Abs => {
                if args.len() != 1 {
                    return Err(Error::Type("schematic abs needs one argument".into()).into());
                }
                if let Some(value) = crate::object::slot::unary(c, "abs", &args[0])? {
                    value
                } else {
                    match &args[0] {
                        Value::Bool(value) => Value::int(i64::from(*value)),
                        Value::Int(value) => Value::Int(value.to_big().abs().into()),
                        Value::Float(value) => Value::Float(value.abs()),
                        Value::Expr(value) => Value::Expr(
                            c.core
                                .func(bela_core::Func::Abs, std::slice::from_ref(value))?,
                        ),
                        value => {
                            return Err(Error::Type(format!(
                                "bad operand type for abs(): '{}'",
                                c.host.type_name(value)
                            ))
                            .into());
                        }
                    }
                }
            }
        };
        Ok(Object::new(c, result))
    }
}
