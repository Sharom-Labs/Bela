use super::*;
use crate::expr::{Func, Node, Special};
use crate::hash::ExprSet;
#[allow(unused_imports)]
use crate::prelude::*;

/// `get_numbered_constants(eq, num)`.
pub(super) fn constants(c: &Context, eqs: &[Expr], n: usize) -> Vec<Expr> {
    numbered_symbols(c, "C", 1, &constant_exclusions(c, eqs), n)
}

/// The solution of `equation` with `name` for the constant that it has more than
/// the equation. Its own name is only new in the equation: a constant of the
/// system that isn't in the equation can have the same.
pub(super) fn with_constant(
    c: &Context,
    equation: &Expr,
    solution: &Expr,
    t: &Expr,
    name: &Expr,
) -> Result<Expr> {
    let known = free(c, equation);
    let new: Vec<Expr> = free(c, solution)
        .into_iter()
        .filter(|s| s != t && !known.contains(s))
        .collect();
    match new.as_slice() {
        [] => Ok(solution.clone()),
        [constant] => xreplace(solution, &[(constant.clone(), name.clone())]),
        _ => not_impl("An equation of the first order has more than one constant."),
    }
}

pub(super) fn dsolve_rhs(c: &Context, eq_: &Expr, hint: &str) -> Result<Expr> {
    let opts = OdeOpts {
        hint: hint.to_string(),
        n: Some(6),
        ..OdeOpts::default()
    };
    match dsolve(c, eq_, None, true, &opts)? {
        DsolveOut::Sols(s) if !s.is_empty() => Ok(rhs(&s[0])),
        _ => Err(Error::Index("list index out of range".into())),
    }
}

/// `dsolve`'s fallback for a system `dsolve_system` can't solve:
/// `(as_set, solutions)`.
pub fn dsolve_legacy(
    c: &Context,
    eqs: &[Expr],
    funcs: Option<&[Expr]>,
    ics: &[(Expr, Expr)],
) -> Result<(bool, Vec<Expr>)> {
    match by_type(c, eqs, funcs, ics) {
        // A division by a function loses the solutions in which it is zero.
        Err(e @ (Error::InvalidArgument(_) | Error::NotImplemented(_))) if !ics.is_empty() => {
            match function_by_function(c, eqs, funcs, ics) {
                Ok(Some(found)) => Ok((false, found)),
                _ => Err(e),
            }
        }
        found => found,
    }
}

/// The solution with initial conditions of a system in which each function has
/// an equation of its own, after the functions before it are known.
fn function_by_function(
    c: &Context,
    eqs: &[Expr],
    funcs: Option<&[Expr]>,
    ics: &[(Expr, Expr)],
) -> Result<Option<Vec<Expr>>> {
    let t = first_t(c, eqs)?;
    let funcs = funcs.map_or_else(|| extract_funcs(eqs), <[Expr]>::to_vec);
    let systems = super::super::canonical_odes(c, eqs, &funcs, &t)?;
    let [system] = systems.as_slice() else {
        return Ok(None);
    };
    let Some(found) = algebraic::one_by_one(c, system, &funcs, &t, ics)? else {
        return Ok(None);
    };
    Ok(Some(super::super::select_equations(
        c, &found, &funcs, &funcs,
    )?))
}

fn by_type(
    c: &Context,
    eqs: &[Expr],
    funcs: Option<&[Expr]>,
    ics: &[(Expr, Expr)],
) -> Result<(bool, Vec<Expr>)> {
    let mut mt = classify_sysode_match(c, eqs, funcs)?;
    let t = first_t(c, &mt.eq)?;
    let flat: Vec<Expr> = mt.func.iter().flatten().cloned().collect();
    for i in 0..mt.eq.len() {
        for fe in mt.func.clone() {
            if fe.len() > 1 {
                continue;
            }
            let fi = mt.func.get(i).and_then(|f| f.first()).cloned();
            let Some(fi) = fi else { continue };
            let o = ode_order(&mt.eq[i], &fi);
            let co = coeff(c, &mt.eq[i], &diffn(c, &fi, &t, o)?);
            if crate::assume::facts(&co).negative() == Some(true) {
                mt.eq[i] = neg(c, &mt.eq[i]);
            }
        }
    }
    let orders: Vec<usize> = mt.order.iter().map(|(_, o)| *o).collect();
    if !orders.iter().all(|o| *o == orders[0]) {
        return value_err("It solves only those systems of equations whose orders are equal");
    }
    if flat.len() != mt.eq.len() {
        return value_err(
            "dsolve() and classify_sysode() work with number of functions being equal to number of equations",
        );
    }
    let Some(ty) = mt.type_of_equation.clone() else {
        return not_impl("");
    };
    let order = orders[0];
    let n = mt.no_of_equation;
    let (is_set, sols) = if mt.is_linear {
        if n == 2 && order == 1 {
            (false, sysode_linear_2eq_order1(c, &mut mt)?)
        } else {
            return Err(Error::Key(format!("sysode_linear_{n}eq_order{order}")));
        }
    } else if n == 2 && order == 1 {
        nonlinear_2eq::sysode_nonlinear_2eq_order1(c, &mut mt, &ty)?
    } else if n == 3 && order == 1 {
        (
            false,
            nonlinear_3eq::sysode_nonlinear_3eq_order1(c, &mt, &ty)?,
        )
    } else {
        return Err(Error::Key(format!("sysode_nonlinear_{n}eq_order{order}")));
    };
    let sols = without_refuted(c, &mt.eq, &flat, sols, &t)?;
    if !ics.is_empty() {
        return Ok((false, with_conditions(c, &mt.eq, &flat, &sols, ics)?));
    }
    Ok((is_set, sols))
}

/// Whether the list has one or more solutions, each an explicit one with all
/// functions.
fn is_explicit(funcs: &[Expr], sols: &[Expr]) -> bool {
    sols.len() % funcs.len() == 0
        && sols.chunks(funcs.len()).all(|one| {
            funcs.iter().all(|f| {
                one.iter()
                    .any(|s| is_eq(s) && lhs(s) == *f && !has(&rhs(s), f))
            })
        })
}

/// The solutions without those that are seen not to hold.
fn without_refuted(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    sols: Vec<Expr>,
    t: &Expr,
) -> Result<Vec<Expr>> {
    if !is_explicit(funcs, &sols) {
        return Ok(sols);
    }
    let mut left: Vec<Expr> = vec![];
    for one in sols.chunks(funcs.len()) {
        let one = general_form(c, eqs, one, t)?;
        if algebraic::holds(c, eqs, &one, t) != Some(false)
            && !left.chunks(funcs.len()).any(|other| other == one)
        {
            left.extend(one);
        }
    }
    if left.is_empty() {
        return not_impl("The solutions found don't solve the system.");
    }
    Ok(left)
}

/// A solution without cases that have no value for some of its constants, and
/// with the bases of squares in place of their roots: such a root changes its
/// sign, where the solution goes on with another branch. Only if what is left is
/// seen to solve the system.
fn general_form(c: &Context, eqs: &[Expr], one: &[Expr], t: &Expr) -> Result<Vec<Expr>> {
    let solves = |one: &[Expr]| -> Result<bool> {
        if one.iter().any(has_infinity) {
            return Ok(false);
        }
        for e in eqs {
            let whole = if is_eq(e) {
                sub(c, &lhs(e), &rhs(e))
            } else {
                e.clone()
            };
            let left = algebraic::with_values(c, &whole, one, t)?;
            if !left.is_zero() && !crate::ode::reduction::vanishes(c, &left, t) {
                return Ok(false);
            }
        }
        Ok(true)
    };
    let given = free(c, &tuple(c, eqs.to_vec()));
    // Without the cases, if the formula holds for the constant 0 as well.
    let mut plain = one.to_vec();
    let mut nonzero = vec![];
    if let Some(found) = without_empty_cases(c, one, &given)? {
        (plain, nonzero) = found;
    }
    let holds_for_all = |one: &[Expr]| -> Result<bool> {
        let there: Vec<Expr> = one
            .iter()
            .map(|s| subs_dict(c, s, &nonzero))
            .collect::<Result<_>>()?;
        Ok(solves(one)? && (nonzero.is_empty() || there.iter().all(is_eq) && solves(&there)?))
    };
    let whole = tuple(c, plain.iter().map(rhs).collect());
    let squares =
        crate::ode::reduction::roots_of_squares(c, &whole, |e| e == t, |base| together(c, base))?;
    if !squares.is_empty() {
        for opposite in [false, true] {
            let other = plain
                .iter()
                .map(|s| {
                    let value = crate::ode::reduction::with_signs(c, &rhs(s), &squares, opposite)?;
                    eq(c, &lhs(s), &factor(c, &value)?)
                })
                .collect::<Result<Vec<_>>>()?;
            if other.iter().all(is_eq) && holds_for_all(&other)? {
                return Ok(other);
            }
        }
    }
    Ok(if plain != one && holds_for_all(&plain)? {
        plain
    } else {
        one.to_vec()
    })
}

/// The solution without a `Piecewise` that has a value in one case only, in which
/// a constant is zero or isn't, and the constants that aren't, with the value 0.
/// `None` if there is none.
fn without_empty_cases(
    c: &Context,
    one: &[Expr],
    given: &ExprSet,
) -> Result<Option<(Vec<Expr>, Vec<(Expr, Expr)>)>> {
    let empty = |e: &Expr| matches!(e.node(), Node::Special(Special::NaN));
    let mut pairs = vec![];
    let (mut zero, mut nonzero) = (vec![], vec![]);
    for node in one
        .iter()
        .flat_map(|s| atoms_where(&rhs(s), |e| is_func(e, Func::Piecewise)))
    {
        let filled: Vec<&Expr> = node
            .args()
            .iter()
            .filter(|case| !empty(&case.args()[0]))
            .collect();
        let [case] = filled.as_slice() else {
            return Ok(None);
        };
        let (value, condition) = (&case.args()[0], &case.args()[1]);
        let (Node::Compound(kind, _), [k, other]) = (condition.node(), condition.args()) else {
            return Ok(None);
        };
        if !is_symbol(k) || given.contains(k) || !other.is_zero() {
            return Ok(None);
        }
        match kind {
            crate::Compound::Equality => zero.push((k.clone(), c.zero())),
            crate::Compound::Unequality => nonzero.push((k.clone(), c.zero())),
            _ => return Ok(None),
        }
        pairs.push((node.clone(), value.clone()));
    }
    if pairs.is_empty() {
        return Ok(None);
    }
    let without = one
        .iter()
        .map(|s| {
            let value = xreplace(&rhs(s), &pairs)?;
            eq(c, &lhs(s), &subs_dict(c, &value, &zero)?)
        })
        .collect::<Result<_>>()?;
    Ok(Some((without, nonzero)))
}

/// The solutions that meet the initial conditions.
fn with_conditions(
    c: &Context,
    eqs: &[Expr],
    funcs: &[Expr],
    sols: &[Expr],
    ics: &[(Expr, Expr)],
) -> Result<Vec<Expr>> {
    let known = free(c, &tuple(c, eqs.to_vec()));
    let of_one = if is_explicit(funcs, sols) {
        funcs.len()
    } else {
        sols.len()
    };
    let (mut met, mut failed) = (Vec::<Expr>::new(), None);
    for one in sols.chunks(of_one) {
        let mut cons: Vec<Expr> = free(c, &tuple(c, one.to_vec()))
            .into_iter()
            .filter(|s| !known.contains(s))
            .collect();
        crate::order::ordered(&mut cons);
        // Another of the solutions can meet conditions that this one doesn't.
        match solve_ics(c, one, funcs, &cons, ics) {
            Ok(solved) => {
                let one: Vec<Expr> = one
                    .iter()
                    .map(|s| subs_dict(c, s, &solved))
                    .collect::<Result<_>>()?;
                if !met.chunks(of_one).any(|other| other == one) {
                    met.extend(one);
                }
            }
            Err(e @ (Error::InvalidArgument(_) | Error::NotImplemented(_))) => failed = Some(e),
            Err(e) => return Err(e),
        }
    }
    match failed {
        Some(e) if met.is_empty() => Err(e),
        _ => Ok(met),
    }
}

mod nonlinear_2eq {
    use super::super::*;

    /// `sysode_nonlinear_2eq_order1(match_)`: `(as_set, solutions)`.
    pub fn sysode_nonlinear_2eq_order1(
        c: &Context,
        mt: &mut SysMatch,
        ty: &str,
    ) -> Result<(bool, Vec<Expr>)> {
        let t = first_t(c, &mt.eq)?;
        if ty == "type5" {
            return Ok((true, type5(c, &mt.func, &t, &mt.eq)?));
        }
        let xt = mt.func[0][0].clone();
        let yt = mt.func[1][0].clone();
        for i in 0..2 {
            let co = fc(&mt.func_coeff, i, &mt.func[i][0], 1)?;
            let mut eqs = c.zero();
            for term in add_args(c, &mt.eq[i]) {
                eqs = a2(c, &eqs, &div(c, &term, &co));
            }
            mt.eq[i] = eqs;
        }
        let eq_ = mt.eq.clone();
        match ty {
            "type1" => Ok((false, type1_2(c, &xt, &yt, &t, &eq_, false)?)),
            "type2" => Ok((false, type1_2(c, &xt, &yt, &t, &eq_, true)?)),
            "type3" => Ok((false, type3(c, &xt, &yt, &t, &eq_)?)),
            "type4" => {
                let sol = type4(c, &xt, &yt, &t, &eq_)?;
                // A set doesn't say which parts of several solutions belong together.
                Ok((sol.len() == 2, sol))
            }
            _ => Err(Error::Type("cannot access local variable 'sol'".into())),
        }
    }

    /// Types 1 (`x' = x**n*f`) and 2 (`x' = exp(n*x)*f`).
    fn type1_2(
        c: &Context,
        xt: &Expr,
        yt: &Expr,
        t: &Expr,
        eq_: &[Expr],
        expo: bool,
    ) -> Result<Vec<Expr>> {
        let cs = constants(c, eq_, 2);
        let (c1, c2) = (&cs[0], &cs[1]);
        let n = wild(c, "n", &[xt.clone(), yt.clone()])?;
        let f = wild(c, "f", &[])?;
        let u = symbol(c, "u");
        let v = symbol(c, "v");
        let dx = diff(c, xt, t)?;
        let pat = if expo {
            sub(c, &dx, &m2(c, &exp(c, &m2(c, &n, xt))?, &f))
        } else {
            sub(c, &dx, &m2(c, &pow(c, xt, &n), &f))
        };
        let r = mtch(c, &eq_[0], &pat)?
            .ok_or_else(|| Error::Type("'NoneType' object is not subscriptable".into()))?;
        let rf = get0(c, &r, &f);
        let g = subs(c, &div(c, &sub(c, &diff(c, yt, t)?, &eq_[1]), &rf), yt, &v)?;
        let ff = subs(c, &subs(c, &rf, xt, &u)?, yt, &v)?;
        let nn = get0(c, &r, &n);
        let ig = integral(c, &div(c, &c.one(), &g), &v)?;
        let phi = if expo {
            if !nn.is_zero() {
                m2(
                    c,
                    &div(c, &int(c, -1), &nn),
                    &log(c, &sub(c, c1, &m2(c, &nn, &ig)))?,
                )
            } else {
                a2(c, c1, &ig)
            }
        } else if !nn.is_one() {
            let one_n = sub(c, &c.one(), &nn);
            pow(
                c,
                &a2(c, c1, &m2(c, &one_n, &ig)),
                &div(c, &c.one(), &one_n),
            )
        } else {
            m2(c, c1, &exp(c, &ig)?)
        };
        let phi = doit(c, &phi)?;
        let inner = doit(
            c,
            &integral(
                c,
                &div(c, &c.one(), &m2(c, &g, &subs(c, &ff, &u, &phi)?)),
                &v,
            )?,
        )?;
        let sol2 = solve_list(
            c,
            &sub(c, &sub(c, &inner, t), c2),
            &v,
            SolveFlags::default(),
        )?;
        let mut sol = vec![];
        for s in sol2 {
            sol.push(eq(c, xt, &subs(c, &phi, &v, &s)?)?);
            sol.push(eq(c, yt, &s)?);
        }
        Ok(sol)
    }

    fn type3(c: &Context, xt: &Expr, yt: &Expr, t: &Expr, eq_: &[Expr]) -> Result<Vec<Expr>> {
        let cs = constants(c, eq_, 4);
        let (c1, c2) = (&cs[0], &cs[1]);
        let vh = FunctionHead::undefined("v", &[])?;
        let u = symbol(c, "u");
        let vu = apply(c, &vh, std::slice::from_ref(&u))?;
        let f = wild(c, "f", &[])?;
        let g = wild(c, "g", &[])?;
        let r1 = mtch(c, &eq_[0], &sub(c, &diff(c, xt, t)?, &f))?
            .ok_or_else(|| Error::Type("'NoneType' object is not subscriptable".into()))?;
        let r2 = mtch(c, &eq_[1], &sub(c, &diff(c, yt, t)?, &g))?
            .ok_or_else(|| Error::Type("'NoneType' object is not subscriptable".into()))?;
        let ff = subs(c, &subs(c, &get0(c, &r1, &f), xt, &u)?, yt, &vu)?;
        let gg = subs(c, &subs(c, &get0(c, &r2, &g), xt, &u)?, yt, &vu)?;
        let deq = eq(c, &diff(c, &vu, &u)?, &div(c, &gg, &ff))?;
        let sol2r = match dsolve(
            c,
            &deq,
            None,
            true,
            &OdeOpts {
                n: Some(6),
                ..OdeOpts::default()
            },
        )? {
            DsolveOut::Sols(s) => s,
            DsolveOut::All(_) => vec![],
        };
        // Each solution of that equation has its own solutions for `u`.
        let mut sol = vec![];
        for s2 in &sol2r {
            if lhs(s2) != vu || has(&rhs(s2), &vu) {
                return not_impl("The orbits of the system have no explicit form.");
            }
            let s2 = &with_constant(c, &deq, s2, &u, c1)?;
            let integ = doit(
                c,
                &integral(c, &div(c, &c.one(), &subs(c, &ff, &vu, &rhs(s2))?), &u)?,
            )?;
            for s in solve_for(
                c,
                &sub(c, &sub(c, &integ, t), c2),
                &u,
                SolveFlags::default(),
            )? {
                sol.push(eq(c, xt, &s)?);
                sol.push(eq(c, yt, &subs(c, &rhs(s2), &u, &s)?)?);
            }
        }
        if sol.is_empty() {
            return not_impl("The time isn't found from the orbits of the system.");
        }
        Ok(sol)
    }

    fn type4(c: &Context, xt: &Expr, yt: &Expr, t: &Expr, eq_: &[Expr]) -> Result<Vec<Expr>> {
        let cs = constants(c, eq_, 2);
        let (c1, c2) = (&cs[0], &cs[1]);
        let u = symbol(c, "u");
        let v = symbol(c, "v");
        let f = wild(c, "f", &[])?;
        let g = wild(c, "g", &[])?;
        let f1 = wild(c, "f1", &[v.clone(), t.clone()])?;
        let f2 = wild(c, "f2", &[v.clone(), t.clone()])?;
        let g1 = wild(c, "g1", &[u.clone(), t.clone()])?;
        let g2 = wild(c, "g2", &[u.clone(), t.clone()])?;
        let r1 = mtch(c, &eq_[0], &sub(c, &diff(c, xt, t)?, &f))?.unwrap();
        let r2 = mtch(c, &eq_[1], &sub(c, &diff(c, yt, t)?, &g))?.unwrap();
        let reps = [(xt.clone(), u.clone()), (yt.clone(), v.clone())];
        let fs = subs_seq(c, &get0(c, &r1, &f), &reps)?;
        let gs = subs_seq(c, &get0(c, &r2, &g), &reps)?;
        let (num, den) = numer_denom(c, &div(c, &fs, &gs));
        let rr1 = mtch(c, &num, &m2(c, &f1, &g1))?.unwrap();
        let rr2 = mtch(c, &den, &m2(c, &f2, &g2))?.unwrap();
        let phi = div(c, &fs, &num);
        let (ff1, ff2) = (get0(c, &rr1, &f1), get0(c, &rr2, &f2));
        let (gg1, gg2) = (get0(c, &rr1, &g1), get0(c, &rr2, &g2));
        let base = add(
            c,
            vec![
                doit(c, &integral(c, &div(c, &ff2, &ff1), &u)?)?,
                neg(c, &doit(c, &integral(c, &div(c, &gg1, &gg2), &v)?)?),
                neg(c, c1),
            ],
        );
        // `base = 0` gives one function from the other, which then has an equation
        // of its own. Its constant is that of the time.
        let along = |known: &Expr, other: &Expr, slope: &Expr| -> Result<Vec<Expr>> {
            let (here, there) = if *known == u { (xt, yt) } else { (yt, xt) };
            let mut sol = vec![];
            for s in solve_for(c, &base, known, SolveFlags::default())? {
                let slope = subs(c, &subs(c, slope, known, &s)?, other, there)?;
                let e = eq(c, &diff(c, there, t)?, &slope)?;
                let opts = OdeOpts {
                    n: Some(6),
                    ..OdeOpts::default()
                };
                let DsolveOut::Sols(found) = dsolve(c, &e, Some(there), true, &opts)? else {
                    continue;
                };
                for one in found {
                    if lhs(&one) != *there || has(&rhs(&one), there) {
                        return not_impl("A function of the system has no explicit form.");
                    }
                    let one = rhs(&with_constant(c, &e, &one, t, c2)?);
                    let both = tuple(c, vec![subs(c, &s, other, &one)?, one]);
                    let both = crate::ode::reduction::plain_constant(c, &both, c1, c1)?;
                    sol.push(eq(c, here, &both.args()[0])?);
                    sol.push(eq(c, there, &both.args()[1])?);
                }
            }
            if sol.is_empty() {
                return not_impl("The orbits of the system have no explicit form.");
            }
            Ok(sol)
        };
        let slope = |a: &Expr, b: &Expr| mul(c, vec![a.clone(), b.clone(), phi.clone()]);
        match along(&u, &v, &slope(&ff2, &gg2)) {
            Err(Error::NotImplemented(_)) => {
                let found = along(&v, &u, &slope(&ff1, &gg1))?;
                Ok(found
                    .chunks(2)
                    .flat_map(|pair| [pair[1].clone(), pair[0].clone()])
                    .collect())
            }
            found => found,
        }
    }

    fn type5(c: &Context, func: &[FuncEntry], t: &Expr, eq_: &[Expr]) -> Result<Vec<Expr>> {
        let cs = constants(c, eq_, 2);
        let (c1, c2) = (&cs[0], &cs[1]);
        let f = wild(c, "f", &[])?;
        let g = wild(c, "g", &[])?;
        let mut found = None;
        for fe in func {
            if fe.len() > 1 {
                let fx = head(&func[0][0]).unwrap();
                let fy = head(&func[0][1]).unwrap();
                let mut r = check_type5(c, eq_, t, &fx, &fy)?;
                let (mut x, mut y) = (fx.clone(), fy.clone());
                if r.is_none() {
                    r = check_type5(c, eq_, t, &fy, &fx)?;
                    std::mem::swap(&mut x, &mut y);
                }
                found = Some((x, y, r));
            }
        }
        let _ = (f, g);
        let Some((x, y, Some((rf, rg)))) = found else {
            return Err(Error::Type("'NoneType' object is not subscriptable".into()));
        };
        let xt = apply(c, &x, std::slice::from_ref(t))?;
        let yt = apply(c, &y, std::slice::from_ref(t))?;
        let x1 = diff(c, &xt, t)?;
        let y1 = diff(c, &yt, t)?;
        let s1 = a2(
            c,
            &m2(c, c1, t),
            &subs(c, &subs(c, &rf, &x1, c1)?, &y1, c2)?,
        );
        let s2 = a2(
            c,
            &m2(c, c2, t),
            &subs(c, &subs(c, &rg, &x1, c1)?, &y1, c2)?,
        );
        Ok(vec![eq(c, &xt, &s1)?, eq(c, &yt, &s2)?])
    }
}

mod nonlinear_3eq {
    use super::super::*;
    #[allow(unused_imports)]
    use bela_polytools::prelude::*;
    #[allow(unused_imports)]
    use bela_simplify::prelude::*;

    pub fn sysode_nonlinear_3eq_order1(c: &Context, mt: &SysMatch, ty: &str) -> Result<Vec<Expr>> {
        let xt = mt.func[0][0].clone();
        let yt = mt.func[1][0].clone();
        let zt = mt.func[2][0].clone();
        let t = first_t(c, &mt.eq)?;
        match ty {
            "type1" | "type2" => type1_2(c, &xt, &yt, &zt, &t, &mt.eq, ty == "type2"),
            _ => not_impl(format!("sysode_nonlinear_3eq_order1 {ty}")),
        }
    }

    fn lcm_numbers(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
        let (fa, fb) = (a.clone(), b.clone());
        let polys = match c.parallel_poly_from_expr(&[fa.clone(), fb.clone()], &[])? {
            Ok(p) => p,
            Err(_) => {
                // numbers: lcm of integers
                let (ia, ib) = (
                    a.as_number().and_then(num_to_i64),
                    b.as_number().and_then(num_to_i64),
                );
                if let (Some(x), Some(y)) = (ia, ib) {
                    fn g(a: i64, b: i64) -> i64 {
                        if b == 0 { a.abs() } else { g(b, a % b) }
                    }
                    let gg = g(x, y);
                    return Ok(int(c, if gg == 0 { 0 } else { (x / gg * y).abs() }));
                }
                return Ok(m2(c, &fa, &fb));
            }
        };
        let l = c.poly_lcm2(&polys[0], &polys[1])?;
        Ok(c.poly_as_expr(&l))
    }

    fn type1_2(
        c: &Context,
        xt: &Expr,
        yt: &Expr,
        zt: &Expr,
        t: &Expr,
        eq_: &[Expr],
        two: bool,
    ) -> Result<Vec<Expr>> {
        let cs = constants(c, eq_, 2);
        let (c1, c2) = (&cs[0], &cs[1]);
        let (u, v, w) = (symbol(c, "u"), symbol(c, "v"), symbol(c, "w"));
        let ex = [xt.clone(), yt.clone(), zt.clone(), t.clone()];
        let p = wild(c, "p", &ex)?;
        let q = wild(c, "q", &ex)?;
        let s = wild(c, "s", &ex)?;
        let f = wild(c, "f", &[])?;
        let dx = diff(c, xt, t)?;
        let dy = diff(c, yt, t)?;
        let dz = diff(c, zt, t)?;
        let none = || Error::Type("'NoneType' object is not subscriptable".into());
        let (rp, rq, rs, rf) = if !two {
            let r = mtch(
                c,
                &sub(c, &dx, &eq_[0]),
                &mul(c, vec![p.clone(), yt.clone(), zt.clone()]),
            )?
            .ok_or_else(none)?;
            let r2 = mtch(
                c,
                &sub(c, &dy, &eq_[1]),
                &mul(c, vec![q.clone(), zt.clone(), xt.clone()]),
            )?
            .ok_or_else(none)?;
            let r3 = mtch(
                c,
                &sub(c, &dz, &eq_[2]),
                &mul(c, vec![s.clone(), xt.clone(), yt.clone()]),
            )?
            .ok_or_else(none)?;
            (get0(c, &r, &p), get0(c, &r2, &q), get0(c, &r3, &s), c.one())
        } else {
            let r1 = mtch(
                c,
                &sub(c, &dx, &eq_[0]),
                &mul(c, vec![yt.clone(), zt.clone(), f.clone()]),
            )?
            .ok_or_else(none)?;
            let r = mtch(
                c,
                &c.collect_const(&get0(c, &r1, &f), &[], true)?,
                &m2(c, &p, &f),
            )?
            .ok_or_else(none)?;
            let rf = get0(c, &r, &f);
            let r2 = mtch(
                c,
                &div(c, &sub(c, &dy, &eq_[1]), &rf),
                &mul(c, vec![q.clone(), zt.clone(), xt.clone()]),
            )?
            .ok_or_else(none)?;
            let r3 = mtch(
                c,
                &div(c, &sub(c, &dz, &eq_[2]), &rf),
                &mul(c, vec![s.clone(), xt.clone(), yt.clone()]),
            )?
            .ok_or_else(none)?;
            (get0(c, &r, &p), get0(c, &r2, &q), get0(c, &r3, &s), rf)
        };
        let (n1, d1) = numer_denom(c, &rp);
        let (n2, d2) = numer_denom(c, &rq);
        let (n3, d3) = numer_denom(c, &rs);
        let eqs = if !two {
            vec![
                add(
                    c,
                    vec![m2(c, &n1, &u), neg(c, &m2(c, &d1, &v)), m2(c, &d1, &w)],
                ),
                add(
                    c,
                    vec![m2(c, &d2, &u), m2(c, &n2, &v), neg(c, &m2(c, &d2, &w))],
                ),
                add(
                    c,
                    vec![
                        m2(c, &d3, &u),
                        neg(c, &m2(c, &d3, &v)),
                        neg(c, &m2(c, &n3, &w)),
                    ],
                ),
            ]
        } else {
            vec![
                add(
                    c,
                    vec![m2(c, &n1, &u), neg(c, &m2(c, &d1, &v)), m2(c, &d1, &w)],
                ),
                add(
                    c,
                    vec![m2(c, &d2, &u), m2(c, &n2, &v), neg(c, &m2(c, &d2, &w))],
                ),
                add(
                    c,
                    vec![neg(c, &m2(c, &d3, &u)), m2(c, &d3, &v), m2(c, &n3, &w)],
                ),
            ]
        };
        let val = match c.solve(
            eqs,
            false,
            vec![u.clone(), v.clone()],
            true,
            SolveFlags::default(),
        )? {
            SolveOutput::Dict(d) => d,
            SolveOutput::Dicts(mut d) if !d.is_empty() => d.remove(0),
            _ => return Err(Error::Key("v".into())),
        };
        let look = |k: &Expr| {
            val.iter()
                .find(|(a, _)| a == k)
                .map(|(_, v)| v.clone())
                .ok_or_else(|| Error::Key(sstr(k)))
        };
        let vals = [look(&v)?, look(&u)?];
        let cc = lcm_numbers(c, &numer_denom(c, &vals[0]).1, &numer_denom(c, &vals[1]).1)?;
        let (a, b) = if !two {
            (subs(c, &vals[1], &w, &cc)?, subs(c, &vals[0], &w, &cc)?)
        } else {
            (subs(c, &vals[0], &w, &cc)?, subs(c, &vals[1], &w, &cc)?)
        };
        let sq = |num: Expr, den: Expr| sqrt(c, &div(c, &num, &den));
        let xx = |e: &Expr| powi(c, e, 2);
        let y_x = sq(
            add(
                c,
                vec![
                    m2(c, &cc, c1),
                    neg(c, c2),
                    neg(c, &mul(c, vec![a.clone(), sub(c, &cc, &a), xx(xt)])),
                ],
            ),
            m2(c, &b, &sub(c, &cc, &b)),
        );
        let z_x = sq(
            add(
                c,
                vec![
                    m2(c, &b, c1),
                    neg(c, c2),
                    neg(c, &mul(c, vec![a.clone(), sub(c, &b, &a), xx(xt)])),
                ],
            ),
            m2(c, &cc, &sub(c, &b, &cc)),
        );
        let z_y = sq(
            add(
                c,
                vec![
                    m2(c, &a, c1),
                    neg(c, c2),
                    neg(c, &mul(c, vec![b.clone(), sub(c, &a, &b), xx(yt)])),
                ],
            ),
            m2(c, &cc, &sub(c, &a, &cc)),
        );
        let x_y = sq(
            add(
                c,
                vec![
                    m2(c, &cc, c1),
                    neg(c, c2),
                    neg(c, &mul(c, vec![b.clone(), sub(c, &cc, &b), xx(yt)])),
                ],
            ),
            m2(c, &a, &sub(c, &cc, &a)),
        );
        let x_z = sq(
            add(
                c,
                vec![
                    m2(c, &b, c1),
                    neg(c, c2),
                    neg(c, &mul(c, vec![cc.clone(), sub(c, &b, &cc), xx(zt)])),
                ],
            ),
            m2(c, &a, &sub(c, &b, &a)),
        );
        let y_z = sq(
            add(
                c,
                vec![
                    m2(c, &a, c1),
                    neg(c, c2),
                    neg(c, &mul(c, vec![cc.clone(), sub(c, &a, &cc), xx(zt)])),
                ],
            ),
            m2(c, &b, &sub(c, &a, &b)),
        );
        let ds = |e: Expr| -> Result<Expr> {
            match dsolve(
                c,
                &e,
                None,
                true,
                &OdeOpts {
                    n: Some(6),
                    ..OdeOpts::default()
                },
            )? {
                DsolveOut::Sols(s) if s.len() == 1 => Ok(s[0].clone()),
                DsolveOut::Sols(s) => Ok(tuple(c, s)),
                DsolveOut::All(_) => unreachable!(),
            }
        };
        let sol1 = ds(sub(
            c,
            &m2(c, &a, &dx),
            &mul(c, vec![sub(c, &b, &cc), y_x, z_x, rf.clone()]),
        ))?;
        let sol2 = ds(sub(
            c,
            &m2(c, &b, &dy),
            &mul(c, vec![sub(c, &cc, &a), z_y, x_y, rf.clone()]),
        ))?;
        let sol3 = ds(sub(
            c,
            &m2(c, &cc, &dz),
            &mul(c, vec![sub(c, &a, &b), x_z, y_z, rf]),
        ))?;
        Ok(vec![sol1, sol2, sol3])
    }
}
