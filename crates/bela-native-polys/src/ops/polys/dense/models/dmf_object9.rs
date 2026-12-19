//! Shared-table operations of `sympy.polys.polyclasses` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::{ClassSpec, Layout, Property, Shape};
use crate::object::{attr, base, class, instance, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
const MODULE: &str = "sympy.polys.polyclasses";
fn get(c: &Ctx<'_>, v: &Value, name: &str) -> Result<Value> {
    // Existing immutable mathematical DMP values supply their level/domain;
    // mutable DMF state and every runtime input always use attribute dispatch.
    if let Some(p) = crate::models::transport::dense_polynomial(&(v)) {
        match name {
            "lev" => return Ok(Value::int(p.lev as i64)),
            "dom" => return Ok(Value::Domain(p.dom.clone())),
            _ => (),
        }
    }
    attr::get(c, v, name)
}
fn is_none(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}
fn items(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    crate::object::iter::items(c, v)
}
fn helper(c: &Ctx<'_>, name: &'static str, args: Vec<Value>) -> Result<Value> {
    let op = crate::OPS
        .iter()
        .copied()
        .find(|op| op.name == name)
        .expect("shared polynomial helper");
    base::call_helper(c, MODULE, name, args, |c, args| {
        c.host.call_operation(c, op, args)
    })
}
fn assign(c: &Ctx<'_>, f: &Value, n: &Value, d: &Value, l: &Value, k: &Value) -> Result<()> {
    for (key, v) in [("num", n), ("den", d), ("lev", l), ("dom", k)] {
        attr::set(c, f, key, v.clone())?;
    }
    Ok(())
}
fn allocate(c: &Ctx<'_>, cls: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        return base::call_on_class(
            c,
            base::Base::Named("builtins", "object"),
            "__new__",
            vec![cls.clone()],
            vec![],
        );
    }
    let Value::ClassIdentity(identity) = cls else {
        return Err(Error::Type("a class is required".into()).into());
    };
    Ok(Value::Shared(
        instance::new(&CLASS, identity.clone()).object(),
    ))
}
fn is_kind(c: &Ctx<'_>, v: &Value, name: &'static str) -> Result<bool> {
    if c.host.exports_containers() {
        let cls = base::global_value(c, "builtins", name, Value::None)?;
        return c.host.instance_of(v, &cls);
    }
    Ok(match name {
        "int" => matches!(v, Value::Int(_) | Value::Bool(_)),
        "list" => matches!(v, Value::List(_)) || crate::object::list::of(v).is_some(),
        "dict" => matches!(v, Value::Dict(_)) || crate::object::dict::of(v).is_some(),
        _ => false,
    })
}
fn sub_one(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    binary(c, "-", v, &Value::int(1))
}
fn dmp(c: &Ctx<'_>, rep: Value, dom: Value, lev: Value) -> Result<Value> {
    base::call_global(c, MODULE, "DMP", vec![rep, dom, lev], vec![], |c, args| {
        // The existing mathematical constructor validates a dense polynomial.
        let level = c.index(&args[2], "lev")?;
        let dom = c
            .domain(&args[1])?
            .ok_or_else(|| Error::Type("polynomial domain expected".into()))?;
        Ok(super::dmp::value(super::dmp::from_rep(
            c,
            args[0].clone(),
            level as usize,
            dom,
        )?))
    })
}
fn parse(c: &Ctx<'_>, rep: Value, dom: Value, mut lev: Value) -> Result<Value> {
    let mut num;
    let mut den;
    if c.host.is_tuple(&rep)? {
        let v = items(c, &rep)?;
        if v.len() != 2 {
            return Err(Error::InvalidArgument(
                if v.len() > 2 {
                    "too many values to unpack (expected 2)"
                } else {
                    "not enough values to unpack (expected 2, got 1)"
                }
                .into(),
            )
            .into());
        }
        num = v[0].clone();
        den = v[1].clone();
        if !is_none(c, &lev) {
            if is_kind(c, &num, "dict")? {
                num = helper(c, "dmp_from_dict", vec![num, lev.clone(), dom.clone()])?;
            }
            if is_kind(c, &den, "dict")? {
                den = helper(c, "dmp_from_dict", vec![den, lev.clone(), dom.clone()])?;
            }
        } else {
            let r = helper(c, "dmp_validate", vec![num])?;
            let v = items(c, &r)?;
            num = v[0].clone();
            let nl = v[1].clone();
            let r = helper(c, "dmp_validate", vec![den])?;
            let v = items(c, &r)?;
            den = v[0].clone();
            if !c.host.eq(&nl, &v[1])? {
                return Err(Error::InvalidArgument("inconsistent number of levels".into()).into());
            }
            lev = nl;
        }
        if c.host
            .truthy(&helper(c, "dmp_zero_p", vec![den.clone(), lev.clone()])?)?
        {
            return Err(Error::ZeroDivision("fraction denominator".into()).into());
        }
        if c.host
            .truthy(&helper(c, "dmp_zero_p", vec![num.clone(), lev.clone()])?)?
        {
            den = helper(c, "dmp_one", vec![lev.clone(), dom.clone()])?;
        } else if c.host.truthy(&helper(
            c,
            "dmp_negative_p",
            vec![den.clone(), lev.clone(), dom.clone()],
        )?)? {
            num = helper(c, "dmp_neg", vec![num, lev.clone(), dom.clone()])?;
            den = helper(c, "dmp_neg", vec![den, lev.clone(), dom.clone()])?;
        }
    } else {
        num = rep;
        if !is_none(c, &lev) {
            if is_kind(c, &num, "dict")? {
                num = helper(c, "dmp_from_dict", vec![num, lev.clone(), dom.clone()])?;
            } else if !is_kind(c, &num, "list")? {
                let n = domain_convert(c, &dom, num)?;
                num = helper(c, "dmp_ground", vec![n, lev.clone()])?;
            }
        } else {
            let r = helper(c, "dmp_validate", vec![num])?;
            let v = items(c, &r)?;
            num = v[0].clone();
            lev = v[1].clone();
        }
        den = helper(c, "dmp_one", vec![lev.clone(), dom])?;
    }
    Ok(Value::Tuple(vec![num, den, lev]))
}
fn domain_convert(c: &Ctx<'_>, dom: &Value, num: Value) -> Result<Value> {
    // The existing shared Domain.convert kernel, with runtime method lookup.
    if c.host.exports_containers() {
        return attr::call(c, dom, "convert", vec![num]);
    }
    let op = crate::OPS
        .iter()
        .copied()
        .find(|o| o.name == "Domain.convert")
        .expect("Domain.convert");
    let a = crate::bind(
        op,
        vec![dom.clone(), num],
        std::iter::empty::<(&str, Value)>(),
    )?;
    op.run(c, &a)
}
fn per(
    c: &Ctx<'_>,
    f: &Value,
    mut num: Value,
    mut den: Value,
    cancel: Value,
    kill: Value,
    mut lev: Value,
    dom: Value,
) -> Result<Value> {
    if c.host.truthy(&kill)? {
        if !c.host.truthy(&lev)? {
            if let Some(result) = c.host.binary_operator("/", &num, &den)? {
                return Ok(result);
            }
            return crate::context::numeric_routing::quotient(c, &num, &den);
        }
        lev = sub_one(c, &lev)?;
    }
    if c.host.truthy(&cancel)? {
        let r = helper(c, "dmp_cancel", vec![num, den, lev.clone(), dom.clone()])?;
        let v = items(c, &r)?;
        num = v[0].clone();
        den = v[1].clone();
    }
    let cls = get(c, f, "__class__")?;
    attr::call(c, &cls, "new", vec![Value::Tuple(vec![num, den]), dom, lev])
}

/// `add(f, g)`
pub static DMF_ADD: Op = Op::method(
    "DMF.add",
    "sympy.polys.polyclasses.DMF.add",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_add,
)
.borrow_objects();

fn dmf_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    arithmetic(c, &a.value(0), &a.value(1), "add")
}

/// `add_ground(f, c)`
pub static DMF_ADD_GROUND: Op = Op::method(
    "DMF.add_ground",
    "sympy.polys.polyclasses.DMF.add_ground",
    "DMF",
    &[pos("f", Ty::Any), pos("c", Ty::Any)],
    Ty::Any,
    dmf_add_ground,
)
.borrow_objects();

fn dmf_add_ground(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let g = attr::call(c, &f, "ground_new", vec![a.value(1)])?;
    binary(c, "+", &f, &g)
}

/// `cancel(f)`
pub static DMF_CANCEL: Op = Op::method(
    "DMF.cancel",
    "sympy.polys.polyclasses.DMF.cancel",
    "DMF",
    &[pos("f", Ty::Any)],
    Ty::Any,
    dmf_cancel,
)
.borrow_objects();

fn dmf_cancel(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    attr::call(c, &f, "per", vec![get(c, &f, "num")?, get(c, &f, "den")?])
}

/// `denom(f)`
pub static DMF_DENOM: Op = Op::method(
    "DMF.denom",
    "sympy.polys.polyclasses.DMF.denom",
    "DMF",
    &[pos("f", Ty::Any)],
    Ty::Any,
    dmf_denom,
)
.borrow_objects();

fn dmf_denom(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    attr::call(c, &f, "half_per", vec![get(c, &f, "den")?])
}

/// `frac_unify(f, g)`
pub static DMF_FRAC_UNIFY: Op = Op::method(
    "DMF.frac_unify",
    "sympy.polys.polyclasses.DMF.frac_unify",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_frac_unify,
)
.borrow_objects();

fn dmf_frac_unify(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    unify(c, &a.value(0), &a.value(1), false)
}

/// `ground_new(self, rep)`
pub static DMF_GROUND_NEW: Op = Op::method(
    "DMF.ground_new",
    "sympy.polys.polyclasses.DMF.ground_new",
    "DMF",
    &[pos("self", Ty::Any), pos("rep", Ty::Any)],
    Ty::Any,
    dmf_ground_new,
)
.borrow_objects();

fn dmf_ground_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    attr::call(
        c,
        &f,
        "new",
        vec![a.value(1), get(c, &f, "dom")?, get(c, &f, "lev")?],
    )
}

/// `half_per(f, rep, kill=False)`
pub static DMF_HALF_PER: Op = Op::method(
    "DMF.half_per",
    "sympy.polys.polyclasses.DMF.half_per",
    "DMF",
    &[
        pos("f", Ty::Any),
        pos("rep", Ty::Any),
        opt("kill", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    dmf_half_per,
)
.borrow_objects();

fn dmf_half_per(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let mut lev = get(c, &f, "lev")?;
    if c.host.truthy(&a.value(2))? {
        if !c.host.truthy(&lev)? {
            return Ok(a.value(1));
        }
        lev = sub_one(c, &lev)?;
    }
    dmp(c, a.value(1), get(c, &f, "dom")?, lev)
}

/// `invert(f, check=True)`
pub static DMF_INVERT: Op = Op::method(
    "DMF.invert",
    "sympy.polys.polyclasses.DMF.invert",
    "DMF",
    &[pos("f", Ty::Any), opt("check", Ty::Truthy, Lit::Bool(true))],
    Ty::Any,
    dmf_invert,
)
.borrow_objects();

fn dmf_invert(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    attr::call_kw(
        c,
        &f,
        "per",
        vec![get(c, &f, "den")?, get(c, &f, "num")?],
        vec![("cancel".into(), Value::Bool(false))],
    )
}

/// `mul(f, g)`
pub static DMF_MUL: Op = Op::method(
    "DMF.mul",
    "sympy.polys.polyclasses.DMF.mul",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_mul,
)
.borrow_objects();

fn dmf_mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    arithmetic(c, &a.value(0), &a.value(1), "mul")
}

/// `neg(f)`
pub static DMF_NEG: Op = Op::method(
    "DMF.neg",
    "sympy.polys.polyclasses.DMF.neg",
    "DMF",
    &[pos("f", Ty::Any)],
    Ty::Any,
    dmf_neg,
)
.borrow_objects();

fn dmf_neg(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let n = helper(
        c,
        "dmp_neg",
        vec![get(c, &f, "num")?, get(c, &f, "lev")?, get(c, &f, "dom")?],
    )?;
    attr::call_kw(
        c,
        &f,
        "per",
        vec![n, get(c, &f, "den")?],
        vec![("cancel".into(), Value::Bool(false))],
    )
}

/// `new(cls, rep, dom, lev=None)`
pub static DMF_NEW: Op = Op::method(
    "DMF.new",
    "sympy.polys.polyclasses.DMF.new",
    "DMF",
    &[
        pos("cls", Ty::Any),
        pos("rep", Ty::Any),
        pos("dom", Ty::Any),
        opt("lev", Ty::Any, Lit::None),
    ],
    Ty::Any,
    dmf_new,
)
.classmethod()
.borrow_objects();

fn dmf_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cls = a.value(0);
    let parsed = attr::call(c, &cls, "_parse", vec![a.value(1), a.value(2), a.value(3)])?;
    let v = items(c, &parsed)?;
    let obj = allocate(c, &cls)?;
    assign(c, &obj, &v[0], &v[1], &v[2], &a.value(2))?;
    Ok(obj)
}

/// `numer(f)`
pub static DMF_NUMER: Op = Op::method(
    "DMF.numer",
    "sympy.polys.polyclasses.DMF.numer",
    "DMF",
    &[pos("f", Ty::Any)],
    Ty::Any,
    dmf_numer,
)
.borrow_objects();

fn dmf_numer(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    attr::call(c, &f, "half_per", vec![get(c, &f, "num")?])
}

/// `one(cls, lev, dom)`
pub static DMF_ONE: Op = Op::method(
    "DMF.one",
    "sympy.polys.polyclasses.DMF.one",
    "DMF",
    &[
        pos("cls", Ty::Any),
        pos("lev", Ty::Any),
        pos("dom", Ty::Any),
    ],
    Ty::Any,
    dmf_one,
)
.classmethod()
.borrow_objects();

fn dmf_one(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(
        c,
        &a.value(0),
        "new",
        vec![Value::int(1), a.value(2), a.value(1)],
    )
}

/// `per(f, num, den, cancel=True, kill=False)`
pub static DMF_PER: Op = Op::method(
    "DMF.per",
    "sympy.polys.polyclasses.DMF.per",
    "DMF",
    &[
        pos("f", Ty::Any),
        pos("num", Ty::Any),
        pos("den", Ty::Any),
        opt("cancel", Ty::Truthy, Lit::Bool(true)),
        opt("kill", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    dmf_per,
)
.borrow_objects();

fn dmf_per(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    per(
        c,
        &f,
        a.value(1),
        a.value(2),
        a.value(3),
        a.value(4),
        get(c, &f, "lev")?,
        get(c, &f, "dom")?,
    )
}

/// `poly_unify(f, g)`
pub static DMF_POLY_UNIFY: Op = Op::method(
    "DMF.poly_unify",
    "sympy.polys.polyclasses.DMF.poly_unify",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_poly_unify,
)
.borrow_objects();

fn dmf_poly_unify(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    unify(c, &a.value(0), &a.value(1), true)
}

/// `pow(f, n)`
pub static DMF_POW: Op = Op::method(
    "DMF.pow",
    "sympy.polys.polyclasses.DMF.pow",
    "DMF",
    &[pos("f", Ty::Any), pos("n", Ty::Int)],
    Ty::Any,
    dmf_pow,
)
.borrow_objects();

fn dmf_pow(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let mut n = a.value(1);
    if !is_kind(c, &n, "int")? {
        return Err(Error::Type(format!("``int`` expected, got {}", c.host.type_repr(&n))).into());
    }
    let mut num = get(c, &f, "num")?;
    let mut den = get(c, &f, "den")?;
    if c.host.compare("<", &n, &Value::int(0))? {
        std::mem::swap(&mut num, &mut den);
        n = unary(c, "-", &n)?;
    }
    let num = helper(
        c,
        "dmp_pow",
        vec![num, n.clone(), get(c, &f, "lev")?, get(c, &f, "dom")?],
    )?;
    let den = helper(
        c,
        "dmp_pow",
        vec![den, n, get(c, &f, "lev")?, get(c, &f, "dom")?],
    )?;
    attr::call_kw(
        c,
        &f,
        "per",
        vec![num, den],
        vec![("cancel".into(), Value::Bool(false))],
    )
}

/// `quo(f, g)`
pub static DMF_QUO: Op = Op::method(
    "DMF.quo",
    "sympy.polys.polyclasses.DMF.quo",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_quo,
)
.borrow_objects();

fn dmf_quo(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    arithmetic(c, &a.value(0), &a.value(1), "quo")
}

/// `sub(f, g)`
pub static DMF_SUB: Op = Op::method(
    "DMF.sub",
    "sympy.polys.polyclasses.DMF.sub",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_sub,
)
.borrow_objects();

fn dmf_sub(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    arithmetic(c, &a.value(0), &a.value(1), "sub")
}

/// `zero(cls, lev, dom)`
pub static DMF_ZERO: Op = Op::method(
    "DMF.zero",
    "sympy.polys.polyclasses.DMF.zero",
    "DMF",
    &[
        pos("cls", Ty::Any),
        pos("lev", Ty::Any),
        pos("dom", Ty::Any),
    ],
    Ty::Any,
    dmf_zero,
)
.classmethod()
.borrow_objects();

fn dmf_zero(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(
        c,
        &a.value(0),
        "new",
        vec![Value::int(0), a.value(2), a.value(1)],
    )
}

crate::register_ops! {
    UNIFIED_PER,
    DMF_ADD,
    DMF_ADD_GROUND,
    DMF_CANCEL,
    DMF_DENOM,
    DMF_FRAC_UNIFY,
    DMF_GROUND_NEW,
    DMF_HALF_PER,
    DMF_INVERT,
    DMF_MUL,
    DMF_NEG,
    DMF_NEW,
    DMF_NUMER,
    DMF_ONE,
    DMF_PER,
    DMF_POLY_UNIFY,
    DMF_POW,
    DMF_QUO,
    DMF_SUB,
    DMF_ZERO,
    DMF_INIT,
    DMF_PARSE,
    DMF_REPR,
    DMF_HASH,
    DMF_RADD,
    DMF_RSUB,
    DMF_RMUL,
    DMF_TRUEDIV,
    DMF_RTRUEDIV,
    DMF_EQ,
    DMF_NE,
    DMF_LT,
    DMF_LE,
    DMF_GT,
    DMF_GE,
    DMF_BOOL,
    DMF_EXQUO,
}

/// `__init__(self, rep, dom, lev=None)`
pub static DMF_INIT: Op = Op::method(
    "DMF.__init__",
    "sympy.polys.polyclasses.DMF.__init__",
    "DMF",
    &[
        pos("self", Ty::Any),
        pos("rep", Ty::Any),
        pos("dom", Ty::Any),
        opt("lev", Ty::Any, Lit::None),
    ],
    Ty::Any,
    dmf_init,
)
.borrow_objects();

fn dmf_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let parsed = attr::call(c, &f, "_parse", vec![a.value(1), a.value(2), a.value(3)])?;
    let v = items(c, &parsed)?;
    let reduced = helper(
        c,
        "dmp_cancel",
        vec![v[0].clone(), v[1].clone(), v[2].clone(), a.value(2)],
    )?;
    let r = items(c, &reduced)?;
    assign(c, &f, &r[0], &r[1], &v[2], &a.value(2))?;
    Ok(Value::None)
}

/// `_parse(cls, rep, dom, lev=None)`
pub static DMF_PARSE: Op = Op::method(
    "DMF._parse",
    "sympy.polys.polyclasses.DMF._parse",
    "DMF",
    &[
        pos("cls", Ty::Any),
        pos("rep", Ty::Any),
        pos("dom", Ty::Any),
        opt("lev", Ty::Any, Lit::None),
    ],
    Ty::Any,
    dmf_parse,
)
.classmethod()
.borrow_objects();

fn dmf_parse(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    parse(c, a.value(1), a.value(2), a.value(3))
}

/// `__repr__(f)`
pub static DMF_REPR: Op = Op::method(
    "DMF.__repr__",
    "sympy.polys.polyclasses.DMF.__repr__",
    "DMF",
    &[pos("f", Ty::Any)],
    Ty::Any,
    dmf_repr,
)
.borrow_objects();

fn dmf_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let cls = get(c, &f, "__class__")?;
    Ok(Value::str(&format!(
        "{}(({}, {}), {})",
        c.host.to_str(&get(c, &cls, "__name__")?)?,
        c.host.to_str(&get(c, &f, "num")?)?,
        c.host.to_str(&get(c, &f, "den")?)?,
        c.host.to_str(&get(c, &f, "dom")?)?
    )))
}

/// `__hash__(f)`
pub static DMF_HASH: Op = Op::method(
    "DMF.__hash__",
    "sympy.polys.polyclasses.DMF.__hash__",
    "DMF",
    &[pos("f", Ty::Any)],
    Ty::Any,
    dmf_hash,
)
.borrow_objects();

fn dmf_hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    let cls = get(c, &f, "__class__")?;
    let name = get(c, &cls, "__name__")?;
    let n = helper(
        c,
        "dmp_to_tuple",
        vec![get(c, &f, "num")?, get(c, &f, "lev")?],
    )?;
    let d = helper(
        c,
        "dmp_to_tuple",
        vec![get(c, &f, "den")?, get(c, &f, "lev")?],
    )?;
    Ok(Value::int(c.host.hash_value(&Value::Tuple(vec![
        name,
        n,
        d,
        get(c, &f, "lev")?,
        get(c, &f, "dom")?,
    ]))?))
}

/// `__radd__(f, g)`
pub static DMF_RADD: Op = Op::method(
    "DMF.__radd__",
    "sympy.polys.polyclasses.DMF.__radd__",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_radd,
)
.borrow_objects();

fn dmf_radd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(c, &a.value(0), "__add__", vec![a.value(1)])
}

/// `__rsub__(f, g)`
pub static DMF_RSUB: Op = Op::method(
    "DMF.__rsub__",
    "sympy.polys.polyclasses.DMF.__rsub__",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_rsub,
)
.borrow_objects();

fn dmf_rsub(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = unary(c, "-", &a.value(0))?;
    attr::call(c, &f, "__add__", vec![a.value(1)])
}

/// `__rmul__(f, g)`
pub static DMF_RMUL: Op = Op::method(
    "DMF.__rmul__",
    "sympy.polys.polyclasses.DMF.__rmul__",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_rmul,
)
.borrow_objects();

fn dmf_rmul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::call(c, &a.value(0), "__mul__", vec![a.value(1)])
}

/// `__truediv__(f, g)`
pub static DMF_TRUEDIV: Op = Op::method(
    "DMF.__truediv__",
    "sympy.polys.polyclasses.DMF.__truediv__",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_truediv,
)
.borrow_objects();

fn dmf_truediv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    operator(c, &a.value(0), &a.value(1), "quo")
}

/// `__rtruediv__(self, g)`
pub static DMF_RTRUEDIV: Op = Op::method(
    "DMF.__rtruediv__",
    "sympy.polys.polyclasses.DMF.__rtruediv__",
    "DMF",
    &[pos("self", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_rtruediv,
)
.borrow_objects();

fn dmf_rtruediv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = attr::call_kw(
        c,
        &a.value(0),
        "invert",
        vec![],
        vec![("check".into(), Value::Bool(false))],
    )?;
    binary(c, "*", &f, &a.value(1))
}

/// `__eq__(f, g)`
pub static DMF_EQ: Op = Op::method(
    "DMF.__eq__",
    "sympy.polys.polyclasses.DMF.__eq__",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_eq,
)
.borrow_objects();

fn dmf_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    equals(c, &a.value(0), &a.value(1), false)
}

/// `__ne__(f, g)`
pub static DMF_NE: Op = Op::method(
    "DMF.__ne__",
    "sympy.polys.polyclasses.DMF.__ne__",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_ne,
)
.borrow_objects();

fn dmf_ne(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    equals(c, &a.value(0), &a.value(1), true)
}

/// `__lt__(f, g)`
pub static DMF_LT: Op = Op::method(
    "DMF.__lt__",
    "sympy.polys.polyclasses.DMF.__lt__",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_lt,
)
.borrow_objects();

fn dmf_lt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = attr::call(c, &a.value(0), "frac_unify", vec![a.value(1)])?;
    let v = items(c, &r)?;
    Ok(Value::Bool(c.host.compare("<", &v[3], &v[4])?))
}

/// `__le__(f, g)`
pub static DMF_LE: Op = Op::method(
    "DMF.__le__",
    "sympy.polys.polyclasses.DMF.__le__",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_le,
)
.borrow_objects();

fn dmf_le(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = attr::call(c, &a.value(0), "frac_unify", vec![a.value(1)])?;
    let v = items(c, &r)?;
    Ok(Value::Bool(c.host.compare("<=", &v[3], &v[4])?))
}

/// `__gt__(f, g)`
pub static DMF_GT: Op = Op::method(
    "DMF.__gt__",
    "sympy.polys.polyclasses.DMF.__gt__",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_gt,
)
.borrow_objects();

fn dmf_gt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = attr::call(c, &a.value(0), "frac_unify", vec![a.value(1)])?;
    let v = items(c, &r)?;
    Ok(Value::Bool(c.host.compare(">", &v[3], &v[4])?))
}

/// `__ge__(f, g)`
pub static DMF_GE: Op = Op::method(
    "DMF.__ge__",
    "sympy.polys.polyclasses.DMF.__ge__",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_ge,
)
.borrow_objects();

fn dmf_ge(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let r = attr::call(c, &a.value(0), "frac_unify", vec![a.value(1)])?;
    let v = items(c, &r)?;
    Ok(Value::Bool(c.host.compare(">=", &v[3], &v[4])?))
}

/// `__bool__(f)`
pub static DMF_BOOL: Op = Op::method(
    "DMF.__bool__",
    "sympy.polys.polyclasses.DMF.__bool__",
    "DMF",
    &[pos("f", Ty::Any)],
    Ty::Any,
    dmf_bool,
)
.borrow_objects();

fn dmf_bool(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.value(0);
    Ok(Value::Bool(!c.host.truthy(&helper(
        c,
        "dmp_zero_p",
        vec![get(c, &f, "num")?, get(c, &f, "lev")?],
    )?)?))
}

crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.polyclasses.DMF",
    name: "DMF",
    module: MODULE,
    properties: &[
        Property {
            name: "is_zero",
            get: is_zero,
            set: None,
        },
        Property {
            name: "is_one",
            get: is_one,
            set: None,
        },
    ],
    methods: &[
        &DMF_INIT,
        &DMF_PARSE,
        &DMF_NEW,
        &DMF_ZERO,
        &DMF_ONE,
        &DMF_GROUND_NEW,
        &DMF_PER,
        &DMF_HALF_PER,
        &DMF_NUMER,
        &DMF_DENOM,
        &DMF_CANCEL,
        &DMF_NEG,
        &DMF_ADD_GROUND,
        &DMF_ADD,
        &DMF_SUB,
        &DMF_MUL,
        &DMF_POW,
        &DMF_QUO,
        &DMF_EXQUO,
        &DMF_INVERT,
        &DMF_POLY_UNIFY,
        &DMF_FRAC_UNIFY,
        &DMF_REPR,
        &DMF_HASH,
        &DMF_RADD,
        &DMF_RSUB,
        &DMF_RMUL,
        &DMF_TRUEDIV,
        &DMF_RTRUEDIV,
        &DMF_EQ,
        &DMF_NE,
        &DMF_LT,
        &DMF_LE,
        &DMF_GT,
        &DMF_GE,
        &DMF_BOOL,
        &super::dmf_protocol9::DMF_NEG,
        &super::dmf_protocol9::DMF_ADD,
        &super::dmf_protocol9::DMF_SUB,
        &super::dmf_protocol9::DMF_MUL,
        &super::dmf_protocol9::DMF_POW,
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[&super::slot_pickle9::CLASS],
    layout: Layout::Slots {
        names: &["num", "den", "lev", "dom"],
        dict: false,
    },
};

fn is_zero(c: &Ctx<'_>, f: &Value) -> Result<Value> {
    helper(c, "dmp_zero_p", vec![get(c, f, "num")?, get(c, f, "lev")?])
}
fn is_one(c: &Ctx<'_>, f: &Value) -> Result<Value> {
    let n = helper(
        c,
        "dmp_one_p",
        vec![get(c, f, "num")?, get(c, f, "lev")?, get(c, f, "dom")?],
    )?;
    if !c.host.truthy(&n)? {
        return Ok(n);
    }
    helper(
        c,
        "dmp_one_p",
        vec![get(c, f, "den")?, get(c, f, "lev")?, get(c, f, "dom")?],
    )
}
fn is_polynomial(c: &Ctx<'_>, f: &Value) -> Result<bool> {
    if c.host.exports_containers() {
        let cls = base::global_value(c, MODULE, "DMP", Value::None)?;
        return c.host.instance_of(f, &cls);
    }
    Ok(match &(f) {
        Value::Payload(__n16_payload_0)
            if crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = crate::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            true
        }
        _ => false,
    })
}
pub fn is_fraction(c: &Ctx<'_>, f: &Value) -> Result<bool> {
    if c.host.exports_containers() {
        let cls = base::global_value(c, MODULE, "DMF", Value::None)?;
        return c.host.instance_of(f, &cls);
    }
    Ok(instance::of(f)
        .map(|s| instance::spec(&s))
        .transpose()?
        .is_some_and(|s| class::mro(s).any(|s| std::ptr::eq(s, &CLASS))))
}
fn domain_call(c: &Ctx<'_>, k: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        return attr::call(c, k, name, args);
    }
    let qualified = format!("Domain.{name}");
    let op = crate::OPS
        .iter()
        .copied()
        .find(|o| o.name == qualified)
        .ok_or_else(|| Error::Unsupported(qualified))?;
    let args = std::iter::once(k.clone()).chain(args).collect();
    op.run(
        c,
        &crate::bind(op, args, std::iter::empty::<(&str, Value)>())?,
    )
}
fn polynomial_rep(c: &Ctx<'_>, g: &Value) -> Result<Value> {
    if let Some(g) = crate::models::transport::dense_polynomial(&(g)) {
        return Ok(g.representation());
    }
    get(c, g, "_rep")
}
fn unify(c: &Ctx<'_>, f: &Value, g: &Value, poly: bool) -> Result<Value> {
    let right = if poly {
        is_polynomial(c, g)?
    } else {
        is_fraction(c, g)?
    };
    if !right || !c.host.eq(&get(c, f, "lev")?, &get(c, g, "lev")?)? {
        return Err(super::dense::poly_error(
            "UnificationFailed",
            format!(
                "Cannot unify {} with {}",
                c.host.to_str(f)?,
                c.host.to_str(g)?
            ),
        ));
    }
    if c.host.eq(&get(c, f, "dom")?, &get(c, g, "dom")?)? {
        let lev = get(c, f, "lev")?;
        let dom = get(c, f, "dom")?;
        let per = get(c, f, "per")?;
        let f = Value::Tuple(vec![get(c, f, "num")?, get(c, f, "den")?]);
        let g = if poly {
            polynomial_rep(c, g)?
        } else {
            Value::Tuple(vec![get(c, g, "num")?, get(c, g, "den")?])
        };
        return Ok(Value::Tuple(vec![lev, dom, per, f, g]));
    }
    let lev = get(c, f, "lev")?;
    let dom = domain_call(c, &get(c, f, "dom")?, "unify", vec![get(c, g, "dom")?])?;
    let nf = helper(
        c,
        "dmp_convert",
        vec![
            get(c, f, "num")?,
            lev.clone(),
            get(c, f, "dom")?,
            dom.clone(),
        ],
    )?;
    let df = helper(
        c,
        "dmp_convert",
        vec![
            get(c, f, "den")?,
            lev.clone(),
            get(c, f, "dom")?,
            dom.clone(),
        ],
    )?;
    let gg = if poly {
        helper(
            c,
            "dmp_convert",
            vec![
                polynomial_rep(c, g)?,
                lev.clone(),
                get(c, g, "dom")?,
                dom.clone(),
            ],
        )?
    } else {
        let n = helper(
            c,
            "dmp_convert",
            vec![
                get(c, g, "num")?,
                lev.clone(),
                get(c, g, "dom")?,
                dom.clone(),
            ],
        )?;
        let d = helper(
            c,
            "dmp_convert",
            vec![
                get(c, g, "den")?,
                lev.clone(),
                get(c, g, "dom")?,
                dom.clone(),
            ],
        )?;
        Value::Tuple(vec![n, d])
    };
    let callback = crate::object::callable::function(crate::object::callable::Function {
        op: &UNIFIED_PER,
        captures: Value::Tuple(vec![f.clone(), dom.clone()]),
        capture_names: &["f", "dom"],
        defaults: vec![Value::Bool(true), Value::Bool(false), lev.clone()],
        name: "per",
        qualname: if poly {
            "DMF.poly_unify.<locals>.per"
        } else {
            "DMF.frac_unify.<locals>.per"
        },
        module: MODULE,
    });
    Ok(Value::Tuple(vec![
        lev,
        dom,
        callback,
        Value::Tuple(vec![nf, df]),
        gg,
    ]))
}
// Source local function's captures are an ordinary lexical environment.
pub static UNIFIED_PER: Op = Op::function(
    "_dmf_unified_per",
    "sympy_bela._runtime.dmf_unified_per",
    &[
        pos("captures", Ty::Any),
        pos("num", Ty::Any),
        pos("den", Ty::Any),
        opt("cancel", Ty::Any, Lit::Bool(true)),
        opt("kill", Ty::Any, Lit::Bool(false)),
        opt("lev", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let captures = items(c, &a.value(0))?;
        per(
            c,
            &captures[0],
            a.value(1),
            a.value(2),
            a.value(3),
            a.value(4),
            a.value(5),
            captures[1].clone(),
        )
    },
)
.borrow_objects();

fn arithmetic(c: &Ctx<'_>, f: &Value, g: &Value, operation: &str) -> Result<Value> {
    let poly = is_polynomial(c, g)?;
    let unified = attr::call(
        c,
        f,
        if poly { "poly_unify" } else { "frac_unify" },
        vec![g.clone()],
    )?;
    let u = items(c, &unified)?;
    let (lev, dom, callback) = (&u[0], &u[1], &u[2]);
    let f = items(c, &u[3])?;
    let (num, den) = if poly {
        let n = match operation {
            "add" | "sub" => helper(
                c,
                if operation == "add" {
                    "dmp_add_mul"
                } else {
                    "dmp_sub_mul"
                },
                vec![
                    f[0].clone(),
                    f[1].clone(),
                    u[4].clone(),
                    lev.clone(),
                    dom.clone(),
                ],
            )?,
            "quo" => f[0].clone(),
            _ => helper(
                c,
                "dmp_mul",
                vec![f[0].clone(), u[4].clone(), lev.clone(), dom.clone()],
            )?,
        };
        let den = if operation == "quo" {
            helper(
                c,
                "dmp_mul",
                vec![f[1].clone(), u[4].clone(), lev.clone(), dom.clone()],
            )?
        } else {
            f[1].clone()
        };
        (n, den)
    } else {
        let g = items(c, &u[4])?;
        let n = if operation == "quo" {
            helper(
                c,
                "dmp_mul",
                vec![f[0].clone(), g[1].clone(), lev.clone(), dom.clone()],
            )?
        } else if operation == "mul" {
            helper(
                c,
                "dmp_mul",
                vec![f[0].clone(), g[0].clone(), lev.clone(), dom.clone()],
            )?
        } else {
            let l = helper(
                c,
                "dmp_mul",
                vec![f[0].clone(), g[1].clone(), lev.clone(), dom.clone()],
            )?;
            let r = helper(
                c,
                "dmp_mul",
                vec![f[1].clone(), g[0].clone(), lev.clone(), dom.clone()],
            )?;
            helper(
                c,
                if operation == "add" {
                    "dmp_add"
                } else {
                    "dmp_sub"
                },
                vec![l, r, lev.clone(), dom.clone()],
            )?
        };
        let d = helper(
            c,
            "dmp_mul",
            vec![
                f[1].clone(),
                g[if operation == "quo" { 0 } else { 1 }].clone(),
                lev.clone(),
                dom.clone(),
            ],
        )?;
        (n, d)
    };
    c.host.call_object(callback, vec![num, den])
}
pub fn operator(c: &Ctx<'_>, f: &Value, g: &Value, operation: &str) -> Result<Value> {
    if is_polynomial(c, g)? || is_fraction(c, g)? {
        return attr::call(c, f, operation, vec![g.clone()]);
    }
    if operation == "add" && domain_contains(c, &get(c, f, "dom")?, g)? {
        let value = domain_convert(c, &get(c, f, "dom")?, g.clone())?;
        return attr::call(c, f, "add_ground", vec![value]);
    }
    let result = (|| {
        let g = attr::call(c, f, "half_per", vec![g.clone()])?;
        attr::call(c, f, operation, vec![g])
    })();
    match result {
        Err(e)
            if c.host.is_type_error(&e)
                || c.host.is_coercion_error(&e)
                || c.host.is_notimplemented_error(&e) =>
        {
            Ok(Value::NotImplemented)
        }
        r => r,
    }
}
fn domain_contains(c: &Ctx<'_>, dom: &Value, g: &Value) -> Result<bool> {
    if c.host.exports_containers() {
        return slot::contains(c, dom, g);
    }
    match domain_convert(c, dom, g.clone()) {
        Ok(_) => Ok(true),
        Err(e) if matches!(crate::exception_class(&e), Some("CoercionFailed")) => Ok(false),
        Err(e) => Err(e),
    }
}
fn equals(c: &Ctx<'_>, f: &Value, g: &Value, ne: bool) -> Result<Value> {
    let result = (|| -> Result<bool> {
        let poly = is_polynomial(c, g)?;
        let unified = attr::call(
            c,
            f,
            if poly { "poly_unify" } else { "frac_unify" },
            vec![g.clone()],
        )?;
        let u = items(c, &unified)?;
        if c.host.eq(&get(c, f, "lev")?, &get(c, g, "lev")?)? {
            if poly {
                let fraction = items(c, &u[3])?;
                let one = helper(
                    c,
                    "dmp_one_p",
                    vec![fraction[1].clone(), get(c, f, "lev")?, get(c, f, "dom")?],
                )?;
                return Ok(c.host.truthy(&one)? && c.host.eq(&fraction[0], &u[4])?);
            }
            return c.host.eq(&u[3], &u[4]);
        }
        Ok(false)
    })();
    match result {
        Err(e) if c.host.is_unification_error(&e) => Ok(Value::Bool(ne)),
        r => r.map(|b| Value::Bool(b != ne)),
    }
}
fn native_special(c: &Ctx<'_>, f: &Value, method: &str, args: Vec<Value>) -> Result<Option<Value>> {
    let Some(state) = instance::of(f) else {
        return Ok(None);
    };
    let spec = instance::spec(&state)?;
    let Some(op) = class::find_method(spec, method) else {
        return Ok(None);
    };
    attr::invoke(c, op, f.clone(), args).map(Some)
}
fn unary(c: &Ctx<'_>, op: &str, v: &Value) -> Result<Value> {
    if let Some(v) = c.host.unary_operator(op, v)? {
        return Ok(v);
    }
    if let Some(v) = native_special(c, v, "__neg__", vec![])? {
        return Ok(v);
    }
    match v {
        Value::Int(i) => Ok(Value::Int((-i.to_big()).into())),
        Value::Bool(b) => Ok(Value::int(-i64::from(*b))),
        _ => c.host.mul(c.core, &Value::int(-1), v),
    }
}
fn binary(c: &Ctx<'_>, op: &str, a: &Value, b: &Value) -> Result<Value> {
    if let Some(v) = c.host.binary_operator(op, a, b)? {
        return Ok(v);
    }
    if let Some(v) = native_special(
        c,
        a,
        match op {
            "+" => "__add__",
            "-" => "__sub__",
            _ => "__mul__",
        },
        vec![b.clone()],
    )? {
        return Ok(v);
    }
    if let (Value::Int(a), Value::Int(b)) = (a, b) {
        return Ok(Value::Int(match op {
            "+" => (a.to_big() + b.to_big()).into(),
            "-" => (a.to_big() - b.to_big()).into(),
            _ => (a.to_big() * b.to_big()).into(),
        }));
    }
    match op {
        "+" => c.host.add(c.core, vec![a.clone(), b.clone()]),
        "*" => c.host.mul(c.core, a, b),
        _ => c.host.add(c.core, vec![a.clone(), unary(c, "-", b)?]),
    }
}

/// Mathematical projection for existing dense-fraction consumers, through
/// the same public attributes used by the class methods (no private profile).
pub fn parts(
    c: &Ctx<'_>,
    value: &Value,
) -> Result<(
    bela_polys::densebasic::Dmp,
    bela_polys::densebasic::Dmp,
    usize,
    bela_polys::domain::Dom,
)> {
    let level = c
        .host
        .index_integer(&get(c, value, "lev")?)?
        .to_i64()
        .ok_or_else(|| Error::InvalidArgument("invalid polynomial level".into()))?;
    let domain = c
        .domain(&get(c, value, "dom")?)?
        .ok_or_else(|| Error::Type("polynomial domain expected".into()))?;
    let level = usize::try_from(level)
        .map_err(|_| Error::InvalidArgument("invalid polynomial level".into()))?;
    let snapshot = |rep: Value| -> Result<bela_polys::densebasic::Dmp> {
        let polynomial = c.host.call_operation(
            c,
            &super::dmp::NEW,
            vec![
                Value::Class("DMP".into()),
                rep,
                Value::Domain(domain.clone()),
                Value::int(level as i64),
            ],
        )?;
        let __n16_source_1469 = polynomial;
        let Some(polynomial) = crate::models::transport::dense_polynomial(&__n16_source_1469)
        else {
            unreachable!("DMP mathematical projection")
        };
        Ok(polynomial.rep.clone())
    };
    let n = snapshot(get(c, value, "num")?)?;
    let d = snapshot(get(c, value, "den")?)?;
    Ok((n, d, level, domain))
}

/// `exquo(f, g)`
pub static DMF_EXQUO: Op = Op::method(
    "DMF.exquo",
    "sympy.polys.polyclasses.DMF.exquo",
    "DMF",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    Ty::Any,
    dmf_exquo,
)
.borrow_objects();

fn dmf_exquo(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    arithmetic(c, &a.value(0), &a.value(1), "quo")
}

/// Mathematical input codec for old-ring kernels. No object state is cached:
/// the public slots are reread at this boundary, just as in the runtime codec.
pub fn coefficient(
    c: &Ctx<'_>,
    value: &Value,
    target: &bela_polys::domain::Dom,
) -> Result<Option<bela_polys::domain::Coef>> {
    use bela_polys::{agca::AgcaRing, domain::Coef, fields::SFrac, rings::SPoly};
    let Some(kind @ (AgcaRing::Local(ring) | AgcaRing::Frac(ring))) = target.agca() else {
        return Ok(None);
    };
    let Some(state) = instance::of(value) else {
        return Ok(None);
    };
    if !class::mro(instance::spec(&state)?).any(|spec| std::ptr::eq(spec, &CLASS)) {
        return Ok(None);
    }
    let (num, den, level, domain) = parts(c, value)?;
    if level + 1 != ring.ring.symbols.len() || domain != ring.dom {
        return Ok(None);
    }
    let fraction = SFrac::new(
        SPoly::from_dense(&ring.ring, &num),
        SPoly::from_dense(&ring.ring, &den),
    )
    .map_err(super::dense::perr)?;
    Ok(Some(match kind {
        AgcaRing::Local(_) => kind.local_new(ring, fraction).map_err(super::dense::perr)?,
        _ => Coef::Frac(std::sync::Arc::new(fraction)),
    }))
}
