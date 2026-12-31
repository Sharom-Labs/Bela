//! The structure theorems: `is_deriv_k` (is `Df/f` the derivative of an
//! element of `k(t)`?) and `is_log_deriv_k_t_radical` (is `Df` the
//! logarithmic derivative of a `k(t)`-radical?).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolymatrixContext as _;
use bela_polytools::prelude::PolytoolsFactorContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::error::Error;
use crate::expr::{Context, Expr};
use crate::number::Number;
use bela_polytools::poly::Poly;
use bela_polytools::polymatrix::PolyMatrix;

use num_rational::BigRational;

use super::constraints::constant_system;
use super::relations::{equal_up_to_constants, equal_up_to_factors, has_plain_constants, rational};
use crate::risch::basics::{
    PolyOrExpr, big_expr, derivation, derivation_basic, ilcm_all, rat_denom,
};
use crate::risch::poly as P;
use crate::risch::{Case, DiffExt, RResult, RischError, not_impl};

/// The check that the tower is elementary (every monomial an `exp` or a
/// `log`).
fn check_elementary(de: &DiffExt) -> RResult<()> {
    let Some(exts) = &de.exts else {
        return Err(Error::Type("object of type 'NoneType' has no len()".into()).into());
    };
    if exts.len() != de.d_list.len() {
        let logs = de.indices("log");
        let nonlog_primitive = de
            .cases
            .iter()
            .enumerate()
            .any(|(i, case)| *case == Case::Primitive && !logs.contains(&i));
        if de.cases.contains(&Case::Tan) || nonlog_primitive {
            return Err(not_impl(
                "Real version of the structure theorems with hypertangent support is not yet implemented.",
            ));
        }
        return Err(not_impl(
            "Nonelementary extensions not supported in the structure theorems.",
        ));
    }
    Ok(())
}

/// `constant_system(Matrix([E_part + L_part]), Matrix([rhs]))` over a
/// Dummy generator: `(A, u)` with `u` as expressions.
fn solve_structure(
    c: &Context,
    rhs: &Expr,
    de: &mut DiffExt,
) -> RResult<Option<(PolyMatrix, Vec<Expr>)>> {
    let mut parts = vec![];
    for i in de.indices("exp") {
        let ti = &de.t_list[i];
        parts.push(P::ex(c, &P::quo(c, &de.d_list[i], &P::poly1(c, ti, ti)?)?));
    }
    for i in de.indices("log") {
        parts.push(P::ex(c, &de.d_list[i]));
    }
    let dum = c.dummy(None, &[], None)?;
    let ds = std::slice::from_ref(&dum);
    let lhs = c.pm_from_exprs(1, parts.len(), &parts, ds)?;
    let rhs = c.pm_from_exprs(1, 1, std::slice::from_ref(rhs), ds)?;
    let (a, u) = constant_system(c, &lhs, &rhs, de)?;
    let u = c.pm_exprs(&u);
    if a.is_empty() {
        return Ok(None);
    }
    // bela soundness guard. The callers read `u` as THE constant
    // solution, entry k for monomial k, and a `None` here adds a new
    // monomial, so a wrong `None` builds a tower whose monomials are not
    // algebraically independent and the Risch algorithm can then "prove"
    // an elementary integral nonelementary. Reading `u` that way is only
    // right when the reduced matrix is the identity: then `I*x == u` has the
    // single solution `x = u`, and it is constant or there is none. That
    // holds whenever the lhs entries (the `Da` of the exponentials and
    // `Db/b` of the logarithms) are linearly independent over the
    // constants, which the theorems themselves maintain while the tower is
    // built (a dependence on the new monomial is found and the monomial is
    // rewritten or the construction declines). A tower that breaks it
    // (e.g. one given by hand) gets a decline instead of a misread.
    let n = parts.len();
    let identity = a.rows == n
        && a.cols == n
        && c.pm_exprs(&a).iter().enumerate().all(|(k, e)| {
            if k / n == k % n {
                e.is_one()
            } else {
                e.is_zero()
            }
        });
    if !identity {
        return Err(not_impl(
            "Structure theorems: the constant system did not reduce to the identity.",
        ));
    }
    for i in &u {
        if !derivation_basic(c, &PolyOrExpr::Expr(i.clone()), de, false)?.is_zero() {
            return Ok(None);
        }
    }
    Ok(Some((a, u)))
}

fn is_rational(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

fn extarg(de: &DiffExt, i: usize) -> RResult<Expr> {
    de.extargs()
        .get(i)
        .cloned()
        .flatten()
        .ok_or_else(|| Error::Type("'NoneType' object is not subscriptable".into()).into())
}

/// The coefficients of the exponentials and logarithms of the tower as
/// expressions, by `decide` ([`super::relations`]). The outer `None` stands for
/// a field over which the derivatives must decide.
#[allow(clippy::type_complexity)]
fn algebraic(
    c: &Context,
    f: &Expr,
    basis: &[Expr],
    de: &DiffExt,
    decide: fn(&Context, &Expr, &[Expr], &[Expr]) -> RResult<Option<Vec<BigRational>>>,
) -> RResult<Option<Option<Vec<Expr>>>> {
    let known = |ext: &Option<String>| matches!(ext.as_deref(), None | Some("exp" | "log"));
    if !de.exts().iter().all(known)
        || !has_plain_constants(basis)
        || !has_plain_constants(std::slice::from_ref(f))
    {
        return Ok(None);
    }
    match decide(c, f, basis, &de.t_list) {
        // `exp(a*x)` is new next to `exp(x)` for most values of `a` only: the
        // derivatives find such a relation, and the construction ends there.
        Ok(None) if with_parameters(c, f, basis, de) => Ok(None),
        Ok(u) => Ok(Some(u.map(|u| u.iter().map(|k| rational(c, k)).collect()))),
        Err(RischError::Err(Error::NotImplemented(_))) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Whether `f` or `basis` have symbols that are not in the tower.
fn with_parameters(c: &Context, f: &Expr, basis: &[Expr], de: &DiffExt) -> bool {
    basis
        .iter()
        .chain([f])
        .any(|e| c.free_symbols(e).iter().any(|s| !de.t_list.contains(s)))
}

/// The same by the derivatives: `dfa/dfd` in terms of those in the tower.
fn coefficients(
    c: &Context,
    dfa: &Poly,
    dfd: &Poly,
    de: &mut DiffExt,
) -> RResult<Option<Vec<Expr>>> {
    let rhs = c.div_(&P::ex(c, dfa), &P::ex(c, dfd));
    let Some((_, u)) = solve_structure(c, &rhs, de)? else {
        return Ok(None);
    };
    if !u.iter().all(is_rational) {
        return Err(not_impl(
            "Cannot work with non-rational coefficients in this case.",
        ));
    }
    Ok(Some(u))
}

/// `D(fa/fd)`, or `fa/fd` itself without `df`.
fn derivative(
    c: &Context,
    fa: &Poly,
    fd: &Poly,
    de: &mut DiffExt,
    df: bool,
) -> RResult<(Poly, Poly)> {
    if !df {
        return Ok((fa.clone(), fd.clone()));
    }
    let num = P::sub(
        c,
        &P::mul(c, fd, &derivation(c, fa, de, false)?)?,
        &P::mul(c, fa, &derivation(c, fd, de, false)?)?,
    )?;
    Ok(P::cancel(c, &num, &P::pow(c, fd, 2))?)
}

/// `is_deriv_k(fa, fd, DE)`: `(ans, u, const)` with `Df/f == Du`, or
/// `None`.
#[allow(clippy::type_complexity)]
pub fn is_deriv_k(
    c: &Context,
    fa: &Poly,
    fd: &Poly,
    de: &mut DiffExt,
) -> RResult<Option<(Vec<(Expr, Expr)>, Expr, Expr)>> {
    check_elementary(de)?;
    let f = c.div_(&P::ex(c, fa), &P::ex(c, fd));
    let mut basis = vec![];
    for i in de.indices("exp") {
        basis.push(de.t_list[i].clone());
    }
    for i in de.indices("log") {
        basis.push(extarg(de, i)?);
    }
    let u = match algebraic(c, &f, &basis, de, equal_up_to_factors)? {
        Some(u) => u,
        None => {
            let dfa = P::sub(
                c,
                &P::mul(c, fd, &derivation(c, fa, de, false)?)?,
                &P::mul(c, fa, &derivation(c, fd, de, false)?)?,
            )?;
            let dfd = P::mul(c, fd, fa)?;
            let (dfa, dfd) = P::cancel(c, &dfa, &dfd)?;
            coefficients(c, &dfa, &dfd, de)?
        }
    };
    let Some(u) = u else {
        return Ok(None);
    };
    let mut terms = vec![];
    for i in de.indices("exp") {
        terms.push(extarg(de, i)?);
    }
    for i in de.indices("log") {
        terms.push(de.t_list[i].clone());
    }
    let ans: Vec<(Expr, Expr)> = terms.into_iter().zip(u.iter().cloned()).collect();
    let result = c.add_(
        ans.iter()
            .map(|(i, j)| c.mul_(vec![i.clone(), j.clone()]))
            .collect(),
    );
    let mut argterms = vec![];
    for i in de.indices("exp") {
        argterms.push(de.t_list[i].clone());
    }
    for i in de.indices("log") {
        argterms.push(extarg(de, i)?);
    }
    let (mut l, mut ld) = (vec![], vec![]);
    for (i, j) in argterms.iter().zip(&u) {
        let (n, d) = c.as_numer_denom(i);
        let powers = |e: &Expr| -> RResult<Expr> {
            let (coeff, terms) = c.sqf_list(e, &[])?;
            let mut f = vec![c.pow_(&coeff, j)];
            for (b, k) in terms {
                f.push(c.pow_(&b, &c.mul_(vec![k.expr(c), j.clone()])));
            }
            Ok(c.mul_(f))
        };
        l.push(powers(&n)?);
        ld.push(powers(&d)?);
    }
    let cst = c.cancel(&c.mul_(vec![c.div_(&f, &c.mul_(l)), c.mul_(ld)]), &[])?;
    Ok(Some((ans, result, cst)))
}

/// `is_log_deriv_k_t_radical(fa, fd, DE, Df)`: `(ans, u, n, const)` with
/// `n*Df == Du/u`, or `None`.
#[allow(clippy::type_complexity)]
pub fn is_log_deriv_k_t_radical(
    c: &Context,
    fa: &Poly,
    fd: &Poly,
    de: &mut DiffExt,
    df: bool,
) -> RResult<Option<(Vec<(Expr, Expr)>, Expr, Expr, Expr)>> {
    check_elementary(de)?;
    let mut basis = vec![];
    for i in de.indices("exp") {
        basis.push(extarg(de, i)?);
    }
    for i in de.indices("log") {
        basis.push(de.t_list[i].clone());
    }
    let f = c.div_(&P::ex(c, fa), &P::ex(c, fd));
    let known = if df {
        algebraic(c, &f, &basis, de, equal_up_to_constants)?
    } else {
        None
    };
    let u = match known {
        Some(u) => u,
        None => {
            let (dfa, dfd) = derivative(c, fa, fd, de, df)?;
            coefficients(c, &dfa, &dfd, de)?
        }
    };
    let Some(u) = u else {
        return Ok(None);
    };
    let n = big_expr(c, ilcm_all(u.iter().map(|i| rat_denom(c, i))));
    let u: Vec<Expr> = u
        .iter()
        .map(|i| c.mul_(vec![i.clone(), n.clone()]))
        .collect();
    let mut terms = vec![];
    for i in de.indices("exp") {
        terms.push(de.t_list[i].clone());
    }
    for i in de.indices("log") {
        terms.push(extarg(de, i)?);
    }
    let ans: Vec<(Expr, Expr)> = terms.into_iter().zip(u.iter().cloned()).collect();
    let result = c.mul_(ans.iter().map(|(i, j)| c.pow_(i, j)).collect());
    let mut argterms = vec![];
    for i in de.indices("exp") {
        argterms.push(extarg(de, i)?);
    }
    for i in de.indices("log") {
        argterms.push(de.t_list[i].clone());
    }
    let sum = c.add_(
        argterms
            .iter()
            .zip(&u)
            .map(|(i, j)| c.mul_(vec![i.clone(), c.div_(j, &n)]))
            .collect(),
    );
    let cst = c.cancel(&c.add_(vec![f, c.neg_(&sum)]), &[])?;
    Ok(Some((ans, result, n, cst)))
}
