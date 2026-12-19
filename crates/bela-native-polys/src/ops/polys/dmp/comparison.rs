//! Equality/ordering slots and actual-user comparison protocols.
use super::{UNIFY, operators::invoke};
use crate::op::{Lit, Ty, opt, pos, posonly};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

pub static STRICT_EQ: Op = Op::method(
    "DMP._strict_eq",
    "sympy.polys.polyclasses.DMP_Python._strict_eq",
    "DMP",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = ctx
            .host
            .dense_polynomial_snapshot(&a.value(0))?
            .ok_or_else(|| Error::Type("dense polynomial expected".into()))?;
        let Some(g) = ctx.host.dense_polynomial_snapshot(&a.value(1))? else {
            return Ok(Value::Bool(false));
        };
        Ok(Value::Bool(
            f.lev == g.lev && f.dom == g.dom && f.rep == g.rep,
        ))
    },
)
.borrow_objects();

fn unpack(ctx: &Ctx<'_>, values: Value) -> Result<(Value, Value)> {
    let iterator = ctx.host.iterator(&values)?;
    let Some(first) = ctx.host.next_object(&iterator)? else {
        return Err(Error::InvalidArgument(
            "not enough values to unpack (expected 2, got 0)".into(),
        )
        .into());
    };
    let Some(second) = ctx.host.next_object(&iterator)? else {
        return Err(Error::InvalidArgument(
            "not enough values to unpack (expected 2, got 1)".into(),
        )
        .into());
    };
    if ctx.host.next_object(&iterator)?.is_some() {
        return Err(Error::InvalidArgument("too many values to unpack (expected 2)".into()).into());
    }
    Ok((first, second))
}

macro_rules! ordering {
    ($id:ident, $name:literal, $symbol:literal) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[pos("f", Ty::Any), pos("g", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let result = invoke(ctx, &a.value(0), &UNIFY, vec![a.value(1)], vec![])?;
                let (f, g) = unpack(ctx, result)?;
                let f = invoke(ctx, &f, &super::TO_LIST, vec![], vec![])?;
                let g = invoke(ctx, &g, &super::TO_LIST, vec![], vec![])?;
                ctx.host.rich_compare($symbol, &f, &g)
            },
        )
        .borrow_objects();
    };
}
ordering!(LT_SLOT, "__lt__", "<");
ordering!(LE_SLOT, "__le__", "<=");
ordering!(GT_SLOT, "__gt__", ">");
ordering!(GE_SLOT, "__ge__", ">=");

pub static EQ_SLOT: Op = Op::method(
    "DMP.__eq__",
    "sympy.polys.polyclasses.DMP.__eq__",
    "DMP",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let (f, g) = (a.value(0), a.value(1));
        if ctx.host.same_object(&f, &g) {
            return Ok(Value::Bool(true));
        }
        if ctx.host.dense_polynomial_snapshot(&g)?.is_none() {
            return Ok(Value::NotImplemented);
        }
        let (f, g) = match invoke(ctx, &f, &UNIFY, vec![g], vec![])
            .and_then(|values| unpack(ctx, values))
        {
            Err(error) if ctx.host.is_unification_error(&error) => return Ok(Value::Bool(false)),
            result => result?,
        };
        // Strict comparison is outside the catch, unlike unpacking.

        invoke(ctx, &f, &STRICT_EQ, vec![g], vec![])
    },
)
.borrow_objects();

pub static NE_SLOT: Op = Op::method(
    "DMP.__ne__",
    "sympy.polys.polyclasses.DMP.__ne__",
    "DMP",
    &[posonly("self", Ty::Any), posonly("value", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let result = invoke(ctx, &a.value(0), &EQ_SLOT, vec![a.value(1)], vec![])?;
        if ctx.host.same_object(&result, &Value::NotImplemented) {
            return Ok(Value::NotImplemented);
        }
        Ok(Value::Bool(!ctx.truthy(&result)?))
    },
)
.borrow_objects()
.object_slot();

pub static EQ: Op = Op::method(
    "DMP.eq",
    "sympy.polys.polyclasses.DMP.eq",
    "DMP",
    &[
        pos("f", Ty::Any),
        pos("g", Ty::Any),
        opt("strict", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let (f, g) = (a.value(0), a.value(1));
        if ctx.truthy(&a.value(2))? {
            return invoke(ctx, &f, &STRICT_EQ, vec![g], vec![]);
        }
        // Runtime comparison owns both sides' NotImplemented reflection. Its
        // default DMP slot above is common policy, not Python mathematics.
        if let Some(result) = ctx.host.runtime_equal(&f, &g)? {
            return Ok(result);
        }
        if ctx.host.dense_polynomial_snapshot(&g)?.is_some() {
            invoke(ctx, &f, &EQ_SLOT, vec![g], vec![])
        } else {
            Ok(Value::Bool(false))
        }
    },
)
.borrow_objects();

pub static NE: Op = Op::method(
    "DMP.ne",
    "sympy.polys.polyclasses.DMP.ne",
    "DMP",
    &[
        pos("f", Ty::Any),
        pos("g", Ty::Any),
        opt("strict", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let result = invoke(
            ctx,
            &a.value(0),
            &EQ,
            vec![a.value(1)],
            vec![("strict".into(), a.value(2))],
        )?;
        Ok(Value::Bool(!ctx.truthy(&result)?))
    },
)
.borrow_objects();
