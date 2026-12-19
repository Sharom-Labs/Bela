//! Second-quantization expression shapes, over the engine's existing kernels.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::op::{pos, varargs};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_physics::secondquant::SqClass;
use bela_core::{Error, Expr};

fn expression(c: &Ctx<'_>, v: &Value, attr: &str) -> Result<Expr> {
    c.host.basic_expr(v)?.ok_or_else(|| {
        Error::Attribute(format!(
            "'{}' object has no attribute '{attr}'",
            c.host.type_name(v)
        ))
        .into()
    })
}
fn unary(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = a.value(0);
    if a.op.name == "evaluate_deltas" {
        return match c.host.basic_expr(&v)? {
            Some(e) => Ok(Value::Expr(c.core.sq_evaluate_deltas(&e)?)),
            None => Ok(v),
        };
    }
    Ok(Value::Expr(
        c.core.sq_apply_operators(&expression(c, &v, "expand")?)?,
    ))
}
macro_rules! unary_functions {
    ($($id:ident, $name:literal;)*) => {$ (
        pub static $id: Op = Op::function($name, concat!("sympy.physics.secondquant.", $name),
            &[pos("e", Ty::Any)], Ty::Any, unary);
    )*};
}
unary_functions! { APPLY, "apply_operators"; DELTAS, "evaluate_deltas"; }

fn apply(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let kind =
        SqClass::from_name(a.op.receiver.expect("declared receiver")).expect("declared operator");
    Ok(Value::Expr(c.core.sq_apply_operator_as(
        &expression(c, &a.value(0), "state")?,
        &c.sympify_expr(&a.value(1))?,
        kind,
    )?))
}
macro_rules! apply_methods {
    ($($id:ident, $class:literal;)*) => {$ (
        pub static $id: Op = Op::method(concat!($class, ".apply_operator"),
            concat!("sympy.physics.secondquant.", $class, ".apply_operator"), $class,
            &[pos("self", Ty::Any), pos("state", Ty::Any)], Ty::Any, apply);
    )*};
}
apply_methods! {
    AB, "AnnihilateBoson"; CB, "CreateBoson";
    AF, "AnnihilateFermion"; CF, "CreateFermion";
}
pub static CONTRACTION: Op = Op::function(
    "contraction",
    "sympy.physics.secondquant.contraction",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |c, a| {
        // Source tests operator classes; it does not sympify other operands.
        let left = c
            .host
            .basic_expr(&a.value(0))?
            .unwrap_or_else(|| c.core.zero());
        let right = c
            .host
            .basic_expr(&a.value(1))?
            .unwrap_or_else(|| c.core.zero());
        Ok(Value::Expr(c.core.sq_contraction(&left, &right)?))
    },
);
pub static PERMUTED: Op = Op::method(
    "PermutationOperator.get_permuted",
    "sympy.physics.secondquant.PermutationOperator.get_permuted",
    "PermutationOperator",
    &[pos("self", Ty::Expr), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::Expr(c.core.sq_get_permuted(
            &a.expr(c, 0)?,
            &expression(c, &a.value(1), "has")?,
        )?))
    },
);

// Native fixtures construct real Compound::SecondQuant nodes, not placeholder
// Symbols or precomputed answers. The public Python constructors stay unchanged.
pub static NEW: Op = Op::function(
    "_secondquant_new",
    "sympy_bela.physics.secondquant._secondquant_new",
    &[pos("kind", Ty::Str), varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        let Value::Str(name) = a.value(0) else {
            unreachable!()
        };
        let kind = SqClass::from_name(name.strip_prefix("secondquant.").unwrap_or(&name))
            .ok_or_else(|| Error::Type(format!("unknown secondquant class {name}")))?;
        let n = a.varargs.len();
        let valid = match kind {
            SqClass::AntiSymmetricTensor => n == 3,
            SqClass::PermutationOperator | SqClass::Commutator => n == 2,
            k if k.is_fermion_state() => n == 1 || n == 2,
            _ => n == 1,
        };
        if !valid {
            return Err(Error::Type(format!("invalid arguments for {name}")).into());
        }
        let args = a
            .varargs
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(c.core.sq_new(kind, args)?))
    },
);

fn occupations(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let args = c.host.get_attr(value, "args")?;
    match &args {
        Value::Tuple(items) => items
            .first()
            .cloned()
            .ok_or_else(|| Error::Index("tuple index out of range".into()).into()),
        Value::List(items) => items
            .first()
            .cloned()
            .ok_or_else(|| Error::Index("list index out of range".into()).into()),
        _ => c.host.sequence_item(&args, 0),
    }
}
pub static INNER_EVAL: Op = Op::method(
    "InnerProduct.eval",
    "sympy.physics.secondquant.InnerProduct.eval",
    "SQInnerProduct",
    &[
        pos("cls", Ty::Any),
        pos("bra", Ty::Any),
        pos("ket", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let left = occupations(c, &a.value(1))?;
        let right = occupations(c, &a.value(2))?;
        let left = c.host.iterator(&left)?;
        let right = c.host.iterator(&right)?;
        let left = std::iter::from_fn(|| c.host.next_item(&left).transpose());
        let right = std::iter::from_fn(|| c.host.next_item(&right).transpose());
        Ok(Value::Expr(c.core.sq_inner_product_values(
            left,
            right,
            |v| c.sympify_expr(&v),
        )?))
    },
)
.classmethod()
.borrow_objects();
