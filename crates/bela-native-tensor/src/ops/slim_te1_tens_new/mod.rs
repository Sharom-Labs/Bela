//! Abstract-tensor constructor coercion/defaults and deprecation policy.
use super::slim_te1_protocol::*;
use super::slim_te1_tens_methods::dict_pairs;
use crate::context::readers::{type_error, value_error};
use crate::object::attr;
use crate::op::{pos, varargs, varkw};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::{Expr, Node};
use bela_tensor::tens as tn;
use tn::TensClass as T;

pub static NEW: Op = Op::function(
    "_slim_te1_tens_new",
    "sympy_bela._runtime._slim_te1_tens_new",
    &[
        pos("name", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    run,
)
.borrow_objects();
crate::register_ops! {NEW}
fn arg(a: &[Value], i: usize, kw: &[(String, Value)], name: &str) -> Option<Value> {
    a.get(i).cloned().or_else(|| keyword(kw, name))
}
fn given(c: &Ctx<'_>, a: &[Value], i: usize, kw: &[(String, Value)], name: &str) -> Option<Value> {
    arg(a, i, kw, name).filter(|v| !none(c, &v))
}
fn required(a: &[Value], i: usize, kw: &[(String, Value)], name: &str, cls: &str) -> Result<Value> {
    arg(a, i, kw, name).ok_or_else(|| {
        type_error(format!(
            "{cls}.__new__() missing 1 required positional argument: '{name}'"
        ))
    })
}
fn symbol(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    if let Some(s) = c.string_value(v) {
        Ok(c.core.symbol(&s))
    } else {
        sym(c, v)
    }
}
fn name_symbol(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    let e = symbol(c, v).map_err(|_| value_error("invalid name"))?;
    if !matches!(e.node(), Node::Symbol(_)) {
        return Err(value_error("invalid name"));
    }
    Ok(e)
}
fn index_type(c: &Ctx<'_>, a: &[Value], kw: &[(String, Value)]) -> Result<Expr> {
    let cx = c.core;
    let name = symbol(c, &required(a, 0, kw, "name", "TensorIndexType")?)?;
    let mut dummy = given(c, a, 1, kw, "dummy_name");
    if let Some(f) = keyword(kw, "dummy_fmt") {
        deprecation(
            c,
            &format!(
                "\n                The dummy_fmt keyword to TensorIndexType is deprecated. Use\n                dummy_name={} instead.\n                ",
                c.host.format_object(&f)?
            ),
            "1.5",
            "deprecated-tensorindextype-dummy-fmt",
        )?;
        dummy = Some(f);
    }
    let dummy = dummy.map(|v| symbol(c, &v)).transpose()?;
    let dim = given(c, a, 2, kw, "dim").map(|v| sym(c, &v)).transpose()?;
    let eps = given(c, a, 3, kw, "eps_dim")
        .map(|v| sym(c, &v))
        .transpose()?;
    let mut msym = arg(a, 4, kw, "metric_symmetry")
        .map(|v| sym(c, &v))
        .transpose()?
        .unwrap_or_else(|| cx.integer(1));
    let mut mname = arg(a, 5, kw, "metric_name")
        .map(|v| symbol(c, &v))
        .transpose()?
        .unwrap_or_else(|| cx.symbol("metric"));
    if let Some(m) = keyword(kw, "metric").filter(|m| !none(c, &m)) {
        let plain = matches!(m, Value::Bool(_))
            || c.host
                .index_integer(&m)
                .ok()
                .and_then(|i| i.to_i64())
                .is_some_and(|i| i == 0 || i == 1);
        mname = if plain {
            cx.symbol("metric")
        } else {
            symbol(c, &attr::get(c, &m, "name")?)?
        };
        msym = cx.integer(if c.host.truthy(&m)? { -1 } else { 1 });
    }
    Ok(tn::index::index_type(
        cx, &name, dummy, dim, eps, msym, mname,
    )?)
}
fn index(c: &Ctx<'_>, a: &[Value], kw: &[(String, Value)], wild: bool) -> Result<Expr> {
    let cx = c.core;
    let cls = if wild {
        "WildTensorIndex"
    } else {
        "TensorIndex"
    };
    let name = required(a, 0, kw, "name", cls)?;
    let ty = sym(c, &required(a, 1, kw, "tensor_index_type", cls)?)?;
    let n = if matches!(c.host.primitive_value(&name)?, Some(Value::Bool(true))) {
        tn::index::IndexName::Auto
    } else {
        tn::index::IndexName::Name(name_symbol(c, &name)?)
    };
    let up = arg(a, 2, kw, "is_up")
        .map(|v| c.host.truthy(&v))
        .transpose()?
        .unwrap_or(true);
    let ignore = if wild {
        Some(
            arg(a, 3, kw, "ignore_updown")
                .map(|v| c.host.truthy(&v))
                .transpose()?
                .unwrap_or(false),
        )
    } else {
        None
    };
    Ok(tn::index::tensor_index(cx, n, &ty, up, ignore)?)
}
fn symmetry(c: &Ctx<'_>, a: &[Value]) -> Result<Expr> {
    let (base, gens) = if a.len() == 1 {
        let t = list(c, &a[0])?;
        if t.len() != 2 {
            return Err(value_error(format!(
                "too many values to unpack (expected 2, got {})",
                t.len()
            )));
        }
        (t[0].clone(), t[1].clone())
    } else if a.len() == 2 {
        (a[0].clone(), a[1].clone())
    } else {
        return Err(type_error(
            "bsgs required, either two separate parameters or one tuple",
        ));
    };
    let base = c.core.tuple(&sequence(c, &base)?)?;
    let gens = c.core.tuple(&sequence(c, &gens)?)?;
    Ok(tn::symmetry::symmetry_from(c.core, &base, &gens))
}
fn head(c: &Ctx<'_>, a: &[Value], kw: &[(String, Value)], wild: bool) -> Result<Expr> {
    let cx = c.core;
    let cls = if wild { "WildTensorHead" } else { "TensorHead" };
    let name = name_symbol(c, &required(a, 0, kw, "name", cls)?)?;
    let types = if wild {
        given(c, a, 1, kw, "index_types")
            .map(|v| sequence(c, &v))
            .transpose()?
            .unwrap_or_default()
    } else {
        sequence(c, &required(a, 1, kw, "index_types", cls)?)?
    };
    let symm = given(c, a, 2, kw, "symmetry")
        .map(|v| sym(c, &v))
        .transpose()?;
    let comm = match arg(a, 3, kw, "comm") {
        Some(v) if none(c, &v) => tn::none_comm(cx),
        Some(v) => c.sympify_expr(&v)?,
        None => cx.integer(0),
    };
    if wild {
        let unordered = arg(a, 4, kw, "unordered_indices")
            .map(|v| c.host.truthy(&v))
            .transpose()?
            .unwrap_or(false);
        Ok(tn::head::wild_head(
            cx, &name, types, symm, &comm, unordered,
        )?)
    } else {
        Ok(tn::head::head(cx, &name, types, symm, &comm)?)
    }
}
fn run(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    let name = text(c, &args.value(0))?;
    let class = T::from_name(&name).ok_or_else(|| type_error(format!("no tensor class {name}")))?;
    let a = &args.varargs;
    let kw = &args.varkw;
    let cx = c.core;
    let ex = match class {
        T::TensorIndexType => index_type(c, a, kw)?,
        T::TensorIndex => index(c, a, kw, false)?,
        T::WildTensorIndex => index(c, a, kw, true)?,
        T::TensorSymmetry => symmetry(c, a)?,
        T::TensorType => {
            deprecation(
                c,
                "TensorType is deprecated. Use tensor_heads() instead.",
                "1.5",
                "deprecated-tensortype",
            )?;
            let types = sequence(c, &required(a, 0, kw, "index_types", "TensorType")?)?;
            let symm = sym(c, &required(a, 1, kw, "symmetry", "TensorType")?)?;
            tn::symmetry::tensor_type(cx, types, &symm)?
        }
        T::TensorHead => head(c, a, kw, false)?,
        T::WildTensorHead => head(c, a, kw, true)?,
        T::Tensor | T::WildTensor => {
            let h = sym(c, &required(a, 0, kw, "tensor_head", &name)?)?;
            let v = required(a, 1, kw, "indices", &name)?;
            let tuple = sym(c, &v)
                .is_ok_and(|e| matches!(e.node(), Node::Compound(bela_core::Compound::Tuple, _)));
            if !tuple
                && !instance(c, &v, "builtins", "tuple")?
                && !instance(c, &v, "builtins", "list")?
            {
                return Err(type_error(format!(
                    "indices should be an array, got {}",
                    c.host.format_object(&v)?
                )));
            }
            let idx = sequence(c, &v)?;
            if class == T::WildTensor {
                tn::wild::wild_tensor(cx, &h, idx)?
            } else {
                tn::tensor::tensor(cx, &h, idx)?
            }
        }
        T::TensMul => tn::mul::new(cx, exprs(c, a)?)?,
        T::TensAdd => tn::add::new(cx, exprs(c, a)?)?,
        T::TensorElement => {
            let e = sym(c, &required(a, 0, kw, "expr", "TensorElement")?)?;
            let d = required(a, 1, kw, "index_map", "TensorElement")?;
            tn::element::new(cx, &e, dict_pairs(c, &d)?)?
        }
        T::PartialDerivative => {
            let e = sym(c, &required(a, 0, kw, "expr", "PartialDerivative")?)?;
            tn::partial::new(cx, &e, exprs(c, &a[1..])?)?
        }
        T::WildTensExpr => tn::raw(
            cx,
            T::WildTensExpr,
            vec![sym(c, &required(a, 0, kw, "expr", &name)?)?],
        ),
    };
    Ok(Value::Expr(ex))
}
