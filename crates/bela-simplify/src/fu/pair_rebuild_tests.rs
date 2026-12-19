use std::collections::HashMap;

use super::*;

// Identical immutable nodes print identically. Retain the full printed
// comparison for distinct nodes: mathematical Expr equality is too weak for
// held argument order.
fn assert_same_repr(before: &Expr, after: &Expr, input: &Expr) {
    if before.id() != after.id() {
        assert_eq!(
            crate::display::srepr(before),
            crate::display::srepr(after),
            "{input}"
        );
    }
}

// The original ordered pair search. The two-term implementation is unchanged;
// only the new pre-construction rejection in the multi-term loop is bypassed.
fn original(c: &Context, rv: &Expr, two: bool) -> Result<Expr> {
    if !is_add(rv) {
        return Ok(rv.clone());
    }
    let mut terms = sympy_args(rv);
    ordered(&mut terms);
    if terms.len() == 2 {
        return c.pair_do(rv, two);
    }
    let mut terms: Vec<Option<Expr>> = terms.into_iter().map(Some).collect();
    let mut hit = false;
    for i in 0..terms.len() {
        let Some(a) = terms[i].clone() else { continue };
        for j in i + 1..terms.len() {
            let Some(b) = terms[j].clone() else { continue };
            let was = c.fa(&a, &b);
            let new = original(c, &was, two)?;
            if new != was {
                terms[i] = Some(new);
                terms[j] = None;
                hit = true;
                break;
            }
        }
    }
    if hit {
        let new = c.add_(
            terms
                .into_iter()
                .flatten()
                .filter(|x| !x.is_zero())
                .collect(),
        );
        if is_add(&new) {
            original(c, &new, two)
        } else {
            Ok(new)
        }
    } else {
        Ok(rv.clone())
    }
}

#[test]
fn preconstruction_rejection_matches_original_search_including_held_forms() {
    crate::test_support::install_subsystems();
    crate::install();
    bela_polys_factor::install();
    bela_polytools::install();
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let sx = c.ff(Func::Sin, &x);
    let cx = c.ff(Func::Cos, &x);
    let sy = c.ff(Func::Sin, &y);
    let cy = c.ff(Func::Cos, &y);
    let atoms = [
        x.clone(),
        y.clone(),
        sx.clone(),
        cx.clone(),
        sy.clone(),
        cy.clone(),
        c.fi(2),
        c.fi(-3),
        c.pow_(&x, &c.fi(2)),
        c.pow_(&y, &c.fi(-1)),
        c.pow_(&sx, &c.fi(2)),
        c.pow_(&cy, &c.fi(-2)),
    ];
    let mut state = 71_u64;
    let mut next = |n: usize| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((state >> 32) as usize) % n
    };
    let mut eligible = 0;
    // Ordered pairs recur in this fixed corpus. Run the standalone rejection
    // check once per exact pair, with owning handles to prevent ID reuse. The
    // full sums below still exercise both implementations on every draw.
    let mut checked = HashMap::new();
    for _ in 0..1200 {
        let mut terms = vec![];
        for _ in 0..3 + next(5) {
            let factors = (0..1 + next(4))
                .map(|_| atoms[next(atoms.len())].clone())
                .collect();
            terms.push(c.mul_(factors));
        }
        for a in &terms {
            for b in &terms {
                let (_, _, rejected) = checked.entry((a.id(), b.id())).or_insert_with(|| {
                    let rejected =
                        plain_pair_term(a) && plain_pair_term(b) && c.trig_split_cannot_match(a, b);
                    if rejected {
                        let was = c.fa(a, b);
                        assert_same_repr(&was, &original(&c, &was, true).unwrap(), &was);
                    }
                    (a.clone(), b.clone(), rejected)
                });
                eligible += usize::from(*rejected);
            }
        }
        for input in [c.add_(terms.clone()), c.add_unevaluated(terms).unwrap()] {
            for two in [false, true] {
                let before = original(&c, &input, two);
                let after = c.pair_do(&input, two);
                match (before, after) {
                    (Ok(a), Ok(b)) => assert_same_repr(&a, &b, &input),
                    (Err(a), Err(b)) => assert_eq!(format!("{a:?}"), format!("{b:?}")),
                    pair => panic!("{input}: {pair:?}"),
                }
            }
        }
    }
    assert!(eligible > 1000);
    let held_power = c.intern(Node::Pow([sx.clone(), c.one()]));
    let held_nested = c.intern(Node::Mul(vec![c.fm(&sx, &cy), cx].into()));
    assert!(!plain_pair_term(&held_power));
    assert!(!plain_pair_term(&held_nested));
}
