//! Coefficient-domain conversion and ground arithmetic at the owned level.
use super::super::dense::mirror::tree::{self, Operation};
use super::super::dense::{coef_in, ground_quotient_err, perr};
use super::{apply, from_rep, polynomial, value};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::dense_polynomial::DensePolynomialValue as Dense;
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::densearith as da;
use bela_polys::densebasic::Dmp;
use bela_polys::domain::Coef;

macro_rules! ground {
    ($id:ident, $name:literal, $dup:ident, $tree:expr, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!("DMP.", $name),
            concat!("sympy.polys.polyclasses.DMP.", $name),
            "DMP",
            &[pos("f", Ty::Any), pos("c", Ty::Any)],
            Ty::Any,
            |ctx, a| {
                let f = polynomial(&a.value(0))?;
                let c = coef_in(ctx, &a.value(1), &f.dom)?;
                if f.lev == 0 {
                    let rep = apply(
                        ctx,
                        &super::super::dense::arith::$dup,
                        vec![
                            f.representation(),
                            Value::element(&f.dom, c),
                            Value::Domain(f.dom.clone()),
                        ],
                    )?;
                    return Ok(value(from_rep(ctx, rep, 0, f.dom.clone())?));
                }
                if let Some(operation) = $tree
                    && let Some(raw) = &f.raw_rep
                {
                    let scalar = Value::element(&f.dom, c.clone());
                    if let Some(result) =
                        tree::run(ctx, &f.dom, &[raw], &[&scalar], f.lev, operation)
                    {
                        return Ok(value(from_rep(ctx, result?, f.lev, f.dom.clone())?));
                    }
                }
                let kernel: fn(&Ctx<'_>, &Dense, &Coef) -> Result<Dmp> = $body;
                let rep = kernel(ctx, &f, &c)?;
                Ok(value(Dense {
                    rep,
                    lev: f.lev,
                    dom: f.dom.clone(),
                    raw_rep: None,
                    source: None,
                }))
            },
        );
    };
}
ground!(
    ADD,
    "add_ground",
    DUP_ADD_GROUND,
    Some(Operation::AddGround),
    |_, f, c| Ok(da::dmp_add_ground(&f.rep, c, f.lev, &f.dom))
);
ground!(
    SUB,
    "sub_ground",
    DUP_SUB_GROUND,
    Some(Operation::SubGround),
    |_, f, c| Ok(da::dmp_sub_ground(&f.rep, c, f.lev, &f.dom))
);
ground!(
    MUL,
    "mul_ground",
    DUP_MUL_GROUND,
    Some(Operation::MulGround),
    |_, f, c| Ok(da::dmp_mul_ground(&f.rep, c, f.lev, &f.dom))
);
ground!(
    QUO,
    "quo_ground",
    DUP_QUO_GROUND,
    None::<Operation>,
    |_, f, c| { da::dmp_quo_ground(&f.rep, c, f.lev, &f.dom).map_err(perr) }
);
ground!(
    EXQUO,
    "exquo_ground",
    DUP_EXQUO_GROUND,
    None::<Operation>,
    |ctx, f, c| {
        da::dmp_exquo_ground(&f.rep, c, f.lev, &f.dom)
            .map_err(|e| ground_quotient_err(ctx, &f.rep, c, &f.dom, e))
    }
);
pub static NEW: Op = Op::method(
    "DMP.ground_new",
    "sympy.polys.polyclasses.DMP.ground_new",
    "DMP",
    &[pos("f", Ty::Any), pos("coeff", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = polynomial(&a.value(0))?;
        let c = a.value(1);
        let mut raw = Value::List(if ctx.truthy(&c)? { vec![c] } else { vec![] });
        for _ in 0..f.lev {
            raw = Value::List(vec![raw]);
        }
        Ok(value(from_rep(ctx, raw, f.lev, f.dom.clone())?))
    },
);
