//! Shared argument binding for the approved Scaling constructor shapes.
use crate::op::{Lit, Param, Ty, kwonly, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::{Compound, Expr, Node};
use bela_vector_core::scaling::{self, Factors};

const ABOUT: Param = kwonly("about", Ty::Basic, Lit::None);

fn about(c: &Ctx<'_>, a: &Args) -> Result<Option<Expr>> {
    if a.value(2).is_none() {
        Ok(None)
    } else {
        a.expr(c, 2).map(Some)
    }
}

pub static SCALING: Op = Op::function(
    "native.Scaling",
    "sympy_bela.ext.native.Scaling",
    &[
        pos("factor", Ty::Any),
        kwonly("frame", Ty::Basic, Lit::None),
        ABOUT,
    ],
    Ty::Basic,
    |c, a| {
        let frame = super::native_frames::optional_frame(c, a.value(1))?;
        let about = about(c, a)?;
        let value = a.value(0);
        let result = match &value {
            Value::Tuple(items) => {
                let xs = items
                    .iter()
                    .map(|x| c.sympify_expr(x))
                    .collect::<Result<Vec<_>>>()?;
                scaling::scaling(
                    c.core,
                    Factors::PerAxis(&xs),
                    frame.as_ref(),
                    about.as_ref(),
                )
            }
            Value::Expr(e) if let Node::Compound(Compound::Tuple, xs) = e.node() => {
                scaling::scaling(c.core, Factors::PerAxis(xs), frame.as_ref(), about.as_ref())
            }
            _ => {
                let k = c.sympify_expr(&value)?;
                scaling::scaling(c.core, Factors::Uniform(&k), frame.as_ref(), about.as_ref())
            }
        };
        Ok(Value::Expr(result?))
    },
);

pub static ALONG: Op = Op::method(
    "NativeScaling.along",
    "sympy_bela.ext.native.Scaling.along",
    "NativeScaling",
    &[pos("direction", Ty::Basic), pos("k", Ty::Expr), ABOUT],
    Ty::Basic,
    |c, a| {
        Ok(Value::Expr(scaling::along(
            c.core,
            &a.expr(c, 0)?,
            &a.expr(c, 1)?,
            about(c, a)?.as_ref(),
        )?))
    },
)
.staticmethod();

crate::register_ops! { SCALING, ALONG }
