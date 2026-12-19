//! Source parent coercion dispatch; deferred with the complete PO3 family.
use crate::object::{attr, base, compare, slot};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

fn instance(c: &Ctx<'_>, value: &Value, module: &str, name: &str, default: Value) -> Result<bool> {
    let test = base::global_value(c, module, "isinstance", Value::Builtin("isinstance"))?;
    let mut class = base::global_value(c, module, name, default)?;
    if let Value::Builtin(name) = class {
        class = Value::Class(name.into());
    }
    let result = if matches!(test, Value::Builtin("isinstance")) {
        Value::Bool(c.host.instance_of(value, &class)?)
    } else {
        base::construct(c, &test, vec![value.clone(), class], vec![])?
    };
    c.host.truthy(&result)
}
fn equal(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<bool> {
    c.host.truthy(&compare::rich_equal(c, left, right)?)
}
fn domain_instance(c: &Ctx<'_>, parent: &Value, module: &str, name: &str) -> Result<bool> {
    instance(
        c,
        &attr::get(c, parent, "domain")?,
        module,
        name,
        Value::Class(name.into()),
    )
}
macro_rules! method {
    ($id:ident, $class:literal, $module:literal, $name:literal, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!($class, ".", $name),
            concat!("sympy.polys.", $module, ".", $class, ".", $name),
            $class,
            &[pos("self", Ty::Any), pos("element", Ty::Any)],
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
method!(RING_NEW, "PolyRing", "rings", "ring_new", |c, a| ring_new(
    c,
    a.value(0),
    a.value(1)
));
method!(RING_CALL, "PolyRing", "rings", "__call__", |c, a| ring_new(
    c,
    a.value(0),
    a.value(1)
));
fn ring_new(c: &Ctx<'_>, this: Value, element: Value) -> Result<Value> {
    let module = "sympy.polys.rings";
    if instance(
        c,
        &element,
        module,
        "PolyElement",
        Value::ClassIdentity(crate::ops::polys::sparse_element_general14::CLASS.identity()),
    )? {
        if equal(c, &this, &attr::get(c, &element, "ring")?)? {
            return Ok(element);
        }
        if domain_instance(c, &this, module, "PolynomialRing")? {
            let ring = attr::get(c, &attr::get(c, &this, "domain")?, "ring")?;
            if equal(c, &ring, &attr::get(c, &element, "ring")?)? {
                return attr::call(c, &this, "ground_new", vec![element]);
            }
        }
        return Err(bela_core::Error::NotImplemented("conversion".into()).into());
    }
    if instance(c, &element, module, "str", Value::Builtin("str"))? {
        return Err(bela_core::Error::NotImplemented("parsing".into()).into());
    }
    if instance(c, &element, module, "dict", Value::Builtin("dict"))? {
        return attr::call(c, &this, "from_dict", vec![element]);
    }
    if instance(c, &element, module, "list", Value::Builtin("list"))? {
        return match attr::call(c, &this, "from_terms", vec![element.clone()]) {
            Ok(value) => Ok(value),
            Err(error) => {
                let class =
                    base::global_value(c, module, "ValueError", Value::Builtin("ValueError"))?;
                if !c.host.exception_matches(&error, &class)? {
                    return Err(error);
                }
                attr::call(c, &this, "from_list", vec![element])
            }
        };
    }
    if instance(c, &element, module, "Expr", Value::Class("Expr".into()))? {
        attr::call(c, &this, "from_expr", vec![element])
    } else {
        attr::call(c, &this, "ground_new", vec![element])
    }
}
method!(FROM_LIST, "PolyRing", "rings", "from_list", |c, a| {
    let this = a.value(0);
    attr::call_lazy(c, &this, "from_dict", || {
        let function = base::global_value(
            c,
            "sympy.polys.rings",
            "dmp_to_dict",
            Value::Builtin("dmp_to_dict"),
        )?;
        let level = crate::raw_ops::binary(
            c,
            crate::Arith::Sub,
            &attr::get(c, &this, "ngens")?,
            &Value::int(1),
        )?;
        let domain = attr::get(c, &this, "domain")?;
        Ok(vec![base::construct(
            c,
            &function,
            vec![a.value(1), level, domain],
            vec![],
        )?])
    })
});
method!(FIELD_NEW, "FracField", "fields", "field_new", |c, a| {
    field_new(c, a.value(0), a.value(1))
});
method!(FIELD_CALL, "FracField", "fields", "__call__", |c, a| {
    field_new(c, a.value(0), a.value(1))
});
fn field_new(c: &Ctx<'_>, this: Value, element: Value) -> Result<Value> {
    let module = "sympy.polys.fields";
    if instance(
        c,
        &element,
        module,
        "FracElement",
        Value::ClassIdentity(crate::ops::polys::fraction_element_general14::CLASS.identity()),
    )? {
        if equal(c, &this, &attr::get(c, &element, "field")?)? {
            return Ok(element);
        }
        if domain_instance(c, &this, module, "FractionField")? {
            let field = attr::get(c, &attr::get(c, &this, "domain")?, "field")?;
            if equal(c, &field, &attr::get(c, &element, "field")?)? {
                return attr::call(c, &this, "ground_new", vec![element]);
            }
        }
        if domain_instance(c, &this, module, "PolynomialRing")? {
            let ring = attr::get(c, &attr::get(c, &this, "domain")?, "ring")?;
            let field = attr::call(c, &ring, "to_field", vec![])?;
            if equal(c, &field, &attr::get(c, &element, "field")?)? {
                return attr::call(c, &this, "ground_new", vec![element]);
            }
        }
        return Err(bela_core::Error::NotImplemented("conversion".into()).into());
    }
    if instance(
        c,
        &element,
        module,
        "PolyElement",
        Value::ClassIdentity(crate::ops::polys::sparse_element_general14::CLASS.identity()),
    )? {
        let cleared = attr::call(c, &element, "clear_denoms", vec![])?;
        let pair = super::slim_po3_monomials::unpack(c, &cleared, 2)?;
        let denom = pair[0].clone();
        let mut numer = pair[1].clone();
        let in_poly = domain_instance(c, &this, module, "PolynomialRing")?
            && equal(
                c,
                &attr::get(c, &numer, "ring")?,
                &attr::get(c, &attr::get(c, &this, "domain")?, "ring")?,
            )?;
        let in_frac = if in_poly {
            false
        } else {
            domain_instance(c, &this, module, "FractionField")?
                && equal(
                    c,
                    &attr::get(c, &numer, "ring")?,
                    &attr::call(
                        c,
                        &attr::get(c, &attr::get(c, &this, "domain")?, "field")?,
                        "to_ring",
                        vec![],
                    )?,
                )?
        };
        if in_poly || in_frac {
            numer = attr::call(c, &attr::get(c, &this, "ring")?, "ground_new", vec![numer])?;
        } else {
            numer = attr::call_lazy(c, &numer, "set_ring", || {
                Ok(vec![attr::get(c, &this, "ring")?])
            })?;
        }
        let denom = attr::call(c, &attr::get(c, &this, "ring")?, "ground_new", vec![denom])?;
        return attr::call(c, &this, "raw_new", vec![numer, denom]);
    }
    let tuple = instance(c, &element, module, "tuple", Value::Builtin("tuple"))?;
    let pair_length = if tuple {
        let len = base::global_value(c, module, "len", Value::Builtin("len"))?;
        let length = if matches!(len, Value::Builtin("len")) {
            Value::int_u64(slot::len(c, &element)? as u64)
        } else {
            base::construct(c, &len, vec![element.clone()], vec![])?
        };
        equal(c, &length, &Value::int(2))?
    } else {
        false
    };
    if pair_length {
        // Capture list, map and ring_new before map's first next().
        let list = base::global_value(c, module, "list", Value::Builtin("list"))?;
        let map = base::global_value(c, module, "map", Value::Builtin("map"))?;
        let ring = attr::get(c, &this, "ring")?;
        let convert = attr::get(c, &ring, "ring_new")?;
        let mapped = if matches!(map, Value::Builtin("map")) {
            let iterator = crate::object::iter::of(c, &element)?;
            crate::object::generator::generator(vec![convert, iterator], |c, locals| {
                let Some(value) = c.host.next_object(&locals[1])? else {
                    return Ok(None);
                };
                base::construct(c, &locals[0], vec![value], vec![]).map(Some)
            })
        } else {
            base::construct(c, &map, vec![convert, element], vec![])?
        };
        let converted = if matches!(list, Value::Builtin("list")) {
            Value::Shared(
                crate::object::list::new(crate::object::iter::items(c, &mapped)?).object(),
            )
        } else {
            base::construct(c, &list, vec![mapped], vec![])?
        };
        let pair = super::slim_po3_monomials::unpack(c, &converted, 2)?;
        return attr::call(c, &this, "new", pair);
    }
    if instance(c, &element, module, "str", Value::Builtin("str"))? {
        return Err(bela_core::Error::NotImplemented("parsing".into()).into());
    }
    if instance(c, &element, module, "Expr", Value::Class("Expr".into()))? {
        attr::call(c, &this, "from_expr", vec![element])
    } else {
        attr::call(c, &this, "ground_new", vec![element])
    }
}

crate::register_ops! { RING_NEW, RING_CALL, FROM_LIST, FIELD_NEW, FIELD_CALL, RING_FROM_EXPR, FIELD_FROM_EXPR, }

pub static RING_FROM_EXPR: Op = Op::method(
    "PolyRing.from_expr",
    "sympy.polys.rings.PolyRing.from_expr",
    "PolyRing",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| from_expr(c, a.value(0), a.value(1), false),
)
.borrow_objects();
pub static FIELD_FROM_EXPR: Op = Op::method(
    "FracField.from_expr",
    "sympy.polys.fields.FracField.from_expr",
    "FracField",
    &[pos("self", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| from_expr(c, a.value(0), a.value(1), true),
)
.borrow_objects();

fn expression_mapping(c: &Ctx<'_>, this: &Value, module: &str) -> Result<Value> {
    // Resolve outer callables before evaluating the inner calls, as Python does.
    let dict = base::global_value(c, module, "dict", Value::Builtin("dict"))?;
    let list = base::global_value(c, module, "list", Value::Builtin("list"))?;
    let zip = base::global_value(c, module, "zip", Value::Builtin("zip"))?;
    let symbols = attr::get(c, this, "symbols")?;
    let gens = attr::get(c, this, "gens")?;
    let zipped = if matches!(zip, Value::Builtin("zip")) {
        let symbols = crate::object::iter::of(c, &symbols)?;
        let gens = crate::object::iter::of(c, &gens)?;
        crate::object::generator::generator(vec![symbols, gens], |c, locals| {
            let Some(symbol) = c.host.next_object(&locals[0])? else {
                return Ok(None);
            };
            let Some(gen_value) = c.host.next_object(&locals[1])? else {
                return Ok(None);
            };
            Ok(Some(Value::Tuple(vec![symbol, gen_value])))
        })
    } else {
        base::construct(c, &zip, vec![symbols, gens], vec![])?
    };
    let pairs = if matches!(list, Value::Builtin("list")) {
        Value::Shared(crate::object::list::new(crate::object::iter::items(c, &zipped)?).object())
    } else {
        base::construct(c, &list, vec![zipped], vec![])?
    };
    if !matches!(dict, Value::Builtin("dict")) {
        return base::construct(c, &dict, vec![pairs], vec![]);
    }
    let state = crate::object::dict::new(crate::object::dict::Flavor::Dict);
    crate::object::init::dict_update(c, &state, "dict", &[pairs], &[])?;
    Ok(Value::Shared(state.object()))
}

fn from_expr(c: &Ctx<'_>, this: Value, expr: Value, field: bool) -> Result<Value> {
    let module = if field {
        "sympy.polys.fields"
    } else {
        "sympy.polys.rings"
    };
    // Mapping failures are outside the source try/except.
    let mapping = expression_mapping(c, &this, module)?;
    let rebuilt = attr::call_lazy(c, &this, "_rebuild_expr", || {
        let expr = if field {
            let sympify = base::global_value(c, module, "sympify", Value::Builtin("sympify"))?;
            if matches!(sympify, Value::Builtin("sympify")) {
                c.host.sympify(c.core, &expr)?
            } else {
                base::construct(c, &sympify, vec![expr.clone()], vec![])?
            }
        } else {
            expr.clone()
        };
        Ok(vec![expr, mapping])
    });
    let rebuilt = match rebuilt {
        Ok(value) => value,
        Err(error) => {
            let class = base::global_value(
                c,
                module,
                "CoercionFailed",
                Value::Class("CoercionFailed".into()),
            )?;
            if !c.host.exception_matches(&error, &class)? {
                return Err(error);
            }
            let kind = if field {
                "a rational function"
            } else {
                "a polynomial"
            };
            return Err(crate::NativeError::raised(
                c,
                module,
                "ValueError",
                vec![Value::str(&format!(
                    "expected an expression convertible to {kind} in {}, got {}",
                    c.host.to_str(&this)?,
                    c.host.to_str(&expr)?
                ))],
            ));
        }
    };
    // EXRAW conversion deliberately returns the expression itself. Feeding it
    // back through field_new would enter from_expr again instead of embedding
    // that ground coefficient (the retained binding did not recurse here).
    if field && (matches!(&rebuilt, Value::Expr(_)) || c.host.basic_expr(&rebuilt)?.is_some()) {
        let domain = attr::get(c, &this, "domain")?;
        let native = match &domain {
            Value::Payload(__n16_payload_0)
                if crate::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let domain = crate::models::transport::DOMAIN
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Some(domain.clone())
            }
            _ => c.host.domain_object(&domain)?,
        };
        if matches!(native, Some(bela_polys::domain::Dom::EXRAW(_))) {
            return attr::call(c, &this, "ground_new", vec![rebuilt]);
        }
    }
    // The final constructor is the source else-suite, not inside its handler.
    attr::call(
        c,
        &this,
        if field { "field_new" } else { "ring_new" },
        vec![rebuilt],
    )
}
