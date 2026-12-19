//! Small operations previously deferred solely for sub-microsecond transport cost.
use crate::{
    Args, Ctx, Op, Result, Value,
    op::{Lit, Ty, opt, pos},
};
#[allow(unused_imports)]
use bela_assumptions::prelude::*;
use bela_core::{
    Error, Special,
    assume::{self, Fact},
    predicate::Pred,
};

fn interval_kind(c: &Ctx<'_>, cls: &Value) -> Result<Option<bool>> {
    Ok(
        if c.host.subclass_of(cls, &Value::Class("Integer".into()))? {
            Some(true)
        } else if c.host.subclass_of(cls, &Value::Class("Rational".into()))? {
            Some(false)
        } else {
            None
        },
    )
}
macro_rules! interval {
    ($id:ident, $owner:literal, $special:ident) => {
        pub static $id: Op = Op::method(
            concat!($owner, ".approximation_interval"),
            concat!("sympy.core.numbers.", $owner, ".approximation_interval"),
            $owner,
            &[pos("self", Ty::Any), pos("number_cls", Ty::Any)],
            Ty::Any,
            |c, a| {
                let Some(integer) = interval_kind(c, &a.value(1))? else {
                    return Ok(Value::None);
                };
                Ok(c.core
                    .approximation_interval(&c.core.special(Special::$special), integer)
                    .map_or(Value::None, |(x, y)| {
                        Value::Tuple(vec![Value::Expr(x), Value::Expr(y)])
                    }))
            },
        );
    };
}
interval!(PI, "Pi", Pi);
interval!(EXP1, "Exp1", E);
interval!(GOLDEN, "GoldenRatio", GoldenRatio);
interval!(EULER, "EulerGamma", EulerGamma);
interval!(CATALAN, "Catalan", Catalan);
interval!(TRIBONACCI, "TribonacciConstant", TribonacciConstant);

macro_rules! constant {
    ($id:ident, $name:literal, $value:expr) => {
        pub static $id: Op = Op::method(
            concat!("CommonHandler.", $name),
            concat!("sympy.assumptions.handlers.common.CommonHandler.", $name),
            "CommonHandler",
            &[pos("expr", Ty::Any), pos("assumptions", Ty::Any)],
            Ty::Any,
            |_, _| Ok($value),
        )
        .staticmethod()
        .borrow_objects();
    };
}
constant!(ALWAYS_TRUE, "AlwaysTrue", Value::Bool(true));
constant!(ALWAYS_FALSE, "AlwaysFalse", Value::Bool(false));
constant!(ALWAYS_NONE, "AlwaysNone", Value::None);

fn query(c: &Ctx<'_>, a: &Args, p: Pred, fact: Fact) -> Result<Value> {
    let object = a.value(0);
    let assumptions = a.value(1);
    if assumptions.is_none() || c.host.same_object(&assumptions, &Value::None) {
        return match &object {
            Value::Expr(e) => Ok(assume::ask(e, fact).map_or(Value::None, Value::Bool)),
            Value::Foreign(_) => c.host.borrow_attr(&object, a.op.name),
            _ => Err(Error::Attribute(format!(
                "'{}' object has no attribute '{}'",
                c.host.type_name(&object),
                a.op.name
            ))
            .into()),
        };
    }
    let expr = c.sympify_expr(&object)?;
    let prop = c.core.applied(&c.core.predicate(p), &[expr]);
    Ok(c.core
        .ask(
            &prop,
            &c.sympify_expr(&assumptions)?,
            &[],
            &crate::assumptions_context::global(c)?,
        )?
        .map_or(Value::None, Value::Bool))
}
macro_rules! query {
    ($id:ident, $name:literal, $pred:ident, $fact:ident) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.assumptions.wrapper.", $name),
            &[pos("obj", Ty::Any), opt("assumptions", Ty::Any, Lit::None)],
            Ty::Any,
            |c, a| query(c, a, Pred::$pred, Fact::$fact),
        )
        .borrow_objects();
    };
}
query!(INFINITE, "is_infinite", Infinite, Infinite);
query!(EXT_REAL, "is_extended_real", ExtendedReal, ExtendedReal);
query!(
    EXT_NONNEG,
    "is_extended_nonnegative",
    ExtendedNonNegative,
    ExtendedNonnegative
);

fn identity(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(a.value(0))
}
macro_rules! identity {
    ($id:ident, $name:literal, $home:literal, $owner:literal) => {
        pub static $id: Op = Op::method(
            $name,
            $home,
            $owner,
            &[pos("self", Ty::Any)],
            Ty::Any,
            identity,
        )
        .borrow_objects();
    };
}
identity!(
    MATRIX_CANONICAL,
    "MatrixExpr.canonicalize",
    "sympy.matrices.expressions.matexpr.MatrixExpr.canonicalize",
    "MatrixExpr"
);
identity!(
    IMMUTABLE,
    "ImmutableRepMatrix.as_immutable",
    "sympy.matrices.immutable.ImmutableRepMatrix.as_immutable",
    "ImmutableRepMatrix"
);
identity!(
    IMMUTABLE_COPY,
    "ImmutableRepMatrix.copy",
    "sympy.matrices.immutable.ImmutableRepMatrix.copy",
    "ImmutableRepMatrix"
);
pub static MATRIX_COEFF: Op = Op::method(
    "MatrixExpr.as_coeff_Mul",
    "sympy.matrices.expressions.matexpr.MatrixExpr.as_coeff_Mul",
    "MatrixExpr",
    &[
        pos("self", Ty::Any),
        opt("rational", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| Ok(Value::Tuple(vec![Value::Expr(c.core.one()), a.value(0)])),
)
.borrow_objects();
pub static DIAG_BLOCKS: Op = Op::method(
    "BlockDiagMatrix.get_diag_blocks",
    "sympy.matrices.expressions.blockmatrix.BlockDiagMatrix.get_diag_blocks",
    "BlockDiagMatrix",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| c.host.borrow_attr(&a.value(0), "args"),
)
.borrow_objects();

fn make_args(c: &Ctx<'_>, a: &Args, lattice: bool) -> Result<Value> {
    let (cls, expr) = (a.value(0), a.value(1));
    if c.host.instance_of(&expr, &cls)? {
        if lattice && matches!(expr, Value::Expr(_)) {
            let e = c.basic(&expr)?;
            return Ok(Value::FrozenSet(
                e.args().iter().cloned().map(Value::Expr).collect(),
            ));
        }
        return c
            .host
            .borrow_attr(&expr, if lattice { "_argset" } else { "args" });
    }
    let expr = c.sympify(&expr)?;
    Ok(if lattice {
        Value::FrozenSet(vec![expr])
    } else {
        Value::Tuple(vec![expr])
    })
}
pub static ASSOC_ARGS: Op = Op::method(
    "AssocOp.make_args",
    "sympy.core.operations.AssocOp.make_args",
    "AssocOp",
    &[pos("cls", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| make_args(c, a, false),
)
.classmethod()
.borrow_objects();
pub static LATTICE_ARGS: Op = Op::method(
    "LatticeOp.make_args",
    "sympy.core.operations.LatticeOp.make_args",
    "LatticeOp",
    &[pos("cls", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    |c, a| make_args(c, a, true),
)
.classmethod()
.borrow_objects();
