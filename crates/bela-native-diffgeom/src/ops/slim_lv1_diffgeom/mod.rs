//! Legacy diffgeom helper kernels. Canonical class registration stays in
//! the binding codec; engine algorithms and callback/error policy are shared.
use crate::context::readers as pyvalues;
use crate::op::{Op, Ty, pos};
use crate::ops::diffgeom21_model as model;
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Expr};
use bela_diffgeom::{Dg, Role};

fn argument(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    if let Some(s) = c.string_value(v) {
        Ok(c.core.str_atom(&s))
    } else {
        c.convert(v)
    }
}
fn expressions(c: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    let it = crate::object::iter::of(c, v)?;
    let mut out = Vec::new();
    while let Some(value) = c.host.next_item(&it)? {
        out.push(argument(c, &value)?);
    }
    Ok(out)
}
fn create(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = c.string(&a.value(0), "role")?;
    let role = Role::from_name(&name)
        .ok_or_else(|| Error::InvalidArgument(format!("unknown diffgeom class {name:?}")))?;
    let args = pyvalues::list(c, &a.value(1))?;
    let want = |k: usize| -> Result<()> {
        if args.len() == k {
            Ok(())
        } else {
            Err(Error::Type(format!(
                "{role:?}() takes {k} arguments ({} given)",
                args.len()
            ))
            .into())
        }
    };
    let classes = model::classes();
    let dg = Dg::new(c.core, &classes);
    let value = match role {
        Role::Point => {
            want(2)?;
            let cs = c.convert(&args[0])?;
            let coordinates = expressions(c, &args[1])?;
            c.detached(|| dg.point(&cs, &coordinates))?
        }
        Role::TensorProduct | Role::WedgeProduct => {
            let args = args
                .iter()
                .map(|v| c.convert(v))
                .collect::<Result<Vec<_>>>()?;
            c.detached(|| dg.tensor_product(role, &args))?
        }
        _ => {
            // Convert before checking arity, as the old constructor did.
            let x = args
                .iter()
                .map(|v| argument(c, v))
                .collect::<Result<Vec<_>>>()?;
            want(match role {
                Role::Differential => 1,
                Role::BaseCovarDerivativeOp => 3,
                _ => 2,
            })?;
            c.detached(|| match role {
                Role::Manifold => dg.manifold(&x[0], &x[1]),
                Role::Patch => dg.patch(&x[0], &x[1]),
                Role::BaseScalarField | Role::BaseVectorField => dg.coord_field(role, &x[0], &x[1]),
                Role::Commutator => dg.commutator(&x[0], &x[1]),
                Role::Differential => dg.differential(&x[0]),
                Role::LieDerivative => dg.lie_derivative(&x[0], &x[1]),
                Role::CovarDerivativeOp => dg.covar_derivative_op(&x[0], &x[1]),
                _ => dg.node(role, &x),
            })?
        }
    };
    Ok(Value::Expr(value))
}
fn call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = c.convert(&a.value(0))?;
    let it = crate::object::iter::of(c, &a.value(1))?;
    let mut args = Vec::new();
    while let Some(value) = c.host.next_item(&it)? {
        args.push(
            if value.is_none() || c.host.same_object(&value, &Value::None) {
                None
            } else {
                Some(c.convert(&value)?)
            },
        );
    }
    let classes = model::classes();
    let dg = Dg::new(c.core, &classes);
    Ok(Value::Expr(c.detached(|| dg.call(&e, &args))?))
}
fn rewrite(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = c.convert(&a.value(0))?;
    let cs = c.convert(&a.value(1))?;
    let classes = model::classes();
    let dg = Dg::new(c.core, &classes);
    Ok(c.detached(|| dg.rewrite_coordinate(&e, &cs))?
        .map(Value::Expr)
        .unwrap_or(Value::None))
}
pub fn text_value(c: &Ctx<'_>, value: &Value, printer: &Value) -> Result<Value> {
    let e = c.convert(value)?;
    let classes = model::classes();
    let error = std::cell::RefCell::new(None);
    let result = Dg::new(c.core, &classes).str(&e, &|part| {
        let printed = c
            .host
            .call_object(printer, vec![Value::Expr(part.clone())])
            .and_then(|v| c.string(&v, "print result"));
        printed.map_err(|e| {
            error.replace(Some(e));
            Error::Unsupported("printing".into())
        })
    });
    if let Some(error) = error.into_inner() {
        return Err(error);
    }
    Ok(result?.map(|s| Value::str(&s)).unwrap_or(Value::None))
}
fn text(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    text_value(c, &a.value(0), &a.value(1))
}
fn exprs(v: Vec<Expr>) -> Value {
    Value::List(v.into_iter().map(Value::Expr).collect())
}
fn rn(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let dim = pyvalues::usize_of(c, &a.value(0))?;
    let data = bela_diffgeom::rn::data(c.core, dim)?;
    let systems = data
        .systems
        .into_iter()
        .map(|(n, s)| Value::Tuple(vec![Value::str(n), exprs(s)]))
        .collect();
    let relations = data
        .relations
        .into_iter()
        .map(|(a, b, s, x)| Value::Tuple(vec![Value::str(a), Value::str(b), exprs(s), exprs(x)]))
        .collect();
    let connections = data
        .connections
        .into_iter()
        .map(|(a, b, s, x)| {
            Value::Tuple(vec![
                Value::int(a as i64),
                Value::int(b as i64),
                exprs(s),
                exprs(x),
            ])
        })
        .collect();
    let fields = data
        .fields
        .into_iter()
        .map(|(name, system, kind, index)| {
            Value::Tuple(vec![
                Value::str(&name),
                Value::int(system as i64),
                Value::str(kind),
                Value::int(index as i64),
            ])
        })
        .collect();
    Ok(Value::Tuple(vec![
        Value::List(systems),
        Value::List(relations),
        Value::List(connections),
        Value::List(fields),
    ]))
}
pub static NEW: Op = Op::function(
    "_slim_lv1_dg_new",
    "sympy_bela._runtime._slim_lv1_dg_new",
    &[pos("role", Ty::Str), pos("args", Ty::Any)],
    Ty::Any,
    create,
)
.borrow_objects();
pub static CALL: Op = Op::function(
    "_slim_lv1_dg_call",
    "sympy_bela._runtime._slim_lv1_dg_call",
    &[pos("e", Ty::Any), pos("args", Ty::Any)],
    Ty::Any,
    call,
)
.borrow_objects();
pub static REWRITE: Op = Op::function(
    "_slim_lv1_dg_rewrite",
    "sympy_bela._runtime._slim_lv1_dg_rewrite",
    &[pos("sym", Ty::Any), pos("cs", Ty::Any)],
    Ty::Any,
    rewrite,
)
.borrow_objects();
pub static STR: Op = Op::function(
    "_slim_lv1_dg_str",
    "sympy_bela._runtime._slim_lv1_dg_str",
    &[pos("e", Ty::Any), pos("print", Ty::Callable)],
    Ty::Any,
    text,
);
pub static RN: Op = Op::function(
    "_slim_lv1_dg_rn",
    "sympy_bela._runtime._slim_lv1_dg_rn",
    &[pos("dim", Ty::Int)],
    Ty::Any,
    rn,
);
crate::register_ops! { NEW, CALL, REWRITE, STR, RN }
