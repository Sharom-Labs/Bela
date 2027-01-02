//! Integral adapters' remaining validation, limits and rule codecs.
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Expr};
use bela_integrals::prelude::*;
use bela_integrals::{Conds, IntegralHints};
use bela_native_integrals_support::codecs::*;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub fn conds(name: &str) -> bela_core::Result<Conds> {
    bela_integrals::slim_ca1::conds(name)
}
fn doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = require(c, &a.value(0))?;
    let name = c.string(&a.value(6), "conds")?;
    let conds = conds(&name)?;
    let option = |i| -> Result<Option<bool>> {
        let v = a.value(i);
        if c.host.same_object(&v, &Value::None) {
            Ok(None)
        } else {
            c.host.strict_bool(&v, "flag").map(Some)
        }
    };
    let hints = IntegralHints {
        deep: a.truthy(c, 1)?,
        meijerg: option(2)?,
        risch: option(3)?,
        manual: option(4)?,
        heurisch: option(5)?,
        conds,
        final_: a.truthy(c, 7)?,
        integrals: a.truthy(c, 8)?,
    };
    bela_integrals::clear_stale_errors();
    let r = c.detached(|| {
        bela_integrals::stated(c.core, c.core.integral_doit(&e, &hints)?, &hints, false)
    })?;
    Ok(separate(r, conds))
}
pub fn separate(r: Expr, conds: Conds) -> Value {
    if conds == Conds::Separate
        && let bela_core::Node::Compound(bela_core::Compound::Tuple, args) = r.node()
        && args.len() == 2
    {
        return Value::Tuple(args.iter().cloned().map(Value::Expr).collect());
    }
    Value::Expr(r)
}
pub fn indexed(c: &Ctx<'_>, limits: &Value) -> Result<Value> {
    let mut ls = vec![];
    for l in c.host.tuple_items(limits)? {
        let list = instance(c, &l, "builtins", "list")?;
        ls.push(if list || instance(c, &l, "builtins", "tuple")? {
            let xs = exprs(c, &l)?;
            if list
                && xs.first().and_then(bela_core::indexed::kind)
                    == Some(bela_core::indexed::Kind::Indexed)
            {
                return Err(Error::Type(
                    "can only concatenate tuple (not \"list\") to tuple".into(),
                )
                .into());
            }
            c.core.tuple(&xs)?
        } else {
            require(c, &l)?
        });
    }
    let (repl, limits) = c.core.indexed_integral_limits(&ls)?;
    Ok(Value::Tuple(vec![
        Value::Dict(
            repl.into_iter()
                .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
                .collect(),
        ),
        values(limits),
    ]))
}
/// Live manual-rule dataclass fields, visited in schema order.
pub fn rule_named(c: &Ctx<'_>, object: &Value, name: &str) -> Result<bela_integrals::manual::Rule> {
    use bela_integrals::manual::construct::{Slot, Value as Field, schema};
    let slots = schema(name).ok_or_else(|| Error::Type(format!("no rule class {name}")))?;
    let optional = |v: Value| -> Result<Option<Expr>> {
        if c.host.same_object(&v, &Value::None) {
            Ok(None)
        } else {
            require(c, &v).map(Some)
        }
    };
    let integrand = optional(get(c, object, "integrand")?)?;
    let variable = optional(get(c, object, "variable")?)?;
    let mut fields = vec![];
    for (field, slot) in slots {
        let v = get(c, object, field)?;
        fields.push(match slot {
            Slot::Expr => Field::Expr(require(c, &v)?),
            Slot::Rule => Field::Rule(rule_of(c, &v)?),
            Slot::OptRule if c.host.same_object(&v, &Value::None) => Field::None,
            Slot::OptRule => Field::Rule(rule_of(c, &v)?),
            Slot::Rules => {
                let iterator = c.host.iterator(&v)?;
                let mut rs = vec![];
                while let Some(v) = c.host.next_item(&iterator)? {
                    rs.push(rule_of(c, &v)?);
                }
                Field::Rules(rs)
            }
            Slot::Exprs => Field::Exprs(exprs(c, &v)?),
            Slot::Pairs => {
                let iterator = c.host.iterator(&v)?;
                let mut pairs = vec![];
                while let Some(v) = c.host.next_item(&iterator)? {
                    pairs.push((rule_of(c, &item(c, &v, 0)?)?, require(c, &item(c, &v, 1)?)?));
                }
                Field::Pairs(pairs)
            }
        });
    }
    bela_integrals::manual::Rule::from_fields(name, integrand, variable, fields)
        .map_err(|e| Error::Type(e).into())
}
pub fn rule_of(c: &Ctx<'_>, object: &Value) -> Result<bela_integrals::manual::Rule> {
    if let Some(rule) = bela_native_integrals_support::get(object) {
        return Ok(rule.clone());
    }
    let name = c.string(
        &get(c, &c.host.class_of(object)?, "_bela_manual_rule")?,
        "rule name",
    )?;
    rule_named(c, object, &name)
}
pub fn de_get(de: &bela_integrals::risch::DiffExt, name: &str) -> Result<Value> {
    let opt = |e: &Option<Expr>| e.clone().map_or(Value::None, Value::Expr);
    Ok(match name {
        "f" => opt(&de.f),
        "x" => Value::Expr(de.x.clone()),
        "T" => values(de.t_list.clone()),
        "D" => Value::List(
            de.d_list
                .iter()
                .cloned()
                .map(|p| Value::poly(p, false))
                .collect(),
        ),
        "fa" => de.fa.clone().map_or(Value::None, |p| Value::poly(p, false)),
        "fd" => de.fd.clone().map_or(Value::None, |p| Value::poly(p, false)),
        "Tfuncs" => de.tfuncs.as_ref().map_or(Value::None, |fs| {
            Value::List(
                fs.iter()
                    .map(|f| {
                        Value::Tuple(vec![
                            Value::Expr(f.var.clone()),
                            Value::Expr(f.body.clone()),
                        ])
                    })
                    .collect(),
            )
        }),
        "backsubs" => de.backsubs.as_ref().map_or(Value::None, |fs| {
            Value::List(
                fs.iter()
                    .map(|(a, b)| {
                        Value::Tuple(vec![Value::Expr(a.clone()), Value::Expr(b.clone())])
                    })
                    .collect(),
            )
        }),
        "exts" => de.exts.as_ref().map_or(Value::None, |fs| {
            Value::List(
                fs.iter()
                    .map(|v| v.as_ref().map_or(Value::None, |v| Value::str(v)))
                    .collect(),
            )
        }),
        "extargs" => de
            .extargs
            .as_ref()
            .map_or(Value::None, |fs| Value::List(fs.iter().map(opt).collect())),
        "cases" => Value::List(de.cases.iter().map(|k| Value::str(k.name())).collect()),
        "case" => Value::str(de.case.name()),
        "t" => Value::Expr(de.t.clone()),
        "d" => Value::poly(de.d.clone(), false),
        "newf" => opt(&de.newf),
        "level" => Value::int(de.level),
        "dummy" => de.dummy.map_or(Value::None, Value::Bool),
        _ => {
            return Err(Error::Attribute(format!(
                "DifferentialExtension has no attribute '{name}'"
            ))
            .into());
        }
    })
}
pub static DOIT: Op = Op::function(
    "slim_ca1_integral_doit",
    "sympy_bela._runtime.slim_ca1_integral_doit",
    &[
        pos("e", Ty::Any),
        opt("deep", Ty::Any, Lit::Bool(true)),
        opt("meijerg", Ty::Any, Lit::None),
        opt("risch", Ty::Any, Lit::None),
        opt("manual", Ty::Any, Lit::None),
        opt("heurisch", Ty::Any, Lit::None),
        opt("conds", Ty::Str, Lit::Str("piecewise")),
        opt("final_", Ty::Any, Lit::Bool(true)),
        opt("integrals", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    doit,
);
pub static INDEXED: Op = Op::function(
    "slim_ca1_indexed_process_limits",
    "sympy_bela._runtime.slim_ca1_indexed_process_limits",
    &[pos("limits", Ty::Any)],
    Ty::Any,
    |c, a| indexed(c, &a.value(0)),
)
.borrow_objects();
pub static RULE: Op = Op::function(
    "slim_ca1_manual_rule_snapshot",
    "sympy_bela._runtime.slim_ca1_manual_rule_snapshot",
    &[pos("object", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(bela_native_integrals_support::value(std::sync::Arc::new(
            rule_of(c, &a.value(0))?,
        )))
    },
)
.borrow_objects();
pub static DE_GET: Op = Op::function(
    "slim_ca1_diffext_get",
    "sympy_bela._runtime.slim_ca1_diffext_get",
    &[pos("value", Ty::Any), pos("name", Ty::Str)],
    Ty::Any,
    |c, a| {
        let de = super::risch_tower::tower(c, &a.value(0))?;
        let name = c.string(&a.value(1), "name")?;
        let de = de.lock().unwrap_or_else(|e| e.into_inner()).clone();
        de_get(&de, &name)
    },
);
pub static TRANSFORM_DUMMY: Op = Op::function(
    "slim_ca1_transform_dummy",
    "sympy_bela._runtime.slim_ca1_transform_dummy",
    &[
        pos("class_", Ty::Str),
        opt("contour", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        let kind = bela_integrals::slim_ca1::transform(&c.string(&a.value(0), "class")?)?;
        Ok(Value::Expr(if a.truthy(c, 1)? {
            bela_integrals::transforms::contour_c(c.core, kind)
        } else {
            bela_integrals::transforms::none_sentinel(c.core, kind)
        }))
    },
);
crate::register_ops! { DOIT, INDEXED, RULE, DE_GET, TRANSFORM_DUMMY, }
