//! Ideal method bodies over live general-object attributes and existing module kernels.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base, generator, iter, slot};
use crate::{Args, Ctx, NativeError, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
const MODULE: &str = "sympy.polys.agca.ideals";
fn get(c: &Ctx<'_>, x: &Value, name: &str) -> Result<Value> {
    attr::get(c, x, name)
}
fn call(c: &Ctx<'_>, x: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    attr::call(c, x, name, args)
}
fn instance(c: &Ctx<'_>, x: &Value, name: &str) -> Result<bool> {
    super::nf_algebraic_support9::is_instance(c, x, MODULE, name)
}
pub fn abstract_error(c: &Ctx<'_>) -> NativeError {
    NativeError::raised(c, "builtins", "NotImplementedError", vec![])
}
fn not_equal(c: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    c.host.truthy(&c.host.rich_compare("!=", a, b)?)
}
fn check(c: &Ctx<'_>, this: &Value, other: &Value) -> Result<Value> {
    if !instance(c, other, "Ideal")?
        || not_equal(c, &get(c, other, "ring")?, &get(c, this, "ring")?)?
    {
        return Err(Error::InvalidArgument(format!(
            "J must be an ideal of {}, got {}",
            c.host.to_str(&get(c, this, "ring")?)?,
            c.host.to_str(other)?
        ))
        .into());
    }
    Ok(Value::None)
}
fn one(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let it = iter::of(c, value)?;
    let first = next(c, &it)?.ok_or_else(|| {
        Error::InvalidArgument("not enough values to unpack (expected 1, got 0)".into())
    })?;
    if next(c, &it)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 1)".into()).into());
    }
    Ok(first)
}
fn next(c: &Ctx<'_>, it: &Value) -> Result<Option<Value>> {
    match it {
        Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)(),
        _ => c.host.next_object(it),
    }
}
pub fn run(c: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let this = a.value(0);
    match name {
        "__init__" => {
            attr::set(c, &this, "ring", a.value(1))?;
            Ok(Value::None)
        }
        "_check_ideal" => check(c, &this, &a.value(1)),
        "contains" => {
            let contains = get(c, &this, "_contains_elem")?;
            let converted = call(c, &get(c, &this, "ring")?, "convert", vec![a.value(1)])?;
            base::construct(c, &contains, vec![converted], vec![])
        }
        "subset" => {
            let other = a.value(1);
            if instance(c, &other, "Ideal")? {
                return call(c, &this, "_contains_ideal", vec![other]);
            }
            let it = iter::of(c, &other)?;
            while let Some(x) = next(c, &it)? {
                if !c.host.truthy(&call(c, &this, "_contains_elem", vec![x])?)? {
                    return Ok(Value::Bool(false));
                }
            }
            Ok(Value::Bool(true))
        }
        "_equals" => {
            let first = call(c, &this, "_contains_ideal", vec![a.value(1)])?;
            if !c.host.truthy(&first)? {
                Ok(first)
            } else {
                call(c, &a.value(1), "_contains_ideal", vec![this])
            }
        }
        "quotient" | "intersect" | "union" | "product" => {
            call(c, &this, "_check_ideal", vec![a.value(1)])?;
            let method = format!("_{name}");
            attr::call_kw(
                c,
                &this,
                &method,
                vec![a.value(1)],
                if name == "quotient" {
                    a.varkw.clone()
                } else {
                    vec![]
                },
            )
        }
        "reduce_element" => Ok(a.value(1)),
        "__add__" | "__radd__" => {
            let other = a.value(1);
            if !instance(c, &other, "Ideal")? {
                let ring = call(
                    c,
                    &get(c, &this, "ring")?,
                    "quotient_ring",
                    vec![this.clone()],
                )?;
                if c.host.instance_of(&other, &get(c, &ring, "dtype")?)? {
                    return Ok(other);
                }
                if c.host
                    .instance_of(&other, &get(c, &get(c, &ring, "ring")?, "dtype")?)?
                {
                    return base::construct(c, &ring, vec![other], vec![]);
                }
                return call(c, &ring, "convert", vec![other]);
            }
            call(c, &this, "_check_ideal", vec![other.clone()])?;
            call(c, &this, "union", vec![other])
        }
        "__mul__" | "__rmul__" => {
            let mut other = a.value(1);
            if !instance(c, &other, "Ideal")? {
                other = match call(c, &get(c, &this, "ring")?, "ideal", vec![other]) {
                    Ok(value) => value,
                    Err(e) if c.host.is_coercion_error(&e) => return Ok(Value::NotImplemented),
                    Err(e) => return Err(e),
                };
            }
            call(c, &this, "_check_ideal", vec![other.clone()])?;
            call(c, &this, "product", vec![other])
        }
        "_zeroth_power" => call(c, &get(c, &this, "ring")?, "ideal", vec![Value::int(1)]),
        "_first_power" => crate::raw_ops::binary(c, crate::Arith::Mul, &this, &Value::int(1)),
        "__eq__" => {
            let other = a.value(1);
            if !instance(c, &other, "Ideal")?
                || not_equal(c, &get(c, &other, "ring")?, &get(c, &this, "ring")?)?
            {
                return Ok(Value::Bool(false));
            }
            call(c, &this, "_equals", vec![other])
        }
        "__ne__" => Ok(Value::Bool(!c.host.eq(&this, &a.value(1))?)),
        _ => Err(abstract_error(c)),
    }
}
fn compatible(c: &Ctx<'_>, other: &Value) -> Result<()> {
    if instance(c, other, "ModuleImplementedIdeal")? {
        Ok(())
    } else {
        Err(abstract_error(c))
    }
}
pub fn implementation(c: &Ctx<'_>, a: &Args, name: &str) -> Result<Value> {
    let this = a.value(0);
    match name {
        "__init__" => {
            base::call_on_class(
                c,
                base::Base::Native(&super::agca_ideal13::CLASS),
                "__init__",
                vec![this.clone(), a.value(1)],
                vec![],
            )?;
            attr::set(c, &this, "_module", a.value(2))?;
            Ok(Value::None)
        }
        "_contains_elem" | "in_terms_of_generators" => call(
            c,
            &get(c, &this, "_module")?,
            if name == "_contains_elem" {
                "contains"
            } else {
                name
            },
            vec![Value::List(vec![a.value(1)])],
        ),
        "_contains_ideal" => {
            compatible(c, &a.value(1))?;
            let method = get(c, &get(c, &this, "_module")?, "is_submodule")?;
            base::construct(c, &method, vec![get(c, &a.value(1), "_module")?], vec![])
        }
        "_intersect" | "_union" => {
            compatible(c, &a.value(1))?;
            let cls = get(c, &this, "__class__")?;
            let ring = get(c, &this, "ring")?;
            let method = get(c, &get(c, &this, "_module")?, &name[1..])?;
            let result =
                base::construct(c, &method, vec![get(c, &a.value(1), "_module")?], vec![])?;
            base::construct(c, &cls, vec![ring, result], vec![])
        }
        "_quotient" => {
            compatible(c, &a.value(1))?;
            let method = get(c, &get(c, &this, "_module")?, "module_quotient")?;
            base::construct(
                c,
                &method,
                vec![get(c, &a.value(1), "_module")?],
                a.varkw.clone(),
            )
        }
        "is_zero" | "is_whole_ring" => call(
            c,
            &get(c, &this, "_module")?,
            if name == "is_zero" {
                name
            } else {
                "is_full_module"
            },
            vec![],
        ),
        "__repr__" => {
            let sstr = base::global_value(c, "sympy.printing.str", "sstr", Value::Builtin("sstr"))?;
            let it = iter::of(c, &get(c, &get(c, &this, "_module")?, "gens")?)?;
            let mut gens = Vec::new();
            while let Some(item) = next(c, &it)? {
                let item = one(c, &item)?;
                gens.push(call(c, &get(c, &this, "ring")?, "to_sympy", vec![item])?);
            }
            let mut text = Vec::new();
            for item in gens {
                let text_value = base::construct(c, &sstr, vec![item], vec![])?;
                text.push(c.host.to_str(&text_value)?);
            }
            Ok(Value::Str(format!("<{}>", text.join(",")).into()))
        }
        "_product" => {
            compatible(c, &a.value(1))?;
            let cls = get(c, &this, "__class__")?;
            let ring = get(c, &this, "ring")?;
            let submodule = get(c, &get(c, &this, "_module")?, "submodule")?;
            let mut products = Vec::new();
            let left = iter::of(c, &get(c, &get(c, &this, "_module")?, "gens")?)?;
            while let Some(item) = next(c, &left)? {
                let x = one(c, &item)?;
                let right = iter::of(c, &get(c, &get(c, &a.value(1), "_module")?, "gens")?)?;
                while let Some(item) = next(c, &right)? {
                    let y = one(c, &item)?;
                    products.push(Value::List(vec![crate::raw_ops::binary(
                        c,
                        crate::Arith::Mul,
                        &x,
                        &y,
                    )?]));
                }
            }
            let submodule = base::construct(c, &submodule, products, vec![])?;
            base::construct(c, &cls, vec![ring, submodule], vec![])
        }
        "reduce_element" => {
            let result = attr::call_kw(
                c,
                &get(c, &this, "_module")?,
                "reduce_element",
                vec![Value::List(vec![a.value(1)])],
                a.varkw.clone(),
            )?;
            slot::get_item(c, &result, &Value::int(0))
        }
        _ => unreachable!("scaffolded Ideal implementation method"),
    }
}
pub fn gens(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let it = iter::of(c, &get(c, &get(c, this, "_module")?, "gens")?)?;
    Ok(generator::generator(vec![it], |c, locals| {
        match next(c, &locals[0])? {
            Some(item) => slot::get_item(c, &item, &Value::int(0)).map(Some),
            None => Ok(None),
        }
    }))
}

// Read-only metadata of existing immutable mathematical carriers. General
// Ideal instances never use these: their dictionaries remain authoritative.
fn ideal_ring(_: &Ctx<'_>, value: &Value) -> Result<Value> {
    let __n16_source_277 = value;
    let Some(ideal) = crate::models::transport::agca_ideal(&__n16_source_277) else {
        unreachable!("ideal carrier metadata")
    };
    Ok(Value::Domain(ideal.ring.clone()))
}
fn ideal_module(_: &Ctx<'_>, value: &Value) -> Result<Value> {
    let __n16_source_283 = value;
    let Some(ideal) = crate::models::transport::agca_ideal(&__n16_source_283) else {
        unreachable!("ideal carrier metadata")
    };
    Ok(Value::AgcaModule(ideal.m.clone()))
}
fn module_gens(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let __n16_source_289 = value;
    let Some(module) = crate::models::transport::agca_module(&__n16_source_289) else {
        unreachable!("module carrier metadata")
    };
    let Some(sub) = module.sub() else {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'gens'",
            c.host.type_name(value)
        ))
        .into());
    };
    let parent = &sub.container;
    Ok(Value::Tuple(
        module
            .gens()
            .iter()
            .map(|data| {
                Value::AgcaElement(std::sync::Arc::new(crate::ModuleElementValue {
                    module: parent.clone(),
                    source: Value::AgcaModule(parent.clone()),
                    data: data.clone(),
                    kind: if parent.is_quotient_like() {
                        crate::ModuleElementKind::Quotient
                    } else {
                        crate::ModuleElementKind::Free
                    },
                }))
            })
            .collect(),
    ))
}
fn element_data(_: &Ctx<'_>, value: &Value) -> Result<Value> {
    let __n16_source_320 = value;
    let Some(element) = crate::models::transport::agca_element(&__n16_source_320) else {
        unreachable!("module element carrier metadata")
    };
    Ok(Value::Tuple(
        element
            .data
            .iter()
            .cloned()
            .map(|coef| Value::element(&element.module.ring, coef))
            .collect(),
    ))
}
use crate::object::value::ValueAttrs;
static IDEAL_ATTRS: ValueAttrs = ValueAttrs {
    class: "ModuleImplementedIdeal",
    attrs: &[("ring", ideal_ring), ("_module", ideal_module)],
};
static MODULE_ATTRS: ValueAttrs = ValueAttrs {
    class: "Module",
    attrs: &[
        ("gens", module_gens),
        ("killed_module", |_, value| {
            let __n16_source_342 = value;
            let Some(module) = crate::models::transport::agca_module(&__n16_source_342) else {
                unreachable!("module carrier metadata")
            };
            module
                .killed_module()
                .cloned()
                .map(Value::AgcaModule)
                .ok_or_else(|| {
                    Error::Attribute("object has no attribute 'killed_module'".into()).into()
                })
        }),
    ],
};
static ELEMENT_ATTRS: ValueAttrs = ValueAttrs {
    class: "ModuleElement",
    attrs: &[
        ("data", element_data),
        ("module", |_, value| {
            let __n16_source_360 = value;
            let Some(element) = crate::models::transport::agca_element(&__n16_source_360) else {
                unreachable!("module element carrier metadata")
            };
            Ok(element.source.clone())
        }),
    ],
};
crate::register_value_attrs! { IDEAL_ATTRS, MODULE_ATTRS, ELEMENT_ATTRS, }
