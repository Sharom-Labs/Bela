//! Candidate gates for native Rust callers. Checkers do not
//! invoke the corresponding producer.
use super::verified::{Request, Result, report};
use crate::{Evidence, Expr};
use bela_result_checkers as checks;

fn gate<T>(
    request: Request,
    produce: impl FnOnce() -> T,
    check: impl FnOnce(&T) -> checks::Verdict,
) -> Result<T> {
    let candidate = produce();
    let checked = report(check(&candidate));
    // These operations do not publish even a provisional value if the
    // checker cannot establish its claim in the bounded fragment.
    if !matches!(checked.0, Evidence::Proved | Evidence::Checked) {
        return Err(request.error(checked));
    }
    request.finish(candidate, vec![], checked)
}

fn request(op: &'static str, scope: &'static str, minimum: Evidence) -> Request {
    Request { op, minimum, scope }
}

/// Produce through the same integration registration as the native adapters.
pub fn integrate_definite_with_evidence(
    e: &Expr,
    x: &Expr,
    lo: &Expr,
    hi: &Expr,
    min: Evidence,
) -> Result<Expr> {
    let candidate = definite_integral_candidate(e, x, lo, hi, min)?;
    check_definite_integral_with_evidence(e, x, lo, hi, candidate, min)
}

/// Produce without treating the checker’s narrower domain as a producer limit.
pub fn definite_integral_candidate(
    e: &Expr,
    x: &Expr,
    lo: &Expr,
    hi: &Expr,
    min: Evidence,
) -> std::result::Result<Expr, crate::VerificationError> {
    let req = request(
        "calculus.integrate_definite",
        "oriented polynomial integral on finite bounds",
        min,
    );
    if [x, lo, hi]
        .iter()
        .any(|arg| !e.same_context(arg) || arg.needs_host())
    {
        return Err(req.no_result(Evidence::Unsupported, "expected same-context native bounds"));
    }
    let limits = e
        .context()
        .tuple(&[x.clone(), lo.clone(), hi.clone()])
        .map_err(|_| req.no_result(Evidence::Failed, "invalid integral limits"))?;
    req.expression("sympy.integrals.integrals.integrate", &[e, &limits])
}

pub fn check_definite_integral_with_evidence(
    e: &Expr,
    x: &Expr,
    lo: &Expr,
    hi: &Expr,
    candidate: Expr,
    min: Evidence,
) -> Result<Expr> {
    gate(
        request(
            "calculus.integrate_definite",
            "oriented polynomial integral on finite bounds",
            min,
        ),
        || candidate,
        |r| checks::check_definite_integral(e, x, lo, hi, r),
    )
}

pub fn check_diff_with_evidence(
    e: &Expr,
    x: &Expr,
    candidate: Expr,
    min: Evidence,
) -> Result<Expr> {
    gate(
        request("calculus.diff", "first derivative", min),
        || candidate,
        |r| checks::check_diff(e, x, r),
    )
}
pub fn check_limit_with_evidence(
    e: &Expr,
    x: &Expr,
    at: &Expr,
    dir: &str,
    candidate: Expr,
    min: Evidence,
) -> Result<Expr> {
    gate(
        request("calculus.limit", "directed analytic germ limit", min),
        || candidate,
        |r| checks::check_limit(e, x, at, dir, r),
    )
}
pub fn check_series_with_evidence(
    e: &Expr,
    x: &Expr,
    at: &Expr,
    order: i64,
    candidate: Expr,
    min: Evidence,
) -> Result<Expr> {
    gate(
        request(
            "calculus.series",
            "Taylor truncation at the specified point and order",
            min,
        ),
        || candidate,
        |r| checks::check_series(e, x, at, order, r),
    )
}
pub fn check_det_with_evidence(
    a: &[Expr],
    n: usize,
    candidate: Expr,
    min: Evidence,
) -> Result<Expr> {
    gate(
        request("matrix.det", "determinant", min),
        || candidate,
        |r| checks::check_det(a, n, r),
    )
}
pub fn check_inverse_with_evidence(
    a: &[Expr],
    n: usize,
    candidate: Vec<Expr>,
    min: Evidence,
) -> Result<Vec<Expr>> {
    gate(
        request("matrix.inv", "square rational matrix inverse", min),
        || candidate,
        |r| checks::check_inverse(a, n, r),
    )
}

pub fn trigsimp_with_evidence(e: &Expr, min: Evidence) -> Result<Expr> {
    let req = request("simplify.trigsimp", "scalar equivalence", min);
    let value = req.expression("sympy.simplify.trigsimp.trigsimp", &[e])?;
    super::verified::check_equivalence_with_evidence(e, &value, min)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Context;
    use bela_core::Func;

    #[test]
    fn injected_plausible_producer_outputs_are_refused() {
        let c = Context::new();
        let x = c.symbol("x");
        let z = c.zero();
        let two = c.integer(2);
        let one = c.one();
        let square = x.powi(2);
        let a = [two.clone(), one.clone(), z.clone(), two.clone()];
        let bad_inverse = [one.clone(), z.clone(), z.clone(), one.clone()];
        let trig = c.func(Func::Sin, &[x.clone()]).unwrap();
        let exp = c.func(Func::Exp, &[x.clone()]).unwrap();
        let wrong_series = &x + 2;
        let req = || request("test", "injected candidate", Evidence::Failed);
        for result in [
            gate(req(), || x.clone(), |r| checks::check_diff(&square, &x, r)),
            gate(
                req(),
                || two.clone(),
                |r| checks::check_limit(&(&trig / &x), &x, &z, "+", r),
            ),
            gate(
                req(),
                || wrong_series,
                |r| checks::check_series(&(&x + 1), &x, &z, 2, r),
            ),
            gate(req(), || one.clone(), |r| checks::check_det(&a, 2, r)),
            gate(
                req(),
                || one.clone(),
                |r| checks::check_integrate(&exp, &x, r),
            ),
            gate(
                req(),
                || &square + 1,
                |r| checks::check_simplify(&square, r),
            ),
            gate(
                req(),
                || trig.clone(),
                |r| checks::check_simplify(&trig.powi(2), r),
            ),
        ] {
            assert_eq!(result.unwrap_err().achieved, Evidence::Failed);
        }
        assert_eq!(
            gate(
                req(),
                || bad_inverse.to_vec(),
                |r| checks::check_inverse(&a, 2, r)
            )
            .unwrap_err()
            .achieved,
            Evidence::Failed
        );
    }
}

/// Verify a complete finite claim in the explicitly specified scalar domain.
pub fn check_solveset_with_evidence(
    e: &Expr,
    x: &Expr,
    domain: &Expr,
    roots: Vec<Expr>,
    min: Evidence,
) -> Result<Vec<Expr>> {
    let req = request("solvers.solveset", "complete finite scalar root set", min);
    let c = x.context();
    let real = domain == &c.reals();
    if !real && domain != &c.complexes() {
        return Err(req.no_result(Evidence::Unsupported, "unsupported scalar domain"));
    }
    if !e.same_context(x)
        || e.needs_host()
        || roots.iter().any(|r| !r.same_context(x) || r.needs_host())
    {
        return Err(req.no_result(
            Evidence::Unsupported,
            "expected same-context native expressions",
        ));
    }
    let residual = super::verified::residual(e)
        .ok_or_else(|| req.no_result(Evidence::Unsupported, "expected a scalar equation"))?;
    gate(
        req,
        || roots,
        |r| checks::check_scalar_solveset(&residual, x, r, real),
    )
}

pub fn check_roots_with_evidence(
    e: &Expr,
    x: &Expr,
    roots: Vec<(Expr, u32)>,
    min: Evidence,
) -> Result<Vec<(Expr, u32)>> {
    gate(
        request(
            "polys.roots",
            "complete complex roots with exact multiplicities",
            min,
        ),
        || roots,
        |r| checks::check_root_multiplicities(e, x, r),
    )
}

pub use checks::LinearFamily;

pub fn linear_solve_with_evidence(rows: &[Vec<Expr>], min: Evidence) -> Result<LinearFamily> {
    let req = request(
        "solvers.linear_solve",
        "complete affine family over QQ (and its scalar extensions)",
        min,
    );
    let candidate = checks::linear_candidate(rows).ok_or_else(|| {
        req.no_result(
            Evidence::Unsupported,
            "invalid or over-budget exact augmented matrix",
        )
    })?;
    check_linear_solve_with_evidence(rows, candidate, min)
}

pub fn check_linear_solve_with_evidence(
    rows: &[Vec<Expr>],
    family: LinearFamily,
    min: Evidence,
) -> Result<LinearFamily> {
    gate(
        request(
            "solvers.linear_solve",
            "complete affine family over QQ (and its scalar extensions)",
            min,
        ),
        || family,
        |f| checks::check_linear_family(rows, f),
    )
}

pub fn finite_solve_with_evidence(
    e: &Expr,
    x: &Expr,
    domain: &[Expr],
    min: Evidence,
) -> Result<Vec<Expr>> {
    let req = request(
        "solvers.finite_solve",
        "complete root set in the explicit finite domain",
        min,
    );
    let residual = super::verified::residual(e)
        .ok_or_else(|| req.no_result(Evidence::Unsupported, "expected a scalar equation"))?;
    let candidate = checks::finite_candidate(&residual, x, domain).ok_or_else(|| {
        req.no_result(
            Evidence::Unsupported,
            "cannot enumerate exact finite domain",
        )
    })?;
    check_finite_solve_with_evidence(e, x, domain, candidate, min)
}

pub fn check_finite_solve_with_evidence(
    e: &Expr,
    x: &Expr,
    domain: &[Expr],
    roots: Vec<Expr>,
    min: Evidence,
) -> Result<Vec<Expr>> {
    let req = request(
        "solvers.finite_solve",
        "complete root set in the explicit finite domain",
        min,
    );
    let residual = super::verified::residual(e)
        .ok_or_else(|| req.no_result(Evidence::Unsupported, "expected a scalar equation"))?;
    gate(
        req,
        || roots,
        |claim| checks::check_finite_domain(&residual, x, domain, claim),
    )
}

pub use checks::{FactorClaim, Factorization, MatrixClaim};

pub fn check_factorization_with_evidence(
    f: &Expr,
    x: &Expr,
    value: Factorization,
    mode: FactorClaim,
    min: Evidence,
) -> Result<Factorization> {
    let (op, scope) = match mode {
        FactorClaim::Irreducible => (
            "polys.factor_list",
            "monic irreducible factorization over QQ",
        ),
        FactorClaim::SquareFree => ("polys.sqf_list", "square-free decomposition over QQ"),
    };
    gate(
        request(op, scope, min),
        || value,
        |out| checks::check_factorization(f, x, out, mode),
    )
}

pub fn check_resultant_with_evidence(
    f: &Expr,
    g: &Expr,
    x: &Expr,
    value: Expr,
    min: Evidence,
) -> Result<Expr> {
    gate(
        request("polys.resultant", "signed scalar resultant over QQ", min),
        || value,
        |out| checks::check_resultant(f, g, x, out),
    )
}

pub fn check_matrix_claim_with_evidence(
    a: &[Expr],
    n: usize,
    value: MatrixClaim,
    min: Evidence,
) -> Result<MatrixClaim> {
    let (op, scope) = match &value {
        MatrixClaim::Jordan { .. } => ("matrix.jordan_form", "exact rational Jordan similarity"),
        MatrixClaim::Lu { .. } => ("matrix.lu", "exact rational LU with row permutation"),
        MatrixClaim::Cholesky { .. } => (
            "matrix.cholesky",
            "exact real rational Cholesky reconstruction",
        ),
        MatrixClaim::Eigenvalues(_) => (
            "matrix.eigenvals",
            "characteristic roots with algebraic multiplicities over QQ",
        ),
    };
    gate(
        request(op, scope, min),
        || value,
        |out| checks::check_matrix_claim(a, n, out),
    )
}

/// `Checked` means certified point agreement only. See the explicit scope.
pub fn check_branch_equivalence_with_evidence(a: &Expr, b: &Expr, min: Evidence) -> Result<Expr> {
    let verdict = checks::check_branch_equivalence(a, b);
    let sampled = matches!(&verdict, checks::Verdict::CertifiedAtPoints { .. });
    let scope = if sampled {
        "certified agreement at listed real points, not a global identity"
    } else {
        "scalar equivalence"
    };
    let req = request("simplify.check_equivalence", scope, min);
    let mut checked = report(verdict);
    if sampled {
        checked.0 = Evidence::Checked;
        checked.1 = "tight overlap of independently evaluated Arb enclosures".into();
    }
    if !matches!(checked.0, Evidence::Proved | Evidence::Checked) {
        return Err(req.error(checked));
    }
    req.finish(b.clone(), vec![], checked)
}

pub fn check_cofactors_with_evidence(
    f: &Expr,
    g: &Expr,
    x: &Expr,
    claim: [Expr; 3],
    min: Evidence,
) -> Result<[Expr; 3]> {
    gate(
        request(
            "polys.cofactors",
            "monic QQ gcd and both exact coprime cofactors",
            min,
        ),
        || claim,
        |out| checks::check_cofactors(f, g, x, out),
    )
}

/// Check the supplied primitive and the *oriented* endpoint difference. A
/// sampled derivative agreement alone cannot certify a definite integral.
pub fn check_integral_witness(
    f: &Expr,
    x: &Expr,
    lo: &Expr,
    hi: &Expr,
    pair: Vec<Expr>,
    min: Evidence,
) -> Result<Vec<Expr>> {
    let r = request(
        "calculus.integrate_certified",
        "primitive on the whole interval and oriented endpoint difference",
        min,
    );
    let [value, primitive] = pair.as_slice() else {
        return Err(r.no_result(Evidence::Failed, "expected value and primitive"));
    };
    let rational =
        |e: &Expr| matches!(e.node(), bela_core::Node::Number(n) if n.to_big_rational().is_some());
    if !matches!(x.node(), bela_core::Node::Symbol(_))
        || ![x, lo, hi, value, primitive]
            .iter()
            .all(|e| f.same_context(e))
        || !rational(lo)
        || !rational(hi)
    {
        return Err(r.no_result(
            Evidence::Unsupported,
            "expected same-context finite rational endpoints",
        ));
    }
    let positive = |e: &Expr| matches!(e.node(), bela_core::Node::Number(n) if n.is_positive());
    let (verified, method) = if let Some(v) =
        bela_primitive_check::polynomial::primitive_verdict(f, x, primitive)
    {
        (v, "dialect derivative-equivalence: polynomial normal form")
    } else if positive(lo)
        && positive(hi)
        && let Some(v) = bela_primitive_check::positive::verdict(f, x, primitive)
    {
        (
            v,
            "dialect derivative-equivalence: positive chart on the closed interval",
        )
    } else if checks::admits_entire_integral(f, x) && checks::admits_entire_integral(primitive, x) {
        match checks::check_integrate(f, x, primitive) {
            checks::Verdict::ProvenByExactCheck { .. } => (
                true,
                "shared exact derivative-equivalence for entire functions",
            ),
            checks::Verdict::Refuted { .. } => (false, "derivative mismatch"),
            _ => {
                return Err(r.no_result(
                    Evidence::Inconclusive,
                    "derivative equivalence was not proved",
                ));
            }
        }
    } else {
        return Err(r.no_result(
            Evidence::Inconclusive,
            "no certified domain on the whole closed interval",
        ));
    };
    if !verified {
        return Err(r.no_result(Evidence::Failed, "derivative mismatch"));
    }
    let expected = primitive_endpoints(x, lo, hi, primitive, min)?;
    if checks::check_exact_simplify(&expected, value) {
        r.finish(pair, vec![], (Evidence::Proved, method.into(), None))
    } else {
        let assessment = super::verified::check_equivalence_with_evidence(&expected, value, min)?;
        // Endpoint samples are not a witness. Only exact endpoint equality can
        // conclude an exact definite integral, even after the derivative proof.
        // `finish` refuses this unless the caller accepts inconclusive results.
        if assessment.evidence != Evidence::Proved {
            return r.finish(
                pair,
                vec![],
                (
                    Evidence::Inconclusive,
                    "exact endpoint equality unavailable".into(),
                    None,
                ),
            );
        }
        r.finish(pair, vec![], (Evidence::Proved, method.into(), None))
    }
}

fn primitive_endpoints(
    x: &Expr,
    lo: &Expr,
    hi: &Expr,
    primitive: &Expr,
    min: Evidence,
) -> std::result::Result<Expr, crate::VerificationError> {
    let ctx = x.context();
    let at = |p| {
        ctx.subs(primitive, x, p).map_err(|_| {
            request("calculus.integrate_certified", "endpoint substitution", min)
                .no_result(Evidence::Unsupported, "endpoint substitution unavailable")
        })
    };
    Ok(&at(hi)? - &at(lo)?)
}

pub fn integral_witness(
    f: &Expr,
    x: &Expr,
    lo: &Expr,
    hi: &Expr,
    min: Evidence,
) -> Result<Vec<Expr>> {
    let r = request(
        "calculus.integrate_certified",
        "primitive on the whole interval and oriented endpoint difference",
        min,
    );
    let primitive = r.expression("sympy.integrals.integrals.integrate", &[f, x])?;
    let value = primitive_endpoints(x, lo, hi, &primitive, min)?;
    check_integral_witness(f, x, lo, hi, vec![value, primitive], min)
}
