//! DMP root operations compose the common dense-root descriptors, not adapters.
use super::super::dense::roots as dense;
use super::{apply, polynomial};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Lit, Ty, opt, pos};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{Op, Value};
use bela_core::Error;

macro_rules! bound {
    ($id:ident, $name:literal, $operation:ident) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[pos("f", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let f = polynomial(&a.value(0))?;
                if f.lev != 0 {
                    return Err(
                        Error::InvalidArgument("univariate polynomial expected".into()).into(),
                    );
                }
                apply(
                    ctx,
                    &dense::$operation,
                    vec![f.representation(), Value::Domain(f.dom.clone())],
                )
            },
        );
    };
}
bound!(CAUCHY_UPPER, "cauchy_upper_bound", DUP_CAUCHY_UPPER_BOUND);
bound!(CAUCHY_LOWER, "cauchy_lower_bound", DUP_CAUCHY_LOWER_BOUND);
bound!(
    MIGNOTTE,
    "mignotte_sep_bound_squared",
    DUP_MIGNOTTE_SEP_BOUND_SQUARED
);
macro_rules! count {
    ($id:ident, $name:literal, $operation:ident) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[
                pos("f", Ty::Any),
                opt("inf", Ty::Any, Lit::None),
                opt("sup", Ty::Any, Lit::None),
            ],
            Ty::Any,
            |ctx, a| {
                let f = polynomial(&a.value(0))?;
                apply(
                    ctx,
                    &dense::$operation,
                    vec![
                        f.representation(),
                        Value::Domain(f.dom.clone()),
                        a.value(1),
                        a.value(2),
                    ],
                )
            },
        );
    };
}
count!(COUNT_REAL, "count_real_roots", DUP_COUNT_REAL_ROOTS);
count!(
    COUNT_COMPLEX,
    "count_complex_roots",
    DUP_COUNT_COMPLEX_ROOTS
);
pub static INTERVALS: Op = Op::method(
    "DMP.intervals",
    "sympy.polys.polyclasses.DMP.intervals",
    "DMP",
    &[
        pos("f", Ty::Any),
        opt("all", Ty::Any, Lit::Bool(false)),
        opt("eps", Ty::Any, Lit::None),
        opt("inf", Ty::Any, Lit::None),
        opt("sup", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false)),
        opt("sqf", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        if f.lev != 0 {
            return Err(Error::Polynomial(
                "Cannot isolate roots of a multivariate polynomial".into(),
            )
            .into());
        }
        let all = ctx.truthy(&a.value(1))?;
        let sqf = ctx.truthy(&a.value(6))?;
        let op = match (all, sqf) {
            (true, true) => &dense::DUP_ISOLATE_ALL_ROOTS_SQF,
            (true, false) => &dense::DUP_ISOLATE_ALL_ROOTS,
            (false, true) => &dense::DUP_ISOLATE_REAL_ROOTS_SQF,
            (false, false) => &dense::DUP_ISOLATE_REAL_ROOTS,
        };
        // `fast` is keyword-only in composition because basis/blackbox differ
        // between the root families; the actual binder selects its position.
        let args = crate::bind(
            op,
            vec![
                f.representation(),
                Value::Domain(f.dom.clone()),
                a.value(2),
                a.value(3),
                a.value(4),
            ],
            vec![("fast", a.value(5))],
        )?;
        op.run(ctx, &args)
    },
);
pub static REFINE: Op = Op::method(
    "DMP.refine_root",
    "sympy.polys.polyclasses.DMP.refine_root",
    "DMP",
    &[
        pos("f", Ty::Any),
        pos("s", Ty::Any),
        pos("t", Ty::Any),
        opt("eps", Ty::Any, Lit::None),
        opt("steps", Ty::Any, Lit::None),
        opt("fast", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        if f.lev != 0 {
            return Err(Error::Polynomial(
                "Cannot refine a root of a multivariate polynomial".into(),
            )
            .into());
        }
        apply(
            ctx,
            &dense::DUP_REFINE_REAL_ROOT,
            vec![
                f.representation(),
                a.value(1),
                a.value(2),
                Value::Domain(f.dom.clone()),
                a.value(3),
                a.value(4),
                Value::None,
                a.value(5),
            ],
        )
    },
);
