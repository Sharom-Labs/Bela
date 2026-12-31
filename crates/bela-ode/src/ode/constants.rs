//! Arbitrary constants of ODE solutions: `constantsimp` (absorbing
//! subexpressions of constants into a constant) and `constant_renumber`
//! (`C1, C2, ...` in order of appearance), from `sympy/solvers/ode/ode.py`.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::cse::cse;
use super::util::*;
use crate::Result;
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::hash::ExprSet;
use crate::order::sort_key;
use bela_polytools::options::PolyOpts;

/// `_get_constant_subexpressions(expr, Cs)`.
fn constant_subexpressions(c: &Context, expr: &Expr, cs: &ExprSet) -> Result<Vec<Expr>> {
    let mut ces = vec![];
    walk(c, expr, cs, &mut ces)?;
    Ok(ces)
}

fn walk(c: &Context, expr: &Expr, cs: &ExprSet, ces: &mut Vec<Expr>) -> Result<()> {
    let syms = free(c, expr);
    if !syms.is_empty() && syms.iter().all(|s| cs.contains(s)) {
        ces.push(expr.clone());
        return Ok(());
    }
    let mut expr = expr.clone();
    if is_func(&expr, Func::Exp) {
        expr = expand(c, &expr)?;
    }
    match expr.node() {
        Node::Add(_) | Node::Mul(_) => {
            let sub: Vec<Expr> = args(&expr)
                .into_iter()
                .filter(|i| free(c, i).iter().all(|s| cs.contains(s)))
                .collect();
            if sub.len() > 1 {
                let x = if is_add(&expr) {
                    add(c, sub)
                } else {
                    mul(c, sub)
                };
                if !crate::assume::is_number(&x) {
                    ces.push(x);
                }
            }
        }
        _ if is_integral(&expr) => {
            let fs = free(c, &expr);
            if fs.iter().all(|s| cs.contains(s))
                && expr.args()[1..].iter().all(|l| l.args().len() == 3)
            {
                ces.push(expr.clone());
            }
        }
        _ => {}
    }
    for i in args(&expr) {
        walk(c, &i, cs, ces)?;
    }
    Ok(())
}

/// `__remove_linear_redundancies(expr, Cs)`.
fn remove_linear_redundancies(c: &Context, expr: &Expr, cs: &ExprSet) -> Result<Expr> {
    let mut csl: Vec<Expr> = cs.iter().cloned().collect();
    crate::order::ordered(&mut csl);
    let cnts: Vec<(Expr, usize)> = csl.iter().map(|i| (i.clone(), count(expr, i))).collect();
    let csl: Vec<(Expr, usize)> = cnts.into_iter().filter(|(_, n)| *n > 0).collect();
    let linear = |e: Expr| -> Result<Expr> {
        if !is_add(&e) {
            return Ok(e);
        }
        let mut d: Vec<(Expr, Vec<Expr>)> = vec![];
        let mut e = e;
        let mut xs = vec![];
        for (i, n) in &csl {
            if count(&e, i) == *n && diffn(c, &e, i, 2)?.is_zero() {
                xs.push(i.clone());
            }
        }
        for x in &xs {
            let y = diff(c, &e, x)?;
            match d.iter_mut().find(|(k, _)| *k == y) {
                Some(v) => v.1.push(x.clone()),
                None => d.push((y, vec![x.clone()])),
            }
        }
        for (_, mut v) in d {
            if v.len() > 1 {
                v.sort_by_key(sstr);
                for x in &v[1..] {
                    e = subs(c, &e, x, &c.zero())?;
                }
            }
        }
        Ok(e)
    };
    fn rec(c: &Context, e: &Expr, linear: &dyn Fn(Expr) -> Result<Expr>) -> Result<Expr> {
        let mut e = e.clone();
        if !e.args().is_empty() {
            let na = e
                .args()
                .iter()
                .map(|a| rec(c, a, linear))
                .collect::<Result<Vec<_>>>()?;
            if na.as_slice() != e.args() {
                e = c.rebuild(e.node(), na)?;
            }
        }
        linear(e)
    }
    if !is_eq(expr) {
        return rec(c, expr, &linear);
    }
    let mut lhs_ = rec(c, &lhs(expr), &linear)?;
    let mut rhs_ = rec(c, &rhs(expr), &linear)?;
    let in_cs = |i: &Expr| is_number(i) || cs.contains(i);
    let plain_symbol = is_plain_symbol;
    if plain_symbol(&lhs_) && cs.contains(&lhs_) {
        std::mem::swap(&mut lhs_, &mut rhs_);
    }
    let atomic = |e: &Expr| e.args().is_empty();
    let parts = |e: &Expr| if atomic(e) { vec![e.clone()] } else { args(e) };
    if (is_add(&lhs_) || plain_symbol(&lhs_)) && (is_add(&rhs_) || plain_symbol(&rhs_)) {
        let (lt, lf): (Vec<Expr>, Vec<Expr>) = parts(&lhs_).into_iter().partition(|i| in_cs(i));
        let (rt, rf): (Vec<Expr>, Vec<Expr>) = parts(&rhs_).into_iter().partition(|i| in_cs(i));
        let z = |v: Vec<Expr>| if v.is_empty() { vec![c.zero()] } else { v };
        let (lt, lf, rt, rf) = (z(lt), z(lf), z(rt), z(rf));
        lhs_ = sub(c, &add(c, lf), &add(c, rf));
        rhs_ = sub(c, &add(c, rt), &add(c, lt));
    } else if (is_mul(&lhs_) || plain_symbol(&lhs_)) && (is_mul(&rhs_) || plain_symbol(&rhs_)) {
        let (lt, lf): (Vec<Expr>, Vec<Expr>) = parts(&lhs_).into_iter().partition(|i| in_cs(i));
        if !lt.is_empty() {
            let lf = if lf.is_empty() { vec![c.one()] } else { lf };
            lhs_ = mul(c, lf);
            rhs_ = div(c, &rhs_, &mul(c, lt));
        }
    }
    eq(c, &lhs_, &rhs_)
}

/// `_conditional_term_factoring(expr)`.
fn conditional_term_factoring(c: &Context, expr: &Expr) -> Result<Expr> {
    let opts = PolyOpts {
        expand: false,
        ..PolyOpts::default()
    };
    let new_expr = c.terms_gcd_opts(expr, &opts, true, false)?;
    if is_mul(&new_expr) {
        let mut infac = false;
        let mut asfac = false;
        for m in args(&new_expr) {
            if is_func(&m, Func::Exp) {
                asfac = true;
            } else if is_add(&m) {
                infac = args(&m)
                    .iter()
                    .any(|t| mul_args(c, t).iter().any(|fi| is_func(fi, Func::Exp)));
            }
            if asfac && infac {
                return Ok(expr.clone());
            }
        }
    }
    Ok(new_expr)
}

/// `constantsimp(expr, constants)`.
pub fn constantsimp(c: &Context, expr: &Expr, cs: &ExprSet) -> Result<Expr> {
    let orig = expr.clone();
    let mut expr = expr.clone();
    for xe in constant_subexpressions(c, &expr, cs)? {
        let mut xes: Vec<Expr> = free(c, &xe).into_iter().collect();
        if xes.is_empty() {
            continue;
        }
        if xes.iter().all(|s| count(&expr, s) == count(&xe, s)) {
            xes.sort_by_key(sstr);
            expr = subs(c, &expr, &xe, &xes[0])?;
        }
    }
    let (mut commons, rexpr) = cse(c, std::slice::from_ref(&expr))?;
    commons.reverse();
    let mut rexpr = rexpr[0].clone();
    for s in &commons {
        let cs_ = symbol_atoms(&s.1);
        if cs_.len() == 1
            && cs.contains(&cs_[0])
            && !symbol_atoms(&rexpr).contains(&cs_[0])
            // A part that holds the constant is put back with its old meaning.
            && !commons.iter().any(|ex| ex != s && has(&ex.1, &cs_[0]))
        {
            rexpr = subs(c, &rexpr, &s.0, &cs_[0])?;
        } else {
            // `cse` takes expressions out of integrands too.
            rexpr = c.put_back(&rexpr, &s.0, &s.1)?;
        }
    }
    expr = remove_linear_redundancies(c, &rexpr, cs)?;
    expr = conditional_term_factoring(c, &expr)?;
    if orig != expr {
        return constantsimp(c, &expr, cs);
    }
    Ok(expr)
}

/// `constant_renumber(expr, variables)`: the constants (the free symbols
/// not in `variables`, or the `Cn` when `variables` is `None`) renamed
/// `C1, C2, ...` in the order they appear, with the terms ordered as if
/// every constant were 1.
pub fn constant_renumber(
    c: &Context,
    expr: &Expr,
    variables: Option<&ExprSet>,
    newconstants: Option<&[Expr]>,
) -> Result<Expr> {
    let mut supplied = newconstants.map(|ns| ns.iter());
    let mut next = || Ok(supplied.as_mut().and_then(Iterator::next).cloned());
    constant_renumber_stream(
        c,
        expr,
        variables,
        if newconstants.is_some() {
            Some(&mut next)
        } else {
            None
        },
    )
}

/// Consume only as many replacement constants as renumbering needs. A host
/// may provide an infinite iterator; iteration is a codec, not solver policy.
pub fn constant_renumber_stream<E: From<crate::Error>>(
    c: &Context,
    expr: &Expr,
    variables: Option<&ExprSet>,
    mut next: Option<&mut dyn FnMut() -> std::result::Result<Option<Expr>, E>>,
) -> std::result::Result<Expr, E> {
    let empty = ExprSet::default();
    let (variables, constantsymbols): (&ExprSet, Vec<Expr>) = match variables {
        Some(v) => (
            v,
            free(c, expr)
                .into_iter()
                .filter(|s| !v.contains(s))
                .collect(),
        ),
        None => (
            &empty,
            free(c, expr)
                .into_iter()
                .filter(|s| match s.node() {
                    Node::Symbol(sym) => {
                        let n = sym.name();
                        n.starts_with('C')
                            && n.len() > 1
                            && n[1..].chars().all(|ch| ch.is_ascii_digit())
                    }
                    _ => false,
                })
                .collect(),
        ),
    };
    let c1: Vec<(Expr, Expr)> = constantsymbols
        .iter()
        .map(|ci| (ci.clone(), c.one()))
        .collect();
    let mut found: Vec<Expr> = vec![];
    let r = renumber_walk(c, expr, &constantsymbols, &c1, &mut found)?;
    let found: Vec<Expr> = found
        .into_iter()
        .filter(|f| !variables.contains(f))
        .collect();
    // The walk leaves a `Piecewise` alone. A constant that is only in one keeps
    // its name, so no other may get it.
    let mut taken = variables.clone();
    taken.extend(
        atoms_where(&r, |e| is_func(e, Func::Piecewise))
            .iter()
            .flat_map(|e| free(c, e))
            .filter(|s| constantsymbols.contains(s) && !found.contains(s)),
    );
    let news: Vec<Expr> = match next.as_mut() {
        Some(next) => {
            let mut news = vec![];
            while news.len() < found.len() {
                let Some(value) = next()? else { break };
                if !taken.contains(&value) {
                    news.push(value);
                }
            }
            news
        }
        None => super::problem::numbered_symbols(c, "C", 1, &taken, found.len()),
    };
    let pairs: Vec<(Expr, Expr)> = found.into_iter().zip(news).collect();
    subs_simultaneous(c, &r, &pairs).map_err(Into::into)
}

fn renumber_walk(
    c: &Context,
    expr: &Expr,
    consts: &[Expr],
    c1: &[(Expr, Expr)],
    found: &mut Vec<Expr>,
) -> Result<Expr> {
    if is_kind(expr, Compound::Tuple) {
        let na = expr
            .args()
            .iter()
            .map(|e| renumber_walk(c, e, consts, c1, found))
            .collect::<Result<Vec<_>>>()?;
        return Ok(tuple(c, na));
    }
    if is_eq(expr) {
        let l = renumber_walk(c, &lhs(expr), consts, c1, found)?;
        let r = renumber_walk(c, &rhs(expr), consts, c1, found)?;
        return eq(c, &l, &r);
    }
    let amp = matches!(expr.node(), Node::Mul(_) | Node::Add(_) | Node::Pow(_));
    if !amp && !is_function(expr) && !consts.iter().any(|k| has(expr, k)) {
        return Ok(expr.clone());
    }
    if is_func(expr, Func::Piecewise) {
        return Ok(expr.clone());
    }
    if consts.contains(expr) {
        if !found.contains(expr) {
            found.push(expr.clone());
        }
        return Ok(expr.clone());
    }
    if is_function(expr) || matches!(expr.node(), Node::Pow(_)) {
        let na = args(expr)
            .iter()
            .map(|a| renumber_walk(c, a, consts, c1, found))
            .collect::<Result<Vec<_>>>()?;
        return c.rebuild(expr.node(), na);
    }
    let mut sortedargs = args(expr);
    let keys: Vec<_> = sortedargs
        .iter()
        .map(|a| subs_seq(c, a, c1).map(|s| sort_key(&s)))
        .collect::<Result<Vec<_>>>()?;
    let mut idx: Vec<usize> = (0..sortedargs.len()).collect();
    idx.sort_by(|a, b| keys[*a].cmp(&keys[*b]));
    sortedargs = idx.into_iter().map(|i| sortedargs[i].clone()).collect();
    let na = sortedargs
        .iter()
        .map(|a| renumber_walk(c, a, consts, c1, found))
        .collect::<Result<Vec<_>>>()?;
    c.rebuild(expr.node(), na)
}

/// `expr.subs(pairs, simultaneous=True)`.
pub fn subs_simultaneous(c: &Context, expr: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
    c.subs_simultaneous_pairs(expr, pairs)
}
