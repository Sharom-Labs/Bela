//! `_condsimp`, `_eval_cond` and `_my_unpolarify` of SymPy 1.14's
//! meijerint.py: naive, rule-based simplification of convergence
//! conditions.
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
use super::*;
use crate::build::matching::Repl;
use crate::expr::Compound;
use crate::order::sympy_args;
#[allow(unused_imports)]
use crate::prelude::*;

fn is_boolean_function(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Compound(
            Compound::And
                | Compound::Or
                | Compound::Not
                | Compound::Xor
                | Compound::Nand
                | Compound::Nor
                | Compound::Xnor
                | Compound::Implies
                | Compound::Equivalent
                | Compound::ITE,
            _
        )
    )
}

fn head(e: &Expr) -> Option<Compound> {
    match e.node() {
        Node::Compound(k, _) => Some(*k),
        _ => None,
    }
}

/// The wilds `p, q, r` and SymPy's rule table, built (and evaluated)
/// exactly as upstream builds it.
struct Rules {
    p: Expr,
    r: Expr,
    rules: Vec<(Expr, Expr)>,
    /// `rel_touchup`'s patterns `arg(p)**q` and
    /// `periodic_argument(polar_lift(p)**q, oo)`.
    touchup: [Expr; 2],
}

thread_local! {
    /// The rule table, which SymPy rebuilds on every call (cheaply, from
    /// its caches): built once per context and settings.
    static RULES: crate::build::memo::Memo<(), Option<std::rc::Rc<Rules>>> =
        Default::default();
}

/// Empty the rule-table memo (part of `clear_cache`).
pub(crate) fn clear_memo() {
    crate::build::memo::clear(&RULES);
}

fn rules(c: &Context) -> Result<std::rc::Rc<Rules>> {
    crate::install();
    let built = crate::build::memo::memoized_if(
        &RULES,
        8,
        c,
        &c.zero(),
        (),
        || build_rules(c).ok().map(std::rc::Rc::new),
        Option::is_some,
    );
    match built {
        Some(r) => Ok(r),
        None => build_rules(c).map(std::rc::Rc::new),
    }
}

fn build_rules(c: &Context) -> Result<Rules> {
    use Compound::{
        Equality as Eq, LessThan as Le, StrictGreaterThan as Gt, StrictLessThan as Lt,
        Unequality as Ne,
    };
    let w = |n: &str| c.wild(n, &[], vec![], vec![]);
    let (p, q, r) = (w("p")?, w("q")?, w("r")?);
    let rel = |k, a: &Expr, b: &Expr| c.relational(k, a, b);
    let and = |v: Vec<Expr>| c.and_or(true, v);
    let or = |v: Vec<Expr>| c.and_or(false, v);
    let pi = c.special(Special::Pi);
    let i = c.imaginary_unit();
    let half = c.mj_rat(1, 2);
    let int = |n: i64| c.int(n);
    let arg = |e: &Expr| c.func_(Func::Arg, vec![e.clone()]);
    let abs = |e: &Expr| c.func_(Func::Abs, vec![e.clone()]);
    let ua = |e: &Expr| {
        c.func_(
            Func::PeriodicArgument,
            vec![e.clone(), c.special(Special::Infinity)],
        )
    };
    let exp_polar = |e: Expr| c.func_(Func::ExpPolar, vec![e]);
    let half_pi = c.mul_(vec![half.clone(), pi.clone()]);
    let argp = arg(&p);
    let two_argp = c.mul_(vec![int(2), argp.clone()]);
    let p2 = c.pow_(&p, &int(2));
    let quad = c.add_(vec![c.div_(&p2, &int(2)), c.one()]);
    let abs_arg_quad = abs(&arg(&quad));
    let cos_abs_arg = c.func_(Func::Cos, vec![abs(&argp)]);
    let t = c.boolean(true);
    let f = c.boolean(false);
    let rules = vec![
        // 0
        (
            or(vec![rel(Lt, &p, &q)?, rel(Eq, &p, &q)?])?,
            rel(Le, &p, &q)?,
        ),
        // 1
        (
            and(vec![
                rel(Le, &abs(&argp), &pi)?,
                rel(
                    Le,
                    &abs(&c.sub_(&argp, &c.mul_(vec![int(2), pi.clone()]))),
                    &pi,
                )?,
            ])?,
            rel(Eq, &c.sub_(&argp, &pi), &c.zero())?,
        ),
        // 2
        (
            and(vec![
                rel(Le, &abs(&c.add_(vec![two_argp.clone(), pi.clone()])), &pi)?,
                rel(Le, &abs(&c.sub_(&two_argp, &pi)), &pi)?,
            ])?,
            rel(Eq, &argp, &c.zero())?,
        ),
        // 3
        (
            and(vec![
                rel(Lt, &abs(&c.add_(vec![two_argp.clone(), pi.clone()])), &pi)?,
                rel(Le, &abs(&c.sub_(&two_argp, &pi)), &pi)?,
            ])?,
            f.clone(),
        ),
        // 4
        (
            and(vec![
                rel(Le, &abs(&c.sub_(&argp, &half_pi)), &half_pi)?,
                rel(
                    Le,
                    &abs(&c.add_(vec![argp.clone(), half_pi.clone()])),
                    &half_pi,
                )?,
            ])?,
            rel(Eq, &argp, &c.zero())?,
        ),
        // 5
        (
            and(vec![
                rel(Le, &abs(&c.sub_(&argp, &half_pi)), &half_pi)?,
                rel(
                    Lt,
                    &abs(&c.add_(vec![argp.clone(), half_pi.clone()])),
                    &half_pi,
                )?,
            ])?,
            f.clone(),
        ),
        // 6: SymPy has `True`, which holds only where `quad` isn't negative;
        // `p**2/2 + 1` matches any expression.
        (
            and(vec![
                rel(Lt, &abs_arg_quad, &pi)?,
                rel(Ne, &abs_arg_quad, &pi)?,
            ])?,
            rel(Lt, &abs_arg_quad, &pi)?,
        ),
        // 7
        (
            or(vec![
                rel(Lt, &abs_arg_quad, &pi)?,
                rel(Ne, &c.div_(&c.one(), &quad), &c.zero())?,
            ])?,
            t.clone(),
        ),
        // 8
        (
            and(vec![
                rel(Le, &abs(&ua(&p)), &pi)?,
                rel(
                    Le,
                    &abs(&ua(&c.mul_(vec![
                        exp_polar(c.mul_(vec![int(-2), pi.clone(), i.clone()])),
                        p.clone(),
                    ]))),
                    &pi,
                )?,
            ])?,
            rel(
                Eq,
                &ua(&c.mul_(vec![
                    exp_polar(c.mul_(vec![int(-1), i.clone(), pi.clone()])),
                    p.clone(),
                ])),
                &c.zero(),
            )?,
        ),
        // 9
        (
            and(vec![
                rel(Le, &abs(&ua(&p)), &half_pi)?,
                rel(
                    Le,
                    &abs(&ua(&c.mul_(vec![
                        exp_polar(c.mul_(vec![int(-1), pi.clone(), i.clone()])),
                        p.clone(),
                    ]))),
                    &half_pi,
                )?,
            ])?,
            rel(
                Eq,
                &ua(&c.mul_(vec![
                    exp_polar(c.mul_(vec![int(-1), i.clone(), pi.clone(), half.clone()])),
                    p.clone(),
                ])),
                &c.zero(),
            )?,
        ),
        // 10
        (
            or(vec![
                rel(Le, &p, &q)?,
                and(vec![rel(Lt, &p, &q)?, r.clone()])?,
            ])?,
            rel(Le, &p, &q)?,
        ),
        // 11
        (
            and(vec![rel(Ne, &p2, &int(1))?, rel(Gt, &p2, &int(1))?])?,
            rel(Gt, &p2, &int(1))?,
        ),
        // 12
        (
            and(vec![
                rel(Ne, &c.div_(&c.one(), &p), &int(1))?,
                rel(Gt, &c.mul_(vec![cos_abs_arg.clone(), abs(&p)]), &int(1))?,
            ])?,
            rel(Gt, &abs(&p), &int(1))?,
        ),
        // 13
        (
            and(vec![
                rel(Ne, &p, &int(2))?,
                rel(Gt, &c.mul_(vec![cos_abs_arg.clone(), abs(&p)]), &int(2))?,
            ])?,
            rel(Gt, &abs(&p), &int(2))?,
        ),
        // 14
        (
            and(vec![
                rel(Lt, &abs(&argp), &half_pi)?,
                rel(Gt, &c.mul_(vec![cos_abs_arg, c.sqrt(&abs(&p2))?]), &int(1))?,
            ])?,
            rel(Gt, &p2, &int(1))?,
        ),
    ];
    let qw = w("q")?;
    let touchup = [
        c.pow_(&c.func_(Func::Arg, vec![p.clone()]), &qw),
        c.func_(
            Func::PeriodicArgument,
            vec![
                c.pow_(&c.func_(Func::PolarLift, vec![p.clone()]), &qw),
                c.special(Special::Infinity),
            ],
        ),
    ];
    Ok(Rules {
        p,
        r,
        rules,
        touchup,
    })
}

fn subs(c: &Context, e: &Expr, m: &Repl) -> Result<Expr> {
    c.subs_dict(e, &m.0)
}

/// `_condsimp(cond, first)`.
pub(crate) fn condsimp(c: &Context, cond: &Expr) -> Result<Expr> {
    let rules = rules(c)?;
    // `cond.replace(lambda _: _.is_Relational, _canonical_coeff)`
    let cond = c.replace_bottom_up(cond, &mut |n| {
        if head(n).is_some_and(|k| k.is_relational()) {
            return Ok(Some(c.canonical_coeff(n)?));
        }
        Ok(None)
    })?;
    absorb(c, &simp(c, &rules, &cond)?)
}

/// `a | (a & b)` and `a & (a | b)` as `a`.
fn absorb(c: &Context, cond: &Expr) -> Result<Expr> {
    let Some(k @ (Compound::And | Compound::Or)) = head(cond) else {
        return Ok(cond.clone());
    };
    let dual = if k == Compound::And {
        Compound::Or
    } else {
        Compound::And
    };
    let args = sympy_args(cond)
        .iter()
        .map(|a| absorb(c, a))
        .collect::<Result<Vec<_>>>()?;
    let kept: Vec<Expr> = args
        .iter()
        .filter(|a| head(a) != Some(dual) || !a.args().iter().any(|part| args.contains(part)))
        .cloned()
        .collect();
    c.logic_rebuild_pub(k, kept)
}

fn simp(c: &Context, rules: &Rules, cond: &Expr) -> Result<Expr> {
    if !is_boolean_function(cond) {
        return Ok(cond.clone());
    }
    let k = head(cond).unwrap();
    let args = sympy_args(cond)
        .iter()
        .map(|a| simp(c, rules, a))
        .collect::<Result<Vec<_>>>()?;
    let mut cond = c.logic_rebuild_pub(k, args)?;
    let mut change = true;
    while change {
        change = false;
        for (fro, to) in &rules.rules {
            if head(fro) != head(&cond) {
                continue;
            }
            let fargs = sympy_args(fro);
            let cargs = sympy_args(&cond);
            for (n, arg1) in cargs.iter().enumerate() {
                let num = if c.free_symbols(&fargs[0]).contains(&rules.r) {
                    1
                } else {
                    0
                };
                let Some(m) = c.pattern_match(arg1, &fargs[num], false)? else {
                    continue;
                };
                if m.0.is_empty() {
                    continue;
                }
                let otherargs = fargs
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != num)
                    .map(|(_, x)| subs(c, x, &m))
                    .collect::<Result<Vec<_>>>()?;
                let mut otherlist = vec![n];
                for arg2 in &otherargs {
                    for (k, arg3) in cargs.iter().enumerate() {
                        if otherlist.contains(&k) {
                            continue;
                        }
                        if arg2 == arg3 {
                            otherlist.push(k);
                            break;
                        }
                        let and2 = head(arg2) == Some(Compound::And);
                        if head(arg3) == Some(Compound::And) && and2 {
                            let a2 = sympy_args(arg2);
                            let a3 = sympy_args(arg3);
                            if a2.len() > 1 && a2[1] == rules.r && a3.contains(&a2[0]) {
                                otherlist.push(k);
                                break;
                            }
                            if a2.len() > 1 && a2[0] == rules.r && a3.contains(&a2[1]) {
                                otherlist.push(k);
                                break;
                            }
                        }
                    }
                }
                if otherlist.len() != otherargs.len() + 1 {
                    continue;
                }
                let mut newargs: Vec<Expr> = cargs
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| !otherlist.contains(k))
                    .map(|(_, a)| a.clone())
                    .collect();
                newargs.push(subs(c, to, &m)?);
                cond = c.logic_rebuild_pub(head(&cond).unwrap(), newargs)?;
                change = true;
                break;
            }
        }
    }
    // final tweak: rel_touchup on every relational.
    c.replace_bottom_up(&cond, &mut |rel| rel_touchup(c, rules, rel))
}

fn rel_touchup(c: &Context, rules: &Rules, rel: &Expr) -> Result<Option<Expr>> {
    let Node::Compound(Compound::Equality, a) = rel.node() else {
        return Ok(None);
    };
    if !a[1].is_zero() {
        return Ok(None);
    }
    let lhs = &a[0];
    let p = &rules.p;
    let [pat1, pat2] = &rules.touchup;
    let mut m = c
        .pattern_match(lhs, pat1, false)?
        .filter(|m| !m.0.is_empty());
    if m.is_none() {
        m = c
            .pattern_match(lhs, pat2, false)?
            .filter(|m| !m.0.is_empty());
    }
    let Some(m) = m else {
        if let Node::Func(Func::PeriodicArgument, v) = lhs.node()
            && v[1] == c.special(Special::Infinity)
            && !crate::build::polar::is_polar(&v[0])
        {
            return Ok(Some(c.relational(
                Compound::StrictGreaterThan,
                &v[0],
                &c.zero(),
            )?));
        }
        return Ok(None);
    };
    let Some((_, mp)) = m.0.iter().find(|(k, _)| k == p) else {
        return Ok(None);
    };
    Ok(Some(c.relational(
        Compound::StrictGreaterThan,
        mp,
        &c.zero(),
    )?))
}

/// `_eval_cond(cond)`: `_condsimp(cond.doit())`.
pub(crate) fn eval_cond(c: &Context, cond: &Expr) -> Result<Expr> {
    condsimp(c, &c.doit(cond)?)
}

/// `_my_unpolarify(f)`: `_eval_cond(unpolarify(f))`.
pub(crate) fn my_unpolarify(c: &Context, f: &Expr) -> Result<Expr> {
    eval_cond(c, &c.unpolarify(f, false)?)
}
