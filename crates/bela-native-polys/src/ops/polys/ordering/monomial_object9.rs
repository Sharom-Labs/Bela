//! Shared-table operations of `sympy.polys.monomials` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, base, class, compare, iter, slot};
use crate::op::{DenseFast, Fast, Lit, Op, Ty, opt, pos, varargs};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
pub const MODULE: &str = "sympy.polys.monomials";

/// `__init__(self, monom, gens=None)`
pub static MONOMIAL_DUNDER_INIT: Op = Op::method(
    "Monomial.__init__",
    "sympy.polys.monomials.Monomial.__init__",
    "Monomial",
    &[
        pos("self", Ty::Any),
        pos("monom", Ty::Any),
        opt("gens", Ty::Any, Lit::None),
    ],
    Ty::Any,
    monomial_dunder_init,
)
.borrow_objects();

pub fn monomial_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mut monom = a.value(1);
    let mut gens = a.value(2);
    // iterable is a structural predicate, not a default mathematical body.
    let iterable = base::call_global(
        c,
        MODULE,
        "iterable",
        vec![monom.clone()],
        vec![],
        |c, args| {
            let value = &args[0];
            if crate::object::instance::of(value).is_some() {
                if let Some(flag) = c.host.optional_attribute(value, "_iterable")? {
                    return Ok(flag);
                }
                return match iter::of(c, value) {
                    Ok(_) => Ok(Value::Bool(true)),
                    Err(e) if crate::exception_class(&e) == Some("TypeError") => {
                        Ok(Value::Bool(false))
                    }
                    Err(e) => Err(e),
                };
            }
            Ok(Value::Bool(c.host.iterable(value)?))
        },
    )?;
    if !c.host.truthy(&iterable)? {
        let expression = helper(
            c,
            "sympify",
            vec![monom.clone()],
            &crate::ops::core::SYMPIFY,
        )?;
        let op = &super::polyutils::DICT_FROM_EXPR;
        let result = match c.host.module_operation(MODULE, "dict_from_expr")? {
            Value::Builtin(_) => op.run(
                c,
                &crate::bind(op, vec![expression], vec![("gens", gens.clone())])?,
            )?,
            function => c.host.call_kw(
                &function,
                vec![expression],
                vec![("gens".into(), gens.clone())],
            )?,
        };
        let parts = iter::items(c, &result)?;
        // Mathematical helper results use the existing value codec; own its
        // builtin mapping before using the ordinary dict methods.
        let rep = if let Value::Dict(entries) = &parts[0] {
            let state = crate::object::dict::new(crate::object::dict::Flavor::Dict);
            for (key, value) in entries {
                crate::object::dict::set_item(c, &state, key.clone(), value.clone())?;
            }
            Value::Shared(state.object())
        } else {
            parts[0].clone()
        };
        gens = parts[1].clone();
        if slot::len(c, &rep)? != 1 {
            return Err(Error::InvalidArgument(format!(
                "Expected a monomial got {}",
                c.host.format_object(&monom)?
            ))
            .into());
        }
        let values = attr::call(c, &rep, "values", vec![])?;
        let values = iter::items(c, &values)?;
        if !compare::equal(c, &values[0], &Value::int(1))? {
            return Err(Error::InvalidArgument(format!(
                "Expected a monomial got {}",
                c.host.format_object(&monom)?
            ))
            .into());
        }
        let keys = attr::call(c, &rep, "keys", vec![])?;
        monom = iter::items(c, &keys)?.remove(0);
    }
    let iterator = iter::of(c, &monom)?;
    let mut exponents = vec![];
    while let Some(item) = c.host.next_object(&iterator)? {
        exponents.push(Value::Int(c.host.int(&item)?));
    }
    attr::set(c, &this, "exponents", Value::Tuple(exponents))?;
    attr::set(c, &this, "gens", gens)?;
    Ok(Value::None)
}

/// `rebuild(self, exponents, gens=None)`
pub static MONOMIAL_REBUILD: Op = Op::method(
    "Monomial.rebuild",
    "sympy.polys.monomials.Monomial.rebuild",
    "Monomial",
    &[
        pos("self", Ty::Any),
        pos("exponents", Ty::Any),
        opt("gens", Ty::Any, Lit::None),
    ],
    Ty::Any,
    monomial_rebuild,
)
.borrow_objects();

pub fn monomial_rebuild(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let cls = attr::get(c, &this, "__class__")?;
    let exponents = a.value(1);
    let mut gens = a.value(2);
    if !c.host.truthy(&gens)? {
        gens = attr::get(c, &this, "gens")?;
    }
    base::construct(c, &cls, vec![exponents, gens], vec![])
}

/// `__len__(self)`
pub static MONOMIAL_DUNDER_LEN: Op = Op::method(
    "Monomial.__len__",
    "sympy.polys.monomials.Monomial.__len__",
    "Monomial",
    &[pos("self", Ty::Any)],
    Ty::Any,
    monomial_dunder_len,
)
.borrow_objects();

pub fn monomial_dunder_len(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let exponents = attr::get(c, &a.value(0), "exponents")?;
    Ok(Value::int(slot::len(c, &exponents)? as i64))
}

/// `__iter__(self)`
pub static MONOMIAL_DUNDER_ITER: Op = Op::method(
    "Monomial.__iter__",
    "sympy.polys.monomials.Monomial.__iter__",
    "Monomial",
    &[pos("self", Ty::Any)],
    Ty::Any,
    monomial_dunder_iter,
)
.borrow_objects();

pub fn monomial_dunder_iter(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let exponents = attr::get(c, &a.value(0), "exponents")?;
    iter::of(c, &exponents)
}

/// `__getitem__(self, item)`
pub static MONOMIAL_DUNDER_GETITEM: Op = Op::method(
    "Monomial.__getitem__",
    "sympy.polys.monomials.Monomial.__getitem__",
    "Monomial",
    &[pos("self", Ty::Any), pos("item", Ty::Any)],
    Ty::Any,
    monomial_dunder_getitem,
)
.borrow_objects();

pub fn monomial_dunder_getitem(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let exponents = attr::get(c, &a.value(0), "exponents")?;
    slot::get_item(c, &exponents, &a.value(1))
}

/// `__hash__(self)`
pub static MONOMIAL_DUNDER_HASH: Op = Op::method(
    "Monomial.__hash__",
    "sympy.polys.monomials.Monomial.__hash__",
    "Monomial",
    &[pos("self", Ty::Any)],
    Ty::Any,
    monomial_dunder_hash,
)
.borrow_objects();

pub fn monomial_dunder_hash(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let cls = attr::get(c, &this, "__class__")?;
    let name = attr::get(c, &cls, "__name__")?;
    let exponents = attr::get(c, &this, "exponents")?;
    let gens = attr::get(c, &this, "gens")?;
    let fields = Value::Tuple(vec![name, exponents, gens]);
    Ok(Value::int(if c.host.exports_containers() {
        c.host.hash_value(&fields)?
    } else {
        crate::object::key::hash(&fields)?
    }))
}

/// `__str__(self)`
pub static MONOMIAL_DUNDER_STR: Op = Op::method(
    "Monomial.__str__",
    "sympy.polys.monomials.Monomial.__str__",
    "Monomial",
    &[pos("self", Ty::Any)],
    Ty::Any,
    monomial_dunder_str,
)
.borrow_objects();

pub fn monomial_dunder_str(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if c.host.truthy(&attr::get(c, &this, "gens")?)? {
        let gens = attr::get(c, &this, "gens")?;
        let exponents = attr::get(c, &this, "exponents")?;
        let left = iter::of(c, &gens)?;
        let right = iter::of(c, &exponents)?;
        let mut terms = vec![];
        while let Some(g) = c.host.next_object(&left)? {
            let Some(e) = c.host.next_object(&right)? else {
                break;
            };
            let g = c.host.format_object(&g)?;
            let e = c.host.format_object(&e)?;
            terms.push(format!("{g}**{e}"));
        }
        return Ok(Value::str(&terms.join("*")));
    }
    let cls = attr::get(c, &this, "__class__")?;
    let name = attr::get(c, &cls, "__name__")?;
    let exponents = attr::get(c, &this, "exponents")?;
    let name = c.host.format_object(&name)?;
    let exponents = c.host.format_object(&exponents)?;
    Ok(Value::str(&format!("{name}({exponents})")))
}

/// `as_expr(self, *gens)`
pub static MONOMIAL_AS_EXPR: Op = Op::method(
    "Monomial.as_expr",
    "sympy.polys.monomials.Monomial.as_expr",
    "Monomial",
    &[pos("self", Ty::Any), varargs("gens", Ty::Any)],
    Ty::Any,
    monomial_as_expr,
)
.borrow_objects();

pub fn monomial_as_expr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mut gens = Value::Tuple(a.varargs.clone());
    if !c.host.truthy(&gens)? {
        gens = attr::get(c, &this, "gens")?;
    }
    if !c.host.truthy(&gens)? {
        return Err(Error::InvalidArgument(format!(
            "Cannot convert {} to an expression without generators",
            c.host.format_object(&this)?
        ))
        .into());
    }
    let left = iter::of(c, &gens)?;
    let right = iter::of(c, &attr::get(c, &this, "exponents")?)?;
    let mut factors = vec![];
    while let Some(gen_) = c.host.next_object(&left)? {
        let Some(exponent) = c.host.next_object(&right)? else {
            break;
        };
        factors.push(crate::arithmetic::arithmetic(c, "**", &gen_, &exponent)?);
    }
    let mul = base::global_value(c, MODULE, "Mul", Value::Class("Mul".into()))?;
    c.call_value(&mul, factors)
}

/// `__eq__(self, other)`
pub static MONOMIAL_DUNDER_EQ: Op = Op::method(
    "Monomial.__eq__",
    "sympy.polys.monomials.Monomial.__eq__",
    "Monomial",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    monomial_dunder_eq,
)
.borrow_objects();

pub fn monomial_dunder_eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let Some(exponents) = other_exponents(c, &a.value(1))? else {
        return Ok(Value::Bool(false));
    };
    let lhs = attr::get(c, &a.value(0), "exponents")?;
    if c.host.exports_containers() {
        c.host.rich_compare("==", &lhs, &exponents)
    } else {
        compare::rich_equal(c, &lhs, &exponents)
    }
}

/// `__ne__(self, other)`
pub static MONOMIAL_DUNDER_NE: Op = Op::method(
    "Monomial.__ne__",
    "sympy.polys.monomials.Monomial.__ne__",
    "Monomial",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    monomial_dunder_ne,
)
.borrow_objects();

pub fn monomial_dunder_ne(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let equal = compare::rich_equal(c, &a.value(0), &a.value(1))?;
    Ok(Value::Bool(!c.host.truthy(&equal)?))
}

/// `__mul__(self, other)`
pub static MONOMIAL_DUNDER_MUL: Op = Op::method(
    "Monomial.__mul__",
    "sympy.polys.monomials.Monomial.__mul__",
    "Monomial",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    monomial_dunder_mul,
)
.borrow_objects();

pub fn monomial_dunder_mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let Some(exponents) = other_exponents(c, &a.value(1))? else {
        return Err(Error::NotImplemented(String::new()).into());
    };
    let this = a.value(0);
    let lhs = attr::get(c, &this, "exponents")?;
    let result = helper(c, "monomial_mul", vec![lhs, exponents], &MONOMIAL_MUL)?;
    attr::call(c, &this, "rebuild", vec![result])
}

/// `__truediv__(self, other)`
pub static MONOMIAL_DUNDER_TRUEDIV: Op = Op::method(
    "Monomial.__truediv__",
    "sympy.polys.monomials.Monomial.__truediv__",
    "Monomial",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    monomial_dunder_truediv,
)
.borrow_objects();

pub fn monomial_dunder_truediv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    let Some(exponents) = other_exponents(c, &other)? else {
        return Err(Error::NotImplemented(String::new()).into());
    };
    let lhs = attr::get(c, &this, "exponents")?;
    let result = helper(c, "monomial_div", vec![lhs, exponents], &MONOMIAL_DIV)?;
    if !result.is_none() {
        return attr::call(c, &this, "rebuild", vec![result]);
    }
    let cls = base::global_value(
        c,
        MODULE,
        "Monomial",
        Value::ClassIdentity(CLASS.identity()),
    )?;
    let divisor = base::construct(c, &cls, vec![other], vec![])?;
    let message = format!(
        "{} does not divide {}",
        c.host.format_object(&divisor)?,
        c.host.format_object(&this)?
    );
    Err(crate::NativeError::Raised {
        module: MODULE,
        class: "ExactQuotientFailed",
        args: vec![this, divisor],
        message,
    })
}

/// `__floordiv__(self, other)`
pub static MONOMIAL_DUNDER_FLOORDIV: Op = Op::method(
    "Monomial.__floordiv__",
    "sympy.polys.monomials.Monomial.__floordiv__",
    "Monomial",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    monomial_dunder_floordiv,
)
.borrow_objects();

pub fn monomial_dunder_floordiv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    monomial_dunder_truediv(c, a)
}

/// `__pow__(self, other)`
pub static MONOMIAL_DUNDER_POW: Op = Op::method(
    "Monomial.__pow__",
    "sympy.polys.monomials.Monomial.__pow__",
    "Monomial",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    monomial_dunder_pow,
)
.borrow_objects();

pub fn monomial_dunder_pow(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let other = a.value(1);
    let n = c.host.int(&other)?;
    if n < bela_core::Integer::from(0) {
        return Err(Error::InvalidArgument(format!(
            "a non-negative integer expected, got {}",
            c.host.format_object(&other)?
        ))
        .into());
    }
    let this = a.value(0);
    let lhs = attr::get(c, &this, "exponents")?;
    let result = helper(c, "monomial_pow", vec![lhs, Value::Int(n)], &MONOMIAL_POW)?;
    attr::call(c, &this, "rebuild", vec![result])
}

/// `gcd(self, other)`
pub static MONOMIAL_GCD: Op = Op::method(
    "Monomial.gcd",
    "sympy.polys.monomials.Monomial.gcd",
    "Monomial",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    monomial_gcd,
)
.borrow_objects();

pub fn monomial_gcd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    let Some(exponents) = other_exponents(c, &other)? else {
        return Err(Error::Type(format!(
            "an instance of Monomial class expected, got {}",
            c.host.format_object(&other)?
        ))
        .into());
    };
    let lhs = attr::get(c, &this, "exponents")?;
    let result = helper(
        c,
        "monomial_gcd",
        vec![lhs, exponents],
        &MONOMIAL_GCD_METHOD,
    )?;
    attr::call(c, &this, "rebuild", vec![result])
}

/// `lcm(self, other)`
pub static MONOMIAL_LCM: Op = Op::method(
    "Monomial.lcm",
    "sympy.polys.monomials.Monomial.lcm",
    "Monomial",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    monomial_lcm,
)
.borrow_objects();

pub fn monomial_lcm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let other = a.value(1);
    let Some(exponents) = other_exponents(c, &other)? else {
        return Err(Error::Type(format!(
            "an instance of Monomial class expected, got {}",
            c.host.format_object(&other)?
        ))
        .into());
    };
    let lhs = attr::get(c, &this, "exponents")?;
    let result = helper(
        c,
        "monomial_lcm",
        vec![lhs, exponents],
        &MONOMIAL_LCM_METHOD,
    )?;
    attr::call(c, &this, "rebuild", vec![result])
}

crate::register_ops! {
    MONOMIAL_DUNDER_INIT,
    MONOMIAL_REBUILD,
    MONOMIAL_DUNDER_LEN,
    MONOMIAL_DUNDER_ITER,
    MONOMIAL_DUNDER_GETITEM,
    MONOMIAL_DUNDER_HASH,
    MONOMIAL_DUNDER_STR,
    MONOMIAL_AS_EXPR,
    MONOMIAL_DUNDER_EQ,
    MONOMIAL_DUNDER_NE,
    MONOMIAL_DUNDER_MUL,
    MONOMIAL_DUNDER_TRUEDIV,
    MONOMIAL_DUNDER_FLOORDIV,
    MONOMIAL_DUNDER_POW,
    MONOMIAL_GCD,
    MONOMIAL_LCM,
    MONOMIAL_MUL,
    MONOMIAL_LDIV,
    MONOMIAL_DIV,
    MONOMIAL_POW,
    MONOMIAL_GCD_METHOD,
    MONOMIAL_LCM_METHOD,
    MONOMIAL_DEG,
}

pub static CLASS: class::ClassSpec = class::ClassSpec {
    key: "sympy.polys.monomials.Monomial",
    name: "Monomial",
    module: MODULE,
    properties: &[],
    methods: &[
        &MONOMIAL_DUNDER_INIT,
        &MONOMIAL_REBUILD,
        &MONOMIAL_DUNDER_LEN,
        &MONOMIAL_DUNDER_ITER,
        &MONOMIAL_DUNDER_GETITEM,
        &MONOMIAL_DUNDER_HASH,
        &MONOMIAL_DUNDER_STR,
        &MONOMIAL_AS_EXPR,
        &MONOMIAL_DUNDER_EQ,
        &MONOMIAL_DUNDER_NE,
        &MONOMIAL_DUNDER_MUL,
        &MONOMIAL_DUNDER_TRUEDIV,
        &MONOMIAL_DUNDER_FLOORDIV,
        &MONOMIAL_DUNDER_POW,
        &MONOMIAL_GCD,
        &MONOMIAL_LCM,
    ],
};
pub static SHAPE: class::Shape = class::Shape {
    class: &CLASS,
    mro: &[&super::slot_pickle9::CLASS],
    layout: class::Layout::Slots {
        names: &["exponents", "gens"],
        dict: false,
    },
};
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}

/// `monomial_mul(A, B)`
pub static MONOMIAL_MUL: Op = Op::function(
    "monomial_mul",
    "sympy.polys.monomials.monomial_mul",
    &[pos("A", Ty::Any), pos("B", Ty::Any)],
    Ty::Any,
    monomial_mul,
)
.borrow_objects()
.fast(Fast::Dense(DenseFast::MonomialMul));

pub fn monomial_mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    zip_apply(c, &a.value(0), &a.value(1), |x, y| {
        crate::raw_ops::binary(c, crate::Arith::Add, &x, &y)
    })
}

/// `monomial_ldiv(A, B)`
pub static MONOMIAL_LDIV: Op = Op::function(
    "monomial_ldiv",
    "sympy.polys.monomials.monomial_ldiv",
    &[pos("A", Ty::Any), pos("B", Ty::Any)],
    Ty::Any,
    monomial_ldiv,
)
.borrow_objects();

pub fn monomial_ldiv(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    zip_apply(c, &a.value(0), &a.value(1), |x, y| {
        crate::raw_ops::binary(c, crate::Arith::Sub, &x, &y)
    })
}

/// `monomial_div(A, B)`
pub static MONOMIAL_DIV: Op = Op::function(
    "monomial_div",
    "sympy.polys.monomials.monomial_div",
    &[pos("A", Ty::Any), pos("B", Ty::Any)],
    Ty::Any,
    monomial_div,
)
.borrow_objects();

pub fn monomial_div(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let result = helper(
        c,
        "monomial_ldiv",
        vec![a.value(0), a.value(1)],
        &MONOMIAL_LDIV,
    )?;
    let iterator = iter::of(c, &result)?;
    while let Some(e) = c.host.next_object(&iterator)? {
        if !c.host.compare(">=", &e, &Value::int(0))? {
            return Ok(Value::None);
        }
    }
    let iterator = iter::of(c, &result)?;
    let mut out = vec![];
    while let Some(e) = c.host.next_object(&iterator)? {
        out.push(e);
    }
    Ok(Value::Tuple(out))
}

/// `monomial_pow(A, n)`
pub static MONOMIAL_POW: Op = Op::function(
    "monomial_pow",
    "sympy.polys.monomials.monomial_pow",
    &[pos("A", Ty::Any), pos("n", Ty::Int)],
    Ty::Any,
    monomial_pow,
)
.borrow_objects();

pub fn monomial_pow(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let iterator = iter::of(c, &a.value(0))?;
    let n = a.value(1);
    let mut out = vec![];
    while let Some(e) = c.host.next_object(&iterator)? {
        out.push(crate::raw_ops::binary(c, crate::Arith::Mul, &e, &n)?);
    }
    Ok(Value::Tuple(out))
}

/// `monomial_gcd(A, B)`
pub static MONOMIAL_GCD_METHOD: Op = Op::function(
    "monomial_gcd",
    "sympy.polys.monomials.monomial_gcd",
    &[pos("A", Ty::Any), pos("B", Ty::Any)],
    Ty::Any,
    monomial_gcd_method,
)
.borrow_objects();

pub fn monomial_gcd_method(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    zip_apply(c, &a.value(0), &a.value(1), |x, y| {
        Ok(if c.host.compare("<", &y, &x)? { y } else { x })
    })
}

/// `monomial_lcm(A, B)`
pub static MONOMIAL_LCM_METHOD: Op = Op::function(
    "monomial_lcm",
    "sympy.polys.monomials.monomial_lcm",
    &[pos("A", Ty::Any), pos("B", Ty::Any)],
    Ty::Any,
    monomial_lcm_method,
)
.borrow_objects()
.fast(Fast::Dense(DenseFast::MonomialLcm));

pub fn monomial_lcm_method(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    zip_apply(c, &a.value(0), &a.value(1), |x, y| {
        Ok(if c.host.compare(">", &y, &x)? { y } else { x })
    })
}

// Existing tuple arithmetic moved out of the Python adapter; no receiver
// state is copied into a monomial-specific record.
pub fn zip_apply(
    c: &Ctx<'_>,
    left: &Value,
    right: &Value,
    mut f: impl FnMut(Value, Value) -> Result<Value>,
) -> Result<Value> {
    let left = iter::of(c, left)?;
    let right = iter::of(c, right)?;
    let mut out = vec![];
    while let Some(x) = c.host.next_object(&left)? {
        let Some(y) = c.host.next_object(&right)? else {
            break;
        };
        out.push(f(x, y)?);
    }
    Ok(Value::Tuple(out))
}
pub fn helper(c: &Ctx<'_>, name: &'static str, args: Vec<Value>, op: &'static Op) -> Result<Value> {
    base::call_helper(c, MODULE, name, args, |c, args| {
        op.run(
            c,
            &crate::bind(op, args, std::iter::empty::<(&str, Value)>())?,
        )
    })
}
pub fn other_exponents(c: &Ctx<'_>, other: &Value) -> Result<Option<Value>> {
    let cls = base::global_value(
        c,
        MODULE,
        "Monomial",
        Value::ClassIdentity(CLASS.identity()),
    )?;
    let is_monomial = if !c.host.exports_containers()
        && let Some(state) = crate::object::instance::of(other)
        && let Value::ClassIdentity(base) = &cls
    {
        crate::class_identity::Identity::is_subclass(
            &crate::object::instance::class(&state)?,
            base,
        )?
    } else {
        c.host.instance_of(other, &cls)?
    };
    if is_monomial {
        return attr::get(c, other, "exponents").map(Some);
    }
    if matches!(other, Value::Tuple(_))
        || c.host
            .instance_of(other, &Value::Class("builtins.tuple".into()))?
        || c.host.instance_of(other, &Value::Class("Tuple".into()))?
    {
        return Ok(Some(
            if !c.host.exports_containers() && matches!(other, Value::Expr(_)) {
                // Decode the immutable symbolic Tuple's existing sequence layout.
                Value::Tuple(iter::items(c, other)?)
            } else {
                other.clone()
            },
        ));
    }
    Ok(None)
}

/// `monomial_deg(M)`
pub static MONOMIAL_DEG: Op = Op::function(
    "monomial_deg",
    "sympy.polys.monomials.monomial_deg",
    &[pos("M", Ty::Any)],
    Ty::Any,
    monomial_deg,
)
.borrow_objects();

pub fn monomial_deg(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let iterator = iter::of(c, &a.value(0))?;
    let mut total = Value::int(0);
    while let Some(item) = c.host.next_object(&iterator)? {
        total = crate::raw_ops::binary(c, crate::Arith::Add, &total, &item)?;
    }
    Ok(total)
}
