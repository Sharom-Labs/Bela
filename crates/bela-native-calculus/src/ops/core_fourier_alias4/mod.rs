//! Core convenience methods reusing existing engine kernels.
use crate::{
    bind::bind,
    op::{Lit, Op, Ty, opt, pos},
};
pub static FOURIER: Op = Op::method(
    "Expr.fourier_series",
    "sympy.core.expr.Expr.fourier_series",
    "Expr",
    &[pos("self", Ty::Any), opt("limits", Ty::Any, Lit::None)],
    Ty::Any,
    |c, a| {
        let op = &super::fourier::FOURIER_SERIES;
        op.run(
            c,
            &bind::<String>(op, vec![a.value(0), a.value(1)], vec![])?,
        )
    },
)
.foreign_receiver(crate::ops::foreign_receiver::run);

pub static SYMBOL_DUMMY: Op = Op::method(
    "Symbol.as_dummy",
    "sympy.core.symbol.Symbol.as_dummy",
    "Symbol",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    |c, a| {
        let e = a.basic(c, 0)?;
        let bela_core::Node::Symbol(s) = e.node() else {
            return Err(bela_core::Error::Type("as_dummy of a non-symbol".into()).into());
        };
        use bela_core::assume::{Fact, ask};
        let given: &[_] = if ask(&e, Fact::Commutative) == Some(false) {
            &[(Fact::Commutative, false)]
        } else {
            &[]
        };
        Ok(crate::Value::Expr(c.core.dummy(
            Some(s.name()),
            given,
            None,
        )?))
    },
)
.foreign_receiver(|op, c, a| crate::ops::foreign_receiver::attribute_receiver(op, c, a, "name"));

pub static BASIC_DUMMY: Op = Op::method(
    "Basic.as_dummy",
    "sympy.core.basic.Basic.as_dummy",
    "Basic",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    |c, a| Ok(crate::Value::Expr(c.core.basic_as_dummy(&a.basic(c, 0)?)?)),
)
.foreign_receiver(crate::ops::foreign_receiver::run);

pub static SUBS_EVALF: Op = Op::method(
    "Subs.evalf",
    "sympy.core.function.Subs.evalf",
    "Subs",
    &[
        pos("self", Ty::Any),
        opt("prec", Ty::Any, Lit::Int(15)),
        crate::op::varkw("options"),
    ],
    Ty::Any,
    |c, a| {
        let receiver = a.value(0);
        let value = if c.host.overrides(&receiver, "doit") {
            c.host
                .call_method_preserving(&receiver, "doit", vec![], vec![])?
        } else {
            let e = c.basic(&receiver)?;
            if !matches!(
                e.node(),
                bela_core::Node::Compound(bela_core::Compound::Subs, _)
            ) {
                // Another receiver by name (C): Python resolves `evalf` on
                // its own class, which does not doit first.
                let op = crate::ops::n12_calls::evalf();
                let args = vec![receiver.clone(), a.value(1)];
                return op.run(c, &bind(op, args, a.varkw.clone())?);
            }
            crate::Value::Expr(c.core.subs_doit_deep(&e, true)?)
        };
        if c.host.basic_expr(&value)?.is_none() || c.host.overrides(&value, "evalf") {
            return c.host.call_method_preserving(
                &value,
                "evalf",
                vec![a.value(1)],
                a.varkw.clone(),
            );
        }
        let op = crate::ops::n12_calls::evalf();
        let args = vec![value, a.value(1)];
        op.run(c, &bind(op, args, a.varkw.clone())?)
    },
)
.foreign_receiver(crate::ops::foreign_receiver::run)
.borrow_objects();

pub static FUNCTION_FDIFF: Op = Op::method(
    "Function.fdiff",
    "sympy.core.function.Function.fdiff",
    "Function",
    &[
        pos("self", Ty::Basic),
        opt("argindex", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    |c, a| {
        use crate::ops::guess_more4::binary;
        use crate::ops::n12_calls::Arith;
        let e = a.basic(c, 0)?;
        let given = a.value(1);
        let exponential = matches!(e.node(),bela_core::Node::Pow([b,_]) if matches!(b.node(),bela_core::Node::Special(bela_core::Special::E)));
        let count = if exponential { 1 } else { e.args().len() };
        if !c.host.compare("<=", &crate::Value::int(1), &given)?
            || !c
                .host
                .compare("<=", &given, &crate::Value::int(count as i64))?
        {
            return Err(bela_core::Error::InvalidArgument(format!(
                "{}{} for Function {e}",
                bela_core::ARGUMENT_INDEX_ERROR,
                c.host.to_str(&given)?
            ))
            .into());
        }
        let shifted = binary(c, Arith::Sub, &given, &crate::Value::int(1))?;
        let ix = match c.host.index_integer(&shifted) {
            Ok(n) => n
                .to_i64()
                .and_then(|v| usize::try_from(v).ok())
                .unwrap_or(usize::MAX),
            Err(_) if !c.host.has_class_member(&shifted, "__index__")? => {
                return Err(bela_core::Error::Type(format!(
                    "tuple indices must be integers or slices, not {}",
                    c.host.type_name(&shifted)
                ))
                .into());
            }
            Err(e) => return Err(e),
        };
        Ok(crate::Value::Expr(c.core.default_fdiff(&e, ix)?))
    },
).foreign_receiver(crate::ops::foreign_receiver::run);

pub static DISAMBIGUATE: Op = Op::function(
    "disambiguate",
    "sympy.core.symbol.disambiguate",
    &[crate::op::varargs("iter", Ty::Any)],
    Ty::Any,
    |c, a| {
        let expressions = a
            .varargs
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<crate::Result<Vec<_>>>()?;
        Ok(crate::Value::Expr(c.core.disambiguate(&expressions)?))
    },
);
