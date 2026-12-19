//! Quantity state and view policy. The prefix marker is one shared set owner,
//! not an adapter-local PySet or a shadow of an instance's live dictionary.
use crate::object::{attr, base, set, slot};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use std::sync::OnceLock;
use bela_core::{Error, Node, Special};
use bela_physics::{
    prelude::*,
    units::{is_prefix, is_quantity},
};

fn markers(c: &Ctx<'_>) -> Result<&'static set::State> {
    static STATE: OnceLock<set::State> = OnceLock::new();
    if STATE.get().is_none() {
        // Runtime allocation and disposal of a losing candidate are unlocked.
        let candidate = set::new(c, set::Flavor::Set)?;
        let _ = STATE.set(candidate);
    }
    Ok(STATE.get().expect("published marker owner"))
}
// These views inspect private presentation fields, not the public args used
// for expression reconstruction. Retained C expressions can outlive a context;
// importing them through public args would discard that private metadata.
fn view_expr(c: &Ctx<'_>, value: &Value) -> Result<bela_core::Expr> {
    match value {
        Value::Expr(expr) => Ok(expr.clone()),
        _ => c.convert(value),
    }
}
fn prefixed(c: &Ctx<'_>, quantity: &Value) -> Result<Value> {
    // This source dictionary lookup must not be changed to getattr(_is_prefixed):
    // class defaults do not override a reconstructed node's construction flag.
    if let Ok(dict) = attr::get(c, quantity, "__dict__") {
        if let Some(Some(value)) = c.host.mapping_get(&dict, &Value::str("_is_prefixed"))? {
            return Ok(value);
        }
    }
    if set::contains(c, markers(c)?, quantity)? {
        return Ok(Value::Bool(true));
    }
    let q = view_expr(c, quantity)?;
    let Node::Compound(_, args) = q.node() else {
        unreachable!()
    };
    Ok(Value::Bool(matches!(
        args[6].node(),
        Node::Special(Special::True)
    )))
}
fn mapper(c: &Ctx<'_>, key: &str) -> Result<Value> {
    let cls = base::global_value(
        c,
        "sympy.physics.units.dimensions",
        "_QuantityMapper",
        Value::ClassIdentity(crate::ops::quantity_mapper10::CLASS.identity()),
    )?;
    attr::get(c, &cls, key)
}
pub static PREFIXED: Op = Op::function(
    "_units_quantity_is_prefixed",
    "sympy_bela._runtime._units_quantity_is_prefixed",
    &[pos("quantity", Ty::Any)],
    Ty::Any,
    |c, a| prefixed(c, &a.value(0)),
)
.borrow_objects();
pub static SET_GLOBAL: Op = Op::function(
    "_units_quantity_set_global",
    "sympy_bela._runtime._units_quantity_set_global",
    &[
        pos("quantity", Ty::Any),
        pos("value", Ty::Any),
        pos("reference", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let quantity = a.value(0);
        let factor = c.sympify_expr(&a.value(1))?;
        if is_prefix(&factor) {
            attr::set(c, &quantity, "_is_prefixed", Value::Bool(true))?;
            set::add(c, markers(c)?, quantity.clone())?;
        }
        let factor = c.core.unit_replace_prefixes(&factor)?;
        slot::set_item(
            c,
            &mapper(c, "_quantity_scale_factors_global")?,
            quantity.clone(),
            Value::Tuple(vec![Value::Expr(factor), a.value(2)]),
        )?;
        slot::set_item(
            c,
            &mapper(c, "_quantity_dimensional_equivalence_map_global")?,
            quantity,
            a.value(2),
        )?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static VIEW: Op = Op::function(
    "_units_quantity_view",
    "sympy_bela._runtime._units_quantity_view",
    &[pos("quantity", Ty::Any), pos("key", Ty::Str)],
    Ty::Any,
    |c, a| {
        let quantity = a.value(0);
        let q = view_expr(c, &quantity)?;
        let Node::Compound(_, args) = q.node() else {
            unreachable!()
        };
        let key = c.string(&a.value(1), "key")?;
        Ok(match key.as_str() {
            "dimension" | "scale_factor" => {
                let cls = base::global_value(
                    c,
                    "sympy.physics.units.unitsystem",
                    "UnitSystem",
                    Value::ClassIdentity(crate::ops::unit_system10::CLASS.identity()),
                )?;
                let system = attr::call(c, &cls, "get_default_unit_system", vec![])?;
                attr::call(
                    c,
                    &system,
                    if key == "dimension" {
                        "get_quantity_dimension"
                    } else {
                        "get_quantity_scale_factor"
                    },
                    vec![quantity],
                )?
            }
            "is_prefixed" => prefixed(c, &quantity)?,
            "latex" => Value::str(&bela_printing::latex::to_latex(&q)),
            "latex_repr" | "unicode_repr" | "ascii_repr" | "mathml_repr" => {
                let index = match key.as_str() {
                    "latex_repr" => 2,
                    "unicode_repr" => 3,
                    "ascii_repr" => 4,
                    _ => 5,
                };
                if let Node::Symbol(s) = args[index].node() {
                    Value::str(s.name())
                } else {
                    Value::None
                }
            }
            _ => return Err(Error::Attribute(key).into()),
        })
    },
)
.borrow_objects();
pub static EVAL_SUBS: Op = Op::function(
    "_units_quantity_eval_subs",
    "sympy_bela._runtime._units_quantity_eval_subs",
    &[
        pos("quantity", Ty::Any),
        pos("old", Ty::Any),
        pos("new", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let q = c.convert(&a.value(0))?;
        let old = c.convert(&a.value(1))?;
        let new = c.convert(&a.value(2))?;
        Ok(if is_quantity(&new) && q != old {
            Value::Expr(q)
        } else {
            Value::None
        })
    },
);
fn name(c: &Ctx<'_>, value: &Value) -> Result<bela_core::Expr> {
    if let Some(text) = c.string_value(value) {
        return Ok(c.core.symbol(&text));
    }
    if let Ok(expr) = c.convert(value) {
        if matches!(expr.node(), Node::Symbol(_)) {
            return Ok(expr);
        }
    }
    Err(Error::Type(format!(
        "name should be a string, not {}",
        c.host.repr(&c.host.class_of(value)?)?
    ))
    .into())
}
pub static NEW: Op = Op::function(
    "_units_quantity",
    "sympy_bela._runtime._units_quantity",
    &[
        pos("cls", Ty::Any),
        pos("physical", Ty::Any),
        pos("n", Ty::Any),
        pos("abbrev", Ty::Any),
        pos("latex", Ty::Any),
        pos("unicode", Ty::Any),
        pos("ascii", Ty::Any),
        pos("mathml", Ty::Any),
        pos("prefixed", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        // Match the old boundary's typed extraction before constructor policy.
        let physical = c.host.strict_bool(&a.value(1), "physical")?;
        let presentations = (4..8)
            .map(|i| {
                let value = a.value(i);
                if value.is_none() || c.host.same_object(&value, &Value::None) {
                    Ok(None)
                } else {
                    c.string(&value, "presentation").map(Some)
                }
            })
            .collect::<Result<Vec<_>>>()?;
        let prefixed = c.host.strict_bool(&a.value(8), "prefixed")?;
        let n = name(c, &a.value(2))?;
        let abbrev = a.value(3);
        let ab = if abbrev.is_none() || c.host.same_object(&abbrev, &Value::None) {
            n.clone()
        } else if c.string_value(&abbrev).is_some() {
            name(c, &abbrev)?
        } else {
            c.sympify_expr(&abbrev)?
        };
        let expr = c.core.unit_quantity(
            physical,
            &n,
            &ab,
            std::array::from_fn(|i| presentations[i].as_deref()),
            prefixed,
        )?;
        let out = c.host.allocate_expression_class(&a.value(0), &expr)?;
        attr::set(c, &out, "_is_prefixed", Value::Bool(prefixed))?;
        Ok(out)
    },
)
.borrow_objects();
fn native_view(c: &Ctx<'_>, value: &Value, key: &str) -> Result<Value> {
    VIEW.run(
        c,
        &crate::bind::<String>(&VIEW, vec![value.clone(), Value::str(key)], vec![])?,
    )
}
const QUANTITY_ATTRS: &[(&str, fn(&Ctx<'_>, &Value) -> Result<Value>)] = &[
    ("dimension", |c, v| native_view(c, v, "dimension")),
    ("scale_factor", |c, v| native_view(c, v, "scale_factor")),
    ("is_prefixed", |c, v| native_view(c, v, "is_prefixed")),
];
static QUANTITY_VALUES: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "Quantity",
    attrs: QUANTITY_ATTRS,
};
static CONSTANT_VALUES: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "PhysicalConstant",
    attrs: QUANTITY_ATTRS,
};
crate::register_value_attrs! { QUANTITY_VALUES, CONSTANT_VALUES }
crate::register_ops! { PREFIXED, SET_GLOBAL, VIEW, EVAL_SUBS, NEW, }
