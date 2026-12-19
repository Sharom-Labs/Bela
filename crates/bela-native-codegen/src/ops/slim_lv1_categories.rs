//! Remaining immutable category-node attributes and names. Registration of
//! runtime opaque identities remains a codec, never mathematical behaviour.
use crate::op::{Op, Ty, pos};
use crate::ops::categories_context_tier2::with_cat;
use crate::{Args, Ctx, Result, Value};
use bela_categories::Role;
use bela_core::{Error, Expr, Node};
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub fn name_argument(c: &Ctx<'_>, name: &Value, empty: &str) -> Result<Expr> {
    if let Some(s) = c.string_value(name) {
        if s.is_empty() {
            return Err(Error::InvalidArgument(empty.into()).into());
        }
        return Ok(c.core.str_atom(&s));
    }
    if let Value::Expr(e) = name {
        if matches!(e.node(), Node::Str(_)) {
            return Ok(e.clone());
        }
    }
    if !c.host.truthy(name)? {
        return Err(Error::InvalidArgument(empty.into()).into());
    }
    Err(Error::Type(format!(
        "name should be a string, not {}",
        c.host.type_repr(name)
    ))
    .into())
}
fn get(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let attr = c.string(&a.value(0), "attr")?;
    let e = c.convert(&a.value(1))?;
    with_cat(c.core, |cat| {
        let role = cat.role(&e);
        let arg = |index: usize| {
            e.args()
                .get(index)
                .cloned()
                .ok_or_else(|| Error::Attribute(attr.clone()))
        };
        let value = match (role, attr.as_str()) {
            (Some(role), "domain") if role.is_morphism() => cat.domain(&e)?,
            (Some(role), "codomain") if role.is_morphism() => cat.codomain(&e)?,
            (Some(Role::Composite), "components") => arg(0)?,
            (Some(Role::Named | Role::Category), "name") => {
                let name = arg(if role == Some(Role::Named) { 2 } else { 0 })?;
                return Ok(Value::str(&match name.node() {
                    Node::Str(s) => s.to_string(),
                    _ => name.to_string(),
                }));
            }
            (Some(Role::Category), "objects") | (Some(Role::Diagram), "conclusions") => arg(1)?,
            (Some(Role::Category), "commutative_diagrams") | (Some(Role::Diagram), "objects") => {
                arg(2)?
            }
            (Some(Role::Diagram), "premises") => arg(0)?,
            _ => return Err(Error::Attribute(attr).into()),
        };
        Ok(Value::Expr(value))
    })
}
fn text(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = c.convert(&a.value(0))?;
    Ok(with_cat(c.core, |cat| cat.str(&e))
        .map(|s| Value::str(&s))
        .unwrap_or(Value::None))
}
pub static GET: Op = Op::function(
    "_slim_lv1_cat_get",
    "sympy_bela._runtime._slim_lv1_cat_get",
    &[pos("attr", Ty::Str), pos("obj", Ty::Any)],
    Ty::Any,
    get,
);
pub static STR: Op = Op::function(
    "_slim_lv1_cat_str",
    "sympy_bela._runtime._slim_lv1_cat_str",
    &[pos("obj", Ty::Any)],
    Ty::Any,
    text,
);
crate::register_ops! { GET, STR, LAYOUT, ARROW_TEXT }

pub type HintFields = (Option<Value>, Option<Value>);
pub fn hints(c: &Ctx<'_>, fields: HintFields) -> Result<bela_categories::grid::Hints> {
    let (layout, transpose) = fields;
    let layout = layout.map(|v| c.string_value(&v).unwrap_or_default());
    let transpose = transpose.map_or(Ok(false), |v| c.host.truthy(&v))?;
    Ok(bela_categories::grid::Hints { layout, transpose })
}
/// Portable fixed-field dictionary codec. The Python class adapter can
/// supply its exact PyDict projection (including PyO3's cast error text).
pub fn hint_fields(c: &Ctx<'_>, v: &Value) -> Result<HintFields> {
    let get = |name: &str| -> Result<Option<Value>> {
        if let Value::Dict(items) = v {
            for (k, value) in items {
                if c.host.eq(k, &Value::str(name))? {
                    return Ok(Some(value.clone()));
                }
            }
            return Ok(None);
        }
        if let Some(value) = c.host.mapping_get(v, &Value::str(name))? {
            return Ok(value);
        }
        let object = crate::object::base::global_value(
            c,
            "builtins",
            "object",
            Value::Class("object".into()),
        )?;
        let sentinel = crate::object::base::construct(c, &object, vec![], vec![])?;
        let value = crate::object::base::call_on_class(
            c,
            crate::object::base::Base::Named("builtins", "dict"),
            "get",
            vec![v.clone(), Value::str(name), sentinel.clone()],
            vec![],
        )?;
        Ok(if c.host.same_object(&value, &sentinel) {
            None
        } else {
            Some(value)
        })
    };
    Ok((get("layout")?, get("transpose")?))
}
fn group(e: Expr) -> bela_categories::grid::Group {
    if matches!(e.node(), Node::Compound(bela_core::Compound::FiniteSet, _)) {
        bela_categories::grid::Group::Set(e)
    } else {
        bela_categories::grid::Group::Object(e)
    }
}
fn groups(
    c: &Ctx<'_>,
    v: &Value,
    decode: &dyn Fn(&Value) -> Result<HintFields>,
) -> Result<bela_categories::grid::Groups> {
    use crate::object::{attr, base, iter};
    let builtin_dict = base::global_value(c, "builtins", "dict", Value::Class("dict".into()))?;
    let dict_type = base::global_value(c, "sympy.containers", "Dict", Value::Class("Dict".into()))?;
    // Resolve the source helper once, before inspecting groups.
    let iterable = base::global_value(c, "sympy.utilities.iterables", "iterable", Value::None)?;
    let mut items = Vec::new();
    if c.host.instance_of(v, &builtin_dict)? || c.host.instance_of(v, &dict_type)? {
        let pairs = attr::call(c, v, "items", vec![])?;
        let it = iter::of(c, &pairs)?;
        while let Some(pair) = c.host.next_item(&it)? {
            let pair = super::fact_kb9::unpack(c, &pair, 2)?;
            let local = if c.host.truthy(&pair[1])? {
                Some(hints(c, decode(&pair[1])?)?)
            } else {
                None
            };
            items.push((group(c.convert(&pair[0])?), local));
        }
    } else {
        let it = iter::of(c, v)?;
        while let Some(value) = c.host.next_item(&it)? {
            let is_iterable = if iterable.is_none() {
                c.host.iterable(&value)?
            } else {
                let result = base::construct(c, &iterable, vec![value.clone()], vec![])?;
                c.host.truthy(&result)?
            };
            let e = if is_iterable {
                let it = iter::of(c, &value)?;
                let mut exprs = Vec::new();
                while let Some(value) = c.host.next_item(&it)? {
                    exprs.push(c.convert(&value)?);
                }
                c.core.finite_set(exprs, true)?
            } else {
                c.convert(&value)?
            };
            items.push((group(e), None));
        }
    }
    Ok(bela_categories::grid::Groups { items })
}
pub fn layout(
    c: &Ctx<'_>,
    value: &Value,
    grouping: Option<&Value>,
    fields: HintFields,
    decode: &dyn Fn(&Value) -> Result<HintFields>,
) -> Result<bela_categories::grid::DiagramGrid> {
    let diagram = super::categories_context_tier2::diagram(c, value)?;
    let hints = hints(c, fields)?;
    let grouping = match grouping {
        Some(v) if c.host.truthy(v)? => {
            let objects = if c.host.exports_containers() {
                crate::object::attr::get(c, value, "objects")?
            } else {
                Value::Expr(diagram.objects.clone())
            };
            if c.host
                .truthy(&crate::object::compare::rich_not_equal(c, v, &objects)?)?
            {
                Some(groups(c, v, decode)?)
            } else {
                None
            }
        }
        _ => None,
    };
    with_cat(c.core, |cat| {
        bela_categories::grid::DiagramGrid::new(cat, &diagram, grouping.as_ref(), &hints)
    })
    .map_err(Into::into)
}
pub static LAYOUT: Op = Op::function(
    "_slim_lv1_category_layout",
    "sympy_bela._runtime._slim_lv1_category_layout",
    &[
        pos("diagram", Ty::Any),
        pos("groups", Ty::Any),
        pos("hints", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let fields = hint_fields(c, &a.value(2))?;
        let grid = layout(c, &a.value(0), Some(&a.value(1)), fields, &|v| {
            hint_fields(c, v)
        })?;
        let rows = Value::List(
            grid.grid
                .rows()
                .iter()
                .map(|row| {
                    Value::List(
                        row.iter()
                            .map(|v| v.clone().map(Value::Expr).unwrap_or(Value::None))
                            .collect(),
                    )
                })
                .collect(),
        );
        let morphisms = Value::Dict(
            grid.morphisms
                .into_items()
                .into_iter()
                .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                .collect(),
        );
        Ok(Value::Tuple(vec![rows, morphisms]))
    },
)
.borrow_objects();

pub const ARROW_FIELDS: &[&str] = &[
    "unit",
    "curving",
    "curving_amount",
    "looping_start",
    "looping_end",
    "horizontal_direction",
    "vertical_direction",
    "label_position",
    "label",
    "label_displacement",
    "arrow_style",
    "forced_label_position",
];
/// Source formatting policy over a lazy field projection. The fixed-field
/// binding codec supplies PyO3's primitive double extraction test; native
/// callers use the equivalent numeric check without a Python dependency.
pub fn read_arrow(
    c: &Ctx<'_>,
    mut read: impl FnMut(&str) -> Result<Value>,
    numeric: &dyn Fn(&Value) -> Result<bool>,
) -> Result<bela_categories::xypic::ArrowString> {
    use crate::object::{attr, base};
    let amount = read("curving_amount")?;
    let int_type = base::global_value(c, "builtins", "int", Value::Class("int".into()))?;
    let amount = if c.host.instance_of(&amount, &int_type)? || numeric(&amount)? {
        let amount = if !c.host.exports_containers()
            && matches!(
                amount,
                Value::Int(_) | Value::Bool(_) | Value::Float(_) | Value::Expr(_)
            ) {
            Value::Int(c.host.int(&amount)?)
        } else {
            attr::call(c, &amount, "__int__", vec![])?
        };
        Some(c.index(&amount, "curving_amount")?)
    } else {
        None
    };
    let looping =
        c.host.truthy(&read("looping_start")?)? && c.host.truthy(&read("looping_end")?)?;
    let mut string = |name, only_truthy| -> Result<String> {
        let v = read(name)?;
        if only_truthy && !c.host.truthy(&v)? {
            Ok(String::new())
        } else {
            c.host.to_str(&v)
        }
    };
    Ok(bela_categories::xypic::ArrowString {
        unit: string("unit", false)?,
        curving: string("curving", true)?,
        curving_amount: amount,
        looping_start: string("looping_start", !looping)?,
        looping_end: string("looping_end", !looping)?,
        horizontal_direction: string("horizontal_direction", false)?,
        vertical_direction: string("vertical_direction", false)?,
        label_position: string("label_position", false)?,
        label: string("label", false)?,
        label_displacement: string("label_displacement", false)?,
        arrow_style: string("arrow_style", true)?,
        forced_label_position: c.host.truthy(&read("forced_label_position")?)?,
    })
}
pub fn numeric_arrow_amount(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    if c.string_value(v).is_some() || matches!(v, Value::Bytes(_)) {
        return Ok(false);
    }
    Ok(c.host.float(v).is_ok())
}
pub fn arrow_fields(
    c: &Ctx<'_>,
    fields: &[Value],
    numeric: &dyn Fn(&Value) -> Result<bool>,
) -> Result<bela_categories::xypic::ArrowString> {
    if fields.len() != ARROW_FIELDS.len() {
        return Err(Error::Type("expected twelve arrow fields".into()).into());
    }
    read_arrow(
        c,
        |name| {
            let i = ARROW_FIELDS
                .iter()
                .position(|field| *field == name)
                .ok_or_else(|| Error::Attribute(name.into()))?;
            Ok(fields[i].clone())
        },
        numeric,
    )
}
pub static ARROW_TEXT: Op = Op::function(
    "_slim_lv1_arrow_text",
    "sympy_bela._runtime._slim_lv1_arrow_text",
    &[pos("fields", Ty::Any)],
    Ty::Str,
    |c, a| {
        let fields = crate::object::iter::items(c, &a.value(0))?;
        Ok(Value::str(
            &arrow_fields(c, &fields, &|v| numeric_arrow_amount(c, v))?.render()?,
        ))
    },
)
.borrow_objects();
