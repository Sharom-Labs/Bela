//! Source recursive expression conversion, staged with the complete PO3 family.
use crate::object::{attr, base, callable, iter};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
const MODULE: &str = "sympy.polys.rings";

pub static RING_REBUILD: Op = Op::method(
    "PolyRing._rebuild_expr",
    "sympy.polys.rings.PolyRing._rebuild_expr",
    "PolyRing",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        pos("mapping", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let domain = attr::get(c, &this, "domain")?;
        let rebuild = callable::function(callable::Function {
            op: &RING_LOCAL_REBUILD,
            captures: Value::Tuple(vec![callable::SELF_CAPTURE, domain, a.value(2), this]),
            capture_names: &["_rebuild", "domain", "mapping", "self"],
            defaults: vec![],
            name: "_rebuild",
            qualname: "PolyRing._rebuild_expr.<locals>._rebuild",
            module: MODULE,
        });
        let function = global(c, "sympify")?;
        let expression = if matches!(function, Value::Builtin("sympify")) {
            c.host.sympify(c.core, &a.value(1))?
        } else {
            base::construct(c, &function, vec![a.value(1)], vec![])?
        };
        base::construct(c, &rebuild, vec![expression], vec![])
    },
)
.borrow_objects();

fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Builtin(name))
}
fn call(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    base::construct(c, function, args, vec![])
}
fn fold(
    c: &Ctx<'_>,
    rebuild: Value,
    expression: &Value,
    multiply: bool,
    module: &str,
) -> Result<Value> {
    let lookup = |name| base::global_value(c, module, name, Value::Builtin(name));
    let reduce = lookup("reduce")?;
    let operator = lookup(if multiply { "mul" } else { "add" })?;
    let list = lookup("list")?;
    let map = lookup("map")?;
    let args = attr::get(c, expression, "args")?;
    let mapped = if matches!(map, Value::Builtin("map")) {
        let iterator = iter::of(c, &args)?;
        crate::object::generator::generator(vec![rebuild, iterator], |c, locals| {
            let Some(value) = c.host.next_object(&locals[1])? else {
                return Ok(None);
            };
            call(c, &locals[0], vec![value]).map(Some)
        })
    } else {
        call(c, &map, vec![rebuild, args])?
    };
    let values = if matches!(list, Value::Builtin("list")) {
        // The map's native generator resumes through iter_ctx. Keep the
        // current host while drawing it, including recursive rebuilds.
        let items = crate::with_iter_host(c.host, || iter::items(c, &mapped))?;
        Value::Shared(crate::object::list::new(items).object())
    } else {
        call(c, &list, vec![mapped])?
    };
    if !matches!(reduce, Value::Builtin("reduce")) {
        // A native callback must be able to invoke the default operator too;
        // a spelling-only Builtin marker is not itself a callable kernel.
        let operator = if matches!(&operator, Value::Builtin("add" | "mul")) {
            callable::function(callable::Function {
                op: &LOCAL_OPERATOR,
                captures: Value::Tuple(vec![Value::Bool(matches!(
                    &operator,
                    Value::Builtin("mul")
                ))]),
                capture_names: &["multiply"],
                defaults: vec![],
                name: if matches!(&operator, Value::Builtin("mul")) {
                    "mul"
                } else {
                    "add"
                },
                qualname: if matches!(&operator, Value::Builtin("mul")) {
                    "mul"
                } else {
                    "add"
                },
                module: "operator",
            })
        } else {
            operator
        };
        return call(c, &reduce, vec![operator, values]);
    }
    let iterator = iter::of(c, &values)?;
    let Some(mut result) = c.host.next_object(&iterator)? else {
        return Err(bela_core::Error::Type(
            "reduce() of empty iterable with no initial value".into(),
        )
        .into());
    };
    while let Some(value) = c.host.next_object(&iterator)? {
        result = match &operator {
            Value::Builtin("mul") => crate::raw_ops::binary(c, crate::Arith::Mul, &result, &value)?,
            Value::Builtin("add") => crate::raw_ops::binary(c, crate::Arith::Add, &result, &value)?,
            _ => call(c, &operator, vec![result, value])?,
        };
    }
    Ok(result)
}

pub static RING_LOCAL_REBUILD: Op = Op::function(
    "_po3_ring_rebuild_local",
    "sympy.polys.rings.PolyRing._rebuild_expr.<locals>._rebuild",
    &[pos("env", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let env = super::slim_po3_monomials::unpack(c, &a.value(0), 4)?;
        let rebuild = &env[0];
        let domain = &env[1];
        let mapping = &env[2];
        let this = &env[3];
        let expr = a.value(1);
        let generator = attr::call(c, mapping, "get", vec![expr.clone()])?;
        if !c.host.same_object(&generator, &Value::None) {
            return Ok(generator);
        }
        if c.host.truthy(&attr::get(c, &expr, "is_Add")?)? {
            return fold(c, rebuild.clone(), &expr, false, MODULE);
        }
        if c.host.truthy(&attr::get(c, &expr, "is_Mul")?)? {
            return fold(c, rebuild.clone(), &expr, true, MODULE);
        }
        let pair = attr::call(c, &expr, "as_base_exp", vec![])?;
        let pair = super::slim_po3_monomials::unpack(c, &pair, 2)?;
        let exponent = &pair[1];
        if c.host.truthy(&attr::get(c, exponent, "is_Integer")?)?
            && c.host
                .truthy(&c.host.rich_compare(">", exponent, &Value::int(1))?)?
        {
            let base = call(c, rebuild, vec![pair[0].clone()])?;
            let int = global(c, "int")?;
            let exponent = if matches!(int, Value::Builtin("int")) {
                Value::Int(c.host.int(exponent)?)
            } else {
                call(c, &int, vec![exponent.clone()])?
            };
            if let Some(value) = crate::object::slot::binary(c, "**", &base, &exponent)? {
                return Ok(value);
            }
            if let Some(value) = c.host.binary_object("**", &base, &exponent)? {
                return Ok(value);
            }
            return Ok(Value::Expr(
                c.core
                    .pow(&c.sympify_expr(&base)?, &c.sympify_expr(&exponent)?)?,
            ));
        }
        attr::call_lazy(c, this, "ground_new", || {
            Ok(vec![attr::call(c, domain, "convert", vec![expr])?])
        })
    },
)
.borrow_objects();


crate::register_ops! { RING_REBUILD, RING_LOCAL_REBUILD, FIELD_REBUILD, FIELD_LOCAL_REBUILD, LOCAL_OPERATOR, }

const FIELD_MODULE: &str = "sympy.polys.fields";
fn field_global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, FIELD_MODULE, name, Value::Builtin(name))
}
fn field_instance(c: &Ctx<'_>, expr: &Value, classes: &[&'static str]) -> Result<bool> {
    let test = field_global(c, "isinstance")?;
    let classes = classes
        .iter()
        .map(|name| base::global_value(c, FIELD_MODULE, name, Value::Class((*name).into())))
        .collect::<Result<Vec<_>>>()?;
    let class = if classes.len() == 1 {
        classes[0].clone()
    } else {
        Value::Tuple(classes)
    };
    if matches!(test, Value::Builtin("isinstance")) {
        c.host.instance_of(expr, &class)
    } else {
        c.host.truthy(&call(c, &test, vec![expr.clone(), class])?)
    }
}
fn power(c: &Ctx<'_>, base: Value, exponent: Value, module: &str) -> Result<Value> {
    power_with(c, base, module, || Ok(exponent))
}
fn power_with(
    c: &Ctx<'_>,
    base: Value,
    module: &str,
    exponent: impl FnOnce() -> Result<Value>,
) -> Result<Value> {
    let int = base::global_value(c, module, "int", Value::Builtin("int"))?;
    let exponent = exponent()?;
    let exponent = if matches!(int, Value::Builtin("int")) {
        Value::Int(c.host.int(&exponent)?)
    } else {
        call(c, &int, vec![exponent])?
    };
    if let Some(value) = crate::object::slot::binary(c, "**", &base, &exponent)? {
        return Ok(value);
    }
    if let Some(value) = c.host.binary_object("**", &base, &exponent)? {
        return Ok(value);
    }
    Ok(Value::Expr(c.core.pow(
        &c.sympify_expr(&base)?,
        &c.sympify_expr(&exponent)?,
    )?))
}

pub static FIELD_REBUILD: Op = Op::method(
    "FracField._rebuild_expr",
    "sympy.polys.fields.FracField._rebuild_expr",
    "FracField",
    &[
        pos("self", Ty::Any),
        pos("expr", Ty::Any),
        pos("mapping", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let domain = attr::get(c, &a.value(0), "domain")?;
        let tuple = field_global(c, "tuple")?;
        let keys = attr::call(c, &a.value(2), "keys", vec![])?;
        let iterator = iter::of(c, &keys)?;
        let powers = crate::object::generator::generator(vec![iterator], |c, locals| {
            while let Some(gen_value) = c.host.next_object(&locals[0])? {
                if c.host.truthy(&attr::get(c, &gen_value, "is_Pow")?)?
                    || field_instance(c, &gen_value, &["ExpBase"])?
                {
                    let pair = attr::call(c, &gen_value, "as_base_exp", vec![])?;
                    return Ok(Some(Value::Tuple(vec![gen_value, pair])));
                }
            }
            Ok(None)
        });
        let powers = if matches!(tuple, Value::Builtin("tuple")) {
            Value::Tuple(iter::items(c, &powers)?)
        } else {
            call(c, &tuple, vec![powers])?
        };
        let rebuild = callable::function(callable::Function {
            op: &FIELD_LOCAL_REBUILD,
            captures: Value::Tuple(vec![callable::SELF_CAPTURE, domain, a.value(2), powers]),
            capture_names: &["_rebuild", "domain", "mapping", "powers"],
            defaults: vec![],
            name: "_rebuild",
            qualname: "FracField._rebuild_expr.<locals>._rebuild",
            module: FIELD_MODULE,
        });
        call(c, &rebuild, vec![a.value(1)])
    },
)
.borrow_objects();

pub static FIELD_LOCAL_REBUILD: Op = Op::function(
    "_po3_field_rebuild_local",
    "sympy.polys.fields.FracField._rebuild_expr.<locals>._rebuild",
    &[pos("env", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        let env = super::slim_po3_monomials::unpack(c, &a.value(0), 4)?;
        let rebuild = &env[0];
        let domain = &env[1];
        let mapping = &env[2];
        let powers = &env[3];
        let expr = a.value(1);
        let generator = attr::call(c, mapping, "get", vec![expr.clone()])?;
        if !c.host.same_object(&generator, &Value::None) {
            return Ok(generator);
        }
        if c.host.truthy(&attr::get(c, &expr, "is_Add")?)? {
            return fold(c, rebuild.clone(), &expr, false, FIELD_MODULE);
        }
        if c.host.truthy(&attr::get(c, &expr, "is_Mul")?)? {
            return fold(c, rebuild.clone(), &expr, true, FIELD_MODULE);
        }
        if c.host.truthy(&attr::get(c, &expr, "is_Pow")?)?
            || field_instance(c, &expr, &["ExpBase", "Exp1"])?
        {
            let pair = attr::call(c, &expr, "as_base_exp", vec![])?;
            let pair = super::slim_po3_monomials::unpack(c, &pair, 2)?;
            let iterator = iter::of(c, powers)?;
            while let Some(item) = c.host.next_object(&iterator)? {
                let item = super::slim_po3_monomials::unpack(c, &item, 2)?;
                let base_exp = super::slim_po3_monomials::unpack(c, &item[1], 2)?;
                if c.host.truthy(&crate::object::compare::rich_equal(
                    c,
                    &base_exp[0],
                    &pair[0],
                )?)? {
                    let modulo = field_global(c, "Mod")?;
                    let remainder = if matches!(modulo, Value::Builtin("Mod")) {
                        c.host.rem(c.core, &pair[1], &base_exp[1])?
                    } else {
                        call(c, &modulo, vec![pair[1].clone(), base_exp[1].clone()])?
                    };
                    if c.host.truthy(&crate::object::compare::rich_equal(
                        c,
                        &remainder,
                        &Value::int(0),
                    )?)? {
                        // Resolve mapping.get before computing int(e/eg).
                        let gen_value = attr::call(c, mapping, "get", vec![item[0].clone()])?;
                        return power_with(c, gen_value, FIELD_MODULE, || {
                            crate::raw_ops::true_divide(c, &pair[1], &base_exp[1])
                        });
                    }
                }
            }
            if c.host.truthy(&attr::get(c, &pair[1], "is_Integer")?)? {
                let s = field_global(c, "S")?;
                let one = if matches!(s, Value::Builtin("S")) {
                    Value::Expr(c.core.integer(1))
                } else {
                    attr::get(c, &s, "One")?
                };
                if !c.host.same_object(&pair[1], &one) {
                    return power(
                        c,
                        call(c, rebuild, vec![pair[0].clone()])?,
                        pair[1].clone(),
                        FIELD_MODULE,
                    );
                }
            }
        } else {
            let inverse = crate::raw_ops::true_divide(c, &Value::int(1), &expr)?;
            if !c
                .host
                .same_object(&attr::call(c, mapping, "get", vec![inverse])?, &Value::None)
            {
                let inverse = crate::raw_ops::true_divide(c, &Value::int(1), &expr)?;
                let value = attr::call(c, mapping, "get", vec![inverse])?;
                return crate::raw_ops::true_divide(c, &Value::int(1), &value);
            }
        }
        match attr::call(c, domain, "convert", vec![expr.clone()]) {
            Ok(value) => Ok(value),
            Err(error) => {
                let class = base::global_value(
                    c,
                    FIELD_MODULE,
                    "CoercionFailed",
                    Value::Class("CoercionFailed".into()),
                )?;
                if !c.host.exception_matches(&error, &class)? {
                    return Err(error);
                }
                if !c.host.truthy(&attr::get(c, domain, "is_Field")?)?
                    && c.host.truthy(&attr::get(c, domain, "has_assoc_Field")?)?
                {
                    attr::call(
                        c,
                        &attr::call(c, domain, "get_field", vec![])?,
                        "convert",
                        vec![expr],
                    )
                } else {
                    Err(error)
                }
            }
        }
    },
)
.borrow_objects();

pub static LOCAL_OPERATOR: Op = Op::function(
    "_po3_expression_operator",
    "sympy_bela._runtime.po3.po3_expression_operator",
    &[
        pos("env", Ty::Any),
        pos("left", Ty::Any),
        pos("right", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let multiply = crate::object::slot::get_item(c, &a.value(0), &Value::int(0))?;
        crate::raw_ops::binary(
            c,
            if c.host.truthy(&multiply)? {
                crate::Arith::Mul
            } else {
                crate::Arith::Add
            },
            &a.value(1),
            &a.value(2),
        )
    },
)
.borrow_objects();
