//! Conversions of expressions to holonomic functions: `expr_to_holonomic`
//! (polynomials, rational and algebraic functions, the table of known
//! functions, Meijer G-function rewriting, and the closure operations on
//! the expression tree), `from_hyper` and `from_meijerg`.
#[allow(unused_imports)]
use bela_integrals::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::sync::Arc;

use bela_core::assume::Fact;
use bela_core::{Compound, Expr, Func, Node, Number};
use bela_polys::domain::Dom;

use crate::function::{Hf, Ics, fracs, normalize};
use crate::operator::{Alg, Op};
use crate::poly::{Base, Dup};
use crate::util::{self as u, add, div, factorial, int, mul, sub};
use crate::{Error, Result, ctx};

/// `DifferentialOperators(dom.old_poly_ring(x), 'Dx')`.
pub fn diff_alg(k: &Dom, x: &Expr) -> Result<Arc<Alg>> {
    let base = Base::with_gen(k, x)?;
    let gen_symbol = ctx().symbol_with("Dx", &[(Fact::Commutative, false)])?;
    Ok(Arc::new(Alg {
        base,
        gen_symbol,
        shift: false,
    }))
}

/// `Op([c])` for an expression `c`.
fn scalar(alg: &Arc<Alg>, c: &Expr) -> Result<Op> {
    Ok(Op::new(vec![alg.base.from_sympy(c)?], alg))
}

/// `op + c` for an expression `c`.
fn plus(op: &Op, c: &Expr) -> Result<Op> {
    Ok(op.add_scalar(&op.base().from_sympy(c)?))
}

/// `op1 - op2`.
fn minus(a: &Op, b: &Op) -> Op {
    a.add(&b.neg())
}

fn neg(e: &Expr) -> Result<Expr> {
    Ok(ctx().neg(e)?)
}

/// SymPy's function `name(*args)` through the engine's by-name dispatch:
/// the shared operation table first, then the by-name API. The frontend
/// that installed the engine registered both.
fn call(name: &str, args: &[Expr]) -> Result<Expr> {
    let r = bela_core::ext::by_name::call(ctx(), name, args, &[]).map_err(|e| {
        Error::Core(match e {
            // A shared operation's own error, as the engine error it names.
            bela_core::Error::Foreign(other) => {
                bela_core::Error::InvalidArgument(other.to_string())
            }
            e => e,
        })
    })?;
    r.ok_or_else(|| Error::Type(format!("{name} returned None")))
}

/// An evalf failure as an engine error, preserving a pending host
/// exception first.
fn evalf_error(e: bela_core::EvalfError) -> Error {
    use bela_core::EvalfError as E;
    Error::Core(bela_core::take_pending_error().unwrap_or_else(|| match e {
        E::PrecisionExhausted(m) => bela_core::Error::PrecisionExhausted(m),
        E::Value(m) => bela_core::Error::InvalidArgument(m),
        E::Type(m) => bela_core::Error::Type(m),
        E::Unsupported(m) => bela_core::Error::NotImplemented(format!("not supported: {m}")),
        E::NotImplemented(m) => bela_core::Error::NotImplemented(m),
    }))
}

/// `e.has(x)`: structural containment.
fn has(e: &Expr, x: &Expr) -> bool {
    bela_core::traverse::post_order(std::slice::from_ref(e)).contains(x)
}

/// The items of a `Tuple` argument.
fn items(e: &Expr) -> Vec<Expr> {
    match e.node() {
        Node::Compound(Compound::Tuple | Compound::TupleArg, a) => a.to_vec(),
        _ => vec![e.clone()],
    }
}

/// `_find_conditions(func, x, x0, order, evalf, use_limit)`.
pub fn find_conditions(
    func: &Expr,
    x: &Expr,
    x0: &Expr,
    order: usize,
    evalf: bool,
    use_limit: bool,
) -> Result<Option<Vec<Expr>>> {
    let c = ctx();
    let mut func = func.clone();
    let mut y0 = vec![];
    for _ in 0..order {
        let mut val = c.subs(&func, x, x0)?;
        if evalf {
            val = c
                .evalf(&val, 15, &bela_core::EvalfOptions::default())
                .map_err(evalf_error)?;
        }
        if use_limit && u::is_nan(&val) {
            val = call("limit", &[func.clone(), x.clone(), x0.clone()])?;
        }
        if u::fact(&val, Fact::Finite)? == Some(false) || u::is_nan(&val) {
            return Ok(None);
        }
        y0.push(val);
        func = bela_core::diff::diff(&func, x)?;
    }
    Ok(Some(y0))
}

/// Initial conditions at `x0`, or at `x0 + 1`, `x0 + 2`, ... where
/// they don't exist.
fn conditions_from(
    func: &Expr,
    x: &Expr,
    x0: &Expr,
    order: usize,
    evalf: bool,
    use_limit: bool,
) -> Result<(Expr, Vec<Expr>)> {
    let mut x0 = x0.clone();
    loop {
        if let Some(y0) = find_conditions(func, x, &x0, order, evalf, use_limit)?
            && !y0.is_empty()
        {
            return Ok((x0, y0));
        }
        x0 = add(&x0, &int(1))?;
    }
}

/// The symbol of the argument of a hypergeometric or Meijer G-function
/// (`z.atoms(Symbol).pop()`).
fn arg_symbol(z: &Expr) -> Result<Expr> {
    let mut syms: Vec<Expr> = vec![];
    for n in bela_core::traverse::post_order(std::slice::from_ref(z)) {
        if matches!(n.node(), Node::Symbol(_)) && !syms.contains(&n) {
            syms.push(n);
        }
    }
    if syms.len() > 1
        && let Some(h) = crate::HOST.get()
        && let Some(s) = h.pop_symbol(z)?
    {
        return Ok(s);
    }
    bela_core::order::ordered(&mut syms);
    syms.into_iter()
        .next()
        .ok_or_else(|| Error::Type("pop from an empty set".into()))
}

/// `(ap, bq, z)` of `hyper(ap, bq, z)`.
fn hyper_parts(func: &Expr) -> Result<(Vec<Expr>, Vec<Expr>, Expr)> {
    match func.node() {
        Node::Func(Func::Hyper, a) if a.len() == 3 => {
            Ok((items(&a[0]), items(&a[1]), a[2].clone()))
        }
        _ => Err(Error::Attribute(format!(
            "'{}' object has no attribute 'ap'",
            bela_core::order::class_name(func)
        ))),
    }
}

/// `[an, aother, bm, bother]` and `z` of a `meijerg`.
fn meijerg_parts(func: &Expr) -> Result<([Vec<Expr>; 4], Expr)> {
    match func.node() {
        Node::Func(Func::Meijerg, a) if a.len() == 3 => {
            let (p, q) = (items(&a[0]), items(&a[1]));
            let g = |t: &[Expr], i: usize| t.get(i).map(items).unwrap_or_default();
            Ok(([g(&p, 0), g(&p, 1), g(&q, 0), g(&q, 1)], a[2].clone()))
        }
        _ => Err(Error::Attribute(format!(
            "'{}' object has no attribute 'ap'",
            bela_core::order::class_name(func)
        ))),
    }
}

/// The initial conditions of a function converted from `simp`, its
/// expanded form (`x0` itself, or `1` when `simp` did not expand).
fn conditions_of(
    simp: &Expr,
    unexpanded: bool,
    x: &Expr,
    x0: &Expr,
    order: usize,
    evalf: bool,
) -> Result<(Expr, Vec<Expr>)> {
    if !unexpanded {
        conditions_from(simp, x, x0, order, false, false)
    } else {
        conditions_from(simp, x, &int(1), order, evalf, false)
    }
}

/// `from_hyper(func, x0, evalf)`.
pub fn from_hyper(func: &Expr, x0: &Expr, evalf: bool) -> Result<Hf> {
    let (a, b, z) = hyper_parts(func)?;
    let x = arg_symbol(&z)?;
    let alg = diff_alg(&Dom::QQ, &x)?;
    let dx = Op::generator(&alg);
    let xdx = dx.rmul(&alg.base.from_sympy(&x)?);
    let mut r1 = scalar(&alg, &int(1))?;
    for ai in &a {
        r1 = r1.mul(&plus(&xdx, ai)?.coeffs);
    }
    let xdx_1 = plus(&xdx, &int(-1))?;
    let mut r2 = dx.clone();
    for bi in &b {
        r2 = r2.mul(&plus(&xdx_1, bi)?.coeffs);
    }
    let sol = minus(&r1, &r2);
    let simp = call("hyperexpand", std::slice::from_ref(func))?;
    let is_hyper = matches!(simp.node(), Node::Func(Func::Hyper, _));
    let (x0, y0) = conditions_of(&simp, is_hyper, &x, x0, sol.order(), evalf)?;
    Hf::bare(sol, &x).composition(&z, Some((x0, Ics::List(y0))))
}

/// `from_meijerg(func, x0, evalf, initcond, domain)`.
pub fn from_meijerg(
    func: &Expr,
    x0: &Expr,
    evalf: bool,
    initcond: bool,
    domain: &Dom,
) -> Result<Hf> {
    let ([an, aother, bm, bother], z) = meijerg_parts(func)?;
    let a: Vec<Expr> = an.iter().chain(&aother).cloned().collect();
    let b: Vec<Expr> = bm.iter().chain(&bother).cloned().collect();
    let (n, m, p) = (an.len() as i64, bm.len() as i64, a.len() as i64);
    let x = arg_symbol(&z)?;
    let alg = diff_alg(domain, &x)?;
    let dx = Op::generator(&alg);
    let xdx = dx.rmul(&alg.base.from_sympy(&x)?);
    let xdx1 = plus(&xdx, &int(1))?;
    let sign = if (m + n - p).rem_euclid(2) == 0 {
        1
    } else {
        -1
    };
    let mut r1 = scalar(&alg, &mul(&x, &int(sign))?)?;
    for ai in &a {
        r1 = r1.mul(&plus(&xdx1, &neg(ai)?)?.coeffs);
    }
    let mut r2 = scalar(&alg, &int(1))?;
    for bi in &b {
        r2 = r2.mul(&plus(&xdx, &neg(bi)?)?.coeffs);
    }
    let sol = minus(&r1, &r2);
    if !initcond {
        return Hf::bare(sol, &x).composition(&z, None);
    }
    let simp = call("hyperexpand", std::slice::from_ref(func))?;
    let is_g = matches!(simp.node(), Node::Func(Func::Meijerg, _));
    let (x0, y0) = conditions_of(&simp, is_g, &x, x0, sol.order(), evalf)?;
    Hf::bare(sol, &x).composition(&z, Some((x0, Ics::List(y0))))
}

/// The annihilator of a function of the lookup table (`_create_table`),
/// in `x`, by the function's name.
fn table_entry(name: &str, alg: &Arc<Alg>) -> Result<Option<Op>> {
    let b = &alg.base;
    let x = b.from_sympy(&b.x)?;
    let c = |v: i64| -> Dup {
        if v == 0 {
            vec![]
        } else {
            vec![b.k.from_int(v)]
        }
    };
    let neg_x = b.neg(&x);
    let coeffs: Vec<Dup> = match name {
        "sin" | "cos" => vec![c(1), c(0), c(1)],
        "exp" => vec![c(-1), c(1)],
        "log" => vec![c(0), c(1), x.clone()],
        "erf" | "erfc" => vec![c(0), b.mul(&c(2), &x), c(1)],
        "erfi" => vec![c(0), b.mul(&c(-2), &x), c(1)],
        "sinh" | "cosh" => vec![c(-1), c(0), c(1)],
        "sinc" => vec![x.clone(), c(2), x.clone()],
        "Si" | "Ci" => vec![c(0), x.clone(), c(2), x.clone()],
        "Shi" => vec![c(0), neg_x, c(2), x.clone()],
        _ => return Ok(None),
    };
    Ok(Some(Op::new(coeffs, alg)))
}

/// `meijerint._rewrite1(func, x)` as sums of Meijer G-functions, and
/// their holonomic functions added (`_convert_meijerint`).
fn convert_meijerint(func: &Expr, x: &Expr, initcond: bool, domain: &Dom) -> Result<Option<Hf>> {
    let c = ctx();
    bela_integrals::clear_stale_errors();
    let r = c.meijer_rewrite1_mode(func, x, true);
    if let Some(e) = bela_core::take_pending_error() {
        return Err(e.into());
    }
    let Some(r) = r? else {
        return Ok(None);
    };
    let (fac, po) = (r.coefficient, r.power);
    let (base, e) = c.base_exp(&po)?;
    let s = if base == *x { e } else { int(0) };
    let mut sol: Option<Hf> = None;
    for t in r.rewrite.terms {
        let facc = mul(&fac, &t.coefficient)?;
        let pow = add(&s, &t.exponent)?;
        let g = t.g.expr(c)?;
        let (coeff, m) = shift(&g, &pow, x)?;
        let h = from_meijerg(&m, &int(0), false, initcond, domain)?;
        let h = h.mul_expr(&mul(&facc, &coeff)?)?;
        sol = Some(match sol {
            None => h,
            Some(s) => s.add(&h)?,
        });
    }
    Ok(sol)
}

/// `e.subs(exp_polar, exp)`: each `exp_polar(a)` as `exp(a)`.
fn exp_polar_to_exp(e: &Expr) -> Result<Expr> {
    let c = ctx();
    let args = e.args();
    if args.is_empty() {
        return Ok(e.clone());
    }
    let new = args
        .iter()
        .map(exp_polar_to_exp)
        .collect::<Result<Vec<_>>>()?;
    if let Node::Func(Func::ExpPolar, _) = e.node() {
        return Ok(c.func(Func::Exp, &new)?);
    }
    if new.as_slice() == args {
        return Ok(e.clone());
    }
    Ok(c.rebuild(e.node(), new)?)
}

/// `_shift(func, s)`: `x**s * G(z)` as `a**-r * G'(z)`.
fn shift(func: &Expr, s: &Expr, x: &Expr) -> Result<(Expr, Expr)> {
    let c = ctx();
    let ([an, aother, bm, bother], mut z) = meijerg_parts(func)?;
    if has(&z, &c.special(bela_core::Special::ImaginaryUnit)) {
        z = exp_polar_to_exp(&z)?;
    }
    let pairs = match c.collect_opts(&z, std::slice::from_ref(x), false, Some(false), true)? {
        Err(pairs) => pairs,
        Ok(e) => vec![(int(1), e)],
    };
    let (bkey, a) = pairs
        .into_iter()
        .next()
        .ok_or_else(|| Error::Type("'NoneType' object is not iterable".into()))?;
    let (b, e) = c.base_exp(&bkey)?;
    let bexp = if b == *x { e } else { int(0) };
    let r = div(s, &bexp)?;
    let shifted = |v: &[Expr]| -> Result<Vec<Expr>> { v.iter().map(|e| add(e, &r)).collect() };
    let g = c.meijerg_new(
        &shifted(&an)?,
        &shifted(&aother)?,
        &shifted(&bm)?,
        &shifted(&bother)?,
        &z,
        true,
    )?;
    Ok((u::pow(&a, &neg(&r)?)?, g))
}

/// The `p/q` of a rational `ratexp` (`AttributeError` otherwise).
fn numer_denom_i64(e: &Expr) -> Result<(i64, i64)> {
    match e.node() {
        Node::Number(Number::Integer(i)) => i
            .to_i64()
            .map(|p| (p, 1))
            .ok_or_else(|| Error::Type("Python int too large to convert to C long".into())),
        Node::Number(Number::Rational(r)) => match (r.numer().to_i64(), r.denom().to_i64()) {
            (Some(p), Some(q)) => Ok((p, q)),
            _ => Err(Error::Type(
                "Python int too large to convert to C long".into(),
            )),
        },
        _ => Err(Error::Attribute(format!(
            "'{}' object has no attribute 'p'",
            bela_core::order::class_name(e)
        ))),
    }
}

fn is_kind(e: &Expr, kind: bela_core::build_predicates::ExprKind) -> bool {
    ctx().is_expr_kind(e, &[], kind) == Some(true)
}

/// `_convert_poly_rat_alg(func, x, x0, y0, lenics, domain, initcond)`.
fn convert_poly_rat_alg(
    func: &Expr,
    x: &Expr,
    x0: &Expr,
    y0: Ics,
    lenics: Option<usize>,
    domain: &Dom,
    initcond: bool,
) -> Result<Option<Hf>> {
    use bela_core::build_predicates::ExprKind;
    let c = ctx();
    let ispoly = is_kind(func, ExprKind::Polynomial);
    let israt = ispoly || is_kind(func, ExprKind::RationalFunction);
    let mut alg_parts: Option<(Expr, Expr, i64, i64)> = None;
    if !(ispoly || israt) {
        let (basepoly, mut ratexp) = c.base_exp(func)?;
        if is_kind(&basepoly, ExprKind::Polynomial) && u::is_number_atom(&ratexp) {
            if matches!(ratexp.node(), Node::Number(Number::Float(_))) {
                ratexp = call("nsimplify", &[ratexp])?;
            }
            let (m, n) = numer_denom_i64(&ratexp)?;
            alg_parts = Some((basepoly, ratexp, m, n));
        } else {
            return Ok(None);
        }
    }
    let alg = diff_alg(domain, x)?;
    let b = alg.base.clone();
    let dx = Op::generator(&alg);
    if !c.free_symbols(func).contains(x) && !has(func, x) {
        return Ok(Some(Hf::new(dx, x, int(0), Ics::List(vec![func.clone()]))));
    }
    let mut y0 = y0;
    let zero = int(0);
    let sol = if ispoly {
        let s = dx.rmul(&b.from_sympy(func)?);
        let s = plus(&s, &neg(&bela_core::diff::diff(func, x)?)?)?;
        let s = normalize(&fracs(&b, &s)?, &alg, false)?;
        let singular = s.is_singular(x0)?;
        if matches!(y0, Ics::None) && *x0 == zero && singular {
            let rep = b.from_sympy(func)?;
            let rev: Vec<_> = rep.iter().rev().cloned().collect();
            if let Some(i) = rev.iter().position(|c| !c.is_zero()) {
                let coeff = rev[i..].iter().map(|c| b.ground_sympy(c)).collect();
                y0 = Ics::Dict(vec![(int(i as i64), coeff)]);
            }
        }
        s
    } else if israt {
        let (p, q) = c.numer_denom(func)?;
        let pq = mul(&p, &q)?;
        let s = dx.rmul(&b.from_sympy(&pq)?);
        let dq = bela_core::diff::diff(&q, x)?;
        let dp = bela_core::diff::diff(&p, x)?;
        let c0 = sub(&mul(&p, &dq)?, &mul(&q, &dp)?)?;
        let s = plus(&s, &c0)?;
        normalize(&fracs(&b, &s)?, &alg, false)?
    } else {
        let (basepoly, ratexp, m, n) = alg_parts.clone().expect("algebraic");
        let cn = mul(&int(n), &div(x, &int(m))?)?;
        let s = plus(&dx.rmul(&b.from_sympy(&cn)?), &int(-1))?;
        let s = Hf::bare(s, x).composition(&basepoly, None)?.ann;
        let singular = s.is_singular(x0)?;
        if matches!(y0, Ics::None) && *x0 == zero && singular && lenics.is_none_or(|l| l <= 1) {
            let rep = b.from_sympy(&basepoly)?;
            let rev: Vec<_> = rep.iter().rev().cloned().collect();
            if let Some(i) = rev.iter().position(|c| !c.is_zero()) {
                let j = b.ground_sympy(&rev[i]);
                let coeff = u::pow(&j, &ratexp)?;
                let indicial = mul(&int(i as i64), &ratexp)?;
                y0 = Ics::Dict(vec![(indicial, vec![coeff])]);
            }
        }
        s
    };
    if y0.truthy() || !initcond {
        return Ok(Some(Hf::new(sol, x, x0.clone(), y0)));
    }
    let lenics = lenics.filter(|l| *l != 0).unwrap_or(sol.order());
    if sol.is_singular(x0)? {
        let h = Hf::new(sol.clone(), x, x0.clone(), Ics::None);
        if let Some(r) = singular_ics(&h, func, lenics)? {
            return Ok(Some(r));
        }
    }
    let (x0, y0) = conditions_from(func, x, x0, lenics, false, true)?;
    Ok(Some(Hf::new(sol, x, x0, Ics::List(y0))))
}

/// The singular initial conditions of `func` at a regular singular
/// point with one simple root `r` of the indicial equation: those of
/// `func/(x - x0)**r`.
fn singular_ics(h: &Hf, func: &Expr, lenics: usize) -> Result<Option<Hf>> {
    let r = h.indicial()?;
    if r.len() == 1 && r[0].1 == 1 {
        let r = r[0].0.clone();
        let g = div(func, &u::pow(&sub(&h.x, &h.x0)?, &r)?)?;
        let ics = find_conditions(&g, &h.x, &h.x0, lenics, false, true)?
            .ok_or_else(|| Error::Type("'NoneType' object is not iterable".into()))?;
        let ics = ics
            .iter()
            .enumerate()
            .map(|(i, j)| div(j, &factorial(i)))
            .collect::<Result<_>>()?;
        return Ok(Some(Hf::new(
            h.ann.clone(),
            &h.x,
            h.x0.clone(),
            Ics::Dict(vec![(r, ics)]),
        )));
    }
    Ok(None)
}

/// `expr_to_holonomic`'s default variable: the one free symbol of `func`
/// (`ValueError` otherwise).
pub fn default_variable(func: &Expr) -> Result<Expr> {
    let syms = ctx().free_symbols(func);
    if syms.len() == 1 {
        return Ok(syms.into_iter().next().expect("one symbol"));
    }
    Err(bela_core::Error::InvalidArgument("Specify the variable for the function".into()).into())
}

/// `expr_to_holonomic`'s default domain: `RR` when `func` has a `Float`,
/// else `QQ`, extended to the fraction field of the free symbols other
/// than `x` (in SymPy's sorted order; SymPy takes them in set order).
pub fn default_domain(func: &Expr, x: &Expr) -> Result<Dom> {
    let c = ctx();
    let float = bela_core::traverse::post_order(std::slice::from_ref(func))
        .iter()
        .any(|n| matches!(n.node(), Node::Number(Number::Float(_))));
    let k = if float { Dom::RR(53) } else { Dom::QQ };
    let mut others: Vec<Expr> = c
        .free_symbols(func)
        .into_iter()
        .filter(|s| s != x)
        .collect();
    bela_core::order::ordered(&mut others);
    if others.is_empty() {
        return Ok(k);
    }
    let gens = others.iter().map(|s| c.expr_gen(s)).collect();
    Ok(Dom::Poly(bela_polys::rings::PolyRing::new(gens, k)).get_field())
}

/// `expr_to_holonomic(func, x, x0, y0, lenics, domain, initcond)`, with
/// the variable and the domain given (see [`default_variable`] and
/// [`default_domain`]).
pub fn expr_to_holonomic(
    func: &Expr,
    x: &Expr,
    x0: &Expr,
    y0: Ics,
    lenics: Option<usize>,
    domain: &Dom,
    initcond: bool,
) -> Result<Hf> {
    let c = ctx();
    if let Some(s) = convert_poly_rat_alg(func, x, x0, y0.clone(), lenics, domain, initcond)? {
        return Ok(s);
    }
    if bela_printing::mro::mro(func).contains(&"Application") {
        let name = bela_core::order::class_name(func).to_string();
        let alg = diff_alg(domain, x)?;
        let entry = if c.free_symbols(func).contains(x) {
            table_entry(&name, &alg)?
        } else {
            None
        };
        let arg0 = func.args()[0].clone();
        let Some(ann) = entry else {
            let Some(mut sol) = convert_meijerint(func, x, false, domain)? else {
                return Err(Error::NotImplemented(String::new()));
            };
            if y0.truthy() {
                sol.y0 = y0.clone();
            }
            if y0.truthy() || !initcond {
                sol.x0 = x0.clone();
                return Ok(sol);
            }
            let lenics = lenics.filter(|l| *l != 0).unwrap_or(sol.ann.order());
            let (x0, y) = conditions_from(func, x, x0, lenics, false, true)?;
            return Ok(Hf::new(sol.ann, x, x0, Ics::List(y)));
        };
        let sol = Hf::new(ann, x, int(0), Ics::None);
        if y0.truthy() || !initcond {
            let mut sol = sol.composition(&arg0, None)?;
            if y0.truthy() {
                sol.y0 = y0;
            }
            sol.x0 = x0.clone();
            return Ok(sol);
        }
        let lenics = lenics.filter(|l| *l != 0).unwrap_or(sol.ann.order());
        let (x0, y) = conditions_from(func, x, x0, lenics, false, true)?;
        return sol.composition(&arg0, Some((x0, Ics::List(y))));
    }
    let args = bela_core::order::sympy_args(func);
    let sub_h = |e: &Expr| expr_to_holonomic(e, x, &int(0), Ics::None, None, domain, false);
    let mut sol = sub_h(&args[0])?;
    match func.node() {
        Node::Add(_) => {
            for a in &args[1..] {
                sol = sol.add(&sub_h(a)?)?;
            }
        }
        Node::Mul(_) => {
            for a in &args[1..] {
                sol = sol.mul(&sub_h(a)?)?;
            }
        }
        Node::Pow(_) => sol = sol.pow(&args[1])?,
        _ => {}
    }
    sol.x0 = x0.clone();
    if y0.truthy() {
        sol.y0 = y0.clone();
    }
    if y0.truthy() || !initcond {
        return Ok(sol);
    }
    if sol.y0.truthy() {
        return Ok(sol);
    }
    let lenics = lenics.filter(|l| *l != 0).unwrap_or(sol.ann.order());
    if sol.ann.is_singular(x0)?
        && let Some(r) = singular_ics(
            &Hf::new(sol.ann.clone(), x, x0.clone(), Ics::None),
            func,
            lenics,
        )?
    {
        return Ok(r);
    }
    let (x0, y) = conditions_from(func, x, x0, lenics, false, true)?;
    Ok(Hf::new(sol.ann, x, x0, Ics::List(y)))
}
