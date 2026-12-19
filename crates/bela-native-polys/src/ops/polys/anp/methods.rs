//! The public methods of `ANP`, with SymPy's signatures.

use super::super::dense::coef_in;
use super::{AnpValue, dup_arg, operand, receiver, value, zero};
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
use bela_polys::densebasic::{self as db, Dmp};
use bela_polys::domain::{Coef, Dom};

fn domain(ctx: &Ctx<'_>, v: &Value) -> Result<Dom> {
    ctx.domain(v)?
        .ok_or_else(|| Error::Type("polynomial domain expected".into()).into())
}

/// `ANP.new(rep, mod, dom)`: trusted parts, all over `dom`.
fn trusted(rep: &Value, modulus: &Value, k: Dom) -> Result<Value> {
    let (Some(rep), Some(modulus)) = (
        crate::models::transport::dense_polynomial(&rep),
        crate::models::transport::dense_polynomial(&modulus),
    ) else {
        return Err(Error::Type("dense polynomial expected".into()).into());
    };
    if rep.dom != k || modulus.dom != k || rep.lev != 0 || modulus.lev != 0 {
        return Err(Error::Runtime("Inconsistent domain".into()).into());
    }
    Ok(value(AnpValue::with_parts(
        rep.rep.leaf().clone(),
        modulus.rep.leaf().clone(),
        k,
    )))
}

fn sympy(ctx: &Ctx<'_>, c: &Coef) -> Value {
    Value::Expr(bela_polytools::bridge::to_sympy(ctx.core, c))
}

fn monomials(f: &AnpValue) -> Vec<(Value, Coef)> {
    db::dmp_to_dict(&Dmp::L(f.rep.clone()), 0)
        .into_iter()
        .map(|(monomial, c)| {
            let exponents = monomial
                .into_iter()
                .map(|e| Value::int_u64(e as u64))
                .collect();
            (Value::Tuple(exponents), c)
        })
        .collect()
}

macro_rules! op {
    ($id:ident, $name:literal, [$($param:literal),*], $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("ANP.", $name),
            concat!("sympy.polys.polyclasses.ANP.", $name),
            "ANP",
            &[$(pos($param, Ty::Any)),*],
            Ty::Any,
            $kernel,
        );
    };
}
/// A method of the receiver alone.
macro_rules! unary {
    ($id:ident, $name:literal, $receiver:literal, $body:expr) => {
        op!($id, $name, [$receiver], |ctx, a| {
            let body: fn(&Ctx<'_>, &AnpValue) -> Result<Value> = $body;
            body(ctx, &*receiver(ctx, &a.value(0))?)
        });
    };
}
/// A method of two unified elements.
macro_rules! binary {
    ($id:ident, $name:literal, $body:expr) => {
        op!($id, $name, ["f", "g"], |ctx, a| {
            let f = receiver(ctx, &a.value(0))?;
            let g = operand(ctx, &f, &a.value(1))?;
            let body: fn(&AnpValue, &AnpValue) -> Result<Value> = $body;
            body(&f, &g)
        });
    };
}
/// A method of the receiver and one coefficient of its domain.
macro_rules! ground {
    ($id:ident, $name:literal, $body:expr) => {
        op!($id, $name, ["f", "c"], |ctx, a| {
            let f = receiver(ctx, &a.value(0))?;
            let c = coef_in(ctx, &a.value(1), &f.dom)?;
            let body: fn(&AnpValue, &Coef) -> Result<AnpValue> = $body;
            Ok(value(body(&f, &c)?))
        });
    };
}
/// A constructor classmethod.
macro_rules! constructor {
    ($id:ident, $name:literal, [$($param:literal),*], $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("ANP.", $name),
            concat!("sympy.polys.polyclasses.ANP.", $name),
            "ANP",
            &[pos("cls", Ty::Any), $(pos($param, Ty::Any)),*],
            Ty::Any,
            $kernel,
        )
        .classmethod();
    };
}

/// `init_normal_ANP(rep, mod, dom)`: both lists normalized into `dom`.
pub static INIT_NORMAL_ANP: Op = Op::function(
    "init_normal_ANP",
    "sympy.polys.polyclasses.init_normal_ANP",
    &[
        pos("rep", Ty::Any),
        pos("mod", Ty::Any),
        pos("dom", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let k = domain(ctx, &a.value(2))?;
        let rep = dup_arg(ctx, &a.value(0), &k, false)?;
        let modulus = dup_arg(ctx, &a.value(1), &k, false)?;
        Ok(value(AnpValue::reduced(rep, modulus, k)?))
    },
);

constructor!(NEW, "new", ["rep", "mod", "dom"], |ctx, a| {
    trusted(&a.value(1), &a.value(2), domain(ctx, &a.value(3))?)
});
constructor!(ZERO, "zero", ["mod", "dom"], |ctx, a| {
    let k = domain(ctx, &a.value(2))?;
    Ok(value(zero(ctx, &a.value(1), k)?))
});
constructor!(ONE, "one", ["mod", "dom"], |ctx, a| {
    let k = domain(ctx, &a.value(2))?;
    let modulus = dup_arg(ctx, &a.value(1), &k, false)?;
    Ok(value(AnpValue::with_parts(vec![k.one()], modulus, k)))
});
constructor!(FROM_LIST, "from_list", ["rep", "mod", "dom"], |ctx, a| {
    let k = domain(ctx, &a.value(3))?;
    let rep = dup_arg(ctx, &a.value(1), &k, true)?;
    let modulus = dup_arg(ctx, &a.value(2), &k, false)?;
    Ok(value(AnpValue::reduced(rep, modulus, k)?))
});

unary!(TO_DMP, "to_DMP", "self", |_, f| Ok(f.dense(&f.rep)));
unary!(MOD_TO_DMP, "mod_to_DMP", "self", |_, f| Ok(
    f.modulus_dense()
));
op!(PER, "per", ["f", "rep"], |ctx, a| {
    let f = receiver(ctx, &a.value(0))?;
    trusted(&a.value(1), &f.dense(&f.modulus), f.dom.clone())
});
op!(CONVERT, "convert", ["f", "dom"], |ctx, a| {
    let f = receiver(ctx, &a.value(0))?;
    Ok(value(f.convert(&domain(ctx, &a.value(1))?)))
});
op!(UNIFY_ANP, "unify_ANP", ["f", "g"], |ctx, a| {
    let f = receiver(ctx, &a.value(0))?;
    let g = operand(ctx, &f, &a.value(1))?;
    let (f, g) = f.unify(&g)?;
    Ok(Value::Tuple(vec![
        f.dense(&f.rep),
        g.dense(&g.rep),
        f.dense(&f.modulus),
        Value::Domain(f.dom.clone()),
    ]))
});
unary!(TO_DICT, "to_dict", "f", |_, f| Ok(Value::Dict(
    monomials(f)
        .into_iter()
        .map(|(m, c)| (m, Value::element(&f.dom, c)))
        .collect()
)));
unary!(TO_SYMPY_DICT, "to_sympy_dict", "f", |ctx, f| Ok(
    Value::Dict(
        monomials(f)
            .into_iter()
            .map(|(m, c)| (m, sympy(ctx, &c)))
            .collect()
    )
));
unary!(TO_LIST, "to_list", "f", |_, f| Ok(Value::List(
    f.elements(&f.rep)
)));
unary!(MOD_TO_LIST, "mod_to_list", "f", |_, f| Ok(
    f.modulus_values()
));
unary!(TO_SYMPY_LIST, "to_sympy_list", "f", |ctx, f| Ok(
    Value::List(f.rep.iter().map(|c| sympy(ctx, c)).collect())
));
unary!(TO_TUPLE, "to_tuple", "f", |_, f| Ok(Value::Tuple(
    f.elements(&f.rep)
)));

ground!(ADD_GROUND, "add_ground", |f, c| Ok(f.add_ground(c)));
ground!(SUB_GROUND, "sub_ground", |f, c| Ok(f.sub_ground(c)));
ground!(MUL_GROUND, "mul_ground", |f, c| Ok(f.mul_ground(c)));
ground!(QUO_GROUND, "quo_ground", |f, c| f.quo_ground(c));

unary!(NEG, "neg", "f", |_, f| Ok(value(f.neg())));
binary!(ADD, "add", |f, g| Ok(value(f.add(g)?)));
binary!(SUB, "sub", |f, g| Ok(value(f.sub(g)?)));
binary!(MUL, "mul", |f, g| Ok(value(f.mul(g)?)));
op!(POW, "pow", ["f", "n"], |ctx, a| {
    let f = receiver(ctx, &a.value(0))?;
    let n = a.value(1);
    if !matches!(n, Value::Int(_) | Value::Bool(_)) {
        return Err(
            Error::Type(format!("``int`` expected, got {}", ctx.host.type_repr(&n))).into(),
        );
    }
    Ok(value(f.pow(ctx.index(&n, "n")?)?))
});
binary!(EXQUO, "exquo", |f, g| Ok(value(f.exquo(g)?)));
binary!(DIV, "div", |f, g| Ok(Value::Tuple(vec![
    value(f.exquo(g)?),
    value(f.per(vec![])),
])));
binary!(QUO, "quo", |f, g| Ok(value(f.exquo(g)?)));
binary!(REM, "rem", |f, g| Ok(value(f.rem(g)?)));
unary!(LC, "LC", "f", |_, f| Ok(Value::element(
    &f.dom,
    db::dup_lc(&f.rep, &f.dom)
)));
unary!(TC, "TC", "f", |_, f| Ok(Value::element(
    &f.dom,
    db::dup_tc(&f.rep, &f.dom)
)));
