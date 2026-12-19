use super::*;
use crate::expr::Context;
#[allow(unused_imports)]
use crate::prelude::*;

fn katsura(c: &Context, n: usize) -> (Vec<Poly>, Vec<Expr>) {
    let x: Vec<_> = (0..=n).map(|i| c.symbol(&format!("u{i}"))).collect();
    let n = n as isize;
    let mut eqs = vec![
        c.op_sub(
            &c.add((-n..=n).map(|i| x[i.unsigned_abs()].clone()))
                .unwrap(),
            &c.one(),
        ),
    ];
    for m in 0..n {
        let terms = (-n..=n)
            .filter(|&i| (m - i).abs() <= n)
            .map(|i| c.op_mul(&x[i.unsigned_abs()], &x[(m - i).unsigned_abs()]));
        eqs.push(c.op_sub(&c.add(terms).unwrap(), &x[m as usize]));
    }
    (
        c.parallel_poly_from_expr(&eqs, &x)
            .unwrap()
            .unwrap_or_else(|_| panic!("polynomial construction")),
        x,
    )
}

fn check(c: &Context, polys: &[Poly]) {
    let expected = c.groebner_of_polys(polys, MonomOrder::Lex).unwrap();
    let actual = c.solver_lex_basis(polys).unwrap();
    assert_eq!(actual.len(), expected.len());
    for (a, b) in actual.iter().zip(&expected) {
        assert_eq!(a.gens, b.gens);
        assert_eq!(a.dom, b.dom);
        assert_eq!(a.rep, b.rep);
    }
}

#[test]
fn solver_fglm_same_reduced_basis() {
    let c = Context::new();
    let (polys, _) = katsura(&c, 2);
    check(&c, &polys);
    let rational: Vec<_> = polys
        .iter()
        .map(|p| c.poly_set_domain(p, &bela_polys::domain::Dom::QQ).unwrap())
        .collect();
    check(&c, &rational);
}

#[test]
fn solver_fglm_keeps_positive_dimension_and_unit_ideal() {
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let z = c.symbol("z");
    for eqs in [
        vec![
            c.op_sub(&c.op_mul(&x, &y), &c.one()),
            c.op_sub(&c.op_mul(&x, &z), &c.one()),
        ],
        vec![x.clone(), c.op_sub(&x, &c.one())],
        vec![c.zero()],
    ] {
        let polys = c
            .parallel_poly_from_expr(&eqs, &[x.clone(), y.clone(), z.clone()])
            .unwrap()
            .unwrap_or_else(|_| panic!("polynomial construction"));
        check(&c, &polys);
    }
    assert!(c.solver_lex_basis(&[]).unwrap().is_empty());
}

#[test]
fn lower_solver_preserves_mixed_domains_and_requested_coordinates() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let gens = vec![x.clone(), y.clone()];
    let half_x = c.div(&x, &c.integer(2)).unwrap();
    let f = c.add(vec![half_x, y.clone(), c.integer(-1)]).unwrap();
    let g = c.add(vec![c.op_sub(&x, &y), c.integer(2)]).unwrap();
    let f = c.poly_new(&f, &gens, None).unwrap();
    let g = c.poly_new(&g, &gens, None).unwrap();
    assert_ne!(f.dom, g.dom);
    let expected = vec![vec![
        c.div(&c.integer(-2), &c.integer(3)).unwrap(),
        c.div(&c.integer(4), &c.integer(3)).unwrap(),
    ]];
    assert_eq!(
        c.solve_generic(&[f, g], &gens, false).unwrap(),
        Some(expected)
    );

    let f = c.add(vec![x.clone(), y.clone(), c.integer(-3)]).unwrap();
    let g = c.add(vec![c.op_sub(&x, &y), c.integer(5)]).unwrap();
    let f = c.poly_new(&f, &gens, None).unwrap();
    let g = c.poly_new(&g, &gens, None).unwrap();
    assert_eq!(
        c.solve_biquadratic_in(&f, &g, &gens).unwrap(),
        Some(Some(vec![vec![c.integer(-1), c.integer(4)]]))
    );
    // Source intentionally uses opt.gens for p's root coordinate, even if
    // its order disagrees with the Groebner input's elimination order.
    assert_eq!(
        c.solve_biquadratic_in(&f, &g, &[y.clone(), x.clone()])
            .unwrap(),
        Some(Some(vec![]))
    );
    assert!(matches!(
        c.solve_biquadratic_in(&f, &g, &[x]),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn biquadratic_unifies_disjoint_input_generators() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let f = c.op_sub(&c.op_mul(&x, &x), &c.one());
    let g = c.op_sub(&c.op_mul(&y, &y), &c.one());
    let f = c.poly_new(&f, std::slice::from_ref(&x), None).unwrap();
    let g = c.poly_new(&g, std::slice::from_ref(&y), None).unwrap();
    assert_eq!(
        c.solve_biquadratic(&f, &g).unwrap().unwrap().unwrap().len(),
        4
    );
    let solutions = c
        .solve_biquadratic_in(&f, &g, &[x, y])
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(solutions.len(), 4);
    for solution in solutions {
        for value in solution {
            assert!(value.is_one() || value == c.integer(-1));
        }
    }
}

#[test]
fn lex_pure_power_path_keeps_the_ordered_fglm_basis() {
    use bela_polys::{domain::Dom, groebnertools::Method, orderings::MonomialOrder};

    let c = Context::new();
    let gens: Vec<_> = (0..5).map(|i| c.symbol(&format!("v{i}"))).collect();
    let eqs: Vec<_> = gens
        .windows(2)
        .map(|pair| {
            c.op_sub(
                &c.op_add(&c.op_mul(&pair[0], &pair[0]), &pair[1]),
                &c.integer(2),
            )
        })
        .chain(std::iter::once(c.op_sub(&gens[4], &c.one())))
        .collect();
    let polys = c
        .parallel_poly_from_expr(&eqs, &gens)
        .unwrap()
        .unwrap_or_else(|_| panic!("polynomial construction"));
    assert!(has_disjoint_lex_powers(&polys));
    assert!(!has_disjoint_lex_powers(&polys[..4]));
    let mut repeated = polys.clone();
    repeated[1] = repeated[0].clone();
    assert!(!has_disjoint_lex_powers(&repeated));
    for domain in [Dom::ZZ, Dom::QQ] {
        let p: Vec<_> = polys
            .iter()
            .map(|f| c.poly_set_domain(f, &domain).unwrap())
            .collect();
        let previous = c
            .groebner_basis_of(&p, gens.clone(), MonomialOrder::Grevlex, Method::Buchberger)
            .unwrap()
            .fglm(&c, MonomialOrder::Lex)
            .unwrap()
            .unwrap()
            .basis;
        assert_eq!(c.solver_lex_basis(&p).unwrap(), previous);
    }
}
