//! Typed module-element conversion: one policy for both adapters.

#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;

use bela_core::Error;
use bela_polys::agca::ModKind;

use super::agca::module_of;
use crate::op::{Lit, opt, pos};
use crate::{Args, Ctx, ModuleElementKind, ModuleElementValue, NativeError, Op, Result, Ty, Value};

#[derive(Clone, Copy)]
enum ConvertKind {
    Base,
    Free,
    Sub,
    Quotient,
}

macro_rules! conversion {
    ($name:ident, $owner:literal, $kind:ident) => {
        pub static $name: Op = Op::method(
            concat!($owner, ".convert"),
            concat!("sympy.polys.agca.modules.", $owner, ".convert"),
            $owner,
            &[
                pos("self", Ty::Any),
                pos("elem", Ty::Any),
                opt("M", Ty::Any, Lit::None),
            ],
            Ty::Any,
            |ctx, args| {
                convert_as(
                    ctx,
                    &args.value(0),
                    &args.value(1),
                    Some(&args.value(2)),
                    ConvertKind::$kind,
                )
            },
        )
        .borrow_objects();
    };
}
conversion!(MODULE_CONVERT, "Module", Base);
conversion!(FREE_CONVERT, "FreeModule", Free);
conversion!(SUB_CONVERT, "SubModule", Sub);
conversion!(QUOTIENT_CONVERT, "QuotientModule", Quotient);

pub static MODULE_CONTAINS: Op = Op::method(
    "Module.contains",
    "sympy.polys.agca.modules.Module.contains",
    "Module",
    &[pos("self", Ty::Any), pos("elem", Ty::Any)],
    Ty::Any,
    contains,
)
.borrow_objects();

pub fn element_of(ctx: &Ctx<'_>, value: &Value) -> Result<Option<Arc<ModuleElementValue>>> {
    match value {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = crate::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Ok(Some(e.clone()))
        }
        _ => {
            if let Some(element) = super::agca_element24::snapshot(ctx, value)? {
                return Ok(Some(element));
            }
            ctx.host.agca_element(value)
        }
    }
}

fn coercion() -> NativeError {
    NativeError::CoercionFailed
}

/// Virtual dispatch is runtime plumbing; conversion/catch policy remains here.
fn virtual_convert(
    ctx: &Ctx<'_>,
    parent: &Value,
    value: &Value,
    origin: Option<&Value>,
) -> Result<Value> {
    if let Some(m) = crate::models::transport::agca_module(&(parent)) {
        let kind = match &m.kind {
            ModKind::Free(_) => ConvertKind::Free,
            ModKind::Sub(_) => ConvertKind::Sub,
            ModKind::Quotient { .. } => ConvertKind::Quotient,
        };
        return convert_as(ctx, parent, value, origin, kind);
    }
    let function = ctx.host.get_attr(parent, "convert")?;
    let mut args = vec![value.clone()];
    if let Some(origin) = origin {
        args.push(origin.clone());
    }
    ctx.host.call_object(&function, args)
}

fn parent_attribute(ctx: &Ctx<'_>, parent: &Value, name: &str) -> Result<Value> {
    ctx.host.get_attr(parent, name)
}

fn converted(
    ctx: &Ctx<'_>,
    parent: &Value,
    data: bela_polys::agca::Vector,
    kind: ModuleElementKind,
) -> Result<Value> {
    let module =
        module_of(ctx, parent)?.ok_or_else(|| Error::Type("expected an AGCA module".into()))?;
    super::agca_element24::from_math(ctx, parent.clone(), &module, data, kind)
}

fn convert_as(
    ctx: &Ctx<'_>,
    parent: &Value,
    value: &Value,
    origin: Option<&Value>,
    kind: ConvertKind,
) -> Result<Value> {
    if matches!(kind, ConvertKind::Base) {
        let dtype = ctx.host.get_attr(parent, "dtype")?;
        return if ctx.host.instance_of(value, &dtype)? {
            Ok(value.clone())
        } else {
            Err(coercion())
        };
    }
    // Source wrappers permit arbitrary data. The same-parent identity branch
    // must run before projecting that data into a mathematical vector.
    let class = match kind {
        ConvertKind::Free => crate::object::base::global_value(
            ctx,
            "sympy.polys.agca.modules",
            "FreeModuleElement",
            Value::ClassIdentity(super::agca_element24::FREE_CLASS.identity()),
        )?,
        ConvertKind::Quotient => crate::object::base::global_value(
            ctx,
            "sympy.polys.agca.modules",
            "QuotientModuleElement",
            Value::ClassIdentity(super::agca_element24::QUOTIENT_CLASS.identity()),
        )?,
        ConvertKind::Sub => crate::object::attr::get(ctx, parent, "dtype")?,
        ConvertKind::Base => unreachable!(),
    };
    if ctx.host.instance_of(value, &class)? {
        let source = crate::object::attr::get(ctx, value, "module")?;
        if ctx.host.same_object(&source, parent) {
            return Ok(value.clone());
        }
    }
    let module =
        module_of(ctx, parent)?.ok_or_else(|| Error::Type("expected an AGCA module".into()))?;
    let element = element_of(ctx, value)?;
    let wanted = if module.is_quotient_like() {
        ModuleElementKind::Quotient
    } else {
        ModuleElementKind::Free
    };
    match kind {
        ConvertKind::Free => {
            if let Some(e) = &element
                && e.kind == ModuleElementKind::Free
            {
                if ctx.host.same_object(&e.source, parent) {
                    return Ok(value.clone());
                }
                if e.module.rank != module.rank {
                    return Err(coercion());
                }
                let data = e
                    .data
                    .iter()
                    .map(|c| crate::elements::convert_coef(ctx, c, &module.ring, &e.module.ring))
                    .collect::<Result<Vec<_>>>()?;
                return converted(ctx, parent, data, ModuleElementKind::Free);
            }
            let data = if crate::object::list::of(value).is_some()
                || crate::object::set::of(value).is_some()
                || ctx.host.iterable(value)?
            {
                let iterator = crate::object::iter::of(ctx, value)?;
                let mut data = Vec::new();
                while let Some(item) = ctx.host.next_object(&iterator)? {
                    data.push(crate::elements::convert(ctx, &item, &module.ring)?);
                }
                if data.len() != module.rank {
                    return Err(coercion());
                }
                data
            } else if ctx
                .host
                .exact_integer(value)?
                .is_some_and(|n| n.to_i64() == Some(0))
            {
                let zero = crate::elements::convert(ctx, &Value::int(0), &module.ring)?;
                vec![zero; module.rank]
            } else {
                return Err(coercion());
            };
            converted(ctx, parent, data, ModuleElementKind::Free)
        }
        ConvertKind::Sub => {
            if element
                .as_ref()
                .is_some_and(|e| e.kind == wanted && ctx.host.same_object(&e.source, parent))
            {
                return Ok(value.clone());
            }
            let container = parent_attribute(ctx, parent, "container")?;
            let result = virtual_convert(ctx, &container, value, origin)?;
            let e = element_of(ctx, &result)?.ok_or_else(coercion)?;
            let result = converted(ctx, parent, e.data.clone(), wanted)?;
            let contains = if ctx.host.has_class_member(parent, "_contains")? {
                let callback = ctx.host.get_attr(parent, "_contains")?;
                let answer = ctx.host.call_object(&callback, vec![result.clone()])?;
                ctx.host.truthy(&answer)?
            } else {
                module.contains_vec(&e.data).map_err(super::dense::perr)?
            };
            if contains {
                Ok(result)
            } else {
                Err(coercion())
            }
        }
        ConvertKind::Quotient => {
            let argument;
            let input = if let Some(e) = &element
                && e.kind == ModuleElementKind::Quotient
            {
                if ctx.host.same_object(&e.source, parent) {
                    return Ok(value.clone());
                }
                let killed = module.killed_module().ok_or_else(coercion)?;
                let previous = e.module.killed_module().ok_or_else(coercion)?;
                if !killed.is_submodule(previous).map_err(super::dense::perr)? {
                    return Err(coercion());
                }
                let data_module = e.module.data_module().ok_or_else(coercion)?.clone();
                argument = Value::AgcaElement(Arc::new(ModuleElementValue {
                    module: data_module.clone(),
                    source: Value::AgcaModule(data_module),
                    data: e.data.clone(),
                    kind: ModuleElementKind::Free,
                }));
                &argument
            } else {
                value
            };
            let base = parent_attribute(ctx, parent, "base")?;
            let result = virtual_convert(ctx, &base, input, None)?;
            let e = element_of(ctx, &result)?.ok_or_else(coercion)?;
            converted(ctx, parent, e.data.clone(), ModuleElementKind::Quotient)
        }
        ConvertKind::Base => unreachable!(),
    }
}

fn contains(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    match virtual_convert(ctx, &args.value(0), &args.value(1), None) {
        Ok(_) => Ok(Value::Bool(true)),
        Err(error) if ctx.host.is_coercion_error(&error) => Ok(Value::Bool(false)),
        Err(error) => Err(error),
    }
}
