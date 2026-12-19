//! Natural domains of functions over the complex numbers (native API
//! design, "Function domains"): the set where a function is defined, with
//! principal branches. This is not where it is continuous or analytic
//! (`continuous_domain` answers that): `sqrt` and `log` are defined on
//! their branch cuts, `log` is not defined at 0.
//!
//! Built-in functions of one argument come from a table. A formula
//! function's domain is composed exactly from its parts: {x : every inner
//! part is defined at x and its value lies in the domain of the function
//! applied to it}, as a plain set where the excluded points can be named,
//! otherwise a condition set. `None` means the function could not be
//! analysed (shown as `Unknown`); it is never a guess.

use bela_core::assume::{Fact, ask};
use bela_core::function::FunctionHead;
use bela_core::raw::FunctionRef;
use bela_core::{Compound, Context, Expr, Func, Node, Result};

/// Where a built-in function of one argument is defined.
enum Builtin {
    /// Every complex number.
    All,
    /// Every complex number except those of the set.
    Excluding(Expr),
    /// The real numbers (a function of a real variable only).
    Real,
}

/// The integer multiples of `step` shifted by `offset`: `{offset + n*step}`.
fn lattice(c: &Context, offset: Expr, step: Expr) -> Result<Expr> {
    let n = c.symbol("n");
    let point = c.add([offset, c.mul([step, n.clone()])?])?;
    let lambda = c.lambda_new(&n, &point)?;
    c.set_rebuild(
        Compound::ImageSet,
        vec![lambda, c.set_singleton(Compound::Integers)],
    )
}

/// `{shift - n : n = 0, 1, 2, ...}`: the poles of the gamma function
/// (`shift` 0) or of the factorial (`shift` −1).
fn descending(c: &Context, shift: i64) -> Result<Expr> {
    let n = c.symbol("n");
    let lambda = c.lambda_new(&n, &c.sub(&c.integer(shift), &n)?)?;
    c.set_rebuild(
        Compound::ImageSet,
        vec![lambda, c.set_singleton(Compound::Naturals0)],
    )
}

fn points(c: &Context, points: &[Expr]) -> Result<Expr> {
    c.finite_set(points.to_vec(), true)
}

/// The table of built-in functions of one argument; `None` for a function
/// not analysed yet.
fn builtin(c: &Context, f: Func) -> Result<Option<Builtin>> {
    use Func::*;
    let i = c.imaginary_unit();
    let pi = c.pi();
    let half_pi = c.mul([c.half(), pi.clone()])?;
    let i_pi = c.mul([i.clone(), pi.clone()])?;
    let i_half_pi = c.mul([i.clone(), half_pi.clone()])?;
    let (one, minus_one) = (c.one(), c.integer(-1));
    let minus_i = c.neg(&i)?;
    Ok(Some(match f {
        Sin | Cos | Exp | Sinh | Cosh | Asin | Acos | Asinh | Acosh | Abs | Re | Im | Conjugate
        | Sign | Erf | Erfc | Erfi | Si | Shi | Fresnels | Fresnelc | Airyai | Airybi
        | Airyaiprime | Airybiprime | Sinc | Expm1 | Exp2 | Cosm1 => Builtin::All,
        Log | Log2 | Log10 | Arg | Asec | Acsc | Asech | Acsch | Ei | Ci | Chi => {
            Builtin::Excluding(points(c, &[c.zero()])?)
        }
        Log1p => Builtin::Excluding(points(c, &[minus_one])?),
        Zeta | LogIntegral => Builtin::Excluding(points(c, &[one])?),
        Atan | Acot => Builtin::Excluding(points(c, &[i, minus_i])?),
        Atanh | Acoth => Builtin::Excluding(points(c, &[one, minus_one])?),
        Tan | Sec => Builtin::Excluding(lattice(c, half_pi, pi)?),
        Cot | Csc => Builtin::Excluding(lattice(c, c.zero(), pi)?),
        Tanh | Sech => Builtin::Excluding(lattice(c, i_half_pi, i_pi)?),
        Coth | Csch => Builtin::Excluding(lattice(c, c.zero(), i_pi)?),
        Gamma | LogGamma | Digamma | Trigamma => Builtin::Excluding(descending(c, 0)?),
        Factorial => Builtin::Excluding(descending(c, -1)?),
        // The principal branch is defined everywhere (−1/e is its branch
        // point, the cut runs along (−∞, −1/e]).
        LambertW => Builtin::All,
        DiracDelta => Builtin::Real,
        _ => return Ok(None),
    }))
}

/// The domain of a built-in function of one argument, if in the table.
pub fn of_builtin(c: &Context, f: Func) -> Result<Option<Expr>> {
    let complexes = c.set_singleton(Compound::Complexes);
    Ok(match builtin(c, f)? {
        Some(Builtin::All) => Some(complexes),
        Some(Builtin::Excluding(excluded)) => Some(c.set_complement(&complexes, &excluded, true)?),
        Some(Builtin::Real) => Some(c.reals()),
        None => None,
    })
}

/// A condition for an expression to be defined.
#[derive(Clone, PartialEq)]
enum Condition {
    /// The expression is not in the set.
    Outside(Expr, Expr),
    /// The expression is in the set.
    Inside(Expr, Expr),
    /// The boolean condition holds.
    Holds(Expr),
}

type Declared<'a> = &'a dyn Fn(&FunctionHead) -> Option<Expr>;

/// Collect the conditions for `e` to be defined; `false` when some part
/// cannot be analysed.
fn collect(
    c: &Context,
    e: &Expr,
    declared: Declared<'_>,
    out: &mut Vec<Condition>,
) -> Result<bool> {
    let push = |condition: Condition, out: &mut Vec<Condition>| {
        if !out.contains(&condition) {
            out.push(condition);
        }
    };
    match e.node() {
        Node::Number(_) | Node::Symbol(_) => Ok(true),
        Node::Special(_) => Ok(ask(e, Fact::Finite) == Some(true)),
        Node::Add(args) | Node::Mul(args) => {
            for a in args.iter() {
                if !collect(c, a, declared, out)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        Node::Pow([base, exponent]) => {
            if !collect(c, base, declared, out)? || !collect(c, exponent, declared, out)? {
                return Ok(false);
            }
            // z**w is exp(w*log(z)) for z ≠ 0; 0**w is 0 when re(w) > 0 and
            // 1 when w = 0, undefined otherwise.
            if ask(base, Fact::Nonzero) == Some(true) || exponent.is_zero() {
                return Ok(true);
            }
            let real_part = c.func(Func::Re, std::slice::from_ref(exponent))?;
            if ask(&real_part, Fact::Positive) == Some(true) {
                return Ok(true);
            }
            if c.free_symbols(exponent).is_empty() {
                // k*g vanishes where g does, for a nonzero number k.
                let vanishing = match base.node() {
                    Node::Mul(args)
                        if args.len() == 2 && args[0].as_number().is_some_and(|n| !n.is_zero()) =>
                    {
                        &args[1]
                    }
                    _ => base,
                };
                push(
                    Condition::Outside(vanishing.clone(), points(c, &[c.zero()])?),
                    out,
                );
            } else {
                let condition = c.and_or(
                    false,
                    vec![
                        c.relational(Compound::Unequality, base, &c.zero())?,
                        c.relational(Compound::StrictGreaterThan, &real_part, &c.zero())?,
                        c.relational(Compound::Equality, exponent, &c.zero())?,
                    ],
                )?;
                push(Condition::Holds(condition), out);
            }
            Ok(true)
        }
        // The unit step of a real argument, undefined at 0 when its value
        // there was left open (NaN).
        Node::Func(Func::Heaviside, args) if args.len() == 2 => {
            if !collect(c, &args[0], declared, out)? {
                return Ok(false);
            }
            push(Condition::Inside(args[0].clone(), c.reals()), out);
            if matches!(args[1].node(), Node::Special(bela_core::Special::NaN)) {
                push(
                    Condition::Outside(args[0].clone(), points(c, &[c.zero()])?),
                    out,
                );
            } else if !collect(c, &args[1], declared, out)? {
                return Ok(false);
            }
            Ok(true)
        }
        // One branch: defined where its value is and its condition holds
        // (`cube_root` is the real root, defined for im(x) = 0).
        Node::Func(Func::Piecewise, pieces) if pieces.len() == 1 => {
            let Node::Compound(Compound::ExprCondPair, pair) = pieces[0].node() else {
                return Ok(false);
            };
            if !collect(c, &pair[0], declared, out)? {
                return Ok(false);
            }
            let condition = &pair[1];
            match condition.node() {
                Node::Compound(Compound::Equality, sides)
                    if sides[1].is_zero()
                        && let Node::Func(Func::Im, inner) = sides[0].node() =>
                {
                    push(Condition::Inside(inner[0].clone(), c.reals()), out);
                }
                _ if *condition == c.boolean(true) => {}
                _ => push(Condition::Holds(condition.clone()), out),
            }
            Ok(true)
        }
        Node::Func(Func::Piecewise, pieces) => branches(c, pieces, declared, out),
        // The angle of a real point other than the origin.
        Node::Func(Func::Atan2, args) if args.len() == 2 => {
            for a in args.iter() {
                if !collect(c, a, declared, out)? {
                    return Ok(false);
                }
                push(Condition::Inside(a.clone(), c.reals()), out);
            }
            let away = c.and_or(
                false,
                vec![
                    c.relational(Compound::Unequality, &args[0], &c.zero())?,
                    c.relational(Compound::Unequality, &args[1], &c.zero())?,
                ],
            )?;
            push(Condition::Holds(away), out);
            Ok(true)
        }
        // A Bessel function of the first kind of integer order is entire
        // in its argument.
        Node::Func(Func::Besselj, args)
            if args.len() == 2
                && matches!(args[0].as_number(), Some(bela_core::Number::Integer(_))) =>
        {
            collect(c, &args[1], declared, out)
        }
        Node::Func(f, args) => {
            for a in args.iter() {
                if !collect(c, a, declared, out)? {
                    return Ok(false);
                }
            }
            let [argument] = &args[..] else {
                return Ok(false);
            };
            match builtin(c, *f)? {
                Some(Builtin::All) => {}
                Some(Builtin::Excluding(excluded)) => {
                    push(Condition::Outside(argument.clone(), excluded), out);
                }
                Some(Builtin::Real) => push(Condition::Inside(argument.clone(), c.reals()), out),
                None => return Ok(false),
            }
            Ok(true)
        }
        Node::Apply(head, args) => {
            for a in args.iter() {
                if !collect(c, a, declared, out)? {
                    return Ok(false);
                }
            }
            if let Some(definition) = head.defined_function() {
                let unfolded = definition.unfold(c, args)?;
                return collect(c, &unfolded, declared, out);
            }
            let Some(domain) = declared(head) else {
                // A head with no declaration (a SymPy undefined function)
                // is defined everywhere.
                return Ok(true);
            };
            let domain = c.import(&domain)?;
            match (&args[..], domain.node()) {
                ([argument], _) => push(Condition::Inside(argument.clone(), domain), out),
                (_, Node::Compound(Compound::ProductSet, factors))
                    if factors.len() == args.len() =>
                {
                    for (argument, factor) in args.iter().zip(factors.iter()) {
                        push(Condition::Inside(argument.clone(), factor.clone()), out);
                    }
                }
                _ => push(Condition::Inside(c.tuple(args)?, domain), out),
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// The conditions of a Piecewise choosing by the order of `g` and a real
/// number, with a value on both sides (the definition of the real odd roots): `g`
/// is real, and what both branches need. `false` for any other Piecewise,
/// and where the branches need different conditions.
fn branches(
    c: &Context,
    pieces: &[Expr],
    declared: Declared<'_>,
    out: &mut Vec<Condition>,
) -> Result<bool> {
    let [first, last] = pieces else {
        return Ok(false);
    };
    let (
        Node::Compound(Compound::ExprCondPair, first),
        Node::Compound(Compound::ExprCondPair, last),
    ) = (first.node(), last.node())
    else {
        return Ok(false);
    };
    let Node::Compound(
        Compound::GreaterThan
        | Compound::StrictGreaterThan
        | Compound::LessThan
        | Compound::StrictLessThan,
        sides,
    ) = first[1].node()
    else {
        return Ok(false);
    };
    if last[1] != c.boolean(true)
        || ask(&sides[1], Fact::Real) != Some(true)
        || !collect(c, &sides[0], declared, out)?
    {
        return Ok(false);
    }
    let real = Condition::Inside(sides[0].clone(), c.reals());
    if !out.contains(&real) {
        out.push(real);
    }
    let known = out.len();
    let mut other = out.clone();
    if !collect(c, &first[0], declared, out)? || !collect(c, &last[0], declared, &mut other)? {
        return Ok(false);
    }
    Ok(out[known..] == other[known..])
}

/// Whether `s` names its elements: finite sets, images of the integers,
/// and unions of these (not a condition set or an unsolved complement).
fn explicit(s: &Expr) -> bool {
    match s.node() {
        Node::Compound(Compound::FiniteSet | Compound::ImageSet | Compound::EmptySet, _) => true,
        Node::Compound(Compound::Union, parts) => parts.iter().all(explicit),
        _ => false,
    }
}

/// Whether `g` is built from single-valued pieces only (arithmetic with
/// integer powers, `exp` and the direct trigonometric and hyperbolic
/// functions), so that solving `g(x) = p` can't return roots that a
/// principal branch rules out (solving `acot(x) = 5` would give `cot(5)`,
/// although acot never takes the value 5).
fn single_valued(g: &Expr) -> bool {
    use Func::*;
    match g.node() {
        Node::Number(_) | Node::Symbol(_) | Node::Special(_) => true,
        Node::Add(args) | Node::Mul(args) => args.iter().all(single_valued),
        Node::Pow([base, exponent]) => {
            matches!(exponent.as_number(), Some(bela_core::Number::Integer(_)))
                && single_valued(base)
        }
        Node::Func(
            Exp | Sin | Cos | Tan | Cot | Sec | Csc | Sinh | Cosh | Tanh | Coth | Sech | Csch,
            args,
        ) => args.iter().all(single_valued),
        _ => false,
    }
}

/// A name for a lattice variable that occurs free in none of `parts`: the
/// first free one of `k`, `m`, `j`, then a fresh dummy.
fn lattice_variable(c: &Context, parts: &[&Expr]) -> Expr {
    ["k", "m", "j"]
        .into_iter()
        .map(|name| c.symbol(name))
        .find(|s| parts.iter().all(|p| !c.has_free(p, s)))
        .unwrap_or_else(|| c.new_dummy(Some("n"), &[]))
}

/// The values of `x` where `g(x)` lies in `excluded`, when they can be named.
fn preimage(c: &Context, x: &Expr, g: &Expr, excluded: &Expr) -> Result<Option<Expr>> {
    if g == x {
        return Ok(Some(excluded.clone()));
    }
    if !c.has_free(g, x) {
        return Ok(None);
    }
    // A linear g(x) = a*x + b maps the excluded set back exactly.
    let slope = c.diff1(g, x)?;
    if !c.has_free(&slope, x) && ask(&slope, Fact::Nonzero) == Some(true) {
        let offset = c.expand(&c.sub(g, &c.mul([slope.clone(), x.clone()])?)?)?;
        if !c.has_free(&offset, x) {
            let back =
                |p: &Expr| -> Result<Expr> { c.expand(&c.div(&c.sub(p, &offset)?, &slope)?) };
            match excluded.node() {
                Node::Compound(Compound::FiniteSet, ps) => {
                    let mapped = ps.iter().map(back).collect::<Result<Vec<_>>>()?;
                    return Ok(Some(c.finite_set(mapped, true)?));
                }
                Node::Compound(Compound::ImageSet, parts)
                    if parts.len() == 2
                        && let Node::Compound(Compound::Lambda, lambda) = parts[0].node()
                        && lambda.len() == 2 =>
                {
                    let n = lambda[0]
                        .args()
                        .first()
                        .cloned()
                        .unwrap_or_else(|| lambda[0].clone());
                    // The lattice variable is bound: where the offset or
                    // slope mentions a free symbol of the same name (a
                    // parameter `n`), rename it first so it captures nothing.
                    let (n, body) = if c.has_free(&offset, &n) || c.has_free(&slope, &n) {
                        let fresh = lattice_variable(c, &[&offset, &slope, &lambda[1]]);
                        let body = c.xreplace_pairs_pub(&lambda[1], &[(n, fresh.clone())]);
                        (fresh, body)
                    } else {
                        (n, lambda[1].clone())
                    };
                    let mapped = c.lambda_new(&n, &back(&body)?)?;
                    return Ok(Some(c.set_rebuild(
                        Compound::ImageSet,
                        vec![mapped, parts[1].clone()],
                    )?));
                }
                _ => return Ok(None),
            }
        }
    }
    // Otherwise solve g(x) = p for each excluded point p.
    let Node::Compound(Compound::FiniteSet, ps) = excluded.node() else {
        return Ok(None);
    };
    if !single_valued(g) {
        return Ok(None);
    }
    let complexes = c.set_singleton(Compound::Complexes);
    let mut solutions = Vec::with_capacity(ps.len());
    for p in ps.iter() {
        let Ok(solved) = bela_core::ext::solve::solveset(c, &c.sub(g, p)?, x, &complexes) else {
            return Ok(None);
        };
        if !explicit(&solved) {
            return Ok(None);
        }
        solutions.push(solved);
    }
    Ok(Some(c.set_union(solutions, true)?))
}

/// The condition "`g` is not in `excluded`", evaluated where decidable.
fn not_in(c: &Context, g: &Expr, excluded: &Expr) -> Result<Expr> {
    match excluded.node() {
        Node::Compound(Compound::FiniteSet, ps) => c.and_or(
            true,
            ps.iter()
                .map(|p| c.relational(Compound::Unequality, g, p))
                .collect::<Result<Vec<_>>>()?,
        ),
        _ => c.not(&c.set_contains(excluded, g)?),
    }
}

/// A name for the bound symbol of a condition set that does not occur
/// free in `body`.
fn bound_names(c: &Context, body: &Expr, count: usize) -> Vec<Expr> {
    let taken = c.free_symbols(body);
    let candidates: &[&str] = if count == 1 {
        &["x", "z", "t", "u", "w"]
    } else {
        &["x", "y", "z", "u", "v", "w", "s", "t"]
    };
    let mut names: Vec<Expr> = candidates
        .iter()
        .map(|name| c.symbol(name))
        .filter(|s| !taken.contains(s))
        .take(count)
        .collect();
    while names.len() < count {
        names.push(c.new_dummy(Some(&format!("x{}", names.len())), &[]));
    }
    names
}

/// The domain of the function `bound ↦ body` over the complex numbers;
/// `declared` gives the declared domain of a declared function head.
pub fn of_formula(
    c: &Context,
    bound: &[Expr],
    body: &Expr,
    declared: Declared<'_>,
) -> Result<Option<Expr>> {
    let mut conditions = Vec::new();
    if !collect(c, body, declared, &mut conditions)? {
        return Ok(None);
    }
    // Present the result over readable bound symbols.
    let names = bound_names(c, body, bound.len());
    let pairs: Vec<(Expr, Expr)> = bound.iter().cloned().zip(names.iter().cloned()).collect();
    let rename = |e: &Expr| c.xreplace_pairs_pub(e, &pairs);
    let complexes = c.set_singleton(Compound::Complexes);
    // Per-argument sets for conditions on a bound symbol itself.
    let mut excluded: Vec<Vec<Expr>> = vec![Vec::new(); names.len()];
    let mut within: Vec<Vec<Expr>> = vec![Vec::new(); names.len()];
    let mut holds = Vec::new();
    for condition in conditions {
        let (expression, set, outside) = match condition {
            Condition::Outside(g, s) => (rename(&g), s, true),
            Condition::Inside(g, s) => (rename(&g), s, false),
            Condition::Holds(p) => {
                holds.push(rename(&p));
                continue;
            }
        };
        let position = names.iter().position(|n| *n == expression);
        let solved = match (position, names.len(), outside) {
            (Some(k), _, true) => Some((k, set.clone())),
            (None, 1, true) => preimage(c, &names[0], &expression, &set)?.map(|s| (0, s)),
            (Some(k), _, false) => {
                within[k].push(set.clone());
                continue;
            }
            _ => None,
        };
        match solved {
            Some((k, s)) => excluded[k].push(s),
            None if outside => holds.push(not_in(c, &expression, &set)?),
            None => holds.push(c.set_contains(&set, &expression)?),
        }
    }
    let mut factors = Vec::with_capacity(names.len());
    for (within, excluded) in within.into_iter().zip(excluded) {
        let mut set = complexes.clone();
        if !within.is_empty() {
            set = c.set_intersection(std::iter::once(set).chain(within).collect(), true)?;
        }
        if !excluded.is_empty() {
            set = c.set_complement(&set, &c.set_union(excluded, true)?, true)?;
        }
        factors.push(set);
    }
    let base = match &factors[..] {
        [one] => one.clone(),
        _ => c.set_rebuild(Compound::ProductSet, factors)?,
    };
    holds.retain(|p| *p != c.boolean(true));
    if holds.is_empty() {
        return Ok(Some(base));
    }
    if holds.contains(&c.boolean(false)) {
        return Ok(Some(c.set_singleton(Compound::EmptySet)));
    }
    let symbol = match &names[..] {
        [one] => one.clone(),
        _ => c.tuple(&names)?,
    };
    let condition = c.and_or(true, holds)?;
    Ok(Some(c.set_rebuild(
        Compound::ConditionSet,
        vec![symbol, condition, base],
    )?))
}

/// The domain of a function head or built-in over the complex numbers;
/// `None` where it cannot be analysed.
pub fn of_function(c: &Context, f: &FunctionRef, declared: Declared<'_>) -> Result<Option<Expr>> {
    let head = match f {
        FunctionRef::Builtin(b) => return of_builtin(c, *b),
        FunctionRef::Head(h) => h,
    };
    if let Some(domain) = declared(head) {
        return Ok(Some(c.import(&domain)?));
    }
    let Some(definition) = head.defined_function() else {
        // A function head with no declaration (a SymPy undefined function)
        // is defined everywhere; native declarations default to `Reals`
        // and are answered by `declared` above.
        let complexes = c.set_singleton(Compound::Complexes);
        return Ok(Some(match head.nargs() {
            Some(&[n]) if n > 1 => c.set_rebuild(Compound::ProductSet, vec![complexes; n])?,
            _ => complexes,
        }));
    };
    if let Some(domain) = definition.domain() {
        return Ok(Some(c.import(domain)?));
    }
    if let Some((bound, body)) = definition.formula() {
        let bound = bound
            .iter()
            .map(|b| c.import(b))
            .collect::<Result<Vec<_>>>()?;
        return of_formula(c, &bound, &c.import(body)?, declared);
    }
    let Some(&[n]) = head.nargs() else {
        return Ok(None);
    };
    let bound: Vec<Expr> = (0..n)
        .map(|k| c.new_dummy(Some(&format!("_a{k}")), &[]))
        .collect();
    let body = definition.unfold(c, &bound)?;
    of_formula(c, &bound, &body, declared)
}
