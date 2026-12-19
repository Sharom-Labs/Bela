//! Quantum method shapes over the engine's registered quantum classes.
use crate::op::{Lit, Op, Ty, opt, pos, varargs, varkw};
use crate::{Ctx, Result, Value};
use bela_core::opaque::OpaqueClass;
use bela_core::{Error, Expr, Node, Special};
#[allow(unused_imports)]
use bela_physics::prelude::*;
use bela_physics::quantum as q;
use bela_physics::quantum::QArg;
use bela_physics::quantum::QRole;

fn class(ctx: &Ctx<'_>, v: &Value) -> Result<OpaqueClass> {
    if let Value::Class(name) | Value::Str(name) = v {
        let role = if matches!(
            name.as_ref(),
            "physics.wigner.Wigner3j" | "sympy.physics.wigner.Wigner3j"
        ) {
            Some(QRole::Wigner3jFn)
        } else {
            QRole::from_name(name.rsplit('.').next().unwrap_or(name))
        };
        if let Some(role) = role {
            if let Some(class) = q::registry::builtin(role) {
                return Ok(class);
            }
        }
    }
    ctx.host
        .quantum_class(v)?
        .ok_or_else(|| Error::Type("not a quantum class".into()).into())
}

pub fn argument(ctx: &Ctx<'_>, v: &Value) -> Result<QArg> {
    let primitive = ctx.host.primitive_value(v)?;
    let v = primitive.as_ref().unwrap_or(v);
    Ok(match v {
        Value::None => QArg::None,
        Value::Expr(e) => QArg::Expr(e.clone()),
        Value::Bool(b) => QArg::Bool(*b),
        Value::Float(x) => QArg::Float(*x),
        Value::Int(i) if i.to_i64().is_some() => QArg::Int(i.to_i64().unwrap()),
        Value::Int(i) => QArg::Expr(ctx.core.integer(i.clone())),
        Value::Str(s) => QArg::Str(s.to_string()),
        Value::Class(_) => QArg::Class(class(ctx, v)?),
        Value::List(xs) | Value::Tuple(xs) => {
            QArg::List(xs.iter().map(|v| argument(ctx, v)).collect::<Result<_>>()?)
        }
        Value::Set(xs) | Value::FrozenSet(xs) => {
            QArg::Set(xs.iter().map(|v| argument(ctx, v)).collect::<Result<_>>()?)
        }
        _ => match ctx.host.quantum_class(v)? {
            Some(c) => QArg::Class(c),
            None if ctx.host.is_expression(v)?
                || crate::owner::boolean_host(ctx.host, "matrix.call.is_explicit_matrix", v) =>
            {
                QArg::Expr(ctx.sympify_expr(v)?)
            }
            None => QArg::Foreign(q::QForeign(std::sync::Arc::new(v.clone()))),
        },
    })
}

pub fn value(a: QArg) -> Result<Value> {
    Ok(match a {
        QArg::None | QArg::Object(_) => Value::None,
        QArg::Float(x) => Value::Float(x),
        QArg::Foreign(v) => {
            v.0.downcast_ref::<Value>()
                .cloned()
                .ok_or_else(|| Error::Type("foreign quantum argument has no native value".into()))?
        }
        QArg::Expr(e) => Value::Expr(e),
        QArg::Bool(b) => Value::Bool(b),
        QArg::Int(i) => Value::int(i),
        QArg::Str(s) => Value::str(&s),
        QArg::Class(c) => {
            let info = q::registry::class_info(&c)
                .ok_or_else(|| Error::Type("not a quantum class".into()))?;
            let module = q::native::class_module(info.role())
                .ok_or_else(|| Error::Type("unknown quantum class".into()))?;
            Value::Class(format!("{module}.{}", c.name()).into())
        }
        QArg::List(xs) => Value::Tuple(xs.into_iter().map(value).collect::<Result<_>>()?),
        QArg::Set(xs) => Value::Set(xs.into_iter().map(value).collect::<Result<_>>()?),
    })
}

fn label(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    let primitive = ctx.host.primitive_value(v)?;
    let v = primitive.as_ref().unwrap_or(v);
    match v {
        Value::Str(s) => Ok(ctx.core.symbol(s)),
        Value::List(xs) | Value::Tuple(xs) => Ok(ctx.core.tuple(
            &xs.iter()
                .map(|v| label(ctx, v))
                .collect::<Result<Vec<_>>>()?,
        )?),
        _ => ctx.sympify_expr(v),
    }
}

// Internal fixture constructor: this is a bela helper, not a SymPy API.
pub static NEW: Op = Op::function(
    "_quantum_new",
    "sympy_bela.physics.quantum.qexpr._quantum_new",
    &[
        pos("cls", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |ctx, a| {
        let cls = class(ctx, &a.value(0))?;
        let info = q::registry::class_info(&cls);
        if info
            .as_ref()
            .is_some_and(|i| i.is(QRole::QubitState) && !i.defines("_eval_args"))
        {
            let args = a
                .varargs
                .iter()
                .map(|v| argument(ctx, v))
                .collect::<Result<Vec<_>>>()?;
            let opts = a
                .varkw
                .iter()
                .map(|(k, v)| Ok((k.clone(), argument(ctx, v)?)))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(ctx.core.qubit_new(&cls, &args, &opts)?));
        }
        if info.as_ref().is_some_and(|i| i.is(QRole::CoupledSpinState)) {
            let args = a
                .varargs
                .iter()
                .map(|v| argument(ctx, v))
                .collect::<Result<Vec<_>>>()?;
            return Ok(Value::Expr(ctx.core.coupled_spin_state_new(&cls, &args)?));
        }
        let role = info.as_ref().map(|i| i.role());
        if matches!(role, Some(QRole::Commutator | QRole::AntiCommutator))
            && a.varargs.len() == 2
            && (!ctx.truthy(&a.varargs[0])? || !ctx.truthy(&a.varargs[1])?)
        {
            return Ok(Value::Expr(ctx.core.zero()));
        }
        let expressions = matches!(
            role,
            Some(
                QRole::InnerProduct
                    | QRole::OuterProduct
                    | QRole::Commutator
                    | QRole::AntiCommutator
                    | QRole::ComplexSpace
                    | QRole::TensorPowerHilbertSpace
                    | QRole::Wigner3j
                    | QRole::CG
                    | QRole::Wigner6j
                    | QRole::Wigner9j
                    | QRole::Wigner3jFn
                    | QRole::WignerD
                    | QRole::TensorProduct
            )
        );
        let args = a
            .varargs
            .iter()
            .map(|v| {
                if expressions {
                    ctx.sympify_expr(v)
                } else {
                    label(ctx, v)
                }
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(ctx.core.q_new(&cls, args)?))
    },
)
.bind_policy(crate::op::BindPolicy {
    diagnostic_name: None,
});

fn class_method(ctx: &Ctx<'_>, _a: &crate::Args, method: &str, owner: &str) -> Result<Value> {
    // These class-method bodies return their declaring class's constants;
    // selecting the receiver's override would recurse on super() calls.
    let role = QRole::from_name(owner).expect("declared quantum role");
    let cls = q::registry::builtin(role).expect("declared quantum class");
    let info =
        q::registry::class_info(&cls).ok_or_else(|| Error::Type("not a quantum class".into()))?;
    debug_assert_eq!(method, "default_args");
    let args = ctx.core.q_default_args(&info)?;
    Ok(Value::Tuple(
        args.into_iter()
            .map(|e| match e.node() {
                Node::Symbol(s) => Value::str(s.name()),
                Node::Special(Special::True) => Value::Bool(true),
                Node::Special(Special::False) => Value::Bool(false),
                _ => Value::Expr(e),
            })
            .collect(),
    ))
}

fn method(ctx: &Ctx<'_>, a: &crate::Args, name: &str) -> Result<Value> {
    let this = ctx.sympify_expr(&a.value(0))?;
    // UGate returns its stored immutable matrix and deliberately ignores
    // format, including non-string values, exactly as its source method.
    value(
        ctx.core
            .q_native_method(&this, name, &[], &vec![])
            .ok_or_else(|| Error::Attribute(format!("no quantum method {name}")))??,
    )
}

macro_rules! cm {
    ($id:ident,$cls:literal,$home:literal,$name:literal) => {
        pub static $id: Op = Op::method(
            concat!($cls, ".", $name),
            concat!("sympy.physics.quantum.", $home, ".", $cls, ".", $name),
            $cls,
            &[pos("cls", Ty::Any)],
            Ty::Any,
            |ctx, a| class_method(ctx, a, $name, $cls),
        )
        .bind_policy(crate::op::BindPolicy {
            diagnostic_name: None,
        })
        .classmethod()
        .borrow_objects();
    };
}
macro_rules! matrix {
    ($id:ident,$cls:literal,$home:literal) => {
        pub static $id: Op = Op::method(
            concat!($cls, ".get_target_matrix"),
            concat!(
                "sympy.physics.quantum.",
                $home,
                ".",
                $cls,
                ".get_target_matrix"
            ),
            $cls,
            &[
                pos("self", Ty::Any),
                opt("format", Ty::Any, Lit::Str("sympy")),
            ],
            Ty::Any,
            |ctx, a| method(ctx, a, "get_target_matrix"),
        )
        .bind_policy(crate::op::BindPolicy {
            diagnostic_name: None,
        });
    };
}

// Generated method declarations.
cm!(M0, "BosonOp", "boson", "default_args");
cm!(M1, "BraBase", "state", "default_args");
cm!(M2, "FermionOp", "fermion", "default_args");
cm!(M3, "IdentityOperator", "operator", "default_args");
cm!(M4, "KetBase", "state", "default_args");
cm!(M5, "Operator", "operator", "default_args");
cm!(M6, "PositionState3D", "cartesian", "default_args");
cm!(M7, "PxBra", "cartesian", "default_args");
cm!(M8, "PxKet", "cartesian", "default_args");
cm!(M9, "PxOp", "cartesian", "default_args");
cm!(M10, "SigmaOpBase", "pauli", "default_args");
cm!(M11, "TimeDepState", "state", "default_args");
matrix!(M12, "UGate", "gate");
cm!(M13, "XBra", "cartesian", "default_args");
cm!(M14, "XKet", "cartesian", "default_args");
cm!(M15, "XOp", "cartesian", "default_args");
cm!(M16, "YOp", "cartesian", "default_args");
cm!(M17, "ZOp", "cartesian", "default_args");
