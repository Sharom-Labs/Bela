//! Kernel unit tests of `bela_polytools` that reach subsystems through
//! kernel hooks (simplify, the solvers, summation): they run here, with
//! every subsystem installed, since a kernel unit test cannot depend on
//! the subsystem crates.
#![allow(unused_imports)]
use bela_polytools::prelude::RootsFormulasContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
use bela_resultants::prelude::SubresultantsQqZzAmvContext as _;

fn install() {
    bela_engine::install_all();
}

/// From `crates/bela-core/src/polys/roots/nonfinite_tests.rs`.
mod polys_roots_nonfinite_tests {
    use super::install;
    use bela_core::*;
    #[allow(unused_imports)]
    use bela_matrix::prelude::*;
    use bela_polys::densebasic::Dmp;
    use bela_polytools::poly::Poly;
    #[allow(unused_imports)]
    use bela_polytools::prelude::*;
    use bela_polytools::roots::*;

    fn coefficient_poly(c: &Context, coefficients: &[Expr]) -> Poly {
        let (dom, cs) = c.construct_domain(coefficients).unwrap();
        Poly {
            rep: Dmp::L(cs),
            gens: vec![c.symbol("x")],
            dom,
        }
    }

    #[test]
    fn opaque_ex_coefficients_do_not_gain_a_formal_nonfinite_field() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let m = bela_core::matrix_data::Matrix::new(
            3,
            3,
            vec![
                x.clone(),
                c.zero(),
                c.one(),
                c.int(-1),
                c.zero(),
                c.pow_(&c.zero(), &x),
                c.zero(),
                c.oo(),
                c.one(),
            ],
        );
        let f = c.matrix_charpoly_poly(&m, &c.symbol("lambda")).unwrap();
        assert!(f.dom.is_ex());
        assert!(
            c.roots_formal_nonfinite(&f, RootsOpts::default(), false)
                .unwrap()
                .is_none()
        );
        assert!(matches!(
            c.roots_raw(&f, RootsOpts::default()),
            Err(Error::Type(message)) if message == "Invalid NaN comparison"
        ));
    }

    #[test]
    fn radical_formulas_read_specialized_expression_coefficients() {
        install();
        let c = Context::new();
        let x = c.symbol("parameter");
        let f = coefficient_poly(
            &c,
            &[
                c.one(),
                c.int(-6),
                c.add_(vec![c.int(5), c.mul_(vec![c.oo(), x])]),
            ],
        );
        let expected = c.roots_quadratic(&f).unwrap();
        let actual = c.roots_merge(c.roots_raw(&f, RootsOpts::default()).unwrap());
        assert_eq!(actual.len(), 2);
        for root in expected {
            assert!(actual.contains(&(root, 1)));
        }
    }
}

/// From `crates/bela-core/src/polys/subresultants_qq_zz/amv.rs`.
mod polys_subresultants_qq_zz_amv {
    use super::install;
    use bela_core::Context;
    use bela_core::*;
    #[allow(unused_imports)]
    use bela_resultants::prelude::*;

    #[test]
    fn zero_remainders_end_pg_sequences() {
        install();
        let c = Context::new();
        let x = c.symbol("x");
        let x2 = c.pow_(&x, &c.int(2));
        let x3 = c.pow_(&x, &c.int(3));
        let p = c.sub_(&x3, &x);
        let q = c.sub_(&x2, &x);
        assert_eq!(c.modified_subresultants_pg(&p, &q, &x).unwrap(), vec![p, q]);
        let p = c.add_(vec![
            x3,
            c.mul_(vec![c.int(2), x2.clone()]),
            x.clone(),
            c.int(2),
        ]);
        let q = c.add_(vec![x2, c.mul_(vec![c.int(3), x.clone()]), c.int(2)]);
        let tail = c.add_(vec![c.mul_(vec![c.int(-2), x.clone()]), c.int(-4)]);
        assert_eq!(
            c.modified_subresultants_pg(&p, &q, &x).unwrap(),
            vec![p, q, tail]
        );
    }
}

#[test]
fn polynomial_radical_and_together_stages_cross_the_neutral_simplify_boundary() {
    use bela_core::Context;
    use bela_polytools::prelude::{PolyRationalContext, SqrtdenestContext};

    install();
    let c = Context::new();
    let sqrt2 = c.pow_(&c.int(2), &c.half());
    let sqrt3 = c.pow_(&c.int(3), &c.half());
    let sqrt6 = c.pow_(&c.int(6), &c.half());
    let nested = c.pow_(
        &c.add_(vec![c.int(5), c.mul_(vec![c.int(2), sqrt6])]),
        &c.half(),
    );
    assert_eq!(
        c.poly_sqrtdenest(&nested, 3).unwrap(),
        c.add_(vec![sqrt2.clone(), sqrt3])
    );
    let inverse = c.div_(&c.one(), &sqrt2);
    assert_eq!(
        bela_core::ext::simplify_residual::radsimp(&c, &inverse, true, 4).unwrap(),
        c.div_(&sqrt2, &c.int(2)),
    );
    let x = c.symbol("x");
    let terms = c.add_(vec![c.div_(&c.one(), &x), c.div_(&c.one(), &c.int(2))]);
    let expected = c.div_(
        &c.add_(vec![x.clone(), c.int(2)]),
        &c.mul_(vec![c.int(2), x]),
    );
    assert_eq!(c.together(&terms).unwrap(), expected);
}
