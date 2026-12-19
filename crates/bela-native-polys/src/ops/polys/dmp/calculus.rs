//! Strict public integer policy and owned dense calculus/transform results.
use super::super::dense::{arith, basic, tools};
use super::{apply, from_rep, polynomial, unify, value};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Lit, Ty, opt, pos, varargs};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

pub fn integer(ctx: &Ctx<'_>, v: &Value) -> Result<i64> {
    match v {
        Value::Int(_) | Value::Bool(_) => ctx.index(v, "integer"),
        Value::Foreign(_) if ctx.host.instance_of(v, &Value::Class("int".into()))? => {
            ctx.host.index_integer(v)?.to_i64().ok_or_else(|| {
                Error::Overflow("Python int too large to convert to C long".into()).into()
            })
        }
        _ => Err(Error::Type(format!("``int`` expected, got {}", ctx.host.type_repr(v))).into()),
    }
}
fn wrapped(ctx: &Ctx<'_>, f: &super::Dense, op: &'static Op, args: Vec<Value>) -> Result<Value> {
    Ok(value(from_rep(
        ctx,
        apply(ctx, op, args)?,
        f.lev,
        f.dom.clone(),
    )?))
}
pub static DEGREE: Op = Op::method(
    "DMP.degree",
    "sympy.polys.polyclasses.DMP.degree",
    "DMP",
    &[pos("f", Ty::Any), opt("j", Ty::Any, Lit::Int(0))],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        let j = integer(ctx, &a.value(1))?;
        apply(
            ctx,
            &basic::DMP_DEGREE_IN,
            vec![
                f.representation(),
                Value::int(j),
                Value::int_u64(f.lev as u64),
            ],
        )
    },
);
pub static NTH: Op = Op::method(
    "DMP.nth",
    "sympy.polys.polyclasses.DMP.nth",
    "DMP",
    &[pos("f", Ty::Any), varargs("N", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        for n in &a.varargs {
            if integer(ctx, n).is_err() {
                return Err(Error::Type("a sequence of integers expected".into()).into());
            }
        }
        apply(
            ctx,
            &basic::DMP_GROUND_NTH,
            vec![
                f.representation(),
                Value::Tuple(a.varargs.clone()),
                Value::int_u64(f.lev as u64),
                Value::Domain(f.dom.clone()),
            ],
        )
    },
);
macro_rules! calculus {
    ($id:ident, $name:literal, $operation:ident) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[
                pos("f", Ty::Any),
                opt("m", Ty::Any, Lit::Int(1)),
                opt("j", Ty::Any, Lit::Int(0)),
            ],
            Ty::Any,
            |ctx, a| {
                let f = polynomial(&a.value(0))?;
                let m = integer(ctx, &a.value(1))?.max(0);
                let j = integer(ctx, &a.value(2))?;
                wrapped(
                    ctx,
                    &f,
                    &tools::$operation,
                    vec![
                        f.representation(),
                        Value::int(m),
                        Value::int(j),
                        Value::int_u64(f.lev as u64),
                        Value::Domain(f.dom.clone()),
                    ],
                )
            },
        );
    };
}
calculus!(DIFF, "diff", DMP_DIFF_IN);
calculus!(INTEGRATE, "integrate", DMP_INTEGRATE_IN);
pub static EVAL: Op = Op::method(
    "DMP.eval",
    "sympy.polys.polyclasses.DMP.eval",
    "DMP",
    &[
        pos("f", Ty::Any),
        pos("a", Ty::Any),
        opt("j", Ty::Any, Lit::Int(0)),
    ],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        let j = integer(ctx, &a.value(2))?;
        if j < 0 || j as usize > f.lev {
            return Err(Error::InvalidArgument(format!("invalid variable index {j}")).into());
        }
        // The object API converts the point before dense evaluation; the
        // standalone dense helper deliberately keeps its raw coefficient.
        let point = super::super::dense::coef_in(ctx, &a.value(1), &f.dom)?;
        let point = Value::element(&f.dom, point);
        if f.lev == 0 {
            return apply(
                ctx,
                &tools::DUP_EVAL,
                vec![f.representation(), point, Value::Domain(f.dom.clone())],
            );
        }
        let rep = apply(
            ctx,
            &tools::DMP_EVAL_IN,
            vec![
                f.representation(),
                point,
                Value::int(j),
                Value::int_u64(f.lev as u64),
                Value::Domain(f.dom.clone()),
            ],
        )?;
        Ok(value(from_rep(ctx, rep, f.lev - 1, f.dom.clone())?))
    },
);
pub static POW: Op = Op::method(
    "DMP.pow",
    "sympy.polys.polyclasses.DMP.pow",
    "DMP",
    &[pos("f", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        let n = integer(ctx, &a.value(1))?;
        if n < 0 {
            return Err(Error::InvalidArgument(
                "Cannot raise polynomial to a negative power".into(),
            )
            .into());
        }
        let mut args = vec![f.representation(), Value::int(n)];
        let op = if f.lev == 0 {
            &arith::DUP_POW
        } else {
            args.push(Value::int_u64(f.lev as u64));
            &arith::DMP_POW
        };
        args.push(Value::Domain(f.dom.clone()));
        wrapped(ctx, &f, op, args)
    },
);
macro_rules! ground {
    ($id:ident, $name:literal, $param:literal, $operation:ident, $univariate:literal) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[pos("f", Ty::Any), pos($param, Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let f = polynomial(&a.value(0))?;
                if $univariate && f.lev != 0 {
                    return Err(
                        Error::InvalidArgument("univariate polynomial expected".into()).into(),
                    );
                }
                let mut args = vec![f.representation(), a.value(1)];
                if !$univariate {
                    args.push(Value::int_u64(f.lev as u64));
                }
                args.push(Value::Domain(f.dom.clone()));
                wrapped(ctx, &f, &tools::$operation, args)
            },
        );
    };
}
ground!(SHIFT, "shift", "a", DUP_SHIFT, true);
ground!(SHIFT_LIST, "shift_list", "a", DMP_SHIFT, false);
ground!(TRUNC, "trunc", "p", DMP_GROUND_TRUNC, false);
ground!(REVERT, "revert", "n", DUP_REVERT, true);
pub static PERMUTE: Op = Op::method(
    "DMP.permute",
    "sympy.polys.polyclasses.DMP.permute",
    "DMP",
    &[pos("f", Ty::Any), pos("P", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        wrapped(
            ctx,
            &f,
            &basic::DMP_PERMUTE,
            vec![
                f.representation(),
                a.value(1),
                Value::int_u64(f.lev as u64),
                Value::Domain(f.dom.clone()),
            ],
        )
    },
);
pub static SLICE: Op = Op::method(
    "DMP.slice",
    "sympy.polys.polyclasses.DMP.slice",
    "DMP",
    &[
        pos("f", Ty::Any),
        pos("m", Ty::Any),
        pos("n", Ty::Any),
        opt("j", Ty::Any, Lit::Int(0)),
    ],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        wrapped(
            ctx,
            &f,
            &basic::DMP_SLICE_IN,
            vec![
                f.representation(),
                a.value(1),
                a.value(2),
                a.value(3),
                Value::int_u64(f.lev as u64),
                Value::Domain(f.dom.clone()),
            ],
        )
    },
);
pub static TRANSFORM: Op = Op::method(
    "DMP.transform",
    "sympy.polys.polyclasses.DMP.transform",
    "DMP",
    &[pos("f", Ty::Any), pos("p", Ty::Any), pos("q", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let first = polynomial(&a.value(0))?;
        if first.lev != 0 {
            return Err(Error::InvalidArgument("univariate polynomial expected".into()).into());
        }
        let (p, q) = unify(ctx, &a.value(1), &a.value(2))?;
        let (f, p) = unify(ctx, &a.value(0), &value(p))?;
        let (f, q) = unify(ctx, &value(f), &value(q))?;
        let p = super::convert(&p, &f.dom);
        wrapped(
            ctx,
            &f,
            &tools::DUP_TRANSFORM,
            vec![
                f.representation(),
                p.representation(),
                q.representation(),
                Value::Domain(f.dom.clone()),
            ],
        )
    },
);
