//! `sympy.solvers`: `solve`, `checksol`, `solveset` (and its real and
//! complex forms), `nonlinsolve`, `rsolve` over values.
//!
//! The algorithms are the engine's (`bela_solvers`); the kernels
//! read SymPy's arguments as its Python code does: which arguments are
//! iterables (matrices give their entries, a `Poly` its expression, an
//! `Eq` of matrices the entries of its difference), whether the symbols
//! were given in order, the flags by truth value, and the result's
//! Python shape (lists, dicts, a set of tuples).
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::prelude::PolyBasicContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_solvers::prelude::ChecksolContext as _;
use bela_solvers::prelude::NonlinsolveContext as _;
use bela_solvers::prelude::RecurrContext as _;
use bela_solvers::prelude::SolvesetContext as _;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

use bela_core::{Compound, Error, Expr, Node};
use bela_solvers::checksol::CheckOpts;
use bela_solvers::solve::SolveFlags;
use bela_solvers::solve::SolveOutput;

use crate::bind::Args;
use crate::context::{Ctx, Items};
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

mod batch;
mod conditions;

pub static SOLVE: Op = Op::function(
    "solve",
    "sympy.solvers.solvers.solve",
    &[
        pos("f", Ty::Any),
        varargs("symbols", Ty::Any),
        varkw("flags"),
    ],
    Ty::Any,
    solve,
);

pub static SOLVE_MANY: Op = Op::function(
    "solve_many",
    "sympy_bela.solve_many",
    &[
        pos("items", Ty::Any),
        varargs("symbols", Ty::Any),
        varkw("flags"),
    ],
    Ty::Any,
    batch::run,
)
.source_documentation(bela_native_base::independent_call_documentation!(
    "solve",
    ">>> from sympy_bela import solve_many\n\
     >>> from sympy_bela.sympy import symbols\n\
     >>> x, y = symbols(\"x y\")\n\
     >>> system = [x + y - 3, x - y - 1]\n\
     >>> solve_many([(x**2 - 1, x), (system, [x, y])])\n\
     [[-1, 1], {x: 2, y: 1}]\n"
));
crate::register_ops! { SOLVE_MANY, DSOLVE_MANY }

pub static CHECKSOL: Op = Op::function(
    "checksol",
    "sympy.solvers.solvers.checksol",
    &[
        pos("f", Ty::Any),
        pos("symbol", Ty::Any),
        opt("sol", Ty::Any, Lit::None),
        varkw("flags"),
    ],
    Ty::Any,
    checksol,
);

pub static SOLVESET: Op = Op::function(
    "solveset",
    "sympy.solvers.solveset.solveset",
    &[
        pos("f", Ty::Expr),
        opt("symbol", Ty::Expr, Lit::None),
        opt("domain", Ty::Any, Lit::Name("Complexes")),
    ],
    Ty::Expr,
    solveset,
);

pub static SOLVESET_REAL: Op = Op::function(
    "solveset_real",
    "sympy.solvers.solveset.solveset_real",
    &[pos("f", Ty::Expr), pos("symbol", Ty::Expr)],
    Ty::Expr,
    solveset_real,
);

pub static SOLVESET_COMPLEX: Op = Op::function(
    "solveset_complex",
    "sympy.solvers.solveset.solveset_complex",
    &[pos("f", Ty::Expr), pos("symbol", Ty::Expr)],
    Ty::Expr,
    solveset_complex,
);

pub static NONLINSOLVE: Op = Op::function(
    "nonlinsolve",
    "sympy.solvers.solveset.nonlinsolve",
    &[pos("system", Ty::Any), varargs("symbols", Ty::Any)],
    Ty::Expr,
    nonlinsolve,
);

pub static RSOLVE: Op = Op::function(
    "rsolve",
    "sympy.solvers.recurr.rsolve",
    &[
        pos("f", Ty::Expr),
        pos("y", Ty::Expr),
        opt("init", Ty::Any, Lit::None),
    ],
    Ty::Expr,
    rsolve,
);

fn type_error(m: String) -> NativeError {
    NativeError::Core(Error::Type(m))
}

fn value_error(m: impl Into<String>) -> NativeError {
    NativeError::Core(Error::InvalidArgument(m.into()))
}

/// An explicit matrix's entries (an immutable matrix expression, or a
/// host matrix object); None for anything else.
fn matrix_entries(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Vec<Expr>>> {
    Ok(match v {
        Value::Expr(e) if bela_matrices::expressions::is_explicit(e) => {
            Some(bela_core::matrix_node::to_matrix(e)?.data)
        }
        value if crate::owner::native_result(value) => Some(
            crate::owner::data::<bela_core::matrix_data::Matrix>(ctx, "matrix.data", value)?.data,
        ),
        Value::Foreign(_)
            if crate::owner::boolean_host(ctx.host, "matrix.call.is_explicit_matrix", v) =>
        {
            Some(
                crate::owner::data_host::<bela_core::matrix_data::Matrix, _>(
                    ctx.core,
                    ctx.host,
                    "matrix.data",
                    v,
                )?
                .data,
            )
        }
        _ => None,
    })
}

/// SymPy's `iterable(v)` (strings and dicts excluded): the items, or None.
pub use crate::context::iterable_items::iterable_items;

/// `_flatten_input` of one equation: appended to `out`; false when it was
/// a matrix (or an `Eq` of matrices), whose entries make `f` not bare.
fn flatten_one(ctx: &Ctx<'_>, fi: &Value, out: &mut Vec<Expr>) -> Result<bool> {
    if let Some(es) = matrix_entries(ctx, fi)? {
        out.extend(es);
        return Ok(false);
    }
    let mut e = match fi {
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            ctx.core.poly_node(&p.poly, p.pure)
        }
        v => ctx.sympify_expr(v)?,
    };
    if bela_core::is_poly_node(&e) {
        e = ctx.core.poly_as_expr(&ctx.core.poly_of_node(&e)?);
    }
    if let Node::Compound(Compound::Equality, args) = e.node()
        && args.iter().any(bela_matrices::expressions::is_explicit)
    {
        // `fi.lhs - fi.rhs`: the matrices' difference, entry by entry.
        let (l, r) = (&args[0], &args[1]);
        let explicit = bela_matrices::expressions::is_explicit;
        if explicit(l) && explicit(r) {
            let (l, r) = (
                bela_core::matrix_node::to_matrix(l)?,
                bela_core::matrix_node::to_matrix(r)?,
            );
            if (l.rows, l.cols) != (r.rows, r.cols) {
                return Err(NativeError::Core(Error::Shape(format!(
                    "Matrix size mismatch: {:?} + {:?}.",
                    (l.rows, l.cols),
                    (r.rows, r.cols)
                ))));
            }
            for (a, b) in l.data.iter().zip(&r.data) {
                out.push(ctx.core.sub(a, b)?);
            }
        } else {
            let d = ctx.core.sub(l, r)?;
            out.extend(bela_core::matrix_node::to_matrix(&d)?.data);
        }
        return Ok(false);
    }
    out.push(e);
    Ok(true)
}

/// The solve flags of an option bag, by truth value (None: not given).
pub fn solve_flags(ctx: &Ctx<'_>, kw: &[(String, Value)]) -> Result<SolveFlags> {
    let mut f = SolveFlags::default();
    let get = |k: &str| kw.iter().rev().find(|(n, _)| n == k).map(|(_, v)| v);
    let flag = |k: &str| -> Result<Option<bool>> {
        match get(k) {
            None | Some(Value::None) => Ok(None),
            Some(v) => ctx.truthy(v).map(Some),
        }
    };
    for (slot, k) in [
        (&mut f.dict, "dict"),
        (&mut f.set, "set"),
        (&mut f.check, "check"),
        (&mut f.implicit, "implicit"),
        (&mut f.bivariate, "bivariate"),
        (&mut f.manual, "manual"),
        (&mut f.particular, "particular"),
        (&mut f.minimal, "minimal"),
        (&mut f.numerical, "numerical"),
        (&mut f.incomplete, "incomplete"),
    ] {
        if let Some(v) = flag(k)? {
            *slot = v;
        }
    }
    // cubics, quartics, quintics: once one is False, the rest are too.
    let mut default = true;
    for (slot, k) in [
        (&mut f.cubics, "cubics"),
        (&mut f.quartics, "quartics"),
        (&mut f.quintics, "quintics"),
    ] {
        let v = flag(k)?.unwrap_or(default);
        *slot = v;
        default = v;
    }
    f.simplify = flag("simplify")?;
    f.rational = flag("rational")?;
    f.quick = flag("quick")?;
    f.force = flag("force")?;
    if let Some(ex) = get("exclude")
        && !ex.is_none()
    {
        f.exclude = match ex {
            Value::Expr(e) => vec![e.clone()],
            v => match iterable_items(ctx, v)? {
                Some(xs) => xs
                    .iter()
                    .map(|x| ctx.sympify_expr(x))
                    .collect::<Result<_>>()?,
                None => {
                    return Err(type_error(format!(
                        "'{}' object is not iterable",
                        ctx.host.type_name(v)
                    )));
                }
            },
        };
    }
    Ok(f)
}

fn exprs(xs: Vec<Expr>) -> Vec<Value> {
    xs.into_iter().map(Value::Expr).collect()
}

fn sol_dict(s: Vec<(Expr, Expr)>) -> Value {
    Value::Dict(
        s.into_iter()
            .map(|(k, v)| (Value::Expr(k), Value::Expr(v)))
            .collect(),
    )
}

pub fn solve_output(r: SolveOutput) -> Value {
    match r {
        SolveOutput::Exprs(v) => Value::List(exprs(v)),
        SolveOutput::Dicts(v) => Value::List(v.into_iter().map(sol_dict).collect()),
        SolveOutput::Dict(s) => sol_dict(s),
        SolveOutput::Tuples(v) => {
            Value::List(v.into_iter().map(|t| Value::Tuple(exprs(t))).collect())
        }
        SolveOutput::Set(k, v) => Value::Tuple(vec![
            Value::List(exprs(k)),
            Value::Set(v.into_iter().map(|t| Value::Tuple(exprs(t))).collect()),
        ]),
        SolveOutput::Value(e) => Value::Expr(e),
    }
}

/// `solve(f, *symbols, **flags)`.
fn solve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let tracking = conditions::requested(ctx, &a.varkw)?;
    let f = a.value(0);
    let given = iterable_items(ctx, &f)?;
    let mut bare_f = given.is_none();
    let items = given.unwrap_or_else(|| vec![f.clone()]);
    let mut eqs = Vec::with_capacity(items.len());
    for fi in &items {
        bare_f &= flatten_one(ctx, fi, &mut eqs)?;
    }
    let mut ordered = true;
    let mut symbols = a.varargs.clone();
    if symbols.is_empty() {
        ordered = false;
    } else {
        if symbols.len() == 1
            && let Some(items) = iterable_items(ctx, &symbols[0])?
        {
            let s = symbols[0].clone();
            ordered = match &s {
                Value::List(_) | Value::Tuple(_) => true,
                Value::Set(_) => false,
                Value::Expr(_) => ctx.host.has_attr(&s, "__getitem__"),
                v => {
                    // A host set is sympified first (a `FiniteSet`, in
                    // its canonical order).
                    if matches!(ctx.host.items(v)?, Some(Items::Set(_))) {
                        false
                    } else {
                        ctx.host.has_attr(v, "__getitem__") || ctx.host.type_name(v) == "generator"
                    }
                }
            };
            symbols = match ctx.host.items(&s)? {
                Some(Items::Set(_)) if matches!(s, Value::Foreign(_)) => match ctx.sympify(&s)? {
                    Value::Expr(fs) => exprs(fs.args().to_vec()),
                    _ => items,
                },
                _ => items,
            };
        }
    }
    let symbols = symbols
        .iter()
        .map(|s| ctx.sympify_expr(s))
        .collect::<Result<Vec<_>>>()?;
    let flags = solve_flags(ctx, &a.varkw)?;
    let core = ctx.core;
    let premises = if tracking && let ([equation], [symbol]) = (eqs.as_slice(), symbols.as_slice())
    {
        let known = if core.free_symbols(equation).len() > 1 {
            ctx.host.global_assumptions()?
        } else {
            vec![]
        };
        use bela_solvers::solve::{affine_denominator_conditions, affine_slope_condition};
        let mut premises = affine_denominator_conditions(core, equation, symbol, &known)?;
        let slope = affine_slope_condition(core, equation, symbol, &known)?;
        premises.extend(slope.filter(|condition| !premises.contains(condition)));
        premises
    } else {
        vec![]
    };
    let r = crate::call_hooks::with_units(ctx, || {
        core.solve_public(eqs, bare_f, symbols, ordered, flags)
    })?;
    let result = solve_output(r);
    Ok(if tracking {
        conditions::output(result, premises)
    } else {
        result
    })
}

/// Whether `v` is a Python `dict` (a mapping SymPy's `isinstance(v,
/// dict)` accepts).
fn is_dict(ctx: &Ctx<'_>, v: &Value) -> Result<bool> {
    Ok(match v {
        Value::Dict(_) => true,
        Value::Foreign(_) => {
            matches!(ctx.host.items(v)?, Some(Items::Mapping(_)))
                && !ctx.host.has_attr(v, "is_Basic")
        }
        _ => false,
    })
}

/// `checksol(f, symbol, sol=None, **flags)`.
fn checksol(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, symbol, sol) = (a.value(0), a.value(1), a.value(2));
    let pairs: Vec<(Value, Value)> = if !sol.is_none() {
        vec![(symbol, sol)]
    } else if is_dict(ctx, &symbol)? {
        match ctx.items(&symbol)? {
            Some(Items::Mapping(kv)) => kv,
            _ => vec![],
        }
    } else {
        return Err(value_error(format!(
            "Expecting (sym, val) or ({{sym: val}}, None) but got ({}, {})",
            ctx.host.to_str(&symbol)?,
            ctx.host.to_str(&sol)?
        )));
    };
    let mut opts = CheckOpts::default();
    for (slot, k) in [
        (&mut opts.minimal, "minimal"),
        (&mut opts.numerical, "numerical"),
        (&mut opts.simplify, "simplify"),
        (&mut opts.force, "force"),
    ] {
        if let Some((_, v)) = a.varkw.iter().rev().find(|(n, _)| n == k) {
            *slot = ctx.truthy(v)?;
        }
    }
    check_one(ctx, &f, &pairs, opts)
}

fn check_one(ctx: &Ctx<'_>, f: &Value, pairs: &[(Value, Value)], opts: CheckOpts) -> Result<Value> {
    if let Some(fs) = iterable_items(ctx, f)? {
        if fs.is_empty() {
            return Err(value_error("no functions to check"));
        }
        // `fuzzy_and` over a generator: stops at the first False.
        let mut unknown = false;
        for fi in &fs {
            match check_one(ctx, fi, pairs, opts)? {
                Value::Bool(false) => return Ok(Value::Bool(false)),
                Value::Bool(true) => {}
                _ => unknown = true,
            }
        }
        return Ok(if unknown {
            Value::None
        } else {
            Value::Bool(true)
        });
    }
    let mut e = match f {
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            ctx.core.poly_as_expr(&p.poly)
        }
        v if ctx.string_value(v).is_some() => ctx.sympify_expr(v)?,
        v => ctx.basic(v)?,
    };
    if bela_core::is_poly_node(&e) {
        e = ctx.core.poly_as_expr(&ctx.core.poly_of_node(&e)?);
    }
    let pairs = pairs
        .iter()
        .map(|(k, v)| Ok((ctx.sympify_expr(k)?, ctx.sympify_expr(v)?)))
        .collect::<Result<Vec<_>>>()?;
    Ok(ctx
        .core
        .checksol(&e, &pairs, opts)?
        .map_or(Value::None, Value::Bool))
}

/// `_valid(e, what)` of the `solveset` shell: `sympify(e)`, a `ValueError`
/// for anything that is not a `Basic`.
fn valid(ctx: &Ctx<'_>, v: &Value, what: &str) -> Result<Expr> {
    let r = match v {
        Value::Expr(e) => return Ok(e.clone()),
        v => match ctx.host.try_sympify(ctx.core, v, false) {
            Ok(r) => r,
            Err(NativeError::Core(Error::Type(_))) => None,
            Err(e) => return Err(e),
        },
    };
    match r {
        Some(Value::Expr(e)) => Ok(e),
        Some(ref p @ Value::Payload(ref __n16_payload_0))
            if bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, _)) =>
        {
            let _ = bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .expect("checked descriptor");
            Ok(p.to_expr().expect("a poly"))
        }
        _ => Err(value_error(format!(
            "{} is not a valid SymPy {what}",
            ctx.host.to_str(v)?
        ))),
    }
}

/// The domain of `solveset`: a SymPy `Set`.
fn domain(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    match v {
        Value::Builtin("Complexes") => Ok(ctx.core.set_singleton(Compound::Complexes)),
        Value::Builtin("Reals") => Ok(ctx.core.set_singleton(Compound::Reals)),
        Value::Expr(e)
            if ctx
                .host
                .instances(std::slice::from_ref(e), &[Value::Class("Set".into())])?[0] =>
        {
            Ok(e.clone())
        }
        v => Err(value_error(format!(
            "{} is not a valid domain",
            ctx.host.to_str(v)?
        ))),
    }
}

fn solveset_in(ctx: &Ctx<'_>, f: &Value, symbol: &Value, d: &Value) -> Result<Value> {
    let f = valid(ctx, f, "expression")?;
    let symbol = match symbol {
        Value::None => None,
        s => Some(valid(ctx, s, "symbol")?),
    };
    let d = domain(ctx, d)?;
    let core = ctx.core;
    let r = ctx.detached(|| core.solveset_parametric(&f, symbol.as_ref(), &d))?;
    Ok(Value::Expr(r))
}

/// `solveset(f, symbol=None, domain=S.Complexes)`.
fn solveset(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    solveset_in(ctx, &a.value(0), &a.value(1), &a.value(2))
}

/// `solveset_real(f, symbol)`.
fn solveset_real(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    solveset_in(ctx, &a.value(0), &a.value(1), &Value::Builtin("Reals"))
}

/// `solveset_complex(f, symbol)`.
fn solveset_complex(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    solveset_in(ctx, &a.value(0), &a.value(1), &Value::Builtin("Complexes"))
}

/// `hasattr(v, "__iter__")`.
fn has_iter(ctx: &Ctx<'_>, v: &Value) -> bool {
    match v {
        Value::List(_) | Value::Tuple(_) | Value::Set(_) | Value::Dict(_) | Value::Str(_) => true,
        Value::Iter(_) => true,
        value if crate::owner::native_result(&value) => true,
        Value::None | Value::Bool(_) | Value::Int(_) | Value::Float(_) => false,
        Value::Class(_) | Value::Builtin(_) => false,
        Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::Tuple, _)) => true,
        v => ctx.host.has_attr(v, "__iter__"),
    }
}

/// `hasattr(v, "__getitem__")`.
fn has_getitem(ctx: &Ctx<'_>, v: &Value) -> bool {
    match v {
        Value::List(_) | Value::Tuple(_) | Value::Dict(_) | Value::Str(_) => true,
        value if crate::owner::native_result(value) => true,
        Value::Set(_) | Value::Iter(_) | Value::None | Value::Bool(_) | Value::Int(_) => false,
        Value::Float(_) | Value::Class(_) | Value::Builtin(_) => false,
        Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::Tuple, _)) => true,
        v => ctx.host.has_attr(v, "__getitem__"),
    }
}

/// `nonlinsolve(system, *symbols)`.
fn nonlinsolve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let msg = || {
        bela_core::error_text::filldedent(
            "Symbols must be given, for which solution of the system is to be found.",
        )
    };
    let system = a.value(0);
    if !ctx.truthy(&system)? {
        return Ok(Value::Expr(ctx.core.set_singleton(Compound::EmptySet)));
    }
    let Some(first) = a.varargs.first() else {
        return Err(value_error(msg()));
    };
    let symbols = if has_iter(ctx, first) {
        first.clone()
    } else {
        Value::Tuple(a.varargs.clone())
    };
    let is_set_or_dict = match &symbols {
        Value::Set(_) | Value::Dict(_) => true,
        Value::Foreign(_) => matches!(
            ctx.host.items(&symbols)?,
            Some(Items::Set(_) | Items::Mapping(_))
        ),
        _ => false,
    };
    if !has_getitem(ctx, &symbols) || is_set_or_dict || !ctx.truthy(&symbols)? {
        return Err(NativeError::Core(Error::Index(msg())));
    }
    let items = |v: &Value| -> Result<Vec<Value>> {
        iterable_items(ctx, v)?.ok_or_else(|| {
            type_error(format!(
                "'{}' object is not iterable",
                ctx.host.type_name(v)
            ))
        })
    };
    let eqs = items(&system)?
        .iter()
        .map(|e| ctx.sympify_expr(e))
        .collect::<Result<Vec<_>>>()?;
    let syms = items(&symbols)?
        .iter()
        .map(|s| ctx.basic(s))
        .collect::<Result<Vec<_>>>()?;
    let core = ctx.core;
    Ok(Value::Expr(ctx.detached(|| core.nonlinsolve(&eqs, &syms))?))
}

/// `rsolve(f, y, init=None)`.
fn rsolve(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let f = a.expr(ctx, 0)?;
    let y = a.expr(ctx, 1)?;
    let init = a.value(2);
    let core = ctx.core;
    let mut pairs = vec![];
    match &init {
        Value::None => {}
        Value::List(xs) => {
            for (i, v) in xs.iter().enumerate() {
                pairs.push((core.integer(i as i64), ctx.basic(v)?));
            }
        }
        v => match ctx.items(v)? {
            Some(Items::Mapping(kv)) => {
                for (k, x) in kv {
                    pairs.push((ctx.basic(&k)?, ctx.basic(&x)?));
                }
            }
            Some(Items::Sequence(xs)) if ctx.host.type_name(v) == "list" => {
                for (i, x) in xs.iter().enumerate() {
                    pairs.push((core.integer(i as i64), ctx.basic(x)?));
                }
            }
            // SymPy reads anything else with `init.items()`.
            _ => {
                return Err(NativeError::Core(Error::Attribute(format!(
                    "'{}' object has no attribute 'items'",
                    ctx.host.type_name(v)
                ))));
            }
        },
    }
    let r = ctx.detached(|| core.rsolve(&f, &y, &pairs))?;
    Ok(r.map_or(Value::None, Value::Expr))
}

const DSOLVE_PARAMS: &[Param] = &[
    pos("eq", Ty::Any),
    opt("func", Ty::Any, Lit::None),
    opt("hint", Ty::Str, Lit::Str("default")),
    opt("simplify", Ty::Truthy, Lit::Bool(true)),
    opt("ics", Ty::Any, Lit::None),
    opt("xi", Ty::Any, Lit::None),
    opt("eta", Ty::Any, Lit::None),
    opt("x0", Ty::Any, Lit::Int(0)),
    opt("n", Ty::Any, Lit::Int(6)),
    varkw("kwargs"),
];

pub static DSOLVE: Op = Op::function(
    "dsolve",
    "sympy.solvers.ode.ode.dsolve",
    DSOLVE_PARAMS,
    Ty::Any,
    |ctx, args| dsolve(ctx, args, false),
);

pub static DSOLVE_NATIVE: Op = Op::function(
    "dsolve_native",
    "sympy_bela.solvers.ode.ode.dsolve_native",
    DSOLVE_PARAMS,
    Ty::Any,
    |ctx, args| dsolve(ctx, args, true),
);

/// `_solution(sols)`: one solution itself, else the list.
fn ode_solution(mut sols: Vec<Expr>) -> Value {
    if sols.len() == 1 {
        Value::Expr(sols.pop().expect("one"))
    } else {
        Value::List(exprs(sols))
    }
}

/// `dsolve(eq, func=None, hint="default", simplify=True, ics=None,
/// xi=None, eta=None, x0=0, n=6, **kwargs)`.
fn dsolve(ctx: &Ctx<'_>, a: &Args, native: bool) -> Result<Value> {
    use bela_ode::ode::AllValue;
    use bela_ode::ode::DsolveOut;
    use bela_ode::ode::OdeOpts;
    use bela_ode::ode::dsolve;
    let eq = a.value(0);
    if let Some(items) = iterable_items(ctx, &eq)? {
        if native
            && items.len() == 2
            && ctx.string(&a.value(2), "hint")? == "default"
            && ctx.truthy(&a.value(3))?
            && !ctx.truthy(&a.value(4))?
            && let Some(funcs) = iterable_items(ctx, &a.value(1))?
            && funcs.len() == 2
        {
            let convert = |v: &[Value]| {
                v.iter()
                    .map(|e| ctx.sympify_expr(e))
                    .collect::<Result<Vec<_>>>()
            };
            if let (Ok(eqs), Ok(funcs)) = (convert(&items), convert(&funcs))
                && let Some((_, solution)) = crate::call_hooks::with_units(ctx, || {
                    Ok(crate::ode_rules::solve_system(ctx.core, &eqs, &funcs))
                })?
            {
                return Ok(ode_solution(solution));
            }
        }
        // A system: `_dsolve_iterable(eq, func, ics)`.
        return ctx.host.call_function(
            "sympy_bela.solvers.ode.systems",
            "_dsolve_iterable",
            vec![eq, a.value(1), a.value(4)],
            vec![],
        );
    }
    let eq = ctx.sympify_expr(&eq)?;
    let opt_expr = |v: Value| -> Result<Option<Expr>> {
        match v {
            Value::None => Ok(None),
            v => ctx.sympify_expr(&v).map(Some),
        }
    };
    let func = opt_expr(a.value(1))?;
    let hint = ctx.string(&a.value(2), "hint")?;
    let simplify = ctx.truthy(&a.value(3))?;
    // `_ics_pairs(ics)`: the items of `sympify(ics)`.
    let ics = match a.value(4) {
        Value::None => vec![],
        v => {
            let d = match v {
                Value::Dict(_) => v,
                v => ctx.sympify(&v)?,
            };
            match ctx.items(&d)? {
                Some(Items::Mapping(kv)) => kv
                    .iter()
                    .map(|(k, x)| Ok((ctx.sympify_expr(k)?, ctx.sympify_expr(x)?)))
                    .collect::<Result<Vec<_>>>()?,
                _ => {
                    return Err(NativeError::Core(Error::Attribute(format!(
                        "'{}' object has no attribute 'items'",
                        ctx.host.type_name(&d)
                    ))));
                }
            }
        }
    };
    let xi = opt_expr(a.value(5))?;
    let eta = opt_expr(a.value(6))?;
    let x0 = opt_expr(a.value(7))?;
    let n = match a.value(8) {
        Value::None => None,
        v => Some(usize::try_from(ctx.index(&v, "n")?).map_err(|_| {
            NativeError::Core(Error::Overflow(
                "can't convert negative int to unsigned".into(),
            ))
        })?),
    };
    let opts = OdeOpts {
        hint,
        ics,
        xi,
        eta,
        x0,
        n,
    };
    let core = ctx.core;
    let r = crate::call_hooks::with_units(ctx, || {
        if native
            && simplify
            && opts.hint() == "default"
            && opts.ics.is_empty()
            && let Some((_rule_id, solution)) = crate::ode_rules::solve(core, &eq, func.as_ref())
        {
            return Ok(DsolveOut::Sols(vec![solution]));
        }
        if native
            && simplify
            && let Some((_rule_id, solution)) =
                crate::ode_rules::solve_requested_jet(core, &eq, func.as_ref(), &opts)
        {
            return Ok(DsolveOut::Sols(vec![solution]));
        }
        if native
            && simplify
            && let Some(solutions) =
                crate::ode_rules::solve_principal_separable(core, &eq, func.as_ref(), &opts)
        {
            return Ok(DsolveOut::Sols(solutions));
        }
        if native
            && simplify
            && opts.hint() == "default"
            && let Some((_rule_id, solution)) =
                crate::ode_rules::solve_separable(core, &eq, func.as_ref(), &opts)
        {
            return Ok(DsolveOut::Sols(vec![solution]));
        }
        if native
            && simplify
            && let Some((_rule_id, solution)) =
                crate::ode_rules::solve_impulse(core, &eq, func.as_ref(), &opts)
        {
            return Ok(DsolveOut::Sols(vec![solution]));
        }
        let result = if native {
            dsolve(core, &eq, func.as_ref(), simplify, &opts)
        } else {
            bela_ode::ode::dsolve_sympy(core, &eq, func.as_ref(), simplify, &opts)
        };
        if matches!(result, Err(Error::NotImplemented(_)))
            && native
            && simplify
            && opts.hint() == "default"
            && opts.ics.is_empty()
            && let Some((_rule_id, solution)) =
                crate::ode_rules::solve_fallback(core, &eq, func.as_ref())
        {
            return Ok(DsolveOut::Sols(vec![solution]));
        }
        if matches!(result, Err(Error::NotImplemented(_)))
            && native
            && simplify
            && let Some((_rule_id, solution)) =
                crate::ode_rules::solve_ivp(core, &eq, func.as_ref(), &opts)
        {
            return Ok(DsolveOut::Sols(vec![solution]));
        }
        result
    })?;
    Ok(match r {
        DsolveOut::Sols(s) => ode_solution(s),
        DsolveOut::All(items) => {
            let mut out = Vec::with_capacity(items.len());
            for (k, v) in items {
                let v = match v {
                    AllValue::Sols(s) => ode_solution(s),
                    AllValue::Hint(h) => Value::str(&h),
                    AllValue::Order(n) => Value::int(n as i64),
                    AllValue::Failed(e) => ctx.host.error_value(NativeError::Core(e))?,
                };
                out.push((Value::str(&k), v));
            }
            Value::Dict(out)
        }
    })
}

bela_native_base::independent_call!(
    DSOLVE_MANY,
    "dsolve_many",
    DSOLVE,
    Some(8),
    dsolve_request,
    "dsolve",
    ">>> from sympy_bela import dsolve_many\n\
     >>> from sympy_bela.sympy import Function, symbols\n\
     >>> x = symbols(\"x\")\n\
     >>> f = Function(\"f\")\n\
     >>> dsolve_many([f(x).diff(x) - f(x), f(x).diff(x) - 1], f(x))\n\
     [Eq(f(x), C1*exp(x)), Eq(f(x), C1 + x)]\n"
);

fn dsolve_request(_: &Ctx<'_>, a: &Args) -> bool {
    use bela_native_base::independent_calls::scalar_tree;
    let Some(Value::Expr(eq)) = a.given(0) else {
        return false;
    };
    a.varkw.is_empty()
        && scalar_tree(eq, &[Compound::Equality, Compound::Derivative, Compound::Tuple])
        && a.given(1).is_none_or(|v| matches!(v, Value::None)
            || matches!(v, Value::Expr(f) if scalar_tree(f, &[]) && matches!(f.node(), Node::Apply(..))))
        && a.given(2).is_none_or(|v| matches!(v, Value::Str(hint) if hint.as_ref() != "all" && hint.as_ref() != "all_Integral"))
        && a.given(3).is_none_or(|v| matches!(v, Value::Bool(_)))
        && (4..=6).all(|i| a.given(i).is_none_or(Value::is_none))
        && (7..=8).all(|i| a.given(i).is_none_or(|v| matches!(v, Value::None | Value::Int(_))))
}
