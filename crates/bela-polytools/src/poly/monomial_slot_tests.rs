use super::*;
use crate::Func;

// Linear grouping is deliberately independent of either hash table.
#[allow(clippy::type_complexity)]
fn linear(c: &Context, exprs: &[Expr], gens: &[Expr]) -> Result<Vec<Vec<(Vec<Integer>, Expr)>>> {
    let mut polys = vec![];
    for expr in exprs {
        let mut poly: Vec<(Vec<Integer>, Expr)> = vec![];
        for term in c.make_add_args(expr) {
            let (mut coeff, mut monom) = (vec![], vec![Integer::ZERO; gens.len()]);
            for factor in c.make_mul_args(&term) {
                if matches!(factor.node(), Node::Number(_)) {
                    coeff.push(factor);
                    continue;
                }
                let (base, exp) = c.poly_power(&factor);
                match gens.iter().position(|g| *g == base) {
                    Some(i) => monom[i] = exp,
                    None if !gens.iter().any(|g| c.has_free_expr(&factor, g)) => coeff.push(factor),
                    None => {
                        return Err(Error::Polynomial(format!(
                            "{} contains an element of the set of generators.",
                            to_str(&factor)
                        )));
                    }
                }
            }
            let value = c.mul_(coeff);
            match poly.iter().position(|(key, _)| *key == monom) {
                Some(i) => poly[i].1 = c.add_(vec![poly[i].1.clone(), value]),
                None => poly.push((monom, value)),
            }
        }
        polys.push(poly);
    }
    Ok(polys)
}

#[test]
fn borrowed_entries_preserve_order_duplicates_and_wide_exponents() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let gens: Vec<_> = (0..16).map(|i| c.symbol(&format!("x{i}"))).collect();
    let y = c.symbol("coefficient");
    let huge = c.integer(Integer::from_big(num_bigint::BigInt::from(1) << 80));
    let mut terms = vec![];
    for i in 0..32 {
        let exponent = match i % 3 {
            0 => huge.clone(),
            1 => c.int(3),
            _ => c.int(2),
        };
        let power = c.pow_(&gens[i % gens.len()], &exponent);
        terms.push(c.raw_mul(vec![c.int(i as i64 - 16), power, y.clone()]));
    }
    terms.extend(terms.clone());
    terms.push(c.one());
    terms.push(c.int(-1));
    let expressions = vec![
        c.raw_add(terms.clone()),
        c.raw_add(terms.into_iter().rev().collect()),
        c.zero(),
    ];
    for g in [gens.clone(), vec![gens[0].clone(), gens[0].clone()], vec![]] {
        assert_eq!(
            c.parallel_dict_if_gens(&expressions, &g).unwrap(),
            linear(&c, &expressions, &g).unwrap()
        );
    }
}

#[test]
fn borrowed_entries_preserve_nonpolynomial_errors() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    for expression in [c.func_(Func::Sin, vec![x.clone()]), c.pow_(&x, &c.int(-3))] {
        let got =
            c.parallel_dict_if_gens(std::slice::from_ref(&expression), std::slice::from_ref(&x));
        let expected = linear(&c, &[expression], std::slice::from_ref(&x));
        assert_eq!(
            got.unwrap_err().to_string(),
            expected.unwrap_err().to_string()
        );
    }
}

/// The terms left when the work is used up aren't converted for nothing.
#[test]
fn conversion_fails_once_the_work_is_used_up() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let sum = [c.raw_add((0..100).map(|k| c.pow_(&x, &c.int(k))).collect())];
    let within = |limit| {
        let gens = std::slice::from_ref(&x);
        let mut found = None;
        let done = bela_par::work::limited(limit, || {
            found = Some(c.parallel_dict_if_gens(&sum, gens));
        });
        (found.expect("no panic"), done.is_some())
    };
    let (found, done) = within(50);
    assert!(found.is_err() && !done);
    let (found, done) = within(100_000);
    assert_eq!(found.unwrap()[0].len(), 100);
    assert!(done);
}
