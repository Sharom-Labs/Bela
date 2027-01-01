use crate::{
    Value,
    bind::Args,
    context::{Ctx, Items},
    error::{NativeError, Result},
    op::{Lit, Op, Ty, kwonly, opt, pos, varargs, varkw},
};
use bela_core::{Error, Expr, Func, Integer, Node};
#[allow(unused_imports)]
use bela_sets::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;
#[allow(unused_imports)]
use bela_special::prelude::*;
use num_traits::{ToPrimitive, Zero};
fn ve(s: impl Into<String>) -> NativeError {
    Error::InvalidArgument(s.into()).into()
}
fn f(c: &Ctx<'_>, name: &str, args: &[Expr]) -> Result<Expr> {
    Ok(c.core
        .func(Func::from_name(name).expect("builtin function"), args)?)
}
fn seq(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    let it = c.host.iterator(v)?;
    let mut out = vec![];
    while let Some(v) = c.host.next_item(&it)? {
        out.push(v);
    }
    Ok(out)
}
fn exprs(c: &Ctx<'_>, v: &Value) -> Result<Vec<Expr>> {
    seq(c, v)?.iter().map(|v| c.sympify_expr(v)).collect()
}
fn int(c: &Ctx<'_>, v: &Value) -> Result<i64> {
    c.host
        .int(v)?
        .to_i64()
        .ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()).into())
}
fn expr_opt(c: &Ctx<'_>, v: &Value) -> Result<Option<Expr>> {
    if v.is_none() {
        Ok(None)
    } else {
        Ok(Some(c.sympify_expr(v)?))
    }
}
fn e1(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(f(c, "expint", &[c.core.one(), a.expr(c, 0)?])?))
}
fn eijk(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let xs = a
        .varargs
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let eval = a
        .varkw
        .iter()
        .find(|(k, _)| k == "evaluate")
        .map(|(_, v)| c.truthy(v))
        .transpose()?
        .unwrap_or(bela_core::parameters::evaluate());
    Ok(Value::Expr(if eval {
        f(c, "LeviCivita", &xs)?
    } else {
        c.core
            .func_unevaluated(Func::from_name("LeviCivita").unwrap(), &xs)?
    }))
}
fn levi(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let xs = a
        .varargs
        .iter()
        .map(|v| c.sympify_expr(v))
        .collect::<Result<Vec<_>>>()?;
    let mut out = c.core.one();
    let mut factorial = c.core.one();
    for i in 0..xs.len() {
        if i > 0 {
            factorial = c.core.mul([factorial, c.core.integer(i as i64)])?;
        }
        for j in i + 1..xs.len() {
            out = c.core.mul([out, c.core.sub(&xs[j], &xs[i])?])?;
        }
        out = c.core.div(&out, &factorial)?;
    }
    Ok(Value::Expr(out))
}
fn ynm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let xs = (0..4).map(|i| a.expr(c, i)).collect::<Result<Vec<_>>>()?;
    let y = f(c, "Ynm", &xs)?;
    Ok(Value::Expr(f(c, "conjugate", &[y])?))
}
fn bspline(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    c.host.hash_value(&a.value(1))?;
    let d = int(c, &a.value(0))?;
    let knots = exprs(c, &a.value(1))?;
    let n = int(c, &a.value(2))?;
    Ok(Value::Expr(c.core.bspline_basis(
        d,
        &knots,
        n,
        &a.expr(c, 3)?,
    )?))
}
fn bsplines(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let knots = exprs(c, &a.value(1))?;
    Ok(Value::List(
        c.core
            .bspline_basis_set(int(c, &a.value(0))?, &knots, &a.expr(c, 2)?)?
            .into_iter()
            .map(Value::Expr)
            .collect(),
    ))
}
fn spline(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(c.core.interpolating_spline(
        &a.expr(c, 0)?,
        &a.expr(c, 1)?,
        &exprs(c, &a.value(2))?,
        &exprs(c, &a.value(3))?,
    )?))
}
fn jacobi(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(c.core.jacobi_normalized(
        &a.expr(c, 0)?,
        &a.expr(c, 1)?,
        &a.expr(c, 2)?,
        &a.expr(c, 3)?,
    )?))
}
fn jn_zeros(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if c.host.to_str(&a.value(2))? != "sympy" {
        return Err(Error::NotImplemented("Unknown method.".into()).into());
    }
    let k = c.host.index_integer(&a.value(1))?;
    Ok(Value::List(
        c.core
            .jn_zeros(c.host.float(&a.value(0))?, &k, int(c, &a.value(3))?)?
            .into_iter()
            .map(Value::Expr)
            .collect(),
    ))
}
fn fold(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = c.sympify(&a.value(0))?;
    let Value::Expr(e) = v else {
        return Ok(v);
    };
    Ok(Value::Expr(c.core.piecewise_fold(
        &e,
        if a.value(1).is_none() {
            None
        } else {
            Some(c.truthy(&a.value(1))?)
        },
    )?))
}
fn exclusive(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(c.core.piecewise_exclusive(
        &a.expr(c, 0)?,
        a.truthy(c, 1)?,
        a.truthy(c, 2)?,
    )?))
}
fn real_root(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(c, 0)?;
    let n = expr_opt(c, &a.value(1))?;
    let eval = if a.value(2).is_none() {
        bela_core::parameters::evaluate()
    } else {
        a.truthy(c, 2)?
    };
    Ok(Value::Expr(c.core.real_root(&e, n.as_ref(), eval)?))
}
fn unbranched(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Expr(f(
        c,
        "periodic_argument",
        &[a.expr(c, 0)?, c.core.special(bela_core::Special::Infinity)],
    )?))
}
fn polarify(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.expr(c, 0)?;
    let lift = a.truthy(c, 2)?;
    if lift || !a.truthy(c, 1)? {
        return Ok(Value::Expr(c.core.polarify(&e, lift)?));
    }
    let (e, pairs) = c.core.polarify_subs(&e)?;
    Ok(Value::Tuple(vec![
        Value::Expr(e),
        Value::Dict(
            pairs
                .into_iter()
                .map(|(x, y)| (Value::Expr(x), Value::Expr(y)))
                .collect(),
        ),
    ]))
}
fn unpolarify(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = a.value(0);
    if matches!(v, Value::Bool(_)) {
        return Ok(v);
    }
    let mut e = c.sympify_expr(&v)?;
    let subs = a.value(1);
    let mut exponents = a.truthy(c, 2)?;
    if !subs.is_none() {
        let ps = match c.items(&subs)? {
            Some(Items::Mapping(ps)) => ps,
            _ => return Err(Error::Type("expected a substitution mapping".into()).into()),
        };
        let ps = ps
            .iter()
            .map(|(x, y)| Ok((c.sympify_expr(x)?, c.sympify_expr(y)?)))
            .collect::<Result<Vec<_>>>()?;
        e = c.core.subs_dict(&e, &ps)?;
        exponents = false;
    }
    Ok(Value::Expr(c.core.unpolarify(&e, exponents)?))
}
fn match_parts(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (re, im) = c.core.match_real_imag_parts(&a.expr(c, 0)?)?;
    Ok(Value::Tuple(vec![
        re.map_or(Value::None, Value::Expr),
        im.map_or(Value::None, Value::Expr),
    ]))
}
static ISPRIME: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("isprime");
static IS_CARMICHAEL: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("is_carmichael");
static FIND_CARMICHAEL_NUMBERS_IN_RANGE: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("find_carmichael_numbers_in_range");
static FIND_FIRST_N_CARMICHAELS: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("find_first_n_carmichaels");
fn carmichael(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = a.op.name.split('.').next_back().unwrap();
    let (new, since, target, kernel) = match name {
        "is_perfect_square" => (
            "is_perfect_square is just a wrapper around sympy.ntheory.primetest.is_square so use that directly instead.",
            "1.11",
            "deprecated-carmichael-static-methods",
            None,
        ),
        "divides" => (
            "divides can be replaced by directly testing n % p == 0.",
            "1.11",
            "deprecated-carmichael-static-methods",
            None,
        ),
        "is_prime" => (
            "is_prime is just a wrapper around sympy.ntheory.primetest.isprime so use that directly instead.",
            "1.11",
            "deprecated-carmichael-static-methods",
            Some(&ISPRIME),
        ),
        "is_carmichael" => (
            "is_carmichael is just a wrapper around sympy.ntheory.factor_.is_carmichael so use that directly instead.",
            "1.13",
            "deprecated-ntheory-symbolic-functions",
            Some(&IS_CARMICHAEL),
        ),
        "find_carmichael_numbers_in_range" => (
            "find_carmichael_numbers_in_range is just a wrapper around sympy.ntheory.factor_.find_carmichael_numbers_in_range so use that directly instead.",
            "1.13",
            "deprecated-ntheory-symbolic-functions",
            Some(&FIND_CARMICHAEL_NUMBERS_IN_RANGE),
        ),
        _ => (
            "find_first_n_carmichaels is just a wrapper around sympy.ntheory.factor_.find_first_n_carmichaels so use that directly instead.",
            "1.13",
            "deprecated-ntheory-symbolic-functions",
            Some(&FIND_FIRST_N_CARMICHAELS),
        ),
    };
    c.host.deprecation_warning(new, since, target, 2)?;
    if let Some(k) = kernel {
        return (k.kernel)(c, a);
    }
    if name == "is_perfect_square" {
        let n = crate::integer_input::as_int(c, &a.value(0))?;
        return Ok(Value::Bool(
            n >= num_bigint::BigInt::zero() && bela_ntheory::util::isqrt(&n).pow(2) == n,
        ));
    }
    let p = a.expr(c, 0)?;
    let n = a.expr(c, 1)?;
    Ok(Value::Bool(c.core.number_mod_op(&n, &p)?.is_zero()))
}
// SymPy's `_stirling1`/`_stirling2` build `row = [0, 1] + [0]*(k - 1)` and
// return `row[k]`: for a negative `k` the loop is empty and Python indexing
// reads the two seed entries (`k = -1` is 1, `k = -2` is 0) or raises.
fn stirling_seed_row(k: &num_bigint::BigInt) -> Result<num_bigint::BigInt> {
    match k.to_i64() {
        Some(-1) => Ok(1.into()),
        Some(-2) => Ok(0.into()),
        _ => Err(Error::Index("list index out of range".into()).into()),
    }
}

// A count, or the error that ended it: the work limit, an interrupt, or a size
// that no memory holds.
fn counted(count: Option<num_bigint::BigInt>) -> Result<num_bigint::BigInt> {
    if let Some(count) = count {
        return Ok(count);
    }
    bela_core::recursion::go_on()?;
    Err(crate::NativeError::Memory)
}

// SymPy's `_eval_stirling2(n, k)` for any integers with `k <= n` (`n` is
// negative for a reduced number with a large `d`).
fn stirling2_py(n: &num_bigint::BigInt, k: &num_bigint::BigInt) -> Result<num_bigint::BigInt> {
    use num_bigint::BigInt;
    let one = BigInt::from(1);
    if n.is_zero() && k.is_zero() {
        return Ok(one);
    }
    if n.is_zero() || k.is_zero() {
        return Ok(BigInt::zero());
    }
    if n == k || *k == one {
        return Ok(one);
    }
    if *k == n - 1 {
        return Ok(n * (n - 1) / 2);
    }
    if k.sign() == num_bigint::Sign::Minus {
        return stirling_seed_row(k);
    }
    let (n, k) = (
        n.to_u64().ok_or_else(|| ve("n too large"))?,
        k.to_u64().ok_or_else(|| ve("k too large"))?,
    );
    counted(bela_core::comb_count::stirling(n, k, false))
}

// SymPy's `_eval_stirling1(n, k)` for `0 <= n` and `k <= n`.
fn stirling1_py(n: &num_bigint::BigInt, k: &num_bigint::BigInt) -> Result<num_bigint::BigInt> {
    use num_bigint::BigInt;
    if k.sign() == num_bigint::Sign::Minus {
        // n == 0, or the special values k = n - 1, n - 2, n - 3 (n < 3: all 0)
        if n.is_zero() || *k >= n - 3 {
            return Ok(BigInt::zero());
        }
        return stirling_seed_row(k);
    }
    let (n, k) = (
        n.to_u64().ok_or_else(|| ve("n too large"))?,
        k.to_u64().ok_or_else(|| ve("k too large"))?,
    );
    counted(bela_core::comb_count::stirling(n, k, true))
}

fn stirling(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = crate::integer_input::as_int(c, &a.value(0))?;
    let k = crate::integer_input::as_int(c, &a.value(1))?;
    if n < num_bigint::BigInt::zero() {
        return Err(ve("n must be nonnegative"));
    }
    if k > n {
        return Ok(Value::Expr(c.core.zero()));
    }
    let d = a.value(2);
    let signed = a.truthy(c, 4)?;
    let v = if c.truthy(&d)? {
        let d = num_bigint::BigInt::from(int(c, &d)?);
        if k < d {
            // The first d items are in d different sets.
            num_bigint::BigInt::from(u8::from(n == k))
        } else {
            stirling2_py(&(&n - &d + 1), &(&k - &d + 1))?
        }
    } else if signed {
        let v = stirling1_py(&n, &k)?;
        if ((&n - &k) % 2u8).is_zero() { v } else { -v }
    } else {
        match int(c, &a.value(3))? {
            1 => stirling1_py(&n, &k)?,
            2 => stirling2_py(&n, &k)?,
            _ => return Err(ve(format!("kind must be 1 or 2, not {k}"))),
        }
    };
    Ok(Value::Expr(c.core.integer(Integer::from_big(v))))
}

pub static F0: Op = Op::function(
    "E1",
    "sympy.functions.special.error_functions.E1",
    &[pos("z", Ty::Any)],
    Ty::Any,
    e1,
);

pub static F1: Op = Op::function(
    "Eijk",
    "sympy.functions.special.tensor_functions.Eijk",
    &[varargs("args", Ty::Any), varkw("kwargs")],
    Ty::Any,
    eijk,
);

pub static F2: Op = Op::function(
    "Ynm_c",
    "sympy.functions.special.spherical_harmonics.Ynm_c",
    &[
        pos("n", Ty::Any),
        pos("m", Ty::Any),
        pos("theta", Ty::Any),
        pos("phi", Ty::Any),
    ],
    Ty::Any,
    ynm,
);

pub static F3: Op = Op::function(
    "bspline_basis",
    "sympy.functions.special.bsplines.bspline_basis",
    &[
        pos("d", Ty::Any),
        pos("knots", Ty::Any),
        pos("n", Ty::Any),
        pos("x", Ty::Any),
    ],
    Ty::Any,
    bspline,
);

pub static F4: Op = Op::function(
    "bspline_basis_set",
    "sympy.functions.special.bsplines.bspline_basis_set",
    &[pos("d", Ty::Any), pos("knots", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    bsplines,
);

pub static F5: Op = Op::function(
    "interpolating_spline",
    "sympy.functions.special.bsplines.interpolating_spline",
    &[
        pos("d", Ty::Any),
        pos("x", Ty::Any),
        pos("X", Ty::Any),
        pos("Y", Ty::Any),
    ],
    Ty::Any,
    spline,
);

pub static F6: Op = Op::function(
    "jacobi_normalized",
    "sympy.functions.special.polynomials.jacobi_normalized",
    &[
        pos("n", Ty::Any),
        pos("a", Ty::Any),
        pos("b", Ty::Any),
        pos("x", Ty::Any),
    ],
    Ty::Any,
    jacobi,
);

pub static F7: Op = Op::function(
    "jn_zeros",
    "sympy.functions.special.bessel.jn_zeros",
    &[
        pos("n", Ty::Any),
        pos("k", Ty::Any),
        opt("method", Ty::Any, Lit::Str("sympy")),
        opt("dps", Ty::Any, Lit::Int(15)),
    ],
    Ty::Any,
    jn_zeros,
);

pub static F8: Op = Op::function(
    "piecewise_exclusive",
    "sympy.functions.elementary.piecewise.piecewise_exclusive",
    &[
        pos("expr", Ty::Any),
        kwonly("skip_nan", Ty::Any, Lit::Bool(false)),
        kwonly("deep", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    exclusive,
);

pub static F9: Op = Op::function(
    "piecewise_fold",
    "sympy.functions.elementary.piecewise.piecewise_fold",
    &[
        pos("expr", Ty::Any),
        opt("evaluate", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    fold,
);

pub static F10: Op = Op::function(
    "polarify",
    "sympy.functions.elementary.complexes.polarify",
    &[
        pos("eq", Ty::Any),
        opt("subs", Ty::Any, Lit::Bool(true)),
        opt("lift", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    polarify,
);

pub static F11: Op = Op::function(
    "real_root",
    "sympy.functions.elementary.miscellaneous.real_root",
    &[
        pos("arg", Ty::Any),
        opt("n", Ty::Any, Lit::None),
        opt("evaluate", Ty::Any, Lit::None),
    ],
    Ty::Any,
    real_root,
);

pub static F12: Op = Op::function(
    "unbranched_argument",
    "sympy.functions.elementary.complexes.unbranched_argument",
    &[pos("arg", Ty::Any)],
    Ty::Any,
    unbranched,
);

pub static F13: Op = Op::function(
    "unpolarify",
    "sympy.functions.elementary.complexes.unpolarify",
    &[
        pos("eq", Ty::Any),
        opt("subs", Ty::Any, Lit::None),
        opt("exponents_only", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    unpolarify,
);

pub static F14: Op = Op::function(
    "stirling",
    "sympy.functions.combinatorial.numbers.stirling",
    &[
        pos("n", Ty::Any),
        pos("k", Ty::Any),
        opt("d", Ty::Any, Lit::None),
        opt("kind", Ty::Any, Lit::Int(2)),
        opt("signed", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    stirling,
);

pub static F15: Op = Op::function(
    "match_real_imag",
    "sympy.functions.elementary.exponential.match_real_imag",
    &[pos("expr", Ty::Any)],
    Ty::Any,
    match_parts,
);

pub static F16: Op = Op::function(
    "eval_levicivita",
    "sympy.functions.special.tensor_functions.eval_levicivita",
    &[varargs("args", Ty::Any)],
    Ty::Any,
    levi,
);

pub static F17: Op = Op::method(
    "carmichael.is_perfect_square",
    "sympy.functions.combinatorial.numbers.carmichael.is_perfect_square",
    "carmichael",
    &[pos("n", Ty::Any)],
    Ty::Any,
    carmichael,
)
.foreign_receiver(crate::kernel::foreign_receiver)
.staticmethod();

pub static F18: Op = Op::method(
    "carmichael.divides",
    "sympy.functions.combinatorial.numbers.carmichael.divides",
    "carmichael",
    &[pos("p", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    carmichael,
)
.foreign_receiver(crate::kernel::foreign_receiver)
.staticmethod();

pub static F19: Op = Op::method(
    "carmichael.is_prime",
    "sympy.functions.combinatorial.numbers.carmichael.is_prime",
    "carmichael",
    &[pos("n", Ty::Any)],
    Ty::Any,
    carmichael,
)
.foreign_receiver(crate::kernel::foreign_receiver)
.staticmethod();

pub static F20: Op = Op::method(
    "carmichael.is_carmichael",
    "sympy.functions.combinatorial.numbers.carmichael.is_carmichael",
    "carmichael",
    &[pos("n", Ty::Any)],
    Ty::Any,
    carmichael,
)
.foreign_receiver(crate::kernel::foreign_receiver)
.staticmethod();

pub static F21: Op = Op::method(
    "carmichael.find_carmichael_numbers_in_range",
    "sympy.functions.combinatorial.numbers.carmichael.find_carmichael_numbers_in_range",
    "carmichael",
    &[pos("x", Ty::Any), pos("y", Ty::Any)],
    Ty::Any,
    carmichael,
)
.foreign_receiver(crate::kernel::foreign_receiver)
.staticmethod();

pub static F22: Op = Op::method(
    "carmichael.find_first_n_carmichaels",
    "sympy.functions.combinatorial.numbers.carmichael.find_first_n_carmichaels",
    "carmichael",
    &[pos("n", Ty::Any)],
    Ty::Any,
    carmichael,
)
.foreign_receiver(crate::kernel::foreign_receiver)
.staticmethod();

fn deep(c: &Ctx<'_>, a: &Args) -> Result<bool> {
    a.varkw
        .iter()
        .find(|(k, _)| k == "deep")
        .map(|(_, v)| c.truthy(v))
        .transpose()
        .map(|v| v.unwrap_or(true))
}
fn piecewise_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(c, 0)?;
    let mut pairs = vec![];
    let deep = deep(c, a)?;
    for p in e.args() {
        let (mut x, mut cond) = (p.args()[0].clone(), p.args()[1].clone());
        if deep {
            let n = c.core.doit(&x)?;
            if n != e {
                x = n;
            }
            cond = c.core.doit(&cond)?;
        }
        pairs.push(c.core.expr_cond_pair_new(&x, &cond)?);
    }
    Ok(Value::Expr(f(c, "Piecewise", &pairs)?))
}
fn piecewise_integrate(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(c, 0)?;
    // C dispatches on the name: another receiver lacks the method.
    if !matches!(e.node(), Node::Func(Func::Piecewise, _)) {
        return Err(bela_core::Error::Attribute(format!(
            "'{}' object has no attribute 'piecewise_integrate'",
            c.host.type_name(&a.value(0))
        ))
        .into());
    }
    let mut pairs = vec![];
    let op = &crate::ops::concrete::INTEGRATE;
    for p in e.args() {
        let args = crate::bind::bind(
            op,
            vec![Value::Expr(p.args()[0].clone()), a.value(1)],
            a.varkw.clone(),
        )?;
        let x = c.basic(&op.run(c, &args)?)?;
        pairs.push(c.core.expr_cond_pair_new(&x, &p.args()[1])?);
    }
    Ok(Value::Expr(f(c, "Piecewise", &pairs)?))
}
fn beta_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(c, 0)?;
    let xs = e.args();
    // `self.args[0]` of an atom receiver.
    let Some(x0) = xs.first() else {
        return Err(bela_core::Error::Index("tuple index out of range".into()).into());
    };
    let (mut x, mut y) = (x0.clone(), xs.get(1).unwrap_or(x0).clone());
    if deep(c, a)? {
        x = c.core.doit(&x)?;
        y = c.core.doit(&y)?;
    }
    Ok(Value::Expr(c.core.beta_doit(&e, &x, &y)?))
}
fn sign_doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(c, 0)?;
    let s = c.core.doit(&e)?;
    if s == e && e.args().is_empty() {
        // `self.args[0]` of an atom receiver.
        return Err(bela_core::Error::Index("tuple index out of range".into()).into());
    }
    if s == e && bela_core::assume::ask(&e.args()[0], bela_core::assume::Fact::Zero) == Some(false)
    {
        let x = &e.args()[0];
        return Ok(Value::Expr(
            c.core.div(x, &f(c, "Abs", std::slice::from_ref(x))?)?,
        ));
    }
    Ok(Value::Expr(s))
}

pub static M0: Op = Op::method(
    "Piecewise.doit",
    "sympy.functions.elementary.piecewise.Piecewise.doit",
    "Piecewise",
    &[pos("self", Ty::Basic), varkw("hints")],
    Ty::Any,
    piecewise_doit,
)
.foreign_receiver(crate::kernel::foreign_receiver);

pub static M1: Op = Op::method(
    "Piecewise.piecewise_integrate",
    "sympy.functions.elementary.piecewise.Piecewise.piecewise_integrate",
    "Piecewise",
    &[pos("self", Ty::Basic), pos("x", Ty::Any), varkw("kwargs")],
    Ty::Any,
    piecewise_integrate,
)
.foreign_receiver(crate::kernel::foreign_receiver);

pub static M2: Op = Op::method(
    "beta.doit",
    "sympy.functions.special.beta_functions.beta.doit",
    "beta",
    &[pos("self", Ty::Basic), varkw("hints")],
    Ty::Any,
    beta_doit,
)
.foreign_receiver(crate::kernel::foreign_receiver);

pub static M3: Op = Op::method(
    "sign.doit",
    "sympy.functions.elementary.complexes.sign.doit",
    "sign",
    &[pos("self", Ty::Basic), varkw("hints")],
    Ty::Any,
    sign_doit,
)
.foreign_receiver(crate::kernel::foreign_receiver);

pub static M4: Op = Op::method(
    "ExpBase.as_numer_denom",
    "sympy.functions.elementary.exponential.ExpBase.as_numer_denom",
    "ExpBase",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    |c, a| (EXPR_AS_NUMER_DENOM.kernel)(c, a),
)
.foreign_receiver(crate::kernel::foreign_receiver);

pub static M5: Op = Op::method(
    "ExpBase.as_base_exp",
    "sympy.functions.elementary.exponential.ExpBase.as_base_exp",
    "ExpBase",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    |c, a| (EXPR_AS_BASE_EXP.kernel)(c, a),
)
.foreign_receiver(crate::kernel::foreign_receiver);

pub static M6: Op = Op::method(
    "exp_polar.as_base_exp",
    "sympy.functions.elementary.exponential.exp_polar.as_base_exp",
    "exp_polar",
    &[pos("self", Ty::Basic)],
    Ty::Any,
    |c, a| (EXPR_AS_BASE_EXP.kernel)(c, a),
)
.foreign_receiver(crate::kernel::foreign_receiver);

pub static M7: Op = Op::method(
    "ReciprocalTrigonometricFunction.fdiff",
    "sympy.functions.elementary.trigonometric.ReciprocalTrigonometricFunction.fdiff",
    "ReciprocalTrigonometricFunction",
    &[
        pos("self", Ty::Basic),
        opt("argindex", Ty::Any, Lit::Int(1)),
    ],
    Ty::Any,
    reciprocal_fdiff,
)
.foreign_receiver(crate::kernel::foreign_receiver);

fn reciprocal_fdiff(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(c, 0)?;
    let name = match e.node() {
        bela_core::Node::Func(Func::Csc, _) => "sin",
        bela_core::Node::Func(Func::Sec, _) => "cos",
        _ => {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute '_reciprocal_of'",
                c.host.type_name(&a.value(0))
            ))
            .into());
        }
    };
    let inner = f(c, name, e.args())?;
    let given = a.value(1);
    if !matches!(c.index(&given, "argindex"), Ok(1)) {
        return Err(Error::InvalidArgument(format!(
            "{}{} for Function {}",
            bela_core::ARGUMENT_INDEX_ERROR,
            c.host.to_str(&given)?,
            inner
        ))
        .into());
    }
    let d = c.core.function_fdiff(&inner, 0)?;
    let inv = c.core.div(&c.core.one(), &d)?;
    let square = c.core.pow(&e, &c.core.integer(2))?;
    Ok(Value::Expr(c.core.neg(&c.core.div(&inv, &square)?)?))
}

static EXPR_AS_NUMER_DENOM: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("Expr.as_numer_denom");
static EXPR_AS_BASE_EXP: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("Expr.as_base_exp");
