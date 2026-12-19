//! The engine's by-name calls (`bela_api::call` conventions: every
//! argument and result an expression) of the operations the table serves.
//!
//! The C API's legacy `bela_call` / `bela_value_call` and the engine
//! crates that call SymPy functions by name (`bela-holonomic`) run these
//! names through the shared operation, so there is one implementation of
//! each; `bela_api` no longer has its own arms for them.
pub use bela_native_base::registry::SymbolValue;

use bela_core::{Context, Expr, Node, Number, Special};

use bela_native_base as base;
use bela_native_base::bind::{Args, bind_as};
use bela_native_base::context::{Ctx, NativeHost};
use bela_native_base::error::{NativeError, Result};
use bela_native_base::op::{Op, Ty};
use bela_native_base::value::Value;

/// The by-name calls served by the table, sorted.
pub static NAMES: &[&str] = &[
    "CRootOf",
    "ComplexRootOf",
    "E1",
    "Eijk",
    "GroebnerBasis",
    "Integral",
    "LC",
    "LM",
    "LT",
    "N",
    "POSform",
    "Poly",
    "Product",
    "PurePoly",
    "RootOf",
    "RootSum",
    "SOPform",
    "Sum",
    "Ynm_c",
    "all_roots",
    "andre_poly",
    "apart",
    "apart_list",
    "assemble_partfrac_list",
    "bernoulli_c_poly",
    "bernoulli_poly",
    "besselsimp",
    "block_collapse",
    "bool_map",
    "bspline_basis",
    "bspline_basis_set",
    "cancel",
    "cbrt",
    "chebyshevt_poly",
    "chebyshevu_poly",
    "checksysodesol",
    "cofactors",
    "collect",
    "collect_const",
    "combsimp",
    "compogen",
    "compose",
    "content",
    "continued_fraction",
    "continued_fraction_convergents",
    "continued_fraction_reduce",
    "count_digits",
    "count_ops",
    "count_roots",
    "cyclotomic_poly",
    "decompogen",
    "decompose",
    "deg",
    "degree",
    "degree_list",
    "denom",
    "det",
    "det_quick",
    "diff",
    "discriminant",
    "distribute_and_over_or",
    "distribute_or_over_and",
    "distribute_xor_over_and",
    "div",
    "dsolve",
    "eigenvals",
    "eliminate_implications",
    "euler_poly",
    "evalf",
    "expand",
    "expand_complex",
    "expand_func",
    "expand_log",
    "expand_mul",
    "expand_multinomial",
    "expand_power_base",
    "expand_power_exp",
    "expand_trig",
    "exptrigsimp",
    "exquo",
    "factor",
    "factor_list",
    "factorint",
    "fraction",
    "fu",
    "gammasimp",
    "gcd",
    "gcd_list",
    "gcdex",
    "gegenbauer_poly",
    "genocchi_poly",
    "gff",
    "gff_list",
    "groebner",
    "ground_roots",
    "hadamard_product",
    "half_gcdex",
    "hermite_poly",
    "hermite_prob_poly",
    "horner",
    "hyperexpand",
    "hypersimilar",
    "hypersimp",
    "idiff",
    "imageset",
    "integrate",
    "interpolate",
    "interpolating_poly",
    "interpolating_spline",
    "inv",
    "inv_quick",
    "invert",
    "is_cnf",
    "is_dnf",
    "is_literal",
    "is_nnf",
    "is_nthpow_residue",
    "is_zero_dimensional",
    "isprime",
    "jacobi_normalized",
    "jacobi_poly",
    "jacobian",
    "kronecker_product",
    "kroneckersimp",
    "laguerre_poly",
    "lcm",
    "lcm_list",
    "legendre_poly",
    "limit",
    "logcombine",
    "minimal_polynomial",
    "minpoly",
    "monic",
    "nextprime",
    "nonlinsolve",
    "npartitions",
    "nroots",
    "nsimplify",
    "nsolve",
    "nth_power_roots_poly",
    "nthroot_mod",
    "numer",
    "pdiv",
    "periodicity",
    "pexquo",
    "piecewise_exclusive",
    "piecewise_fold",
    "polarify",
    "pollard_pm1",
    "pollard_rho",
    "poly",
    "powdenest",
    "powsimp",
    "pquo",
    "prem",
    "prevprime",
    "primefactors",
    "primerange",
    "primitive",
    "product",
    "quadratic_congruence",
    "quo",
    "rad",
    "radsimp",
    "ratsimp",
    "real_root",
    "real_roots",
    "reduce_abs_inequalities",
    "reduce_abs_inequality",
    "reduce_inequalities",
    "reduced",
    "refine_root",
    "rem",
    "residue",
    "resultant",
    "root",
    "rootof",
    "rref",
    "rsolve",
    "rsolve_hyper",
    "rsolve_poly",
    "rsolve_ratio",
    "series",
    "signsimp",
    "simplify",
    "simplify_logic",
    "singularities",
    "solve",
    "solve_linear",
    "solve_linear_system",
    "solve_univariate_inequality",
    "solveset",
    "spherical_bessel_fn",
    "sqf",
    "sqf_list",
    "sqf_norm",
    "sqf_part",
    "sqrt_mod_iter",
    "sqrtdenest",
    "stationary_points",
    "sturm",
    "subresultants",
    "subs",
    "summation",
    "swinnerton_dyer_poly",
    "symmetric_poly",
    "symmetrize",
    "terms_gcd",
    "to_cnf",
    "to_dnf",
    "to_nnf",
    "together",
    "total_degree",
    "trace",
    "trigsimp",
    "trunc",
    "unpolarify",
    "viete",
    "xreplace",
];

/// The operation serving the by-name call `name` (a method takes the
/// receiver first).
pub fn op(name: &str) -> Option<&'static Op> {
    let new = match name {
        "deg" => "geometry.deg",
        "det" => "MatrixBase.det",
        "eigenvals" => "MatrixBase.eigenvals",
        "idiff" => "geometry.idiff",
        "inv" => "MatrixBase.inv",
        "jacobian" => "MatrixBase.jacobian",
        "rad" => "geometry.rad",
        // The expression adapter uses decimal digits. The typed `evalf`
        // descriptor is the separate low-level binary-parts function.
        "evalf" => "N",
        "GroebnerBasis" => "groebner",
        "Poly" | "PurePoly" => "Poly.__new__",
        "RootOf" => "RootOf.__new__",
        "ComplexRootOf" | "CRootOf" => "ComplexRootOf.__new__",
        "RootSum" => "RootSum.__new__",
        "rref" => "MatrixBase.rref",
        "subs" => "Basic.subs",
        "xreplace" => "Basic.xreplace",
        n if NAMES.binary_search(&n).is_ok() => n,
        _ => return None,
    };
    base::find(new)
}

/// The options of the `**args` bags that SymPy takes as strings: a C
/// caller names them by a symbol (`order=grlex`, `domain=QQ`).
const STRING_OPTIONS: &[&str] = &["order", "method", "domain", "solver"];

/// An expression argument as the value the operation takes: `true`/`false`
/// are bools, a symbol given for a string parameter (or a string option)
/// is its name, an integer for an int parameter is an int.
fn value(op: &Op, param: Option<usize>, key: Option<&str>, e: Expr) -> Value {
    let param = param.and_then(|i| op.params.get(i));
    let ty = param.map(|p| p.ty);
    // det_quick intentionally defers validation of method until it needs
    // Matrix.det. Legacy callers use a symbol to spell that method name.
    let string_option = (param.is_none() && key.is_some_and(|k| STRING_OPTIONS.contains(&k)))
        || (op.name == "det_quick" && param.is_some_and(|p| p.name == "method"));
    let domain_param = param.is_some_and(|p| p.name == "domain");
    match e.node() {
        Node::Special(s) if s.is_boolean() => Value::Bool(*s == Special::True),
        Node::Symbol(s) if matches!(ty, Some(Ty::Str)) || string_option => Value::str(s.name()),
        // A `domain` parameter named by a symbol (`minimal_polynomial(...,
        // domain=QQ)`): the domain.
        Node::Symbol(_) if domain_param => {
            static OWNERS: std::sync::OnceLock<Vec<&'static SymbolValue>> =
                std::sync::OnceLock::new();
            for convert in
                OWNERS.get_or_init(|| base::registry::services::<SymbolValue>().collect())
            {
                if let Some(value) = (convert.0)(&e) {
                    return value;
                }
            }
            Value::Expr(e)
        }
        // A by-name caller builds a list argument as a `Tuple`.
        Node::Compound(bela_core::Compound::Tuple, items) => {
            Value::Tuple(items.iter().cloned().map(Value::Expr).collect())
        }
        _ => match (ty, e.as_number()) {
            (Some(Ty::Int), Some(Number::Integer(i))) => Value::Int(i.clone()),
            _ => Value::Expr(e),
        },
    }
}

/// A result as an expression (containers as `Tuple`s, a dict as the
/// `Tuple` of its `(key, value)` pairs, a poly as its `Poly` node, a
/// matrix as an `ImmutableDenseMatrix`, `None` as None).
pub fn result(c: &Context, v: Value) -> Result<Option<Expr>> {
    let item = |x: Value| result(c, x).map(|e| e.unwrap_or_else(|| c.zero()));
    Ok(Some(match v {
        Value::None => return Ok(None),
        Value::Bool(b) => c.special(if b { Special::True } else { Special::False }),
        Value::Int(i) => c.integer(i),
        Value::Expr(e) => e,

        Value::Float(x) if x == f64::NEG_INFINITY => c.special(Special::NegativeInfinity),
        // A Groebner basis as the `Tuple` of its items (`list(G)`).
        Value::List(xs) | Value::Tuple(xs) => {
            let items = xs.into_iter().map(item).collect::<Result<Vec<_>>>()?;
            c.tuple(&items)?
        }
        Value::Set(xs) | Value::FrozenSet(xs) => {
            let items = xs.into_iter().map(item).collect::<Result<Vec<_>>>()?;
            c.finite_set(items, true)?
        }
        // A generator's items, drawn to the end (a by-name caller gets
        // SymPy's `list(...)` as a `Tuple`).
        Value::Iter(it) => {
            let mut items = vec![];
            loop {
                let next = {
                    let mut f = it.lock().unwrap_or_else(|e| e.into_inner());
                    f()?
                };
                match next {
                    Some(x) => items.push(item(x)?),
                    None => break,
                }
            }
            c.tuple(&items)?
        }
        Value::Dict(kv) => {
            let items = kv
                .into_iter()
                .map(|(k, x)| Ok(c.tuple(&[item(k)?, item(x)?])?))
                .collect::<Result<Vec<_>>>()?;
            c.tuple(&items)?
        }
        // Engine-owned containers (a native `defaultdict(int)` result of
        // `count_digits`) as the builtin values they hold.
        other if base::object::dict::of(&other).is_some() => {
            let d = base::object::dict::of(&other).expect("checked");
            let ctx = base::Ctx::new(c, &base::NativeHost);
            return result(c, Value::Dict(base::object::dict::items(&ctx, &d)?));
        }
        other if base::object::list::of(&other).is_some() => {
            let l = base::object::list::of(&other).expect("checked");
            return result(c, Value::List(base::object::list::items(&l)?));
        }
        other => {
            let ctx = Ctx::new(c, &NativeHost);
            for route in base::registry::legacy_routes() {
                if let base::payload::Attempt::Handled(expression) = (route.project)(&ctx, &other)?
                {
                    return Ok(Some(expression));
                }
            }
            return Err(NativeError::Core(bela_core::Error::Unsupported(format!(
                "a {other:?} result as an expression"
            ))));
        }
    }))
}

/// The bound positional and keyword values of a by-name call of `op`.
pub fn arguments(
    name: &str,
    op: &Op,
    args: &[Expr],
    kwargs: &[(&str, Expr)],
) -> (Vec<Value>, Vec<(String, Value)>) {
    // A constructor (`Poly(rep, *gens)`, `PurePoly(...)`, `CRootOf(f, i)`,
    // `RootSum(...)`) takes the class (by name) first.
    if op.name.ends_with(".__new__") {
        let mut positional = vec![Value::str(name)];
        positional.extend(args.iter().map(|e| value(op, None, None, e.clone())));
        let keywords = kwargs
            .iter()
            .map(|(k, e)| ((*k).to_owned(), value(op, None, Some(k), e.clone())))
            .collect();
        return (positional, keywords);
    }
    // `interpolate(((x, y), ...), x)`: a by-name caller builds the list of
    // points as a `Tuple` of `Tuple`s, SymPy's a list of tuples.
    if op.name == "interpolate" && kwargs.is_empty() && args.len() == 2 {
        let items = |e: &Expr| match e.node() {
            Node::Compound(bela_core::Compound::Tuple, xs) => {
                Some(xs.iter().cloned().map(Value::Expr).collect::<Vec<_>>())
            }
            _ => None,
        };
        if let Some(points) = items(&args[0]) {
            let data = points
                .into_iter()
                .map(|p| match &p {
                    Value::Expr(e) => items(e).map_or(p, Value::Tuple),
                    _ => p,
                })
                .collect();
            return (
                vec![Value::List(data), Value::Expr(args[1].clone())],
                vec![],
            );
        }
    }
    // `SOPform`/`POSform(variables, minterms, dontcares)`: a by-name
    // caller writes a term as an integer, a `Tuple` of bits or a `Tuple`
    // of `(variable, value)` pairs (SymPy's dict).
    if matches!(op.name, "SOPform" | "POSform") {
        let tuple = |e: &Expr| match e.node() {
            Node::Compound(bela_core::Compound::Tuple, xs) => Some(xs.to_vec()),
            _ => None,
        };
        let term = |t: &Expr| -> Value {
            let Some(xs) = tuple(t) else {
                return match t.as_number() {
                    Some(Number::Integer(i)) => Value::Int(i.clone()),
                    _ => value(op, None, None, t.clone()),
                };
            };
            let pairs: Option<Vec<(Value, Value)>> = xs
                .iter()
                .map(|p| match tuple(p) {
                    Some(kv) if kv.len() == 2 && kv[0].as_number().is_none() => Some((
                        Value::Expr(kv[0].clone()),
                        value(op, None, None, kv[1].clone()),
                    )),
                    _ => None,
                })
                .collect();
            match pairs {
                Some(kv) if !kv.is_empty() => Value::Dict(kv),
                _ => Value::List(xs.into_iter().map(|b| value(op, None, None, b)).collect()),
            }
        };
        let positional = args
            .iter()
            .enumerate()
            .map(|(i, e)| match (i, tuple(e)) {
                (0, Some(vs)) => Value::List(vs.into_iter().map(Value::Expr).collect()),
                (1 | 2, Some(ts)) => Value::List(ts.iter().map(term).collect()),
                _ => value(op, Some(i), None, e.clone()),
            })
            .collect();
        let keywords = kwargs
            .iter()
            .map(|(k, e)| {
                let v = match tuple(e) {
                    Some(ts) if *k == "dontcares" || *k == "minterms" => {
                        Value::List(ts.iter().map(term).collect())
                    }
                    Some(vs) if *k == "variables" => {
                        Value::List(vs.into_iter().map(Value::Expr).collect())
                    }
                    _ => value(op, op.index(k), Some(k), e.clone()),
                };
                ((*k).to_owned(), v)
            })
            .collect();
        return (positional, keywords);
    }
    // A continued fraction: a by-name caller builds the terms (and a
    // trailing period) as `Tuple`s, SymPy's are lists.
    if matches!(
        op.name,
        "continued_fraction_reduce" | "continued_fraction_convergents"
    ) && kwargs.is_empty()
        && args.len() == 1
        && let Node::Compound(bela_core::Compound::Tuple, xs) = args[0].node()
    {
        let terms = xs
            .iter()
            .map(|t| match t.node() {
                Node::Compound(bela_core::Compound::Tuple, p) => {
                    Value::List(p.iter().cloned().map(Value::Expr).collect())
                }
                _ => Value::Expr(t.clone()),
            })
            .collect();
        return (vec![Value::List(terms)], vec![]);
    }
    // `interpolating_poly(n, x, X, Y)`: a symbol names the points (SymPy's
    // string).
    if op.name == "interpolating_poly" {
        let positional = args
            .iter()
            .enumerate()
            .map(|(i, e)| match e.node() {
                Node::Symbol(s) if i >= 2 => Value::str(s.name()),
                // The points: SymPy's lists.
                Node::Compound(bela_core::Compound::Tuple, xs) if i >= 2 => {
                    Value::List(xs.iter().cloned().map(Value::Expr).collect())
                }
                _ => value(op, Some(i), None, e.clone()),
            })
            .collect();
        let keywords = kwargs
            .iter()
            .map(|(k, e)| {
                let v = match e.node() {
                    Node::Symbol(s) => Value::str(s.name()),
                    _ => value(op, op.index(k), Some(k), e.clone()),
                };
                ((*k).to_owned(), v)
            })
            .collect();
        return (positional, keywords);
    }
    // `xreplace(e, ((old, new), ...))` or `xreplace(e, old, new)`: a
    // by-name caller builds the rule as pairs; the operation takes a dict.
    if op.name == "Basic.xreplace" && kwargs.is_empty() {
        let pair = |p: &Expr| match p.node() {
            Node::Compound(bela_core::Compound::Tuple, kv) if kv.len() == 2 => {
                Some((Value::Expr(kv[0].clone()), Value::Expr(kv[1].clone())))
            }
            _ => None,
        };
        let rule = match args {
            [_, old, new] => Some(vec![(Value::Expr(old.clone()), Value::Expr(new.clone()))]),
            [_, rule] => match rule.node() {
                Node::Compound(bela_core::Compound::Tuple, ps) => {
                    ps.iter().map(pair).collect::<Option<Vec<_>>>()
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(rule) = rule {
            return (
                vec![Value::Expr(args[0].clone()), Value::Dict(rule)],
                vec![],
            );
        }
    }
    let (positional, mut keywords) = expression_arguments(op, args, kwargs);
    // Legacy apart_list takes dummies with next(); a by-name caller supplies a tuple.
    if op.name == "apart_list" {
        for (k, v) in &mut keywords {
            if k == "dummies"
                && let Value::Tuple(items) = v
            {
                let mut items = std::mem::take(items).into_iter();
                *v = Value::iter(move || Ok(items.next()));
            }
        }
    }
    (positional, keywords)
}

fn expression_arguments(
    op: &Op,
    args: &[Expr],
    kwargs: &[(&str, Expr)],
) -> (Vec<Value>, Vec<(String, Value)>) {
    let positional = args
        .iter()
        .enumerate()
        .map(|(i, e)| value(op, (i < op.params.len()).then_some(i), None, e.clone()))
        .collect();
    let keywords = kwargs
        .iter()
        .map(|(k, e)| ((*k).to_owned(), value(op, op.index(k), Some(k), e.clone())))
        .collect();
    (positional, keywords)
}

/// `name(*args, **kwargs)` by name, through the shared operation (native
/// host). None when the table does not serve `name`.
/// Mechanical owner decoders can replace a legacy argument without adding a
/// mathematical by-name dispatch arm. Existing conversions remain compatible
/// until their area owner migrates; decline is not an error or a projection.
pub fn routed_arguments(
    c: &Ctx<'_>,
    name: &str,
    op: &Op,
    args: &[Expr],
    kwargs: &[(&str, Expr)],
) -> Result<(Vec<Value>, Vec<(String, Value)>)> {
    let values = arguments(name, op, args, kwargs);
    let offset = usize::from(op.name.ends_with(".__new__"));
    decode_arguments(c, op, args, kwargs, values, offset)
}

/// Adapt expression handles to the declared operation signature, with no
/// legacy alias or implicit receiver. As with typed dispatch, callers supply
/// a method's receiver themselves.
pub fn descriptor_arguments(
    c: &Ctx<'_>,
    op: &Op,
    args: &[Expr],
    kwargs: &[(&str, Expr)],
) -> Result<(Vec<Value>, Vec<(String, Value)>)> {
    decode_arguments(
        c,
        op,
        args,
        kwargs,
        expression_arguments(op, args, kwargs),
        0,
    )
}

fn decode_arguments(
    c: &Ctx<'_>,
    op: &Op,
    args: &[Expr],
    kwargs: &[(&str, Expr)],
    (mut positional, mut keywords): (Vec<Value>, Vec<(String, Value)>),
    offset: usize,
) -> Result<(Vec<Value>, Vec<(String, Value)>)> {
    let routes = base::registry::legacy_routes();
    if routes.is_empty() {
        return Ok((positional, keywords));
    }
    for (i, expression) in args.iter().enumerate() {
        if let Some(value) = positional.get_mut(i + offset) {
            for route in routes {
                if let base::payload::Attempt::Handled(decoded) =
                    (route.decode)(c, op, i + offset, expression)?
                {
                    *value = decoded;
                    break;
                }
            }
        }
    }
    for ((name, expression), (_, value)) in kwargs.iter().zip(&mut keywords) {
        for route in routes {
            if let base::payload::Attempt::Handled(decoded) =
                (route.decode)(c, op, op.index(name).unwrap_or(usize::MAX), expression)?
            {
                *value = decoded;
                break;
            }
        }
    }
    Ok((positional, keywords))
}

/// Bind a legacy expression call using its historically exposed spelling.
/// Other aliases keep the descriptor's existing diagnostic policy.
pub fn bind_call<K: AsRef<str> + Into<String>>(
    op: &'static Op,
    legacy_name: Option<&str>,
    positional: Vec<Value>,
    keywords: impl IntoIterator<Item = (K, Value)>,
) -> Result<Args> {
    let display_name = match (legacy_name, op.name) {
        (Some(name @ "idiff"), "geometry.idiff")
        | (Some(name @ "rad"), "geometry.rad")
        | (Some(name @ "deg"), "geometry.deg") => Some(name),
        _ => None,
    };
    bind_as(op, display_name, positional, keywords)
}

pub fn call(
    c: &Context,
    name: &str,
    args: &[Expr],
    kwargs: &[(&str, Expr)],
) -> Option<Result<Option<Expr>>> {
    let op = op(name)?;
    Some((|| {
        let ctx = Ctx::new(c, &NativeHost);
        let (positional, keywords) = routed_arguments(&ctx, name, op, args, kwargs)?;
        let bound = bind_call(op, Some(name), positional, keywords)?;
        let v = op.run(&Ctx::new(c, &NativeHost), &bound)?;
        result(c, v)
    })())
}
