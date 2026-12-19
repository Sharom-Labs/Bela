//! Hyperexpand orchestration and primitive record codecs, shared with C.
//! The existing asymptotic/hyperexpand kernel is called, never modified.
use super::slim_ca1_support::*;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::{Error, Expr};
use bela_simplify::hyperexpand::Formula;
use bela_simplify::hyperexpand::GFn;
use bela_simplify::hyperexpand::HyperFn;
use bela_simplify::hyperexpand::Mat;
use bela_simplify::hyperexpand::MeijerShift;
use bela_simplify::hyperexpand::MeijerUnShift;
use bela_simplify::hyperexpand::Op as HxOp;
use bela_simplify::prelude::HyperexpandContext as _;
use bela_simplify::prelude::HyperexpandExpandContext as _;
use bela_simplify::prelude::HyperexpandLerchphiContext as _;
use bela_simplify::prelude::HyperexpandLookupContext as _;
use bela_simplify::prelude::HyperexpandMeijerContext as _;
use bela_simplify::prelude::HyperexpandOpsContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

fn hf(c: &Ctx<'_>, a: &Args, offset: usize) -> Result<HyperFn> {
    Ok(c.core
        .hx_fn(exprs(c, &a.value(offset))?, exprs(c, &a.value(offset + 1))?))
}
fn gf(c: &Ctx<'_>, a: &Args, offset: usize) -> Result<GFn> {
    Ok(c.core.hx_gfn(
        exprs(c, &a.value(offset))?,
        exprs(c, &a.value(offset + 1))?,
        exprs(c, &a.value(offset + 2))?,
        exprs(c, &a.value(offset + 3))?,
    ))
}
fn x(c: &Ctx<'_>) -> Result<Expr> {
    Ok(c.core.hx_coll()?.1)
}
fn mat(m: &Mat) -> Value {
    Value::List(m.iter().map(|r| values(r.clone())).collect())
}
fn bcm(b: Vec<Expr>, cc: Vec<Expr>, m: Mat) -> Value {
    Value::Tuple(vec![values(b), values(cc), mat(&m)])
}
fn op_out(op: HxOp) -> Value {
    let mut cs = op.coeffs;
    cs.reverse();
    Value::Tuple(vec![
        Value::str(op.kind),
        values(cs),
        op.label.map_or(Value::None, |s| Value::str(&s)),
    ])
}
fn ops_out(ops: Vec<HxOp>) -> Value {
    Value::List(ops.into_iter().map(op_out).collect())
}
fn gout(g: GFn) -> Value {
    Value::Tuple(vec![values(g.an), values(g.ap), values(g.bm), values(g.bq)])
}
fn shift_a(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(op_out(
        c.core.hx_shift_a(&require(c, &a.value(0))?, &x(c)?)?,
    ))
}
fn shift_b(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(op_out(
        c.core.hx_shift_b(&require(c, &a.value(0))?, &x(c)?)?,
    ))
}
fn unshift(c: &Ctx<'_>, a: &Args, first: bool) -> Result<Value> {
    let i = unsigned(c, &a.value(2), "i")?;
    let (ap, bq, z, x) = (
        exprs(c, &a.value(0))?,
        exprs(c, &a.value(1))?,
        require(c, &a.value(3))?,
        x(c)?,
    );
    let op = c.detached(|| {
        if first {
            c.core.hx_unshift_a(&ap, &bq, i, &z, &x)
        } else {
            c.core.hx_unshift_b(&ap, &bq, i, &z, &x)
        }
    })?;
    Ok(op_out(op))
}
fn meijer_shift(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let k = match c.string(&a.value(0), "kind")?.as_str() {
        "A" => MeijerShift::A,
        "B" => MeijerShift::B,
        "C" => MeijerShift::C,
        _ => MeijerShift::D,
    };
    Ok(op_out(c.core.hx_meijer_shift(
        k,
        &require(c, &a.value(1))?,
        &x(c)?,
    )?))
}
fn meijer_unshift(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let i = unsigned(c, &a.value(5), "i")?;
    let k = match c.string(&a.value(0), "kind")?.as_str() {
        "A" => MeijerUnShift::A,
        "B" => MeijerUnShift::B,
        "C" => MeijerUnShift::C,
        _ => MeijerUnShift::D,
    };
    let g = GFn {
        an: exprs(c, &a.value(1))?,
        ap: exprs(c, &a.value(2))?,
        bm: exprs(c, &a.value(3))?,
        bq: exprs(c, &a.value(4))?,
    };
    let (z, x) = (require(c, &a.value(6))?, x(c)?);
    Ok(op_out(
        c.detached(|| c.core.hx_meijer_unshift(k, &g, i, &z, &x))?,
    ))
}
fn reduce_order(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, ops) = c.core.hx_reduce_order(&hf(c, a, 0)?, &x(c)?)?;
    Ok(Value::Tuple(vec![values(f.ap), values(f.bq), ops_out(ops)]))
}
fn reduce_meijer(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (g, ops) = c.core.hx_reduce_order_meijer(&gf(c, a, 0)?, &x(c)?)?;
    Ok(Value::Tuple(vec![gout(g), ops_out(ops)]))
}
fn basis(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, z, closed) = (
        hf(c, a, 0)?,
        require(c, &a.value(2))?,
        require(c, &a.value(3))?,
    );
    let (b, cc, m) = c.detached(|| c.core.hx_basis(&f, &z, &closed))?;
    Ok(bcm(b, cc, m))
}
fn instantiations(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = Formula {
        func: hf(c, a, 0)?,
        symbols: exprs(c, &a.value(2))?,
        bcm: None,
    };
    let func = hf(c, a, 3)?;
    if func.ap.len() != f.func.ap.len() || func.bq.len() != f.func.bq.len() {
        return Err(Error::Type("Cannot instantiate other number of parameters".into()).into());
    }
    let result = c.core.hx_instantiations(&f, &func)?;
    Ok(Value::List(
        result
            .into_iter()
            .map(|xs| {
                Value::List(
                    xs.into_iter()
                        .map(|(k, v)| Value::Tuple(vec![Value::Expr(k), Value::Expr(v)]))
                        .collect(),
                )
            })
            .collect(),
    ))
}
fn collection(c: &Ctx<'_>, _: &Args) -> Result<Value> {
    let (coll, _) = c.detached(|| c.core.hx_coll())?;
    let mut out = vec![];
    for f in &coll.formulas {
        let Some((b, cc, m)) = &f.bcm else {
            continue;
        };
        out.push(Value::Tuple(vec![
            values(f.func.ap.clone()),
            values(f.func.bq.clone()),
            Value::Expr(coll.z.clone()),
            values(f.symbols.clone()),
            values(b.clone()),
            values(cc.clone()),
            mat(m),
        ]));
    }
    Ok(Value::List(out))
}
fn lookup(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let func = hf(c, a, 0)?;
    c.detached(|| -> Result<Value> {
        let (coll, _) = c.core.hx_coll()?;
        Ok(c.core
            .hx_lookup(&coll, &func)?
            .map_or(Value::None, |(f, b, cc, m)| {
                Value::Tuple(vec![
                    values(f.ap),
                    values(f.bq),
                    Value::Expr(coll.z.clone()),
                    bcm(b, cc, m),
                ])
            }))
    })
}
fn meijer_collection(c: &Ctx<'_>, _: &Args) -> Result<Value> {
    let coll = c.detached(|| c.core.hx_meijer_coll())?;
    Ok(Value::List(
        coll.formulas
            .iter()
            .enumerate()
            .map(|(i, f)| {
                Value::Tuple(vec![
                    gout(f.func.clone()),
                    Value::Expr(f.z.clone()),
                    values(f.symbols.clone()),
                    bcm(f.b.clone(), f.c.clone(), f.m.clone()),
                    f.matcher.map_or(Value::None, |_| Value::int_u64(i as u64)),
                ])
            })
            .collect(),
    ))
}
fn meijer_instantiate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let index = unsigned(c, &a.value(0), "index")?;
    let func = gf(c, a, 1)?;
    c.detached(|| -> Result<Value> {
        let coll = c.core.hx_meijer_coll()?;
        let Some(f) = coll.formulas.get(index) else {
            return Ok(Value::None);
        };
        Ok(c.core
            .hx_meijer_instantiate(&coll, f, &func)?
            .map_or(Value::None, |f| {
                Value::Tuple(vec![gout(f.func), bcm(f.b, f.c, f.m)])
            }))
    })
}
fn build_formula(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = hf(c, a, 0)?;
    let f = c.detached(|| c.core.hx_build_formula(&f))?;
    Ok(Value::Tuple(vec![Value::Expr(f.z), bcm(f.b, f.c, f.m)]))
}
fn lerchphi(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = hf(c, a, 0)?;
    Ok(c.detached(|| c.core.hx_try_lerchphi(&f))?
        .map_or(Value::None, |(b, cc, m, z)| {
            Value::Tuple(vec![Value::Expr(z), bcm(b, cc, m)])
        }))
}
fn derivative(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let row = exprs(c, &a.value(0))?;
    let iterator = c.host.iterator(&a.value(1))?;
    let mut m = vec![];
    while let Some(r) = c.host.next_item(&iterator)? {
        m.push(exprs(c, &r)?);
    }
    let z = require(c, &a.value(2))?;
    Ok(values(c.detached(|| c.core.hx_deriv(&row, &m, &z))?))
}
macro_rules! hx {
    ($id:ident,$name:literal,[$($arg:literal),*],$run:expr) => {
        pub static $id: Op = Op::function(concat!("slim_ca1_hx_",$name),concat!("sympy_bela._runtime.slim_ca1_hx_",$name),&[$(pos($arg,Ty::Any)),*],Ty::Any,$run);
    };
}
hx!(X, "_x", [], |c, _| Ok(Value::Expr(x(c)?)));
hx!(MOD1, "_mod1", ["e"], |c, a| {
    let e = require(c, &a.value(0))?;
    Ok(Value::Expr(e.context().hx_mod1(&e)))
});
hx!(GAMMA, "hf_gamma", ["ap", "bq"], |c, a| Ok(Value::int_u64(
    c.core.hx_gamma(&hf(c, a, 0)?) as u64
)));
hx!(SUITABLE, "hf_suitable", ["ap", "bq"], |c, a| Ok(
    Value::Bool(c.core.hx_suitable(&hf(c, a, 0)?))
));
hx!(SHIFT_A, "shift_a", ["ai"], shift_a);
hx!(SHIFT_B, "shift_b", ["bi"], shift_b);
hx!(UNSHIFT_A, "unshift_a", ["ap", "bq", "i", "z"], |c, a| {
    unshift(c, a, true)
});
hx!(UNSHIFT_B, "unshift_b", ["ap", "bq", "i", "z"], |c, a| {
    unshift(c, a, false)
});
hx!(MEIJER_SHIFT, "meijer_shift", ["kind", "bi"], meijer_shift);
hx!(
    MEIJER_UNSHIFT,
    "meijer_unshift",
    ["kind", "an", "ap", "bm", "bq", "i", "z"],
    meijer_unshift
);
hx!(REDUCE_OP, "reduce_order_op", ["ai", "bj"], |c, a| Ok(c
    .core
    .hx_reduce_op(&require(c, &a.value(0))?, &require(c, &a.value(1))?, &x(c)?)?
    .map_or(Value::None, op_out)));
hx!(MINUS, "meijer_minus", ["b", "a"], |c, a| Ok(c
    .core
    .hx_meijer_minus(&require(c, &a.value(0))?, &require(c, &a.value(1))?, &x(c)?)?
    .map_or(Value::None, op_out)));
hx!(PLUS, "meijer_plus", ["a", "b"], |c, a| Ok(c
    .core
    .hx_meijer_plus(&require(c, &a.value(0))?, &require(c, &a.value(1))?, &x(c)?)?
    .map_or(Value::None, op_out)));
hx!(REDUCE, "reduce_order", ["ap", "bq"], reduce_order);
hx!(
    REDUCE_MEIJER,
    "reduce_order_meijer",
    ["an", "ap", "bm", "bq"],
    reduce_meijer
);
hx!(BASIS, "formula_basis", ["ap", "bq", "z", "closed"], basis);
hx!(
    INSTANTIATIONS,
    "find_instantiations",
    ["fap", "fbq", "symbols", "ap", "bq"],
    instantiations
);
hx!(COLLECTION, "formula_collection", [], collection);
hx!(LOOKUP, "lookup_origin", ["ap", "bq"], lookup);
hx!(
    MEIJER_COLLECTION,
    "meijer_collection",
    [],
    meijer_collection
);
hx!(
    MEIJER_INSTANTIATE,
    "meijer_instantiate",
    ["index", "an", "ap", "bm", "bq"],
    meijer_instantiate
);
hx!(
    BUILD,
    "build_hypergeometric_formula",
    ["ap", "bq"],
    build_formula
);
hx!(LERCHPHI, "try_lerchphi", ["ap", "bq"], lerchphi);
hx!(SIMP, "make_simp", ["z", "e"], |c, a| {
    let (z, e) = (require(c, &a.value(0))?, require(c, &a.value(1))?);
    Ok(Value::Expr(c.detached(|| e.context().hx_simp(&e, &z))?))
});
hx!(DERIVATIVE, "derivative_step", ["row", "m", "z"], derivative);
hx!(CLOSED, "closed_form", ["c", "b"], |c, a| Ok(Value::Expr(
    c.core
        .hx_closed_form(&exprs(c, &a.value(0))?, &exprs(c, &a.value(1))?)
)));
crate::register_ops! { X,MOD1,GAMMA,SUITABLE,SHIFT_A,SHIFT_B,UNSHIFT_A,UNSHIFT_B,MEIJER_SHIFT,MEIJER_UNSHIFT,REDUCE_OP,MINUS,PLUS,REDUCE,REDUCE_MEIJER,BASIS,INSTANTIATIONS,COLLECTION,LOOKUP,MEIJER_COLLECTION,MEIJER_INSTANTIATE,BUILD,LERCHPHI,SIMP,DERIVATIVE,CLOSED, }
