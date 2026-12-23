//! `sympy.ntheory.factor_`: `factorint` (integers, `Mul`s, dicts,
//! factorials; `visual`, `multiple`, the verbose trace through
//! [`Host::print_line`](crate::Host::print_line)), `factorrat`,
//! `primefactors`, `perfect_power`, `multiplicity` and the divisor
//! functions, with SymPy's argument readings.

use num_bigint::BigInt;
use num_traits::{One, Signed, ToPrimitive, Zero};
use bela_core::{Error, Expr, Func, Integer, Node, Number};
use bela_ntheory::factor as nf;

use super::{as_int, int_val, ints};
use crate::bind::Args;
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::ops::n7_calls::{Arith, binary};
use crate::value::Value;

pub mod divisors;
pub mod power;
pub mod smooth;
pub use divisors::*;
pub use power::*;
pub use smooth::*;

/// `factorint`'s algorithm options, as given (SymPy reads their truth).
#[derive(Clone)]
struct Opts {
    limit: Value,
    use_trial: Value,
    use_rho: Value,
    use_pm1: Value,
    use_ecm: Value,
    verbose: Value,
}

impl Opts {
    fn default_with(limit: Value, verbose: Value) -> Opts {
        Opts {
            limit,
            use_trial: Value::Bool(true),
            use_rho: Value::Bool(true),
            use_pm1: Value::Bool(true),
            use_ecm: Value::Bool(true),
            verbose,
        }
    }

    /// The options of SymPy's recursive calls, which leave `use_ecm` at its
    /// default.
    fn without_ecm(&self) -> Opts {
        Opts {
            use_ecm: Value::Bool(true),
            ..self.clone()
        }
    }
}

/// The hooks of one `factorint`: the host's `factor_cache`, and the verbose
/// trace printed as it is produced.
struct Hooks<'a, 'b> {
    ctx: &'a Ctx<'b>,
    cache: Option<Box<dyn nf::Hooks>>,
    error: Option<NativeError>,
}

impl nf::Hooks for Hooks<'_, '_> {
    fn cache_get(&mut self, n: &BigInt) -> Option<BigInt> {
        self.cache.as_mut()?.cache_get(n)
    }
    fn cache_set(&mut self, n: &BigInt, p: &BigInt) {
        if let Some(c) = self.cache.as_mut() {
            c.cache_set(n, p);
        }
    }
    fn cache_add(&mut self, n: &BigInt, factors: &[BigInt]) {
        if let Some(c) = self.cache.as_mut() {
            c.cache_add(n, factors);
        }
    }
    fn keep_going(&mut self) -> bool {
        if self.error.is_some() {
            return false;
        }
        match self.ctx.host.check_runtime_signals() {
            Ok(()) => true,
            Err(error) => {
                self.error = Some(error);
                false
            }
        }
    }
    fn print(&mut self, line: String) {
        if self.error.is_none()
            && let Err(e) = self.ctx.host.print_line(&line)
        {
            self.error = Some(e);
        }
    }
}

fn print(ctx: &Ctx<'_>, verbose: bool, line: &str) -> Result<()> {
    if verbose {
        ctx.host.print_line(line)?;
    }
    Ok(())
}

/// A `{factor: exponent}` dict of `int`s, in insertion order.
fn factors_dict(f: nf::Factors) -> Value {
    Value::Dict(
        f.0.into_iter()
            .map(|(p, e)| (int_val(p), Value::int(e as i64)))
            .collect(),
    )
}

/// `factorint(n, ...)` of an integer.
fn factorint_int(ctx: &Ctx<'_>, n: &BigInt, o: &Opts) -> Result<nf::Factors> {
    let limit = if ctx.truthy(&o.limit)? {
        Some(int_of_value(ctx, &o.limit)?)
    } else {
        None
    };
    let opts = nf::Opts {
        limit,
        use_trial: ctx.truthy(&o.use_trial)?,
        use_rho: ctx.truthy(&o.use_rho)?,
        use_pm1: ctx.truthy(&o.use_pm1)?,
        use_ecm: ctx.truthy(&o.use_ecm)?,
        verbose: ctx.truthy(&o.verbose)?,
    };
    let mut h = Hooks {
        ctx,
        cache: ctx
            .host
            .factor_hooks()
            .map(bela_native_ntheory_support::factor_scope::hooks),
        error: None,
    };
    let r = nf::factorint_with(n, &opts, &mut h);
    match h.error {
        Some(e) => Err(e),
        None => Ok(r),
    }
}

/// Python's `int(v)`.
fn int_of_value(ctx: &Ctx<'_>, v: &Value) -> Result<BigInt> {
    match v {
        Value::Int(i) => Ok(i.to_big()),
        _ => Ok(ctx.host.int(v)?.to_big()),
    }
}

/// SymPy's `isprime(v)`: False for a value `as_int` rejects.
fn isprime_value(ctx: &Ctx<'_>, v: &Value) -> Result<bool> {
    match as_int(ctx, v) {
        Ok(n) => Ok(bela_ntheory::primetest::isprime(&n)),
        Err(NativeError::Core(Error::InvalidArgument(_))) => Ok(false),
        Err(e) => Err(e),
    }
}

/// The integer a key or exponent value holds, if it is one.
fn small_int(v: &Value) -> Option<BigInt> {
    match v {
        Value::Int(i) => Some(i.to_big()),
        Value::Bool(b) => Some(BigInt::from(u8::from(*b))),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => Some(i.to_big()),
            _ => None,
        },
        _ => None,
    }
}

/// Python's `a == b` of two dict keys.
fn key_eq(ctx: &Ctx<'_>, a: &Value, b: &Value) -> Result<bool> {
    match (small_int(a), small_int(b)) {
        (Some(x), Some(y)) => Ok(x == y),
        _ => ctx.host.eq(a, b),
    }
}

fn position(ctx: &Ctx<'_>, d: &[(Value, Value)], k: &Value) -> Result<Option<usize>> {
    for (i, (key, _)) in d.iter().enumerate() {
        if key_eq(ctx, key, k)? {
            return Ok(Some(i));
        }
    }
    Ok(None)
}

/// What kind of argument `factorint` has.
enum Arg {
    /// A dict (`exact`: `type(n) is dict`; `host`: the caller's object,
    /// which SymPy updates in place and returns).
    Dict {
        items: Vec<(Value, Value)>,
        exact: bool,
        host: Option<Value>,
    },
    Mul(Expr),
    Other,
}

fn classify(ctx: &Ctx<'_>, n: &Value) -> Result<Arg> {
    match n {
        Value::Dict(kv) => Ok(Arg::Dict {
            items: kv.clone(),
            exact: true,
            host: None,
        }),
        Value::Expr(e) if matches!(e.node(), Node::Mul(_)) => Ok(Arg::Mul(e.clone())),
        // `isinstance(n, Dict)`: `n = dict(n)`, a new dict of its items.
        Value::Expr(e) if bela_core::order::class_name(e) == "Dict" => {
            let items = match ctx.items(n)? {
                Some(crate::context::Items::Mapping(kv)) => kv,
                _ => e
                    .args()
                    .iter()
                    .filter_map(|p| match p.args() {
                        [k, v] => Some((Value::Expr(k.clone()), Value::Expr(v.clone()))),
                        _ => None,
                    })
                    .collect(),
            };
            Ok(Arg::Dict {
                items,
                exact: true,
                host: None,
            })
        }
        Value::Foreign(_) => {
            let name = ctx.host.type_name(n);
            if !matches!(
                name.as_str(),
                "dict" | "Dict" | "defaultdict" | "OrderedDict"
            ) {
                return Ok(Arg::Other);
            }
            let Some(crate::context::Items::Mapping(items)) = ctx.items(n)? else {
                return Ok(Arg::Other);
            };
            Ok(match name.as_str() {
                // `isinstance(n, Dict)`: `n = dict(n)`, a new dict.
                "Dict" => Arg::Dict {
                    items,
                    exact: true,
                    host: None,
                },
                _ => Arg::Dict {
                    items,
                    exact: name == "dict",
                    host: Some(n.clone()),
                },
            })
        }
        _ => Ok(Arg::Other),
    }
}

/// `{int(k): int(v) for k, v in n.as_powers_dict().items()}`.
fn mul_powers(ctx: &Ctx<'_>, e: &Expr) -> Result<Vec<(Value, Value)>> {
    let core = ctx.core;
    let mut acc: Vec<(Expr, Expr)> = vec![];
    // `self.args` in SymPy's order.
    for t in bela_core::order::sympy_args_iter(e) {
        let (b, x) = match t.node() {
            Node::Pow(_) => match t.args()[0].as_number() {
                // `Pow.as_base_exp`: `(1/q)**e` is `q**-e`.
                Some(Number::Rational(r)) if r.numer().to_big().is_one() => (
                    core.integer(Integer::from_big(r.denom().to_big())),
                    core.neg(&t.args()[1])?,
                ),
                _ => (t.args()[0].clone(), t.args()[1].clone()),
            },
            _ => (t.clone(), core.one()),
        };
        match acc.iter_mut().find(|(k, _)| *k == b) {
            Some(entry) => entry.1 = core.add(vec![entry.1.clone(), x])?,
            None => acc.push((b, x)),
        }
    }
    // A dict comprehension: bases with the same `int` (`int(cos(E))` and
    // `int(sin(1))` are both 0) keep the first key's place and the last
    // value.
    let mut out: Vec<(Integer, Integer)> = vec![];
    for (k, v) in acc {
        let (k, v) = (
            ctx.host.int(&Value::Expr(k))?,
            ctx.host.int(&Value::Expr(v))?,
        );
        match out.iter_mut().find(|(kk, _)| *kk == k) {
            Some(entry) => entry.1 = v,
            None => out.push((k, v)),
        }
    }
    Ok(out
        .into_iter()
        .map(|(k, v)| (Value::Int(k), Value::Int(v)))
        .collect())
}

/// `Mul(*[S.NegativeOne] + [Pow(*i, evaluate=False) for i in
/// sorted(d.items())], evaluate=False)` (`S.One` for an empty dict).
fn visual_product(ctx: &Ctx<'_>, mut d: Vec<(Value, Value)>) -> Result<Value> {
    let core = ctx.core;
    if d.is_empty() {
        return Ok(Value::Expr(core.one()));
    }
    let mut args = vec![];
    if let Some(i) = position(ctx, &d, &Value::int(-1))? {
        d.remove(i);
        args.push(core.integer(-1));
    }
    let mut keyed = d
        .into_iter()
        .map(|(k, v)| {
            let kk = small_int(&k).ok_or_else(|| unsortable(ctx, &k))?;
            let vv = small_int(&v).ok_or_else(|| unsortable(ctx, &v))?;
            Ok(((kk, vv), (k, v)))
        })
        .collect::<Result<Vec<_>>>()?;
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, (k, v)) in keyed {
        let b = ctx.sympify_expr(&k)?;
        let x = ctx.sympify_expr(&v)?;
        args.push(core.pow_unevaluated(&b, &x)?);
    }
    Ok(Value::Expr(core.mul_unevaluated(args)?))
}

fn unsortable(ctx: &Ctx<'_>, v: &Value) -> NativeError {
    NativeError::Core(Error::Type(format!(
        "'<' not supported between instances of '{}' and 'int'",
        ctx.host.type_name(v)
    )))
}

fn factorint_value(
    ctx: &Ctx<'_>,
    n: &Value,
    o: &Opts,
    visual: &Value,
    multiple: bool,
) -> Result<Value> {
    if multiple {
        let fac = factorint_value(ctx, n, &o.without_ecm(), &Value::Bool(false), false)?;
        return factor_list(ctx, fac, |a, b| a.0.cmp(&b.0));
    }
    let arg = classify(ctx, n)?;
    let is_dict_or_mul = !matches!(arg, Arg::Other);
    let mut factordict: Vec<(Value, Value)> = vec![];
    let mut changed = false;
    if !is_dict_or_mul && ctx.truthy(visual)? {
        let f = factorint_value(ctx, n, &o.without_ecm(), &Value::Bool(false), false)?;
        if let Value::Dict(kv) = f {
            factordict = kv;
        }
    } else if let Arg::Mul(e) = &arg {
        factordict = mul_powers(ctx, e)?;
    } else if let Arg::Dict { items, .. } = &arg {
        factordict = items.clone();
    }
    if !factordict.is_empty() && is_dict_or_mul {
        let keys: Vec<Value> = factordict.iter().map(|(k, _)| k.clone()).collect();
        for key in keys {
            if isprime_value(ctx, &key)? {
                continue;
            }
            let i = position(ctx, &factordict, &key)?.expect("a key of the dict");
            let (_, e) = factordict.remove(i);
            changed = true;
            let d = factorint_value(ctx, &key, &o.without_ecm(), &Value::Bool(false), false)?;
            let Value::Dict(d) = d else { continue };
            for (k, v) in d {
                let ve = binary(ctx, Arith::Mul, &v, &e)?;
                match position(ctx, &factordict, &k)? {
                    Some(j) => {
                        factordict[j].1 = binary(ctx, Arith::Add, &factordict[j].1, &ve)?;
                    }
                    None => factordict.push((k, ve)),
                }
            }
        }
    }
    let exact_dict = matches!(arg, Arg::Dict { exact: true, .. });
    let visual_given = matches!(visual, Value::Bool(_));
    if ctx.truthy(visual)? || (exact_dict && !visual_given) {
        // SymPy's dict argument is updated in place first.
        if let Arg::Dict { host: Some(h), .. } = &arg
            && changed
        {
            write_back(ctx, h, &factordict)?;
        }
        return visual_product(ctx, factordict);
    }
    match arg {
        Arg::Dict { host: Some(h), .. } => {
            if changed {
                write_back(ctx, &h, &factordict)?;
            }
            return Ok(h);
        }
        Arg::Dict { .. } | Arg::Mul(_) => return Ok(Value::Dict(factordict)),
        Arg::Other => {}
    }
    let all_off = !ctx.truthy(&o.use_trial)?
        && !ctx.truthy(&o.use_rho)?
        && !ctx.truthy(&o.use_pm1)?
        && !ctx.truthy(&o.use_ecm)?;
    if all_off {
        return Err(NativeError::Core(Error::Assertion(String::new())));
    }
    let mut n = n.clone();
    if let Value::Expr(e) = &n
        && let Node::Func(Func::Factorial, args) = e.node()
    {
        let x = as_int(ctx, &Value::Expr(args[0].clone()))?;
        if x >= BigInt::from(20) {
            let verbose = ctx.truthy(&o.verbose)?;
            let x = x.to_u64().ok_or_else(|| {
                NativeError::Core(Error::Overflow("factorial argument too large".into()))
            })?;
            let mut f = nf::Factors::default();
            // `sieve.primerange(2, x + 1)`: the shared sieve grows.
            for p in bela_ntheory::generate::global::sieve_primes(2, x + 1) {
                let (mut m, mut q) = (0u64, x / p);
                while q != 0 {
                    m += q;
                    q /= p;
                }
                f.0.push((BigInt::from(p), m));
            }
            if verbose {
                for (k, e) in &f.0 {
                    print(ctx, true, &format!("\t{k} ** {e}"))?;
                }
                print(ctx, true, "Factorization is complete.")?;
            }
            return Ok(factors_dict(f));
        }
        n = Value::Expr(ctx.core.func(Func::Factorial, &[args[0].clone()])?);
    }
    let n = as_int(ctx, &n)?;
    Ok(factors_dict(factorint_int(ctx, &n, o)?))
}

/// `d.clear(); d.update(items)` of the caller's dict.
fn write_back(ctx: &Ctx<'_>, d: &Value, items: &[(Value, Value)]) -> Result<()> {
    let clear = ctx.host.get_method(d, "clear")?;
    ctx.host.call_kw(&clear, vec![], vec![])?;
    let update = ctx.host.get_method(d, "update")?;
    ctx.host
        .call_kw(&update, vec![Value::Dict(items.to_vec())], vec![])?;
    Ok(())
}

type Entry = (BigInt, BigInt);

/// `sum(([p] * fac[p] if fac[p] > 0 else [S.One/p]*(-fac[p]) for p in
/// order), [])` over a dict of integers sorted by `order`.
fn factor_list(
    ctx: &Ctx<'_>,
    fac: Value,
    order: impl FnMut(&Entry, &Entry) -> std::cmp::Ordering,
) -> Result<Value> {
    let items = match fac {
        Value::Dict(kv) => kv,
        v => match ctx.items(&v)? {
            Some(crate::context::Items::Mapping(kv)) => kv,
            _ => return Ok(Value::List(vec![])),
        },
    };
    let mut es = items
        .iter()
        .map(|(k, v)| {
            let kk = small_int(k).ok_or_else(|| unsortable(ctx, k))?;
            let vv = small_int(v).ok_or_else(|| unsortable(ctx, v))?;
            Ok((kk, vv))
        })
        .collect::<Result<Vec<Entry>>>()?;
    es.sort_by(order);
    let mut out = vec![];
    for (p, e) in es {
        if e.is_positive() {
            for _ in 0..e.to_u64().unwrap_or(0) {
                out.push(int_val(p.clone()));
            }
        } else {
            let inv = rational_expr(ctx.core, BigInt::one(), p.clone())?;
            for _ in 0..(-e).to_u64().unwrap_or(0) {
                out.push(Value::Expr(inv.clone()));
            }
        }
    }
    Ok(Value::List(out))
}

const FACTOR_PARAMS: &[crate::op::Param] = &[
    pos("n", Ty::Any),
    opt("limit", Ty::Any, Lit::None),
    opt("use_trial", Ty::Any, Lit::Bool(true)),
    opt("use_rho", Ty::Any, Lit::Bool(true)),
    opt("use_pm1", Ty::Any, Lit::Bool(true)),
    opt("use_ecm", Ty::Any, Lit::Bool(true)),
    opt("verbose", Ty::Any, Lit::Bool(false)),
    opt("visual", Ty::Any, Lit::None),
    opt("multiple", Ty::Any, Lit::Bool(false)),
];

pub static FACTORINT: Op = Op::function(
    "factorint",
    "sympy.ntheory.factor_.factorint",
    FACTOR_PARAMS,
    Ty::Any,
    factorint,
);

fn factorint(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let o = Opts {
        limit: a.value(1),
        use_trial: a.value(2),
        use_rho: a.value(3),
        use_pm1: a.value(4),
        use_ecm: a.value(5),
        verbose: a.value(6),
    };
    let multiple = ctx.truthy(&a.value(8))?;
    factorint_value(ctx, &a.value(0), &o, &a.value(7), multiple)
}

pub static FACTORRAT: Op = Op::function(
    "factorrat",
    "sympy.ntheory.factor_.factorrat",
    &[
        pos("rat", Ty::Any),
        opt("limit", Ty::Any, Lit::None),
        opt("use_trial", Ty::Any, Lit::Bool(true)),
        opt("use_rho", Ty::Any, Lit::Bool(true)),
        opt("use_pm1", Ty::Any, Lit::Bool(true)),
        opt("verbose", Ty::Any, Lit::Bool(false)),
        opt("visual", Ty::Any, Lit::None),
        opt("multiple", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    factorrat,
);

fn factorrat(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let o = Opts {
        limit: a.value(1),
        use_trial: a.value(2),
        use_rho: a.value(3),
        use_pm1: a.value(4),
        use_ecm: Value::Bool(true),
        verbose: a.value(5),
    };
    let rat = a.value(0);
    let f = factorrat_dict(ctx, &rat, &o)?;
    if ctx.truthy(&a.value(7))? {
        // sorted by `p if e > 0 else 1/p`
        let key = |(p, e): &Entry| -> (BigInt, BigInt) {
            if e.is_positive() {
                (p.clone(), BigInt::one())
            } else {
                (BigInt::one(), p.clone())
            }
        };
        return factor_list(ctx, Value::Dict(f), |a, b| {
            let ((ap, aq), (bp, bq)) = (key(a), key(b));
            (ap * &bq).cmp(&(bp * &aq))
        });
    }
    if !ctx.truthy(&a.value(6))? {
        return Ok(Value::Dict(f));
    }
    visual_product(ctx, f)
}

fn factorrat_dict(ctx: &Ctx<'_>, rat: &Value, o: &Opts) -> Result<Vec<(Value, Value)>> {
    let (p, q) = match rat {
        Value::Expr(e) => match e.as_number() {
            Some(Number::Integer(i)) => (i.to_big(), BigInt::one()),
            Some(Number::Rational(r)) => (r.numer().to_big(), r.denom().to_big()),
            _ => return Err(no_attribute(ctx, rat, "p")),
        },
        _ => return Err(no_attribute(ctx, rat, "p")),
    };
    let mut f = factorint_int(ctx, &p, o)?.0;
    for (k, e) in factorint_int(ctx, &q, o)?.0 {
        let e = e as i64;
        match f.iter_mut().find(|(x, _)| *x == k) {
            Some(entry) => entry.1 = (entry.1 as i64 - e) as u64,
            None => f.push((k, (-e) as u64)),
        }
    }
    let mut f: Vec<(BigInt, i64)> = f.into_iter().map(|(k, e)| (k, e as i64)).collect();
    if f.len() > 1 {
        f.retain(|(k, _)| !k.is_one());
    }
    Ok(f.into_iter()
        .map(|(k, e)| (int_val(k), Value::int(e)))
        .collect())
}

fn rational_expr(core: &bela_core::Context, p: BigInt, q: BigInt) -> Result<Expr> {
    Ok(core.rational(Integer::from_big(p), Integer::from_big(q))?)
}

fn no_attribute(ctx: &Ctx<'_>, v: &Value, name: &str) -> NativeError {
    NativeError::Core(Error::Attribute(format!(
        "'{}' object has no attribute '{name}'",
        ctx.host.type_name(v)
    )))
}

pub static PRIMEFACTORS: Op = Op::function(
    "primefactors",
    "sympy.ntheory.factor_.primefactors",
    &[
        pos("n", Ty::Any),
        opt("limit", Ty::Any, Lit::None),
        opt("verbose", Ty::Any, Lit::Bool(false)),
        varkw("kwargs"),
    ],
    Ty::Any,
    primefactors,
);

fn primefactors(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = int_of_value(ctx, &a.value(0))?;
    let mut o = Opts::default_with(a.value(1), a.value(2));
    for (k, v) in &a.varkw {
        match k.as_str() {
            "use_trial" => o.use_trial = v.clone(),
            "use_rho" => o.use_rho = v.clone(),
            "use_pm1" => o.use_pm1 = v.clone(),
            "use_ecm" => o.use_ecm = v.clone(),
            "visual" | "multiple" => {}
            _ => {
                return Err(NativeError::Core(Error::Type(format!(
                    "factorint() got an unexpected keyword argument '{k}'"
                ))));
            }
        }
    }
    let mut factors =
        factorint_value(ctx, &int_val(n), &o, &Value::None, false).and_then(|d| match d {
            Value::Dict(kv) => kv
                .iter()
                .map(|(k, _)| small_int(k).ok_or_else(|| unsortable(ctx, k)))
                .collect::<Result<Vec<_>>>(),
            _ => Ok(vec![]),
        })?;
    factors.sort();
    let mut s: Vec<BigInt> = vec![];
    if let Some((last, rest)) = factors.split_last() {
        s.extend(
            rest.iter()
                .filter(|f| !(f.is_zero() || f.is_one() || **f == BigInt::from(-1)))
                .cloned(),
        );
        if bela_ntheory::primetest::isprime(last) {
            s.push(last.clone());
        }
    }
    Ok(ints(s))
}
