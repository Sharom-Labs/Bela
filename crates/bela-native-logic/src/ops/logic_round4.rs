//! Boolean class evaluators and normal-form methods.
use crate::{
    Value,
    bind::Args,
    context::Ctx,
    error::Result,
    op::{Lit, Op, Ty, opt, pos, varargs},
};
use bela_core::{Compound, Error, Node};
#[allow(unused_imports)]
use bela_logic::prelude::*;
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;
fn normal(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(c, 0)?;
    let flag = a.truthy(c, 1)?;
    Ok(Value::Expr(if a.op.name.ends_with("to_anf") {
        c.core.to_anf(&e, flag)?
    } else {
        c.core.to_nnf_opt(&e, flag)?
    }))
}
fn ite_eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let values = &a.varargs;
    if values.len() != 3 {
        return Err(Error::InvalidArgument(if values.len() > 3 {
            "too many values to unpack (expected 3)".into()
        } else {
            format!(
                "not enough values to unpack (expected 3, got {})",
                values.len()
            )
        })
        .into());
    }
    let mut cond = values[0].clone();
    if let Value::Expr(e) = &cond {
        if let Node::Compound(k, xs) = e.node() {
            if matches!(k, Compound::Equality | Compound::Unequality) {
                let mut replacement = None;
                for (i, x) in xs.iter().enumerate() {
                    if matches!(x.node(), Node::Special(bela_core::Special::True)) {
                        replacement = Some(xs[1 - i].clone());
                        break;
                    }
                    if matches!(x.node(), Node::Special(bela_core::Special::False)) {
                        replacement = Some(c.core.not(&xs[1 - i])?);
                        break;
                    }
                }
                if let Some(x) = replacement {
                    cond = Value::Expr(if *k == Compound::Unequality {
                        c.core.not(&x)?
                    } else {
                        x
                    })
                }
            }
        }
    }
    let is_true = |v: &Value| matches!(v,Value::Expr(e) if matches!(e.node(),Node::Special(bela_core::Special::True)));
    let is_false = |v: &Value| matches!(v,Value::Expr(e) if matches!(e.node(),Node::Special(bela_core::Special::False)));
    if is_true(&cond) {
        return Ok(values[1].clone());
    }
    if is_false(&cond) {
        return Ok(values[2].clone());
    }
    if c.host.eq(&values[1], &values[2])? {
        return Ok(values[1].clone());
    }
    if is_true(&values[1]) && is_false(&values[2]) {
        return Ok(cond);
    }
    if is_false(&values[1]) && is_true(&values[2]) {
        return Ok(Value::Expr(c.core.not(&c.sympify_expr(&cond)?)?));
    }
    let args = [cond, values[1].clone(), values[2].clone()]
        .iter()
        .map(|v| c.core.as_boolean(&c.sympify_expr(v)?).map_err(Into::into))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(c.core.logic_new("ITE", args, false)?))
}
fn eval(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = a.op.receiver.expect("logic class");
    if name == "ITE" {
        return ite_eval(c, a);
    }
    if name == "Not" {
        let v = a.value(1);
        if match &(v) {
            Value::Payload(__n16_payload_0)
                if bela_native_poly_values::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
            {
                let _ = bela_native_poly_values::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                true
            }
            _ => false,
        } {
            return Ok(Value::None);
        }
        if !matches!(
            v,
            Value::Expr(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_)
        ) {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'is_Not'",
                c.host.type_name(&v)
            ))
            .into());
        }
    }
    let args = if name == "Not" {
        vec![a.expr(c, 1)?]
    } else {
        a.varargs
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?
    };
    if name == "Implies" && args.len() != 2 {
        return Err(Error::InvalidArgument(format!(
            "{} operand(s) used for an Implies (pairs are required): {}",
            args.len(),
            c.host.to_str(&Value::Tuple(a.varargs.clone()))?
        ))
        .into());
    }
    let out = if name == "Exclusive" {
        let mut pairs = vec![];
        for i in 0..args.len() {
            for j in i + 1..args.len() {
                pairs.push(
                    c.core.not(
                        &c.core
                            .and_or(true, vec![args[i].clone(), args[j].clone()])?,
                    )?,
                )
            }
        }
        c.core.and_or(true, pairs)?
    } else {
        c.core.logic_new(name, args.clone(), true)?
    };
    let unchanged_not = matches!(out.node(),Node::Compound(Compound::Not,xs) if name=="Not" && &xs[..]==args.as_slice());
    let undecided_implication = name == "Implies"
        && args
            .iter()
            .all(|e| matches!(e.node(),Node::Compound(k,_) if k.is_relational()))
        && matches!(out.node(), Node::Compound(Compound::Implies, _));
    Ok(if unchanged_not || undecided_implication {
        Value::None
    } else {
        Value::Expr(out)
    })
}

pub static M0: Op = Op::function(
    "simplify_univariate",
    "sympy.logic.boolalg.simplify_univariate",
    &[pos("expr", Ty::Expr)],
    Ty::Expr,
    univariate,
);

pub static M2: Op = Op::method(
    "Equivalent.to_nnf",
    "sympy.logic.boolalg.Equivalent.to_nnf",
    "Equivalent",
    &[
        pos("self", Ty::Basic),
        opt("simplify", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Expr,
    normal,
);

pub static M4: Op = Op::method(
    "ITE.eval",
    "sympy.logic.boolalg.ITE.eval",
    "ITE",
    &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    eval,
)
.classmethod();

pub static M5: Op = Op::method(
    "ITE.to_nnf",
    "sympy.logic.boolalg.ITE.to_nnf",
    "ITE",
    &[
        pos("self", Ty::Basic),
        opt("simplify", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Expr,
    normal,
);

pub static M6: Op = Op::method(
    "Implies.eval",
    "sympy.logic.boolalg.Implies.eval",
    "Implies",
    &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    eval,
)
.classmethod();

pub static M7: Op = Op::method(
    "Implies.to_nnf",
    "sympy.logic.boolalg.Implies.to_nnf",
    "Implies",
    &[
        pos("self", Ty::Basic),
        opt("simplify", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Expr,
    normal,
);

pub static M9: Op = Op::method(
    "Nand.eval",
    "sympy.logic.boolalg.Nand.eval",
    "Nand",
    &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    eval,
)
.classmethod();

pub static M10: Op = Op::method(
    "Nor.eval",
    "sympy.logic.boolalg.Nor.eval",
    "Nor",
    &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    eval,
)
.classmethod();

pub static M11: Op = Op::method(
    "Not.eval",
    "sympy.logic.boolalg.Not.eval",
    "Not",
    &[pos("cls", Ty::Any), pos("arg", Ty::Any)],
    Ty::Any,
    eval,
)
.classmethod();

pub static M12: Op = Op::method(
    "Not.to_nnf",
    "sympy.logic.boolalg.Not.to_nnf",
    "Not",
    &[
        pos("self", Ty::Basic),
        opt("simplify", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Expr,
    normal,
);

pub static M15: Op = Op::method(
    "Xor.to_nnf",
    "sympy.logic.boolalg.Xor.to_nnf",
    "Xor",
    &[
        pos("self", Ty::Basic),
        opt("simplify", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Expr,
    normal,
);

pub static M16: Op = Op::method(
    "Exclusive.eval",
    "sympy.logic.boolalg.Exclusive.eval",
    "Exclusive",
    &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    eval,
)
.classmethod();

pub static M17: Op = Op::method(
    "Xnor.eval",
    "sympy.logic.boolalg.Xnor.eval",
    "Xnor",
    &[pos("cls", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    eval,
)
.classmethod();

fn univariate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(c.core.simplify_univariate(&a.expr(c, 0)?)?))
}

pub static M18: Op = Op::method(
    "BooleanFunction.binary_check_and_simplify",
    "sympy.logic.boolalg.BooleanFunction.binary_check_and_simplify",
    "BooleanFunction",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::List(
            a.varargs
                .iter()
                .map(|v| {
                    let op = &crate::ops::logic_inference::AS_BOOLEAN;
                    op.run(
                        c,
                        &crate::bind::bind::<String>(op, vec![v.clone()], vec![])?,
                    )
                })
                .collect::<Result<Vec<_>>>()?,
        ))
    },
)
.classmethod();
pub static M19: Op = Op::method(
    "Boolean.to_nnf",
    "sympy.logic.boolalg.Boolean.to_nnf",
    "Boolean",
    &[
        pos("self", Ty::Basic),
        opt("simplify", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |_, a| Ok(a.value(0)),
)
.identity_on_basic();

pub static M22: Op = Op::method(
    "BooleanTrue.as_set",
    "sympy.logic.boolalg.BooleanTrue.as_set",
    "BooleanTrue",
    &[pos("self", Ty::Basic)],
    Ty::Expr,
    |c, _| Ok(Value::Expr(c.core.as_set(&c.core.boolean(true))?)),
);
pub static M23: Op = Op::method(
    "BooleanFalse.as_set",
    "sympy.logic.boolalg.BooleanFalse.as_set",
    "BooleanFalse",
    &[pos("self", Ty::Basic)],
    Ty::Expr,
    |c, _| Ok(Value::Expr(c.core.as_set(&c.core.boolean(false))?)),
);
