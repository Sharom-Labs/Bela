//! Indexed boundary policy. Indexed mathematics stays in the frozen kernel;
//! layout/view metadata and host-sensitive coercion live in the shared table.
use super::slim_te1_protocol::*;
use crate::context::readers::{type_error, value_error};
use crate::object::{attr, base, slot};
use crate::op::{Lit, opt, pos};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use bela_core::{
    Error, Expr, Node,
    assume::Fact,
    indexed::{self as ix, index_methods as im},
};

pub static NEW: Op = Op::function(
    "_slim_te1_indexed_new",
    "sympy_bela._runtime._slim_te1_indexed_new",
    &[
        pos("name", Ty::Any),
        pos("label", Ty::Any),
        pos("rest", Ty::Any),
        opt("assumptions", Ty::Any, Lit::None),
    ],
    Ty::Any,
    new,
)
.borrow_objects();
pub static LAYOUT: Op = Op::function(
    "_slim_te1_indexed_layout",
    "sympy_bela._runtime._slim_te1_indexed_layout",
    &[pos("obj", Ty::Any), opt("value", Ty::Any, Lit::None)],
    Ty::Any,
    layout,
)
.borrow_objects();
macro_rules! queries{($($id:ident,$key:literal,$kernel:expr;)*)=>{$(
    pub static $id:Op=Op::function(concat!("_slim_te1_indexed_",$key),concat!("sympy_bela._runtime._slim_te1_indexed_",$key),&[pos("obj",Ty::Any)],Ty::Any,$kernel).borrow_objects();
)*};}
queries! {
    SHAPE,"shape",|c,a|{let n=c.convert(&a.value(0))?;if ix::kind(&n)==Some(ix::Kind::Indexed)&&ix::kind(&n.args()[0])!=Some(ix::Kind::Base){return attr::get(c,&Value::Expr(n.args()[0].clone()),"shape");}Ok(optional(ix::shape(&n)?))};
    BOUNDS,"bounds",|c,a|{Ok(ix::bounds(&c.convert(&a.value(0))?).map(|(a,b)|Value::Tuple(vec![optional(a),optional(b)])).unwrap_or(Value::None))};
    FACTS,"facts",|c,a|{Ok(Value::Dict(ix::facts(&c.convert(&a.value(0))?).into_iter().map(|(f,v)|(Value::str(f.name()),Value::Bool(v))).collect()))};
}
pub static RANK: Op = Op::function(
    "_slim_te1_indexed_check_rank",
    "sympy_bela._runtime._slim_te1_indexed_check_rank",
    &[pos("obj", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |c, a| {
        ix::check_rank(
            &c.convert(&a.value(0))?,
            usize_value(c, &a.value(1), "negative rank")?,
        )?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static CONTRACTION: Op = Op::function(
    "get_contraction_structure",
    "sympy_bela._runtime.get_contraction_structure",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| contraction(c, a.value(0), None),
)
.borrow_objects();
pub static ORDERED_CONTRACTION: Op = Op::function(
    "_slim_te1_contraction_structure",
    "sympy_bela._runtime._slim_te1_contraction_structure",
    &[pos("expr", Ty::Any), pos("order", Ty::Any)],
    Ty::Any,
    |c, a| contraction(c, a.value(0), Some(a.value(1))),
)
.borrow_objects();
crate::register_ops! {NEW,LAYOUT,SHAPE,BOUNDS,FACTS,RANK,CONTRACTION,ORDERED_CONTRACTION}
fn sequence_value(c: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(matches!(v, Value::Tuple(_) | Value::List(_))
        || instance(c, v, "builtins", "tuple")?
        || instance(c, v, "builtins", "list")?
        || c.host
            .basic_expr(v)?
            .is_some_and(|e| matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _))))
}
fn tuple_value(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    let v = if sequence_value(c, v)? {
        list(c, v)?
    } else {
        vec![v.clone()]
    };
    Ok(c.core.tuple(
        &v.iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?,
    )?)
}
fn assumptions(c: &Ctx<'_>, v: &Value) -> Result<Vec<(Fact, bool)>> {
    if none(c, &v) {
        return Ok(vec![]);
    }
    let mut given = vec![];
    let mut custom = None;
    for (k, v) in super::slim_te1_tens_methods::mapping_items(c, v, false)? {
        let k = text(c, &k)?;
        let Some(f) = Fact::from_name(&k) else {
            if !none(c, &v) {
                let _ = c.host.truthy(&v)?;
                if custom.is_none() {
                    custom = Some(k);
                }
            }
            continue;
        };
        if f == Fact::Commutative
            && (none(c, &v)
                || !(c.host.eq(&v, &Value::Bool(true))? || c.host.eq(&v, &Value::Bool(false))?))
        {
            return Err(value_error("Symbol commutativity must be True or False."));
        }
        if !none(c, &v) {
            given.push((f, c.host.truthy(&v)?));
        }
    }
    if let Some(k) = custom {
        return Err(value_error(format!("unknown assumption {k:?}")));
    }
    Ok(given)
}
fn new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = text(c, &a.value(0))?;
    let label = a.value(1);
    let rest = list(c, &a.value(2))?;
    let k = match name.as_str() {
        "Idx" => ix::Kind::Idx,
        "IndexedBase" => ix::Kind::Base,
        _ => ix::Kind::Indexed,
    };
    let given = assumptions(c, &a.value(3))?;
    let label_expr = if let Some(text) = c.string_value(&label) {
        c.core.symbol_with(
            &text,
            if k == ix::Kind::Idx {
                &[(Fact::Integer, true)]
            } else {
                &given
            },
        )?
    } else {
        if k == ix::Kind::Base
            && (instance(c, &label, "sympy.matrices.matrixbase", "MatrixBase")?
                || instance(c, &label, "sympy.tensor.array", "NDimArray")?)
        {
            return Ok(label);
        }
        if k == ix::Kind::Base
            && attr::has(c, &label, "__getitem__")?
            && !attr::has(c, &label, "is_Symbol")?
        {
            return c.sympify(&label);
        }
        if k == ix::Kind::Indexed {
            if rest.is_empty() {
                return Err(Error::TensorIndex("Indexed needs at least one index.".into()).into());
            }
            let isbase = owned_array(&label)
                || c.host.basic_expr(&label)?.is_some_and(|e| {
                    ix::kind(&e) == Some(ix::Kind::Base) || matches!(e.node(), Node::Symbol(_))
                });
            if !isbase && !attr::has(c, &label, "__getitem__")? {
                return Err(type_error(
                    "\nThe base can only be replaced with a string, Symbol, IndexedBase or an\nobject with a method for getting items (i.e. an object with a\n`__getitem__` method).",
                ));
            }
            if !isbase
                && instance(c, &label, "collections.abc", "Iterable")?
                && rest
                    .iter()
                    .all(|v| c.sympify_expr(v).is_ok_and(|e| e.is_number()))
            {
                let indices = rest
                    .iter()
                    .map(|v| c.sympify_expr(v).map(Value::Expr))
                    .collect::<Result<Vec<_>>>()?;
                return slot::get_item(
                    c,
                    &label,
                    &if indices.len() == 1 {
                        indices[0].clone()
                    } else {
                        Value::List(indices)
                    },
                );
            }
        }
        if none(c, &label) && k == ix::Kind::Base {
            return c.host.sympify_with(
                c.core,
                &label,
                &crate::SympifyOptions {
                    strict: true,
                    ..Default::default()
                },
            );
        }
        c.sympify_expr(&label)?
    };
    if k == ix::Kind::Idx && matches!(label_expr.node(), Node::Number(_)) {
        return Ok(Value::Expr(ix::construct(
            c.core,
            k,
            vec![label_expr],
            given,
        )?));
    }
    let mut args = vec![label_expr];
    for r in rest {
        if k == ix::Kind::Idx && sequence_value(c, &r)? {
            for b in list(c, &r)? {
                if none(c, &b) {
                    attr::get(c, &b, "is_integer")?;
                }
            }
        }
        if none(c, &r) && k == ix::Kind::Indexed {
            args.push(ix::null(c.core));
        } else if !none(c, &r) {
            args.push(
                if k == ix::Kind::Base || (k != ix::Kind::Indexed && sequence_value(c, &r)?) {
                    tuple_value(c, &r)?
                } else {
                    c.sympify_expr(&r)?
                },
            );
        }
    }
    Ok(Value::Expr(ix::construct(c.core, k, args, given)?))
}
type LayoutState = (bela_core::WeakExpr, Value);
static LAYOUTS: LazyLock<Mutex<HashMap<usize, LayoutState>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
fn layout(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = c.convert(&a.value(0))?;
    let value = a.value(1);
    let setting = !none(c, &value);
    let mut map = LAYOUTS.lock().unwrap_or_else(|p| p.into_inner());
    let mut removed = vec![];
    if setting {
        if map.len() >= 64 && map.len().is_power_of_two() {
            let dead = map
                .iter()
                .filter(|(_, (w, _))| !w.is_alive())
                .map(|(id, _)| *id)
                .collect::<Vec<_>>();
            removed.extend(dead.into_iter().filter_map(|id| map.remove(&id)));
        }
        removed.extend(map.insert(e.id(), (e.downgrade(), value)));
    }
    let result = map
        .get(&e.id())
        .filter(|(w, _)| w.is_alive())
        .map(|(_, v)| v.clone());
    drop(map);
    drop(removed);
    Ok(result.unwrap_or_else(|| Value::Tuple(vec![Value::int(0), Value::None])))
}
fn structure(s: im::Structure) -> Value {
    Value::Dict(
        s.into_iter()
            .map(|(k, v)| {
                let k = match k {
                    im::Key::None => Value::None,
                    im::Key::Indices(v) => Value::Tuple(v.into_iter().map(Value::Expr).collect()),
                    im::Key::Expr(e) => Value::Expr(e),
                };
                let v = match v {
                    im::Value::Single(e) => Value::Expr(e),
                    im::Value::Terms(v) => Value::Set(v.into_iter().map(Value::Expr).collect()),
                    im::Value::Nested(v) => Value::List(v.into_iter().map(structure).collect()),
                };
                (k, v)
            })
            .collect(),
    )
}
fn contraction(c: &Ctx<'_>, expr: Value, order: Option<Value>) -> Result<Value> {
    attr::get(c, &expr, "is_Atom")?;
    let e = c.sympify_expr(&expr)?;
    Ok(structure(if let Some(order) = order {
        im::contraction_with_order(&e, &mut |v| {
            base::construct(c, &order, vec![expressions(v)], vec![])
                .and_then(|v| sequence(c, &v))
                .map_err(crate::NativeError::into_core)
        })?
    } else {
        im::get_contraction_structure(&e)?
    }))
}
