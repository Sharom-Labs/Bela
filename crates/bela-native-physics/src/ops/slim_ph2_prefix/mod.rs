//! Prefix constructor, live registry search and prefix-unit policy.
use crate::object::{attr, base, compare, iter, slot};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use bela_core::{Expr, Node};
use bela_physics::{
    prelude::*,
    units::{PrefixResult, is_prefix},
};

fn next(c: &Ctx<'_>, cursor: &Value) -> Result<Option<Value>> {
    match cursor {
        Value::Iter(f) => (f.lock().map_err(crate::object::poisoned)?)(),
        _ => c.host.next_object(cursor),
    }
}
fn expression(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    c.sympify_expr(v)
}
fn result(c: &Ctx<'_>, value: PrefixResult) -> Result<Value> {
    match value {
        PrefixResult::Fallback => Ok(Value::None),
        PrefixResult::Expression(e) => Ok(Value::Expr(e)),
        PrefixResult::Search(factor) => {
            let mut candidates = Vec::new();
            let mut registries = ["PREFIXES", "BIN_PREFIXES"].into_iter();
            let mut cursor = None;
            let mut pending = None;
            let mut scale_at = |index: usize| {
                let value = (|| -> Result<Option<Expr>> {
                    while candidates.len() <= index {
                        if let Some(current) = &cursor {
                            if let Some(value) = next(c, current)? {
                                candidates.push(value);
                                continue;
                            }
                        }
                        let Some(name) = registries.next() else {
                            return Ok(None);
                        };
                        let registry = base::global_value(
                            c,
                            "sympy.physics.units.prefixes",
                            name,
                            Value::Dict(vec![]),
                        )?;
                        cursor = Some(iter::of(c, &attr::call(c, &registry, "values", vec![])?)?);
                    }
                    Ok(Some(expression(
                        c,
                        &attr::get(c, &candidates[index], "scale_factor")?,
                    )?))
                })();
                value.map_err(|error| {
                    pending = Some(error);
                    bela_core::Error::Unsupported("prefix scale metadata callback".into())
                })
            };
            let found = c.core.unit_prefix_index(&factor, &mut scale_at);
            if let Some(error) = pending {
                return Err(error);
            }
            Ok(match found? {
                Some(index) => candidates[index].clone(),
                None => Value::Expr(factor),
            })
        }
    }
}
pub static NEW: Op = Op::function(
    "_units_prefix",
    "sympy_bela._runtime._units_prefix",
    &[
        pos("cls", Ty::Any),
        pos("name", Ty::Any),
        pos("abbrev", Ty::Any),
        pos("exponent", Ty::Any),
        pos("base", Ty::Any),
        pos("latex", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let latex = a.value(5);
        let latex = if latex.is_none() || c.host.same_object(&latex, &Value::None) {
            None
        } else {
            Some(c.string(&latex, "latex")?)
        };
        let abbrev = match c.string_value(&a.value(2)) {
            Some(s) => c.core.symbol(&s),
            None => expression(c, &a.value(2))?,
        };
        let e = c.core.unit_prefix(
            &expression(c, &a.value(1))?,
            &abbrev,
            &expression(c, &a.value(3))?,
            &expression(c, &a.value(4))?,
            latex.as_deref(),
        )?;
        c.host.allocate_expression_class(&a.value(0), &e)
    },
)
.borrow_objects();
pub static VIEW: Op = Op::function(
    "_units_prefix_view",
    "sympy_bela._runtime._units_prefix_view",
    &[pos("prefix", Ty::Any), pos("view", Ty::Str)],
    Ty::Any,
    |c, a| {
        let value = a.value(0);
        let e = match &value {
            Value::Expr(e) => e.clone(),
            _ => c.convert(&value)?,
        };
        let Node::Compound(_, args) = e.node() else {
            unreachable!()
        };
        let key = c.string(&a.value(1), "view")?;
        Ok(match key.as_str() {
            "scale" => Value::Expr(c.core.unit_prefix_scale(&e)?),
            "latex_repr" => {
                if let Node::Symbol(s) = args[4].node() {
                    Value::str(s.name())
                } else {
                    Value::None
                }
            }
            "latex" => Value::str(&bela_printing::latex::to_latex(&e)),
            "repr" => {
                let name = c
                    .host
                    .repr(&Value::str(&bela_core::display::to_str(&args[0])))?;
                let abbrev = c
                    .host
                    .repr(&Value::str(&bela_core::display::to_str(&args[1])))?;
                let exponent = c.host.repr(&Value::Expr(args[2].clone()))?;
                Value::str(&if args[3] == c.core.integer(10) {
                    format!("Prefix({name}, {abbrev}, {exponent})")
                } else {
                    format!(
                        "Prefix({name}, {abbrev}, {exponent}, {})",
                        c.host.repr(&Value::Expr(args[3].clone()))?
                    )
                })
            }
            _ => return Err(bela_core::Error::Attribute(key).into()),
        })
    },
)
.borrow_objects();
pub static BINARY: Op = Op::function("_units_prefix_binary", "sympy_bela._runtime._units_prefix_binary",
    &[pos("prefix",Ty::Any),pos("other",Ty::Any),pos("op",Ty::Str)], Ty::Any, |c,a| {
        let e = c.convert(&a.value(0))?;
        let other = a.value(1);
        let op = c.string(&a.value(2),"op")?;
        if op == "rdiv" {
            let one = compare::equal(c,&other,&Value::int(1))?;
            let value = expression(c,&other)?;
            return result(c,c.core.unit_prefix_binary(&op,&e,&value,None,false,one)?);
        }
        let Ok(value) = c.convert(&other) else { return Ok(Value::None); };
        let quantity = matches!(value.node(),Node::Compound(k,_) if matches!(k.name(),"Quantity"|"PhysicalConstant"));
        if op == "mul" && !is_prefix(&value) && !quantity { return Ok(Value::None); }
        let scale = if attr::has(c,&other,"scale_factor")? { Some(expression(c,&attr::get(c,&other,"scale_factor")?)?) } else { None };
        result(c,c.core.unit_prefix_binary(&op,&e,&value,scale.as_ref(),quantity,false)?)
    }).borrow_objects();
fn prefix_unit(c: &Ctx<'_>, unit: &Value, prefixes: &Value) -> Result<Value> {
    // Resolve providers once, at the same point as the source implementation.
    let quantity = base::global_value(
        c,
        "sympy.physics.units.quantities",
        "Quantity",
        Value::Class("Quantity".into()),
    )?;
    let systems = base::global_value(
        c,
        "sympy.physics.units.unitsystem",
        "UnitSystem",
        Value::ClassIdentity(crate::ops::unit_system10::CLASS.identity()),
    )?;
    let dimensions = attr::get(c, &systems, "_quantity_dimensional_equivalence_map_global")?;
    let scales = attr::get(c, &systems, "_quantity_scale_factors_global")?;
    let cursor = iter::of(c, &attr::call(c, prefixes, "values", vec![])?)?;
    let mut out = Vec::new();
    while let Some(prefix) = next(c, &cursor)? {
        let name = format!(
            "{}{}",
            c.host.to_str(&attr::get(c, &prefix, "name")?)?,
            c.host.to_str(&attr::get(c, unit, "name")?)?
        );
        let abbrev = format!(
            "{}{}",
            c.host.to_str(&attr::get(c, &prefix, "abbrev")?)?,
            c.host.to_str(&attr::get(c, unit, "abbrev")?)?
        );
        let q = c.host.call_kw_preserving(
            &quantity,
            vec![Value::str(&name)],
            vec![
                ("abbrev".into(), Value::str(&abbrev)),
                ("is_prefixed".into(), Value::Bool(true)),
            ],
        )?;
        slot::set_item(c, &dimensions, q.clone(), unit.clone())?;
        let scale = attr::get(c, &prefix, "scale_factor")?;
        slot::set_item(
            c,
            &scales,
            q.clone(),
            Value::Tuple(vec![scale, unit.clone()]),
        )?;
        out.push(q);
    }
    Ok(Value::List(out))
}
pub static UNIT: Op = Op::function(
    "_units_prefix_unit",
    "sympy_bela._runtime._units_prefix_unit",
    &[pos("unit", Ty::Any), pos("prefixes", Ty::Any)],
    Ty::Any,
    |c, a| prefix_unit(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
pub static MANY: Op = Op::function(
    "_units_prefix_many",
    "sympy_bela._runtime._units_prefix_many",
    &[pos("units", Ty::Any), pos("prefixes", Ty::Any)],
    Ty::Any,
    |c, a| {
        let cursor = iter::of(c, &a.value(0))?;
        let mut out = Vec::new();
        while let Some(unit) = next(c, &cursor)? {
            if let Value::List(values) = prefix_unit(c, &unit, &a.value(1))? {
                out.extend(values);
            }
        }
        Ok(Value::List(out))
    },
)
.borrow_objects();
crate::register_ops! { NEW, VIEW, BINARY, UNIT, MANY, }
