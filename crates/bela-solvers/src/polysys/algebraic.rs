//! Zero-dimensional systems with solutions that radicals can't express.
//!
//! Every solution of a zero-dimensional ideal lies over a root of one
//! polynomial `h(t)`: a lex basis in shape position, `x_i - p_i(t)` and
//! `h(t)`, has exactly the solutions `x_i = p_i(root of h)`. The roots are
//! `CRootOf`s, so the list is complete whether radicals exist or not.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiDivisionContext as _;
use bela_polytools::prelude::PolyApiDomainConversionContext as _;
use bela_polytools::prelude::PolyApiFactorizationContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
use bela_polytools::prelude::RootofRootsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_polys::densebasic as db;
use bela_polys::domain::Dom;

use super::Solutions;
use crate::Context;
use crate::error::{Error, Result};
use crate::expr::Expr;
use bela_polytools::poly::Poly;

/// Whether an error says that some roots have no form in radicals.
pub(crate) fn is_unsolvable_factor(e: &Error) -> bool {
    matches!(e, Error::Polynomial(m) if m == bela_polytools::roots::UNSOLVABLE_FACTOR)
}

/// The system has solutions, and some of them can't be written down.
const INEXPRESSIBLE: &str =
    "some solutions of the polynomial system can't be written with radicals or CRootOf";

fn unsupported() -> Error {
    Error::NotImplemented(INEXPRESSIBLE.into())
}

/// Whether [`solutions`] gave up: not a reason to call the system unsolvable.
pub(crate) fn is_inexpressible(e: &Error) -> bool {
    matches!(e, Error::NotImplemented(m) if m == INEXPRESSIBLE)
}

/// Factorization into irreducible polynomials, which `rootof` needs too.
fn factors_exactly(dom: &Dom) -> bool {
    match dom {
        Dom::ZZ | Dom::QQ | Dom::ZZ_I | Dom::QQ_I | Dom::Alg(_) => true,
        Dom::Poly(r) | Dom::Frac(r) => matches!(r.dom, Dom::ZZ | Dom::QQ),
        _ => false,
    }
}

/// All solutions of the system, in the order of its generators: those over
/// a factor whose roots are radicals as before, the others through `CRootOf`.
pub(crate) fn solutions(c: &Context, system: &[Poly]) -> Result<Solutions> {
    let gens = system[0].gens.clone();
    let last = gens.len() - 1;
    if system[0].dom.is_ex() {
        // Algebraic coefficients belong to a number field.
        return match over_number_field(c, system)? {
            Some(system) => solutions(c, &system),
            None => Err(unsupported()),
        };
    }
    if !factors_exactly(&system[0].dom) {
        return Err(unsupported());
    }
    let basis = c.solver_lex_basis(system)?;
    if let Some(points) = independent_blocks(c, &basis)? {
        return Ok(points);
    }
    let Some(f) = basis.iter().find(|f| c.is_univariate_last(f)) else {
        return Err(unsupported());
    };
    let f = c.poly_ltrim(f, last)?;
    let (_, factors) = c.poly_factor_list_pub(&f)?;
    if factors.len() == 1 {
        return over_primitive_element(c, &basis);
    }
    let expressed = c.roots_keys(&f, false)?;
    let mut out = vec![];
    for (factor, _) in factors {
        // The factors are coprime, so no solution belongs to two of them.
        let mut part: Vec<Poly> = basis
            .iter()
            .filter(|p| !c.is_univariate_last(p))
            .cloned()
            .collect();
        part.push(lift(c, &factor, &gens, last));
        // Radicals only where `roots` chooses them for the whole polynomial:
        // for a factor alone it may find some that are of no use to anybody.
        let radicals = match c.roots_keys(&factor, true) {
            Ok(roots) => roots.iter().all(|r| expressed.contains(r)),
            Err(e) if is_unsolvable_factor(&e) => false,
            Err(e) => return Err(e),
        };
        out.extend(if radicals {
            with_radicals_or_without(c, &part)?
        } else {
            solutions(c, &part)?
        });
    }
    Ok(out)
}

/// The solutions when the unknowns fall into blocks that share no equation:
/// every choice of one solution from each block. `None` for a single block.
fn independent_blocks(c: &Context, basis: &[Poly]) -> Result<Option<Solutions>> {
    let gens = &basis[0].gens;
    let last = gens.len() - 1;
    let used: Vec<Vec<usize>> = basis
        .iter()
        .map(|p| {
            let terms = db::dmp_to_dict(&p.rep, last);
            (0..=last)
                .filter(|&i| terms.iter().any(|(m, _)| m[i] > 0))
                .collect()
        })
        .collect();
    let mut block: Vec<usize> = (0..=last).collect();
    for variables in &used {
        let Some(&first) = variables.first() else {
            return Err(unsupported());
        };
        for &i in variables {
            let (from, to) = (block[i], block[first]);
            for b in &mut block {
                if *b == from {
                    *b = to;
                }
            }
        }
    }
    if block.iter().all(|&b| b == block[0]) {
        return Ok(None);
    }
    let mut points = vec![vec![c.zero(); last + 1]];
    let mut blocks = block.clone();
    blocks.sort_unstable();
    blocks.dedup();
    for b in blocks {
        let members: Vec<usize> = (0..=last).filter(|&i| block[i] == b).collect();
        let own: Vec<Expr> = members.iter().map(|&i| gens[i].clone()).collect();
        let part: Vec<Poly> = basis
            .iter()
            .zip(&used)
            .filter(|(_, variables)| block[variables[0]] == b)
            .map(|(p, _)| {
                let terms: Vec<_> = db::dmp_to_dict(&p.rep, last)
                    .into_iter()
                    .map(|(m, a)| (members.iter().map(|&i| m[i]).collect(), a))
                    .collect();
                let rep = db::dmp_from_dict(&terms, own.len() - 1, &p.dom);
                c.poly_with(rep, own.clone(), p.dom.clone())
            })
            .collect();
        let found = with_radicals_or_without(c, &part)?;
        let mut next = vec![];
        for point in &points {
            for values in &found {
                let mut point = point.clone();
                for (&i, value) in members.iter().zip(values) {
                    point[i] = value.clone();
                }
                next.push(point);
            }
        }
        points = next;
    }
    Ok(Some(points))
}

/// The solutions through radicals if those express all of them.
fn with_radicals_or_without(c: &Context, system: &[Poly]) -> Result<Solutions> {
    match c.solve_reduced_system(system, &system[0].gens, false, true) {
        Err(e) if is_unsolvable_factor(&e) => solutions(c, system),
        r => Ok(r?.unwrap_or_default()),
    }
}

/// The system over the number field of its coefficients, if they have one.
fn over_number_field(c: &Context, system: &[Poly]) -> Result<Option<Vec<Poly>>> {
    let opts = bela_polytools::options::PolyOpts {
        gens: system[0].gens.clone(),
        extension: true,
        ..Default::default()
    };
    let mut out: Vec<Poly> = vec![];
    for p in system {
        let p = match c.poly_new_opts(&c.poly_as_expr(p), &opts) {
            Ok(p) => p,
            Err(Error::Polynomial(_) | Error::NotImplemented(_)) => return Ok(None),
            Err(e) => return Err(e),
        };
        out.push(p);
    }
    let mut common = out[0].clone();
    for p in &out[1..] {
        common = c.poly_unify(&common, p)?.0;
    }
    if !factors_exactly(&common.dom) {
        return Ok(None);
    }
    out.iter()
        .map(|p| Ok(c.poly_unify(&common, p)?.1))
        .collect::<Result<_>>()
        .map(Some)
}

/// The univariate `f` as a polynomial in `gens`, its generator the one at
/// `position`.
fn lift(c: &Context, f: &Poly, gens: &[Expr], position: usize) -> Poly {
    let terms: Vec<_> = db::dmp_to_dict(&f.rep, 0)
        .into_iter()
        .map(|(m, coefficient)| {
            let mut monomial = vec![0; gens.len()];
            monomial[position] = m[0];
            (monomial, coefficient)
        })
        .collect();
    let rep = db::dmp_from_dict(&terms, gens.len() - 1, &f.dom);
    c.poly_with(rep, gens.to_vec(), f.dom.clone())
}

/// `f` over the field of `dom`.
fn over(c: &Context, f: &Poly, field: &Dom) -> Result<Poly> {
    if f.dom == *field {
        Ok(f.clone())
    } else {
        c.poly_set_domain(f, field)
    }
}

/// The solutions of an ideal through an element `t` that takes a different
/// value at each of them: an unknown, or else a combination of all of them.
fn over_primitive_element(c: &Context, basis: &[Poly]) -> Result<Solutions> {
    let gens = basis[0].gens.clone();
    let n = gens.len();
    let field = basis[0].dom.get_field();
    let mut ideal: Vec<Poly> = basis
        .iter()
        .map(|p| over(c, p, &field))
        .collect::<Result<_>>()?;
    let mut square_free = true;
    let mut inexpressible = None;
    for i in (0..n).rev() {
        // `gens[i]` last, the others in their order.
        let mut order: Vec<usize> = (0..n).filter(|&k| k != i).collect();
        order.push(i);
        let system: Vec<Poly> = ideal.iter().map(|p| c.poly_reorder(p, &order)).collect();
        let basis = c.solver_lex_basis(&system)?;
        let points = match shape_solutions(c, &basis, &field) {
            Err(e) if is_inexpressible(&e) => {
                // The roots for another unknown may be free of parameters.
                inexpressible = Some(e);
                continue;
            }
            r => r?,
        };
        if let Some(points) = points {
            let mut out = vec![];
            for point in points {
                let mut values = vec![c.zero(); n];
                for (&k, value) in order.iter().zip(point) {
                    values[k] = value;
                }
                out.push(values);
            }
            return Ok(out);
        }
        let minimal = basis
            .iter()
            .find(|f| c.is_univariate_last(f))
            .ok_or_else(unsupported)?;
        let minimal = c.poly_ltrim(minimal, n - 1)?;
        let part = c.poly_sqf_part(&minimal)?;
        square_free &= c.poly_degree(&part, 0) == c.poly_degree(&minimal, 0);
        ideal.push(over(c, &lift(c, &part, &gens, i), &field)?);
    }
    if let Some(e) = inexpressible {
        return Err(e);
    }
    if !square_free {
        // With a square-free polynomial for each unknown the ideal is
        // radical (Seidenberg's lemma): multiplicities no longer matter.
        return over_primitive_element(c, &ideal);
    }
    // Over a radical ideal, `sum(k**i*x_i)` separates the solutions for all
    // but finitely many `k`: at most `n - 1` for each pair of solutions.
    let mut extended = gens;
    extended.push(c.dummy(None, &[], None)?);
    let mut system: Vec<Poly> = ideal
        .iter()
        .map(|p| {
            let mut terms = db::dmp_to_dict(&p.rep, n - 1);
            for (monomial, _) in &mut terms {
                monomial.push(0);
            }
            let rep = db::dmp_from_dict(&terms, n, &field);
            c.poly_with(rep, extended.clone(), field.clone())
        })
        .collect();
    let mut k = 1i64;
    loop {
        crate::interrupt::check()?;
        let mut scale = 1i64;
        let mut terms = vec![];
        for i in 0..=n {
            let mut monomial = vec![0; n + 1];
            monomial[i] = 1;
            terms.push((monomial, field.from_int(if i == n { -1 } else { scale })));
            scale = scale.checked_mul(k).ok_or_else(unsupported)?;
        }
        let rep = db::dmp_from_dict(&terms, n, &field);
        system.push(c.poly_with(rep, extended.clone(), field.clone()));
        let basis = c.solver_lex_basis(&system)?;
        if let Some(mut points) = shape_solutions(c, &basis, &field)? {
            for point in &mut points {
                point.pop();
            }
            return Ok(points);
        }
        system.pop();
        k += 1;
    }
}

/// The solutions of a lex basis `x_i - p_i(t)`, `h(t)` (`None` for one of
/// another form), a value for each generator.
fn shape_solutions(c: &Context, basis: &[Poly], field: &Dom) -> Result<Option<Solutions>> {
    let gens = &basis[0].gens;
    let t = gens.len() - 1;
    if basis.len() != gens.len() {
        return Ok(None);
    }
    let mut minimal = None;
    let mut coordinates: Vec<Option<Poly>> = vec![None; t];
    for p in basis {
        let p = over(c, p, field)?;
        if c.is_univariate_last(&p) {
            minimal = Some(c.poly_ltrim(&p, t)?);
            continue;
        }
        let mut of_t = vec![];
        let mut lead = None;
        for (monomial, coefficient) in db::dmp_to_dict(&p.rep, t) {
            match monomial[..t].iter().sum::<usize>() {
                0 => of_t.push((vec![monomial[t]], field.neg(&coefficient))),
                1 if monomial[t] == 0 && lead.is_none() => {
                    let i = monomial.iter().position(|&e| e == 1).expect("a generator");
                    lead = Some((i, coefficient));
                }
                _ => return Ok(None),
            }
        }
        let Some((i, lead)) = lead else {
            return Ok(None);
        };
        for (_, coefficient) in &mut of_t {
            *coefficient = field.exquo(coefficient, &lead).map_err(|_| unsupported())?;
        }
        let rep = db::dmp_from_dict(&of_t, 0, field);
        coordinates[i] = Some(c.poly_with(rep, vec![gens[t].clone()], field.clone()));
    }
    let (Some(minimal), Some(coordinates)) =
        (minimal, coordinates.into_iter().collect::<Option<Vec<_>>>())
    else {
        return Ok(None);
    };
    let mut out = vec![];
    for (factor, _) in c.poly_factor_list_pub(&minimal)?.1 {
        let reduced: Vec<Vec<(Vec<usize>, Expr)>> = coordinates
            .iter()
            .map(|p| Ok(c.poly_terms(&c.poly_rem(p, &factor)?)))
            .collect::<Result<_>>()?;
        let radicals = c.poly_degree(&factor, 0).is_some_and(|d| d <= 2);
        let roots = if radicals {
            c.roots_keys(&factor, true)?
        } else {
            // `CRootOf` has numeric coefficients only.
            let factor = match field {
                Dom::Poly(_) | Dom::Frac(_) => {
                    let factor = c.poly_new(&c.poly_as_expr(&factor), &factor.gens, None)?;
                    if !matches!(factor.dom, Dom::ZZ | Dom::QQ) {
                        return Err(unsupported());
                    }
                    factor
                }
                _ => factor,
            };
            c.rootof_all_roots(&factor, false)?
        };
        for root in roots {
            crate::interrupt::check()?;
            let mut point = vec![];
            for terms in &reduced {
                let value = c.add(terms.iter().map(|(m, a)| {
                    c.mul_(vec![a.clone(), c.pow_(&root, &c.integer(m[0] as i64))])
                }))?;
                point.push(if radicals { c.expand_(&value) } else { value });
            }
            point.push(root);
            out.push(point);
        }
    }
    Ok(Some(out))
}
