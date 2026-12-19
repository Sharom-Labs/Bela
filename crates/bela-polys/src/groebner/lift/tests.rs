use super::*;
use num_rational::BigRational;

const ORDER: MonomOrder = MonomOrder::Grevlex;
fn p(terms: &[([u32; 2], i64)]) -> GPoly {
    GPoly::new(
        terms
            .iter()
            .map(|(m, c)| (m.to_vec(), Dom::QQ.from_int(*c)))
            .collect(),
        &Dom::QQ,
        ORDER,
    )
}
fn solve(h: &[GPoly], g: &GPoly, dom: &Dom) -> Outcome {
    lift(h, g, dom, ORDER, &mut Work::new(MAX_WORK)).unwrap()
}

#[test]
fn textbook_needs_buchberger_pairs_and_keeps_input_order() {
    let h1 = p(&[([1, 0], 1), ([0, 1], 1), ([0, 0], -2)]);
    let h2 = p(&[([1, 1], 1), ([0, 0], -1)]);
    let h = [p(&[]), h1.clone(), h2, h1];
    let goal = p(&[([2, 0], 1), ([0, 2], 1), ([0, 0], -2)]);
    let Outcome::Member(row) = solve(&h, &goal, &Dom::ZZ) else {
        panic!("integral textbook lift")
    };
    assert_eq!(row.len(), 4);
    assert!(row[0].is_zero() && row[3].is_zero());
    assert_eq!(
        solve(&h, &p(&[([1, 0], 1), ([0, 0], -1)]), &Dom::QQ),
        Outcome::NotMember
    );
}

#[test]
fn random_known_members_lift_across_all_orders() {
    let mut seed = 47u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for order in [MonomOrder::Lex, MonomOrder::Grlex, MonomOrder::Grevlex] {
        for _ in 0..30 {
            let mut sample = || {
                GPoly::new(
                    (0..3)
                        .map(|_| {
                            let m = vec![(next() % 3) as u32, (next() % 3) as u32];
                            (
                                m,
                                Coef::Rat(BigRational::new(
                                    ((next() % 9) as i64 - 4).into(),
                                    ((next() % 5) + 1).into(),
                                )),
                            )
                        })
                        .collect(),
                    &Dom::QQ,
                    order,
                )
            };
            let h = [sample(), sample(), sample()];
            let mut work = Work::new(MAX_WORK);
            let mut g = p(&[]);
            for generator in &h {
                g = add(
                    g,
                    multiply(generator, &sample(), order, &mut work).unwrap(),
                    order,
                    &mut work,
                )
                .unwrap();
            }
            assert!(matches!(
                lift(&h, &g, &Dom::QQ, order, &mut work).unwrap(),
                Outcome::Member(_)
            ));
        }
    }
}

#[test]
fn coefficient_size_budget_and_integral_retraction() {
    let z = num_bigint::BigInt::from(1) << 900usize;
    let h = GPoly {
        terms: vec![(vec![1, 0], Coef::Int(z))],
    };
    let x = p(&[([1, 0], 1)]);
    assert!(matches!(
        solve(std::slice::from_ref(&h), &x, &Dom::QQ),
        Outcome::Member(_)
    ));
    assert_eq!(
        solve(std::slice::from_ref(&h), &x, &Dom::ZZ),
        Outcome::Unknown("fractional_cofactors")
    );
    assert!(matches!(
        solve(std::slice::from_ref(&h), &h, &Dom::ZZ),
        Outcome::Member(_)
    ));
    assert_eq!(
        lift(&[h], &x, &Dom::QQ, ORDER, &mut Work::new(2)).unwrap(),
        Outcome::Unknown("budget")
    );
    assert_eq!(solve(&[], &x, &Dom::QQ), Outcome::NotMember);
    assert_eq!(solve(&[], &p(&[]), &Dom::QQ), Outcome::Member(vec![]));
}
