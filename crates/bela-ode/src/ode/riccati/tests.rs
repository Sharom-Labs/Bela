use super::*;
use proptest::prelude::*;

fn context() -> Context {
    crate::test_support::install_subsystems();
    Context::new()
}

/// `sum coeffs[i] * x**i` with rational coefficients `(p, q)`.
fn polynomial(c: &Context, x: &Expr, coeffs: &[(i64, i64)]) -> Expr {
    add(
        c,
        coeffs
            .iter()
            .enumerate()
            .map(|(i, &(p, q))| m2(c, &rat(c, p, q), &powi(c, x, i as i64)))
            .collect(),
    )
}

fn coefficients(nonzero: bool) -> impl Strategy<Value = Vec<(i64, i64)>> {
    prop::collection::vec((-6i64..=6, 1i64..=3), 1..4).prop_filter(
        "a nonzero polynomial",
        move |v| !nonzero || v.iter().any(|&(p, _)| p != 0),
    )
}

fn unknowns(c: &Context, m: usize) -> Vec<Expr> {
    (0..m)
        .map(|i| c.dummy(Some(&format!("C{i}")), &[], None).unwrap())
        .collect()
}

fn monic(c: &Context, x: &Expr, psyms: &[Expr]) -> Expr {
    let m = psyms.len();
    let mut terms = vec![powi(c, x, m as i64)];
    for (i, s) in psyms.iter().enumerate() {
        terms.push(m2(c, s, &powi(c, x, (m - 1 - i) as i64)));
    }
    add(c, terms)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Collecting the coefficient equations from the operator's rational
    /// coefficients gives the same equations, in the same order, as
    /// expanding the auxiliary equation with the unknowns in it, so the
    /// linear solve (and the Riccati solution) is unchanged.
    #[test]
    fn rational_coefficient_equations_match_the_expanded_equation(
        numa in coefficients(false),
        dena in coefficients(true),
        numy in coefficients(false),
        deny in coefficients(true),
        m in 1usize..7,
    ) {
        let c = context();
        let x = c.symbol("x");
        let [numa, dena, numy, deny] =
            [&numa, &dena, &numy, &deny].map(|v| polynomial(&c, &x, v));
        let operator = AuxOperator::new(&c, &numa, &dena, &numy, &deny, &x).unwrap();
        let psyms = unknowns(&c, m);
        let psol = monic(&c, &x, &psyms);
        let fast = operator
            .rational_coefficient_equations(&c, &x, &psyms)
            .unwrap()
            .expect("rational coefficients");
        let expanded = operator
            .symbolic_coefficient_equations(&c, &x, &psol, m)
            .unwrap();
        prop_assert_eq!(&fast, &expanded);
        prop_assert_eq!(
            c.linsolve_eqs(&fast, &psyms).unwrap(),
            c.linsolve_eqs(&expanded, &psyms).unwrap()
        );
    }
}

/// The solved coefficients satisfy the auxiliary equation: with `numy = 0`
/// and `deny = 1` it is `dena*p'' - numa*p = 0`, and `x**2*p'' - 2*p = 0`
/// has the monic quadratic solution `x**2` only.
#[test]
fn solved_coefficients_satisfy_the_auxiliary_equation() {
    let c = context();
    let x = c.symbol("x");
    let (psol, coeffs, exists, is_general) = solve_aux_eq(
        &c,
        &int(&c, 2),
        &powi(&c, &x, 2),
        &c.zero(),
        &c.one(),
        &x,
        2,
    )
    .unwrap();
    assert!(exists && !is_general);
    let p = xreplace(&psol, &coeffs.unwrap()).unwrap();
    assert_eq!(p, powi(&c, &x, 2));
}

/// Symbolic or irrational operator coefficients take the expanding path.
#[test]
fn non_rational_coefficients_use_the_expanding_path() {
    let c = context();
    let (x, a) = (c.symbol("x"), c.symbol("a"));
    let psyms = unknowns(&c, 2);
    for numa in [a.clone(), sqrt(&c, &int(&c, 2))] {
        let operator =
            AuxOperator::new(&c, &numa, &c.one(), &int(&c, 1), &x, &x).unwrap();
        assert_eq!(
            operator
                .rational_coefficient_equations(&c, &x, &psyms)
                .unwrap(),
            None
        );
    }
}
