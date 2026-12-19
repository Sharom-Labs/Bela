//! Small helpers shared by the ODE solvers: SymPy's expression methods
//! (`diff`, `match`, `coeff`, `collect`, ...) as short free functions.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_simplify::prelude::SeparatevarsContext as _;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use crate::build::matching::Repl;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::function::FunctionHead;
use crate::hash::ExprSet;
use crate::number::Number;
use crate::order::sympy_args;
use crate::solve::SolveFlags;
use crate::solve::SolveOutput;
use crate::{Error, Result};

pub use crate::util::{atoms_where, has, has_where, is_add, is_mul, is_symbol};

/// An integer number as `i64`.
pub fn num_to_i64(n: &Number) -> Option<i64> {
    match n {
        Number::Integer(i) => i.to_i64(),
        _ => None,
    }
}

// -- predicates --

pub fn is_pow(e: &Expr) -> bool {
    matches!(e.node(), Node::Pow(_))
}

pub fn is_func(e: &Expr, f: Func) -> bool {
    matches!(e.node(), Node::Func(g, _) if *g == f)
}

pub fn is_kind(e: &Expr, k: Compound) -> bool {
    matches!(e.node(), Node::Compound(j, _) if *j == k)
}

#[doc(hidden)]
pub fn is_derivative(e: &Expr) -> bool {
    is_kind(e, Compound::Derivative)
}

#[doc(hidden)]
pub fn is_integral(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(Compound::Integral | Compound::NonElementaryIntegral, _)
    )
}

#[doc(hidden)]
pub fn is_eq(e: &Expr) -> bool {
    is_kind(e, Compound::Equality)
}

/// `isinstance(e, AppliedUndef)`.
#[doc(hidden)]
pub fn is_applied_undef(e: &Expr) -> bool {
    matches!(e.node(), Node::Apply(h, _) if h.is_undefined())
}

/// `e.is_Function`: an applied function (built-in or user-defined).
pub fn is_function(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(..) | Node::Apply(..))
}

/// `e.func == Symbol`: a plain symbol (not a `Dummy` or `Wild`).
pub fn is_plain_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(s) if s.dummy_index().is_none()
        && !s.is_wild()
        && !s.is_wild_function()
        && s.subclass().is_none())
}

pub fn is_number(e: &Expr) -> bool {
    matches!(e.node(), Node::Number(_))
}

#[doc(hidden)]
pub fn is_rational_lit(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

pub fn is_integer_lit(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(_)))
}

pub fn is_float_lit(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Float(_)))
}

pub fn is_true(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True))
}

pub fn is_false(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::False))
}

pub fn is_special(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(t) if *t == s)
}

/// `e.has(oo, -oo, zoo, nan)`.
#[doc(hidden)]
pub fn has_infinity(e: &Expr) -> bool {
    has_where(e, |n| {
        matches!(
            n.node(),
            Node::Special(
                Special::Infinity
                    | Special::NegativeInfinity
                    | Special::ComplexInfinity
                    | Special::NaN
            )
        )
    })
}

pub fn has_integral(e: &Expr) -> bool {
    has_where(e, is_integral)
}

pub fn has_func(e: &Expr, f: Func) -> bool {
    has_where(e, |n| is_func(n, f))
}

/// `e.has(Order)`.
pub fn has_order(e: &Expr) -> bool {
    has_where(e, |n| is_kind(n, Compound::Order))
}

// -- structure --

/// The arguments of `e` in SymPy's order.
pub fn args(e: &Expr) -> Vec<Expr> {
    sympy_args(e)
}

#[doc(hidden)]
pub fn lhs(e: &Expr) -> Expr {
    e.args()[0].clone()
}

#[doc(hidden)]
pub fn rhs(e: &Expr) -> Expr {
    e.args()[1].clone()
}

/// The head of an applied undefined function `f(x)`.
#[doc(hidden)]
pub fn head(e: &Expr) -> Option<FunctionHead> {
    match e.node() {
        Node::Apply(h, _) => Some(h.clone()),
        _ => None,
    }
}

/// The distinct applied undefined functions in `e` (`e.atoms(AppliedUndef)`).
pub fn applied_undefs(e: &Expr) -> Vec<Expr> {
    atoms_where(e, is_applied_undef)
}

/// The distinct derivatives in `e` (`e.atoms(Derivative)`).
pub fn derivatives(e: &Expr) -> Vec<Expr> {
    atoms_where(e, is_derivative)
}

/// `e.free_symbols`.
pub fn free(c: &Context, e: &Expr) -> ExprSet {
    c.free_symbols(e)
}

pub fn has_free(c: &Context, e: &Expr, s: &Expr) -> bool {
    c.free_symbols(e).contains(s)
}

/// `e.atoms(Symbol)`, sorted.
pub fn symbol_atoms(e: &Expr) -> Vec<Expr> {
    let mut v = atoms_where(e, is_symbol);
    crate::order::ordered(&mut v);
    v
}

/// `e.count(x)`: the number of subexpressions equal to `x`, counted with
/// repetition in the tree.
pub fn count(e: &Expr, x: &Expr) -> usize {
    if e == x {
        return 1;
    }
    e.args().iter().map(|a| count(a, x)).sum()
}

// -- construction --

#[doc(hidden)]
pub fn int(c: &Context, v: i64) -> Expr {
    c.integer(v)
}

pub fn rat(c: &Context, p: i64, q: i64) -> Expr {
    c.rational(p, q).expect("nonzero denominator")
}

#[doc(hidden)]
pub fn add(c: &Context, v: Vec<Expr>) -> Expr {
    c.add_(v)
}

#[doc(hidden)]
pub fn mul(c: &Context, v: Vec<Expr>) -> Expr {
    c.mul_(v)
}

#[doc(hidden)]
pub fn a2(c: &Context, a: &Expr, b: &Expr) -> Expr {
    c.add_(vec![a.clone(), b.clone()])
}

#[doc(hidden)]
pub fn m2(c: &Context, a: &Expr, b: &Expr) -> Expr {
    c.mul_(vec![a.clone(), b.clone()])
}

#[doc(hidden)]
pub fn sub(c: &Context, a: &Expr, b: &Expr) -> Expr {
    c.sub_(a, b)
}

#[doc(hidden)]
pub fn div(c: &Context, a: &Expr, b: &Expr) -> Expr {
    c.div_(a, b)
}

#[doc(hidden)]
pub fn neg(c: &Context, a: &Expr) -> Expr {
    c.neg_(a)
}

#[doc(hidden)]
pub fn pow(c: &Context, a: &Expr, b: &Expr) -> Expr {
    c.pow_(a, b)
}

#[doc(hidden)]
pub fn powi(c: &Context, a: &Expr, n: i64) -> Expr {
    c.pow_(a, &c.integer(n))
}

#[doc(hidden)]
pub fn sqrt(c: &Context, a: &Expr) -> Expr {
    c.pow_(a, &rat(c, 1, 2))
}

#[doc(hidden)]
pub fn func(c: &Context, f: Func, a: &[Expr]) -> Result<Expr> {
    c.func(f, a)
}

#[doc(hidden)]
pub fn f1(c: &Context, f: Func, a: &Expr) -> Result<Expr> {
    c.func(f, std::slice::from_ref(a))
}

pub fn exp(c: &Context, a: &Expr) -> Result<Expr> {
    f1(c, Func::Exp, a)
}

pub fn log(c: &Context, a: &Expr) -> Result<Expr> {
    f1(c, Func::Log, a)
}

pub fn symbol(c: &Context, name: &str) -> Expr {
    c.symbol(name)
}

#[doc(hidden)]
pub fn dummy(c: &Context, name: &str) -> Expr {
    c.dummy(Some(name), &[], None).expect("a Dummy")
}

/// `Dummy()` with SymPy's automatic name.
pub fn dummy_anon(c: &Context) -> Expr {
    c.dummy(None, &[], None).expect("a Dummy")
}

/// `Wild(name, exclude=exclude)`.
pub fn wild(c: &Context, name: &str, exclude: &[Expr]) -> Result<Expr> {
    c.wild(name, &[], exclude.to_vec(), vec![])
}

/// `Eq(a, b)` (evaluated).
pub fn eq(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    c.relational(Compound::Equality, a, b)
}

/// `Tuple(*args)`.
pub fn tuple(c: &Context, a: Vec<Expr>) -> Expr {
    c.tuple_(a)
}

/// `f(*args)` for a function head.
pub fn apply(c: &Context, h: &FunctionHead, a: &[Expr]) -> Result<Expr> {
    c.apply(h, a)
}

/// `Integral(f, x)`.
#[doc(hidden)]
pub fn integral(c: &Context, f: &Expr, x: &Expr) -> Result<Expr> {
    c.integral_indef(f, x)
}

/// `Integral(f, (x, a, b))`, `a` or `b` possibly `None`.
#[doc(hidden)]
pub fn integral_lim(
    c: &Context,
    f: &Expr,
    x: &Expr,
    a: Option<&Expr>,
    b: Option<&Expr>,
) -> Result<Expr> {
    c.integral_opt(f, x, a, b)
}

/// `integrate(f, x)`.
#[doc(hidden)]
pub fn integrate(c: &Context, f: &Expr, x: &Expr) -> Result<Expr> {
    c.integrate_x(f, x)
}

/// `Subs(expr, x, p)`.
pub fn subs_obj(c: &Context, e: &Expr, x: &Expr, p: &Expr) -> Result<Expr> {
    c.subs_new(e, vec![x.clone()], vec![p.clone()])
}

// -- calculus --

/// `e.diff(x)`.
pub fn diff(c: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
    c.diff1(e, x)
}

/// `e.diff(x, n)` (`e` itself for `n = 0`).
#[doc(hidden)]
pub fn diffn(c: &Context, e: &Expr, x: &Expr, n: usize) -> Result<Expr> {
    if n == 0 {
        return Ok(e.clone());
    }
    c.derivative_(e, vec![(x.clone(), c.integer(n as i64))], true)
}

/// `e.diff(*variable_count)` for a derivative's `(variable, count)` pairs.
pub fn diff_vc(c: &Context, e: &Expr, vc: &[(Expr, Expr)]) -> Result<Expr> {
    c.derivative_(e, vc.to_vec(), true)
}

/// The `(variable, count)` pairs of a `Derivative`.
pub fn variable_count(d: &Expr) -> Vec<(Expr, Expr)> {
    d.args()[1..]
        .iter()
        .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
        .collect()
}

/// `d.variables`: each variable repeated by its count.
pub fn variables(d: &Expr) -> Vec<Expr> {
    let mut out = vec![];
    for (v, n) in variable_count(d) {
        let k = n.as_number().and_then(num_to_i64).unwrap_or(1);
        for _ in 0..k {
            out.push(v.clone());
        }
    }
    out
}

/// `e.doit()`.
pub fn doit(c: &Context, e: &Expr) -> Result<Expr> {
    c.doit(e)
}

// -- substitution --

#[doc(hidden)]
pub fn subs(c: &Context, e: &Expr, old: &Expr, new: &Expr) -> Result<Expr> {
    c.subs(e, old, new)
}

/// `e.subs([(old, new), ...])`, in order.
pub fn subs_seq(c: &Context, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
    let mut r = e.clone();
    for (o, n) in pairs {
        r = c.subs(&r, o, n)?;
    }
    Ok(r)
}

/// `e.subs({old: new, ...})`.
pub fn subs_dict(c: &Context, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
    c.subs_dict(e, pairs)
}

/// `e.xreplace({old: new, ...})`.
pub fn xreplace(e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
    if pairs.is_empty() {
        return Ok(e.clone());
    }
    let map = pairs.iter().cloned().collect();
    Ok(crate::subs::xreplace(std::slice::from_ref(e), &map)?
        .pop()
        .unwrap())
}

// -- matching --

/// `e.match(pattern)`.
pub fn mtch(c: &Context, e: &Expr, pat: &Expr) -> Result<Option<Repl>> {
    c.pattern_match(e, pat, false)
}

/// `m[w]` of a match (`None` if missing).
pub fn get(m: &Repl, w: &Expr) -> Option<Expr> {
    m.0.iter().find(|(k, _)| k == w).map(|(_, v)| v.clone())
}

/// `m.get(w, 0)`.
pub fn get0(c: &Context, m: &Repl, w: &Expr) -> Expr {
    get(m, w).unwrap_or_else(|| c.zero())
}

// -- simplification and algebra --

#[doc(hidden)]
pub fn expand(c: &Context, e: &Expr) -> Result<Expr> {
    c.expand(e)
}

/// `expand_mul(e)`.
pub fn expand_mul(c: &Context, e: &Expr) -> Expr {
    c.expand_mul_(e)
}

/// `_mexpand(e)`.
pub fn mexpand(c: &Context, e: &Expr) -> Expr {
    c.mexpand_(e)
}

pub fn simplify(c: &Context, e: &Expr) -> Result<Expr> {
    c.simplified(e)
}

#[doc(hidden)]
pub fn cancel(c: &Context, e: &Expr) -> Result<Expr> {
    c.cancel(e, &[])
}

pub fn factor(c: &Context, e: &Expr) -> Result<Expr> {
    c.factor(e, &[])
}

pub fn together(c: &Context, e: &Expr) -> Result<Expr> {
    c.together(e)
}

/// `e.as_numer_denom()`.
pub fn numer_denom(c: &Context, e: &Expr) -> (Expr, Expr) {
    c.as_numer_denom(e)
}

/// `e.coeff(x)`.
#[doc(hidden)]
pub fn coeff(c: &Context, e: &Expr, x: &Expr) -> Expr {
    c.expr_coeff(e, x)
}

/// `e.as_independent(*deps, as_Add=as_add)`.
pub fn as_independent(
    c: &Context,
    e: &Expr,
    deps: &[Expr],
    as_add: Option<bool>,
) -> (Expr, Expr) {
    c.as_independent(e, deps, as_add)
}

/// `collect(e, syms, exact=exact)`.
pub fn collect(c: &Context, e: &Expr, syms: &[Expr], exact: Option<bool>) -> Result<Expr> {
    match c.collect(e, syms, true, Some(exact.unwrap_or(false)))? {
        Ok(r) => Ok(r),
        Err(pairs) => Ok(c.add_(pairs.into_iter().map(|(k, v)| c.mul_(vec![k, v])).collect())),
    }
}

/// `collect(e, syms, func=f)`: the coefficients mapped by `f` (with
/// `evaluate=True`, which collects inside the terms first).
pub fn collect_func(
    c: &Context,
    e: &Expr,
    syms: &[Expr],
    f: impl Fn(&Expr) -> Result<Expr>,
) -> Result<Expr> {
    let simple = |s: &Expr| {
        is_symbol(s)
            || is_symbol(&c.neg_(s))
            || has_where(s, |n| matches!(n.node(), Node::Symbol(w) if w.is_wild()))
    };
    let mut reps: Vec<(Expr, Expr)> = vec![];
    for s in syms {
        if !simple(s) && !reps.iter().any(|(k, _)| k == s) {
            let d = c.dummy(None, &[(crate::assume::Fact::Commutative, true)], None)?;
            reps.push((s.clone(), d));
        }
    }
    let syms2: Vec<Expr> = syms
        .iter()
        .map(|s| {
            reps.iter()
                .find(|(k, _)| k == s)
                .map_or_else(|| s.clone(), |(_, d)| d.clone())
        })
        .collect();
    let e2 = if reps.is_empty() {
        e.clone()
    } else {
        c.subs_dict(e, &reps)?
    };
    let r = collect_rec(c, &e2, &syms2, &f)?;
    let back: Vec<(Expr, Expr)> = reps.into_iter().map(|(k, d)| (d, k)).collect();
    xreplace(&r, &back)
}

fn collect_rec(
    c: &Context,
    expr: &Expr,
    syms: &[Expr],
    f: &dyn Fn(&Expr) -> Result<Expr>,
) -> Result<Expr> {
    let expr = match expr.node() {
        Node::Add(_) => {
            let o = c.get_o(expr);
            let mut parts = vec![];
            for a in args(expr) {
                if Some(&a) != o.as_ref() {
                    parts.push(collect_rec(c, &a, syms, f)?);
                }
            }
            let mut r = c.add_(parts);
            if let Some(o) = o {
                r = c.add_(vec![r, o]);
            }
            r
        }
        Node::Mul(_) => {
            let parts = args(expr)
                .iter()
                .map(|a| collect_rec(c, a, syms, f))
                .collect::<Result<Vec<_>>>()?;
            return Ok(c.mul_(parts));
        }
        Node::Pow([b, e]) => {
            let b = collect_rec(c, b, syms, f)?;
            return Ok(c.pow_(&b, e));
        }
        _ => expr.clone(),
    };
    let pairs = match c.collect(&expr, syms, false, Some(false))? {
        Err(p) => p,
        Ok(r) => vec![(c.one(), r)],
    };
    let mut terms = vec![];
    for (k, v) in pairs {
        terms.push(c.mul_(vec![k, f(&v)?]));
    }
    Ok(c.add_(terms))
}

/// `collect(e, syms, evaluate=False)`: the `(key, coefficient)` pairs.
pub fn collect_dict(c: &Context, e: &Expr, syms: &[Expr]) -> Result<Vec<(Expr, Expr)>> {
    match c.collect(e, syms, false, Some(false))? {
        Err(p) => Ok(p),
        Ok(r) => Ok(vec![(c.one(), r)]),
    }
}

/// `powsimp(e)`.
pub fn powsimp(c: &Context, e: &Expr) -> Expr {
    c.powsimp(e, false, crate::build::power_options::Combine::All, false)
}

/// `powsimp(e, combine='exp', deep=True)`.
pub fn powsimp_exp_deep(c: &Context, e: &Expr) -> Expr {
    c.powsimp(e, true, crate::build::power_options::Combine::Exp, false)
}

/// `separatevars(e)`.
pub fn separatevars(c: &Context, e: &Expr) -> Result<Expr> {
    c.separatevars(e, false)
}

/// The parts of `separatevars(e, dict=True, symbols=symbols)`: the factor
/// of each symbol, then the coefficient; `None` when a factor holds two of
/// the symbols.
pub fn separatevars_dict(
    c: &Context,
    e: &Expr,
    symbols: &[Expr],
) -> Result<Option<Vec<Expr>>> {
    let expr = c.separatevars(e, false)?;
    let mut parts: Vec<Vec<Expr>> = vec![vec![]; symbols.len() + 1];
    for i in c.make_mul_args(&expr) {
        let fs = c.free_symbols(&i);
        let hits: Vec<usize> = (0..symbols.len())
            .filter(|k| fs.contains(&symbols[*k]))
            .collect();
        match hits.len() {
            0 => parts[symbols.len()].push(i),
            1 => parts[hits[0]].push(i),
            _ => return Ok(None),
        }
    }
    Ok(Some(parts.into_iter().map(|p| c.mul_(p)).collect()))
}

/// `posify(e)`: the expression with positive dummies and the reverse map.
pub fn posify(c: &Context, e: &Expr) -> Result<(Expr, Vec<(Expr, Expr)>)> {
    c.posify(e)
}

/// `str(e)`.
pub fn sstr(e: &Expr) -> String {
    crate::display::to_str(e)
}

/// `Add.make_args(e)`.
pub fn add_args(c: &Context, e: &Expr) -> Vec<Expr> {
    c.make_add_args(e)
}

/// `Mul.make_args(e)`.
pub fn mul_args(c: &Context, e: &Expr) -> Vec<Expr> {
    c.make_mul_args(e)
}

/// `e.as_base_exp()`.
pub fn base_exp(c: &Context, e: &Expr) -> (Expr, Expr) {
    c.as_base_exp(e)
}

pub fn not_impl<T>(msg: impl Into<String>) -> Result<T> {
    Err(Error::NotImplemented(msg.into()))
}

pub fn value_err<T>(msg: impl Into<String>) -> Result<T> {
    Err(Error::InvalidArgument(msg.into()))
}

/// `solve(eq, x, simplify=False)` as a list, empty on
/// `NotImplementedError`.
pub fn solve_for(c: &Context, eq: &Expr, x: &Expr, flags: SolveFlags) -> Result<Vec<Expr>> {
    match c.solve(vec![eq.clone()], true, vec![x.clone()], false, flags) {
        Ok(SolveOutput::Exprs(v)) => Ok(v),
        Ok(SolveOutput::Dicts(ds)) => Ok(ds
            .into_iter()
            .filter_map(|d| d.into_iter().find(|(k, _)| k == x).map(|(_, v)| v))
            .collect()),
        Ok(_) => Ok(vec![]),
        Err(Error::NotImplemented(_)) => Ok(vec![]),
        Err(e) => Err(e),
    }
}

/// `solve(eq, x)` as a list, raising `NotImplementedError` through.
pub fn solve_list(c: &Context, eq: &Expr, x: &Expr, flags: SolveFlags) -> Result<Vec<Expr>> {
    match c.solve(vec![eq.clone()], true, vec![x.clone()], false, flags)? {
        SolveOutput::Exprs(v) => Ok(v),
        SolveOutput::Dicts(ds) => Ok(ds
            .into_iter()
            .filter_map(|d| d.into_iter().find(|(k, _)| k == x).map(|(_, v)| v))
            .collect()),
        _ => Ok(vec![]),
    }
}

/// `d.doit(deep=False)` of a `Derivative`.
pub fn derivative_doit_shallow(c: &Context, d: &Expr) -> Result<Expr> {
    let rv = c.derivative_(&d.args()[0], variable_count(d), true)?;
    if rv != *d && is_derivative(&rv) {
        return derivative_doit_shallow(c, &rv);
    }
    Ok(rv)
}

/// `preorder_traversal(e)`: each node before its arguments, in SymPy's
/// argument order.
pub fn preorder(e: &Expr) -> Vec<Expr> {
    let mut out = vec![];
    let mut stack = vec![e.clone()];
    while let Some(n) = stack.pop() {
        let a = args(&n);
        out.push(n);
        for x in a.into_iter().rev() {
            stack.push(x);
        }
    }
    out
}
