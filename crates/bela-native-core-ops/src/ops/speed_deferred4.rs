//! Previously speed-deferred operations using shared integer/logic kernels.
use crate::{
    Value,
    bind::Args,
    context::Ctx,
    error::{NativeError, Result},
    op::{Lit, Op, Ty, opt, pos, varargs, varkw},
};
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Signed, ToPrimitive, Zero};
use bela_core::{Error, Integer};
use bela_logic::prelude::BoolalgAnfContext as _;
fn ve(s: impl Into<String>) -> NativeError {
    Error::InvalidArgument(s.into()).into()
}
fn vi(n: BigInt) -> Value {
    Value::Int(Integer::from_big(n))
}
fn ai(c: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    // An exact `int` (never a bool) is its own value: no failing bool
    // extraction, `__index__` probe or `int()` call.
    if let Value::Foreign(_) = v
        && let Some(i) = c.host.exact_integer(v)?
    {
        return Ok(i.to_big());
    }
    if matches!(v, Value::Bool(_))
        || matches!(v, Value::Foreign(_)) && c.host.strict_bool(v, "n").is_ok()
    {
        return Err(ve(format!("{} is not an integer", c.host.to_str(v)?)));
    }
    crate::integer_input::as_int(c, v)
}
fn ints(c: &Ctx<'_>, a: &Args) -> Result<Vec<BigInt>> {
    if a.varargs.len() < 2 {
        return Err(Error::Type(format!(
            "{}() takes at least 2 arguments ({} given)",
            a.op.name,
            a.varargs.len()
        ))
        .into());
    }
    a.varargs.iter().map(|v| ai(c, v)).collect()
}
fn ilcm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(vi(ints(c, a)?.iter().fold(BigInt::one(), |g, n| g.lcm(n))))
}
fn lehmer(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(vi(ai(c, &a.value(0))?.gcd(&ai(c, &a.value(1))?)))
}
fn igcdex(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (x, y, g) = bela_ntheory::util::igcdex(&ai(c, &a.value(0))?, &ai(c, &a.value(1))?);
    Ok(Value::Tuple(vec![vi(x), vi(y), vi(g)]))
}
fn nthroot(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let y = ai(c, &a.value(0))?;
    let n = ai(c, &a.value(1))?;
    if y.is_negative() {
        return Err(ve("y must be nonnegative"));
    }
    if n < BigInt::one() {
        return Err(ve("n must be positive"));
    }
    let (r, exact) = if y <= BigInt::one() || n.is_one() {
        (y, true)
    } else if n > BigInt::from(y.bits()) {
        (BigInt::one(), false)
    } else {
        bela_ntheory::integer_nthroot(&y, n.to_u32().ok_or_else(|| ve("n is too large"))?)
    };
    Ok(Value::Tuple(vec![vi(r), Value::Bool(exact)]))
}
fn ilog(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (e, b) =
        bela_ntheory::util::integer_log(&ai(c, &a.value(0))?, &ai(c, &a.value(1))?).map_err(ve)?;
    Ok(Value::Tuple(vec![Value::int_u64(e), Value::Bool(b)]))
}
fn isqrt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = a.value(0);
    if c.host.compare("<", &v, &Value::int(0))? {
        return Err(ve("n must be nonnegative"));
    }
    Ok(vi(bela_ntheory::util::isqrt(&c.host.int(&v)?.to_big())))
}
fn digits(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = a.value(0);
    let b = a.value(1);
    // Exact ints: the same steps natively (`b < 0`, `not n`, `abs(n)`).
    if let (Some(ni), Some(bi)) = (c.host.exact_integer(&n)?, c.host.exact_integer(&b)?) {
        let (ni, bi) = (ni.to_big(), bi.to_big());
        if bi.is_negative() {
            return Err(ve("base must be int greater than 1"));
        }
        if ni.is_zero() {
            return Ok(Value::int(1));
        }
        let (e, _) = bela_ntheory::util::integer_log(&ni.abs(), &bi).map_err(ve)?;
        return Ok(Value::int_u64(1 + e));
    }
    if c.host.compare("<", &b, &Value::int(0))? {
        return Err(ve("base must be int greater than 1"));
    }
    if !c.host.truthy(&n)? {
        return Ok(Value::int(1));
    }
    let absolute = match &n {
        Value::Bool(b) => Value::int(i64::from(*b)),
        Value::Int(i) => vi(i.to_big().abs()),
        Value::Float(f) => Value::Float(f.abs()),
        Value::Expr(e) => Value::Expr(
            c.core
                .func(bela_core::Func::Abs, std::slice::from_ref(e))?,
        ),
        Value::Foreign(_) if c.host.has_attr(&n, "__abs__") => {
            c.host
                .call_method_preserving(&n, "__abs__", vec![], vec![])?
        }
        _ => {
            return Err(Error::Type(format!(
                "bad operand type for abs(): '{}'",
                c.host.type_name(&n)
            ))
            .into());
        }
    };
    let n = ai(c, &absolute)?;
    let (e, _) = bela_ntheory::util::integer_log(&n, &ai(c, &b)?).map_err(ve)?;
    Ok(Value::int_u64(1 + e))
}
fn trailing(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if !c.host.truthy(&a.value(0))? {
        return Ok(Value::int(0));
    }
    let n = c.host.int(&a.value(0))?.to_big();
    // `bit_scan1(int(n))`: None for a nonzero `n` whose int is 0 (`0.5`).
    Ok(n.trailing_zeros().map_or(Value::None, Value::int_u64))
}
fn mod_inverse(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let x = a.value(0);
    let m = a.value(1);
    let integers = ai(c, &x).and_then(|x| ai(c, &m).map(|m| (x, m)));
    if let Err(error) = &integers {
        let value_error = crate::exception_class(error) == Some("ValueError")
            || matches!(error, NativeError::Core(Error::Foreign(f))
                if f.kind() == bela_core::foreign::ExceptionKind::Value);
        if !value_error {
            return Err(integers.unwrap_err());
        }
    }
    if let Ok((x, m)) = integers {
        if m.abs() != BigInt::one() {
            let (s, _, g) = bela_ntheory::util::igcdex(&x, &m);
            if g.is_one() {
                return Ok(vi(s.mod_floor(&m)));
            }
        }
    } else {
        let x = c.sympify_expr(&x)?;
        let m = c.sympify_expr(&m)?;
        if !(bela_core::assume::is_number(&x) && bela_core::assume::is_number(&m)) {
            return Err(Error::Type("\nExpected numbers for arguments; symbolic `mod_inverse` is not\nimplemented but symbolic expressions can be handled with the similar\nfunction, sympy.polys.polytools.invert".into()).into());
        }
        match bela_core::assume::ask(
            &c.core.sub(&m, &c.core.one())?,
            bela_core::assume::Fact::Positive,
        ) {
            Some(true) => return Ok(Value::Expr(c.core.div(&c.core.one(), &x)?)),
            None => return Err(ve(format!("m > 1 did not evaluate; try to simplify {}", m))),
            _ => {}
        }
    }
    Err(ve(format!(
        "inverse of {} (mod {}) does not exist",
        c.host.to_str(&x)?,
        c.host.to_str(&m)?
    )))
}
fn fuzzy_bool(c: &Ctx<'_>, v: &Value) -> Result<Option<bool>> {
    if v.is_none() || c.host.same_object(v, &Value::None) {
        return Ok(None);
    }
    if let Value::Expr(e) = v {
        match e.node() {
            bela_core::Node::Special(bela_core::Special::True) => return Ok(Some(true)),
            bela_core::Node::Special(bela_core::Special::False) => return Ok(Some(false)),
            _ => {}
        }
    }
    // Tuple membership compares each stored bool first, including builtin
    // numeric reflected-dispatch rules; v == True can call a different slot.
    let booleans = Value::Tuple(vec![Value::Bool(true), Value::Bool(false)]);
    if crate::object::slot::contains(c, &booleans, v)? {
        return Ok(Some(c.host.truthy(v)?));
    }
    Ok(None)
}
fn fuzzy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = a.op.name;
    if name == "fuzzy_bool" {
        return Ok(fuzzy_bool(c, &a.value(0))?.map_or(Value::None, Value::Bool));
    }
    if name == "fuzzy_not" {
        return Ok(
            if a.value(0).is_none() || c.host.same_object(&a.value(0), &Value::None) {
                Value::None
            } else {
                Value::Bool(!c.host.truthy(&a.value(0))?)
            },
        );
    }
    let items = c.host.iterator(&a.value(0))?;
    let mut unknown = false;
    let mut parity = false;
    while let Some(v) = c.host.next_object(&items)? {
        let b = fuzzy_bool(c, &v)?;
        match name {
            "fuzzy_and" | "fuzzy_nand" => {
                if b == Some(false) {
                    return Ok(Value::Bool(name == "fuzzy_nand"));
                } else {
                    unknown |= b.is_none();
                }
            }
            "fuzzy_or" => {
                if b == Some(true) {
                    return Ok(Value::Bool(true));
                } else {
                    unknown |= b.is_none();
                }
            }
            _ => {
                if b.is_none() {
                    return Ok(Value::None);
                }
                parity ^= b.unwrap();
            }
        }
    }
    Ok(if unknown {
        Value::None
    } else {
        Value::Bool(match name {
            "fuzzy_and" => true,
            "fuzzy_nand" | "fuzzy_or" => false,
            _ => parity,
        })
    })
}
pub static S0: Op = Op::function(
    "ilcm",
    "sympy.core.intfunc.ilcm",
    &[varargs("args", Ty::Any)],
    Ty::Any,
    ilcm,
)
.borrow_objects();
pub static S1: Op = Op::function(
    "igcd_lehmer",
    "sympy.core.intfunc.igcd_lehmer",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    lehmer,
)
.borrow_objects();
pub static S2: Op = Op::function(
    "igcdex",
    "sympy.core.intfunc.igcdex",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    igcdex,
)
.borrow_objects();
pub static S3: Op = Op::function(
    "integer_nthroot",
    "sympy.core.intfunc.integer_nthroot",
    &[pos("y", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    nthroot,
)
.borrow_objects();
pub static S4: Op = Op::function(
    "integer_log",
    "sympy.core.intfunc.integer_log",
    &[pos("n", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    ilog,
)
.borrow_objects();
pub static S5: Op = Op::function(
    "isqrt",
    "sympy.core.intfunc.isqrt",
    &[pos("n", Ty::Any)],
    Ty::Any,
    isqrt,
)
.borrow_objects();
pub static S6: Op = Op::function(
    "num_digits",
    "sympy.core.intfunc.num_digits",
    &[pos("n", Ty::Any), opt("base", Ty::Any, Lit::Int(10))],
    Ty::Any,
    digits,
)
.borrow_objects();
pub static S7: Op = Op::function(
    "trailing",
    "sympy.core.intfunc.trailing",
    &[pos("n", Ty::Any)],
    Ty::Any,
    trailing,
)
.borrow_objects();
pub static S8: Op = Op::function(
    "mod_inverse",
    "sympy.core.intfunc.mod_inverse",
    &[pos("a", Ty::Any), pos("m", Ty::Any)],
    Ty::Any,
    mod_inverse,
)
.borrow_objects();
pub static S9: Op = Op::function(
    "fuzzy_bool",
    "sympy.core.logic.fuzzy_bool",
    &[pos("x", Ty::Any)],
    Ty::Any,
    fuzzy,
)
.borrow_objects();
pub static S10: Op = Op::function(
    "fuzzy_not",
    "sympy.core.logic.fuzzy_not",
    &[pos("v", Ty::Any)],
    Ty::Any,
    fuzzy,
)
.borrow_objects();
pub static S11: Op = Op::function(
    "fuzzy_and",
    "sympy.core.logic.fuzzy_and",
    &[pos("args", Ty::Any)],
    Ty::Any,
    fuzzy,
)
.borrow_objects();
pub static S12: Op = Op::function(
    "fuzzy_or",
    "sympy.core.logic.fuzzy_or",
    &[pos("args", Ty::Any)],
    Ty::Any,
    fuzzy,
)
.borrow_objects();
pub static S13: Op = Op::function(
    "fuzzy_xor",
    "sympy.core.logic.fuzzy_xor",
    &[pos("args", Ty::Any)],
    Ty::Any,
    fuzzy,
)
.borrow_objects();
pub static S14: Op = Op::function(
    "fuzzy_nand",
    "sympy.core.logic.fuzzy_nand",
    &[pos("args", Ty::Any)],
    Ty::Any,
    fuzzy,
)
.borrow_objects();

fn identity(_c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(a.value(0))
}
fn anf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(
        c.core.to_anf(&a.basic(c, 0)?, a.truthy(c, 1)?)?,
    ))
}
fn class_key(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (i, j) = match a.op.receiver {
        Some("Add") => (3, 1),
        Some("Atom") => (2, 0),
        Some("Mul") => (3, 0),
        Some("Number") => (1, 0),
        Some("Pow") => (3, 2),
        _ => (5, 0),
    };
    let name = if a.op.receiver == Some("Number") {
        Value::Str("Number".into())
    } else {
        match a.value(0) {
            Value::Class(name) => Value::Str(name.rsplit('.').next().unwrap_or(&name).into()),
            v => c.host.get_attr(&v, "__name__")?,
        }
    };
    Ok(Value::Tuple(vec![Value::int(i), Value::int(j), name]))
}
pub static S15: Op = Op::method(
    "Add.class_key",
    "sympy.core.add.Add.class_key",
    "Add",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    class_key,
)
.classmethod();
pub static S16: Op = Op::method(
    "Atom.class_key",
    "sympy.core.basic.Atom.class_key",
    "Atom",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    class_key,
)
.classmethod();
pub static S17: Op = Op::method(
    "Basic.class_key",
    "sympy.core.basic.Basic.class_key",
    "Basic",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    class_key,
)
.classmethod();
pub static S18: Op = Op::method(
    "Mul.class_key",
    "sympy.core.mul.Mul.class_key",
    "Mul",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    class_key,
)
.classmethod();
pub static S19: Op = Op::method(
    "Number.class_key",
    "sympy.core.numbers.Number.class_key",
    "Number",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    class_key,
)
.classmethod();
pub static S20: Op = Op::method(
    "Pow.class_key",
    "sympy.core.power.Pow.class_key",
    "Pow",
    &[pos("cls", Ty::Any)],
    Ty::Any,
    class_key,
)
.classmethod();
pub static S21: Op = Op::method(
    "And.to_anf",
    "sympy.logic.boolalg.And.to_anf",
    "And",
    &[
        pos("self", Ty::Basic),
        opt("deep", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    anf,
);
pub static S22: Op = Op::method(
    "Or.to_anf",
    "sympy.logic.boolalg.Or.to_anf",
    "Or",
    &[
        pos("self", Ty::Basic),
        opt("deep", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    anf,
);
pub static S23: Op = Op::method(
    "Not.to_anf",
    "sympy.logic.boolalg.Not.to_anf",
    "Not",
    &[
        pos("self", Ty::Basic),
        opt("deep", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    anf,
);
pub static S24: Op = Op::method(
    "Equivalent.to_anf",
    "sympy.logic.boolalg.Equivalent.to_anf",
    "Equivalent",
    &[
        pos("self", Ty::Basic),
        opt("deep", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    anf,
);
pub static S25: Op = Op::method(
    "Implies.to_anf",
    "sympy.logic.boolalg.Implies.to_anf",
    "Implies",
    &[
        pos("self", Ty::Basic),
        opt("deep", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    anf,
);
pub static S26: Op = Op::method(
    "Atom.doit",
    "sympy.core.basic.Atom.doit",
    "Atom",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    identity,
);
pub static S27: Op = Op::method(
    "BooleanAtom.simplify",
    "sympy.logic.boolalg.BooleanAtom.simplify",
    "BooleanAtom",
    &[pos("self", Ty::Any), varargs("a", Ty::Any), varkw("kw")],
    Ty::Any,
    identity,
);
pub static S28: Op = Op::method(
    "BooleanAtom.expand",
    "sympy.logic.boolalg.BooleanAtom.expand",
    "BooleanAtom",
    &[pos("self", Ty::Any), varargs("a", Ty::Any), varkw("kw")],
    Ty::Any,
    identity,
);

pub static PROD: Op = Op::function(
    "prod",
    "sympy.core.mul.prod",
    &[pos("a", Ty::Any), opt("start", Ty::Any, Lit::Int(1))],
    Ty::Any,
    |c, a| {
        let iterator = c.host.iterator(&a.value(0))?;
        let mut result = a.value(1);
        while let Some(item) = c.host.next_object(&iterator)? {
            result = super::polys::elements::operators::binary(
                c,
                super::polys::elements::operators::Arith::Mul,
                &result,
                &item,
            )?;
        }
        Ok(result)
    },
)
.borrow_objects();
pub static LEADING: Op = Op::method(
    "Add.extract_leading_order",
    "sympy.core.add.Add.extract_leading_order",
    "Add",
    &[
        pos("self", Ty::Basic),
        pos("symbols", Ty::Any),
        opt("point", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let symbols = a.value(1);
        let values = if c.host.is_sequence(&symbols)? {
            crate::context::readers::list(c, &symbols)?
        } else {
            vec![symbols]
        };
        let symbols = values
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        let point = a.value(2);
        let default_points = !c.host.truthy(&point)?;
        let mut terms = vec![];
        for term in bela_core::order::sympy_args(&a.basic(c, 0)?) {
            let mut pairs = vec![];
            if default_points {
                pairs.extend(symbols.iter().map(|s| (s.clone(), c.core.zero())));
            } else {
                let iterator = c.host.iterator(&point)?;
                for symbol in &symbols {
                    let Some(value) = c.host.next_object(&iterator)? else {
                        break;
                    };
                    pairs.push((symbol.clone(), c.sympify_expr(&value)?));
                }
            }
            let order = c.core.order(&term, Some(&pairs))?;
            terms.push((term, order));
        }
        Ok(Value::Tuple(
            c.core
                .extract_leading_orders(terms)?
                .into_iter()
                .map(|(term, order)| Value::Tuple(vec![Value::Expr(term), Value::Expr(order)]))
                .collect(),
        ))
    },
)
.borrow_objects();

pub static FACTORS: Op = Op::method(
    "Expr.as_ordered_factors",
    "sympy.core.expr.Expr.as_ordered_factors",
    "Expr",
    &[pos("self", Ty::Any), opt("order", Ty::Any, Lit::None)],
    Ty::Any,
    |_, a| Ok(Value::List(vec![a.value(0)])),
);
