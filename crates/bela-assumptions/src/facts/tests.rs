use super::*;
use crate::expr::Context;

#[test]
fn cached_formulas_keep_atomic_theory_equivalences() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    for which in [Facts::All, Facts::Number, Facts::Matrix] {
        assert_eq!(
            c.public_known_facts(which, &x).unwrap(),
            c.known_facts(which, &x).unwrap()
        );
    }
}

#[test]
fn public_formula_keeps_sat_definitions_separate() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let public = c.public_number_facts(&x).unwrap();
    let theory = c.number_facts(&x).unwrap();
    assert_ne!(public, theory);
    let mut parts = vec![public];
    for p in super::super::cnf::COMPOSITES {
        parts.push(
            c.equivalent(vec![
                c.q(p, std::slice::from_ref(&x)),
                c.pred_or(
                    super::super::cnf::composite(p).unwrap(),
                    Some(std::slice::from_ref(&x)),
                ),
            ])
            .unwrap(),
        );
    }
    assert_eq!(theory, c.and_or(true, parts).unwrap());
}

#[test]
fn chain_of_implications() {
    crate::test_support::install_subsystems();
    // 1 -> 2, 2 -> 3, and 1 excludes 4
    let clauses = vec![vec![-1, 2], vec![-2, 3], vec![-1, -4]];
    let r = single_fact_lookup(&clauses, 4, &[1, 2, 3, 4]);
    assert_eq!(r[0], (vec![0, 1, 2], vec![3]));
    assert_eq!(r[1], (vec![1, 2], vec![]));
    assert_eq!(r[2], (vec![2], vec![]));
    assert_eq!(r[3], (vec![3], vec![0]));
}

#[test]
fn generated_tables_match_independent_sat_derivation() {
    crate::test_support::install_subsystems();
    let derived = compute().expect("derive the known facts");
    let generated = tables();
    // Clause order does not carry meaning; the CNF expression ordering
    // and enum ordering need not agree. Check every literal in every
    // clause, not just counts or a few familiar implications.
    let canonical = |clauses: &[PredClause]| clauses.iter().cloned().collect::<BTreeSet<_>>();
    assert_eq!(canonical(&derived.all), canonical(&generated.all));
    assert_eq!(canonical(&derived.number), canonical(&generated.number));
    assert_eq!(canonical(&derived.matrix), canonical(&generated.matrix));
    assert_eq!(derived.lookup, generated.lookup);
}

#[test]
fn known_facts() {
    crate::test_support::install_subsystems();
    // as many clauses as SymPy's ask_generated
    assert_eq!(known_clauses(Facts::All).len(), 105);
    let (imp, rej) = lookup(Pred::Zero).unwrap();
    assert!(imp.contains(&Pred::Even) && imp.contains(&Pred::Real));
    assert!(rej.contains(&Pred::Positive));
}

use crate::predicate::as_applied_builtin;

fn compute() -> Result<Tables> {
    use crate::expr::Context;
    let ctx = Context::new();
    let x = ctx.symbol("x");
    let clauses = |which| -> Result<Vec<PredClause>> {
        let cnf = ctx.assume_cnf(&ctx.known_facts(which, &x)?)?;
        Ok(cnf
            .clauses
            .iter()
            .map(|c| {
                c.iter()
                    .map(|(e, n)| (as_applied_builtin(e).expect("a unary predicate").0, *n))
                    .collect()
            })
            .collect())
    };
    let keys: Vec<Expr> = unary_preds()
        .map(|p| ctx.q(p, std::slice::from_ref(&x)))
        .collect();
    let lookup = ctx
        .single_fact_lookup_exprs(&keys, &ctx.known_facts(Facts::All, &x)?)?
        .into_iter()
        .zip(unary_preds())
        .map(|((imp, rej), p)| {
            let preds = |v: Vec<usize>| -> Vec<Pred> {
                v.into_iter()
                    .map(|i| as_applied_builtin(&keys[i]).expect("key").0)
                    .collect()
            };
            (p, preds(imp), preds(rej))
        })
        .collect();
    Ok(Tables {
        all: clauses(Facts::All)?,
        number: clauses(Facts::Number)?,
        matrix: clauses(Facts::Matrix)?,
        lookup,
    })
}
