use super::context::*;
use super::facts::*;
use super::proof::*;
use std::sync::Arc;
use bela_core::expr::Context;

use Property::*;
use Sign::{Negative as N, Positive as P};

const LIMITS: Limits = Limits {
    subjects: 8,
    facts: 64,
    depth: 32,
    steps: 64,
    clause_width: 8,
};

fn arena() -> (Arc<Universe>, Subject, Subject) {
    let context = Context::new();
    let x = context.symbol("x");
    let y = context.symbol("y");
    let universe = Arc::new(Universe::new([x.clone(), y.clone(), x.clone()]));
    let (x, y) = (universe.subject(&x).unwrap(), universe.subject(&y).unwrap());
    (universe, x, y)
}
fn revisions() -> Revisions {
    Revisions {
        theory: THEORY_VERSION,
        registry: 1,
        evaluation: 1,
        global: 1,
    }
}
fn lit(subject: Subject, property: Property, sign: Sign) -> Literal {
    Literal::new(subject, property, sign)
}
fn fact(literal: Literal) -> Fact {
    Fact {
        literal,
        origin: Origin::Symbol,
    }
}
fn row(properties: &[Property]) -> [bool; Property::ALL.len()] {
    let mut row = [false; Property::ALL.len()];
    for &property in properties {
        row[property as usize] = true;
    }
    row
}
fn positive() -> [bool; Property::ALL.len()] {
    row(&[
        Defined,
        FiniteComplex,
        FiniteReal,
        FiniteComplexNonzero,
        FiniteRealNonzero,
        NotEqualZero,
        PositiveFiniteReal,
    ])
}
fn negative() -> [bool; Property::ALL.len()] {
    row(&[
        Defined,
        FiniteComplex,
        FiniteReal,
        FiniteComplexNonzero,
        FiniteRealNonzero,
        NotEqualZero,
        NegativeFiniteReal,
    ])
}
fn complex() -> [bool; Property::ALL.len()] {
    row(&[Defined, FiniteComplex, FiniteComplexNonzero, NotEqualZero])
}
fn zero() -> [bool; Property::ALL.len()] {
    row(&[Defined, FiniteComplex, FiniteReal, Zero])
}
fn infinity() -> [bool; Property::ALL.len()] {
    row(&[Defined, Infinite, NotEqualZero])
}
fn nan() -> [bool; Property::ALL.len()] {
    row(&[Nan])
}
fn model(row: [bool; Property::ALL.len()]) -> Model {
    Model(vec![row, [false; Property::ALL.len()]])
}
fn snapshot(universe: Arc<Universe>, facts: &[Literal]) -> Snapshot {
    Snapshot::root(universe, revisions(), facts.iter().copied(), []).unwrap()
}
fn certificate(snapshot: &Snapshot, goal: Goal, steps: Vec<Step>) -> Certificate {
    Certificate {
        format_version: CERTIFICATE_VERSION,
        snapshot: snapshot.id(),
        revisions: snapshot.revisions(),
        goal,
        steps,
    }
}
fn direct(snapshot: &Snapshot, literal: Literal, base_model: Model) -> Certificate {
    certificate(
        snapshot,
        Goal::Entails {
            query: literal,
            base_model,
        },
        vec![
            Step::Fact(fact(literal)),
            Step::OppositeQuery,
            Step::Resolve {
                left: 0,
                right: 1,
                pivot: literal.atom,
            },
        ],
    )
}
fn implication(
    snapshot: &Snapshot,
    premises: &[Literal],
    rule: Rule,
    query: Literal,
    base_model: Model,
) -> Certificate {
    let mut steps: Vec<_> = premises
        .iter()
        .map(|&literal| Step::Fact(fact(literal)))
        .collect();
    steps.push(Step::Theory {
        rule,
        subject: query.atom.subject,
    });
    let mut derived = steps.len() - 1;
    for (index, premise) in premises.iter().enumerate() {
        steps.push(Step::Resolve {
            left: index,
            right: derived,
            pivot: premise.atom,
        });
        derived = steps.len() - 1;
    }
    let opposite = steps.len();
    steps.push(Step::OppositeQuery);
    steps.push(Step::Resolve {
        left: derived,
        right: opposite,
        pivot: query.atom,
    });
    certificate(snapshot, Goal::Entails { query, base_model }, steps)
}

#[test]
fn subjects_are_interned_owned_and_arena_scoped() {
    let (universe, x, _) = arena();
    assert_eq!(universe.len(), 2);
    let (other, other_x, _) = arena();
    assert!(!universe.owns(other_x));
    assert!(!other.owns(x));
    assert!(matches!(
        Snapshot::root(universe, revisions(), [lit(other_x, Defined, P)], []),
        Err(ContextError::ForeignSubject)
    ));
}

#[test]
fn contexts_capture_globals_and_revisions_without_polluting_parents() {
    let (universe, x, _) = arena();
    let mut globals = vec![lit(x, Defined, P)];
    let root = Snapshot::root(universe.clone(), revisions(), [], globals.clone()).unwrap();
    let child = root.push([lit(x, FiniteReal, P)]).unwrap();
    globals.push(lit(x, Defined, N));
    let changed = Snapshot::root(
        universe.clone(),
        Revisions {
            global: 2,
            registry: 3,
            evaluation: 4,
            ..revisions()
        },
        [],
        globals,
    )
    .unwrap();
    assert_eq!(root.facts(10, 10).unwrap().len(), 1);
    assert_eq!(child.facts(10, 10).unwrap().len(), 2);
    assert_eq!(changed.facts(10, 10).unwrap().len(), 2);
    assert_eq!(child.revisions(), root.revisions());
    assert_ne!(root.id(), child.id());
    assert_ne!(root.revisions(), changed.revisions());
    let weak = Arc::downgrade(&universe);
    drop(universe);
    drop(child);
    drop(root);
    drop(changed);
    assert!(weak.upgrade().is_none());
}

#[test]
fn captured_fact_origin_cannot_be_forged() {
    let (universe, x, _) = arena();
    let query = lit(x, FiniteReal, P);
    let context = snapshot(universe, &[query]);
    let mut proof = direct(&context, query, model(positive()));
    assert_eq!(check(&context, &proof, LIMITS), Ok(Checked::Entails(query)));
    proof.steps[0] = Step::Fact(Fact {
        literal: query,
        origin: Origin::Global,
    });
    assert_eq!(
        check(&context, &proof, LIMITS),
        Err(CheckError::UncapturedFact)
    );
}

#[test]
fn every_small_boolean_model_and_both_literal_polarities_replay() {
    let (universe, x, _) = arena();
    let mut valid = 0;
    for bits in 0..(1usize << Property::ALL.len()) {
        let row = std::array::from_fn(|i| bits & (1 << i) != 0);
        if !Rule::ALL.iter().all(|rule| {
            rule.clause(x)
                .iter()
                .any(|l| row[l.atom.property as usize] == (l.sign == P))
        }) {
            continue;
        }
        valid += 1;
        for property in Property::ALL {
            let query = lit(x, property, if row[property as usize] { P } else { N });
            let context = snapshot(universe.clone(), &[query]);
            let proof = direct(&context, query, model(row));
            assert_eq!(check(&context, &proof, LIMITS), Ok(Checked::Entails(query)));
        }
    }
    assert!(valid > 10);
}

#[test]
fn rules_hold_for_zero_nan_infinities_real_and_nonreal_examples() {
    let (_, x, _) = arena();
    // Independent domain truth tables: +oo, -oo, zoo, NaN, finite +/-real,
    // zero, a finite nonreal complex, and wholly unclassified/undefined input.
    for values in [
        zero(),
        nan(),
        infinity(),
        infinity(),
        infinity(),
        positive(),
        negative(),
        complex(),
        [false; Property::ALL.len()],
    ] {
        for rule in Rule::ALL {
            assert!(
                rule.clause(x)
                    .iter()
                    .any(|l| values[l.atom.property as usize] == (l.sign == P)),
                "{rule:?}"
            );
        }
    }
    assert!(complex()[FiniteComplexNonzero as usize]);
    assert!(!complex()[FiniteRealNonzero as usize]);
    assert!(infinity()[NotEqualZero as usize]);
    assert!(!infinity()[FiniteComplexNonzero as usize]);
    assert!(!nan()[Defined as usize]);
}

#[test]
fn all_catalogue_rules_have_valid_positive_or_negative_resolution_proofs() {
    let (universe, x, _) = arena();
    let cases = [
        (
            Rule::FiniteDefined,
            vec![FiniteComplex],
            Defined,
            P,
            positive(),
        ),
        (
            Rule::RealFinite,
            vec![FiniteReal],
            FiniteComplex,
            P,
            positive(),
        ),
        (
            Rule::ComplexNonzeroFinite,
            vec![FiniteComplexNonzero],
            FiniteComplex,
            P,
            complex(),
        ),
        (
            Rule::ComplexNonzeroUnequal,
            vec![FiniteComplexNonzero],
            NotEqualZero,
            P,
            complex(),
        ),
        (
            Rule::RealNonzeroReal,
            vec![FiniteRealNonzero],
            FiniteReal,
            P,
            positive(),
        ),
        (
            Rule::RealNonzeroComplex,
            vec![FiniteRealNonzero],
            FiniteComplexNonzero,
            P,
            positive(),
        ),
        (
            Rule::FiniteUnequalComplexNonzero,
            vec![FiniteComplex, NotEqualZero],
            FiniteComplexNonzero,
            P,
            complex(),
        ),
        (
            Rule::RealUnequalRealNonzero,
            vec![FiniteReal, NotEqualZero],
            FiniteRealNonzero,
            P,
            negative(),
        ),
        (Rule::ZeroReal, vec![Zero], FiniteReal, P, zero()),
        (Rule::ZeroNotUnequal, vec![Zero], NotEqualZero, N, zero()),
        (
            Rule::PositiveNonzero,
            vec![PositiveFiniteReal],
            FiniteRealNonzero,
            P,
            positive(),
        ),
        (
            Rule::NegativeNonzero,
            vec![NegativeFiniteReal],
            FiniteRealNonzero,
            P,
            negative(),
        ),
        (
            Rule::PositiveNotNegative,
            vec![PositiveFiniteReal],
            NegativeFiniteReal,
            N,
            positive(),
        ),
        (
            Rule::InfiniteNotFinite,
            vec![Infinite],
            FiniteComplex,
            N,
            infinity(),
        ),
        (Rule::NanNotDefined, vec![Nan], Defined, N, nan()),
        (Rule::NanNotInfinite, vec![Nan], Infinite, N, nan()),
    ];
    assert_eq!(cases.len() + 1, Rule::ALL.len()); // RealPartition is non-Horn.
    for (rule, antecedents, property, sign, values) in cases {
        let premises: Vec<_> = antecedents.into_iter().map(|p| lit(x, p, P)).collect();
        let context = snapshot(universe.clone(), &premises);
        let query = lit(x, property, sign);
        let proof = implication(&context, &premises, rule, query, model(values));
        assert_eq!(
            check(&context, &proof, LIMITS),
            Ok(Checked::Entails(query)),
            "{rule:?}"
        );
    }
}

#[test]
fn corrupted_steps_queries_domains_and_arena_references_fail_replay() {
    let (universe, x, y) = arena();
    let premise = lit(x, FiniteComplexNonzero, P);
    let query = lit(x, FiniteComplex, P);
    let context = snapshot(universe, &[premise]);
    let proof = implication(
        &context,
        &[premise],
        Rule::ComplexNonzeroFinite,
        query,
        model(complex()),
    );
    assert_eq!(check(&context, &proof, LIMITS), Ok(Checked::Entails(query)));
    let (_, foreign, _) = arena();
    let bad_steps = [
        Step::Fact(fact(premise.flipped())),
        Step::Theory {
            rule: Rule::RealNonzeroReal,
            subject: x,
        },
        Step::Theory {
            rule: Rule::ComplexNonzeroFinite,
            subject: y,
        },
        Step::Theory {
            rule: Rule::ComplexNonzeroFinite,
            subject: foreign,
        },
        Step::Resolve {
            left: 99,
            right: 1,
            pivot: premise.atom,
        },
        Step::Resolve {
            left: 2,
            right: 1,
            pivot: premise.atom,
        },
        Step::Resolve {
            left: 0,
            right: 0,
            pivot: premise.atom,
        },
        Step::Resolve {
            left: 0,
            right: 1,
            pivot: query.atom,
        },
    ];
    for step in bad_steps {
        let mut bad = proof.clone();
        bad.steps[2] = step;
        assert!(check(&context, &bad, LIMITS).is_err());
    }
    let mut bad = proof.clone();
    bad.steps.pop();
    assert_eq!(
        check(&context, &bad, LIMITS),
        Err(CheckError::MissingContradiction)
    );
    let mut bad = proof.clone();
    bad.goal = Goal::Entails {
        query: lit(x, FiniteReal, P),
        base_model: model(complex()),
    };
    assert!(check(&context, &bad, LIMITS).is_err());
    let mut bad = proof.clone();
    bad.goal = Goal::Entails {
        query: lit(foreign, FiniteComplex, P),
        base_model: model(complex()),
    };
    assert_eq!(
        check(&context, &bad, LIMITS),
        Err(CheckError::ForeignSubject)
    );
}

#[test]
fn inconsistent_base_has_a_checked_core_and_cannot_explode_into_query_answers() {
    let (universe, x, _) = arena();
    let a = lit(x, Nan, P);
    let b = lit(x, Defined, P);
    let context = snapshot(universe, &[a, b]);
    let mut proof = implication(
        &context,
        &[a],
        Rule::NanNotDefined,
        b.flipped(),
        model(nan()),
    );
    assert_eq!(
        check(&context, &proof, LIMITS),
        Err(CheckError::InvalidBaseModel)
    );
    // Replace the temporary query hypothesis with an actual context premise.
    proof.goal = Goal::Inconsistent;
    proof.steps[3] = Step::Fact(fact(b));
    assert_eq!(check(&context, &proof, LIMITS), Ok(Checked::Inconsistent));
    proof.steps[3] = Step::OppositeQuery;
    assert_eq!(
        check(&context, &proof, LIMITS),
        Err(CheckError::UnexpectedHypothesis)
    );
}

#[test]
fn abstract_countermodel_alone_is_not_a_false_proof() {
    let (universe, x, _) = arena();
    let context = snapshot(universe, &[]);
    let proof = certificate(
        &context,
        Goal::Entails {
            query: lit(x, FiniteRealNonzero, N),
            base_model: model(complex()),
        },
        vec![Step::OppositeQuery],
    );
    assert_eq!(
        check(&context, &proof, LIMITS),
        Err(CheckError::MissingContradiction)
    );
}

#[test]
fn snapshot_and_every_revision_are_bound_to_the_certificate() {
    let (universe, x, _) = arena();
    let query = lit(x, FiniteReal, P);
    let context = snapshot(universe, &[query]);
    let proof = direct(&context, query, model(positive()));
    let pushed = context.push([]).unwrap();
    assert_eq!(
        check(&pushed, &proof, LIMITS),
        Err(CheckError::WrongSnapshot)
    );
    for revisions in [
        Revisions {
            registry: 2,
            ..revisions()
        },
        Revisions {
            global: 2,
            ..revisions()
        },
        Revisions {
            evaluation: 2,
            ..revisions()
        },
        Revisions {
            theory: THEORY_VERSION + 1,
            ..revisions()
        },
    ] {
        let mut bad = proof.clone();
        bad.revisions = revisions;
        assert_eq!(
            check(&context, &bad, LIMITS),
            Err(CheckError::WrongRevision)
        );
    }
}

#[test]
fn budgets_fail_closed_and_larger_budget_retries_are_not_cached() {
    let (universe, x, _) = arena();
    let query = lit(x, FiniteReal, P);
    let context = snapshot(universe, &[query]);
    let proof = direct(&context, query, model(positive()));
    for limits in [
        Limits {
            subjects: 0,
            ..LIMITS
        },
        Limits { steps: 2, ..LIMITS },
        Limits { facts: 0, ..LIMITS },
        Limits { depth: 0, ..LIMITS },
        Limits {
            clause_width: 0,
            ..LIMITS
        },
    ] {
        assert_eq!(
            check(&context, &proof, limits),
            Err(CheckError::ResourceLimit)
        );
    }
    assert_eq!(check(&context, &proof, LIMITS), Ok(Checked::Entails(query)));
    let mut nested = context;
    for _ in 1..256 {
        nested = nested.push([]).unwrap();
    }
    assert!(matches!(nested.push([]), Err(ContextError::ResourceLimit)));
}

#[test]
fn unknown_theory_and_malformed_models_fail_closed() {
    let (universe, x, _) = arena();
    let query = lit(x, FiniteReal, P);
    let future = Snapshot::root(
        universe.clone(),
        Revisions {
            theory: 999,
            ..revisions()
        },
        [query],
        [],
    )
    .unwrap();
    assert_eq!(
        check(&future, &direct(&future, query, model(positive())), LIMITS),
        Err(CheckError::UnsupportedTheory)
    );
    let context = snapshot(universe, &[query]);
    for base_model in [Model(vec![]), Model(vec![[true; Property::ALL.len()]; 2])] {
        assert_eq!(
            check(&context, &direct(&context, query, base_model), LIMITS),
            Err(CheckError::InvalidBaseModel)
        );
    }
    for (index, property) in Property::ALL.into_iter().enumerate() {
        assert_eq!(property as usize, index);
    }
}

#[test]
fn real_partition_closes_zero_nonzero_and_sign_gaps() {
    use super::search;
    // The shadow producer intentionally admits only one subject.
    let expression = Context::new().symbol("partition");
    let universe = Arc::new(Universe::new([expression.clone()]));
    let x = universe.subject(&expression).unwrap();
    for (premises, property) in [
        ([(FiniteReal, P), (Zero, N)], FiniteRealNonzero),
        ([(FiniteReal, P), (FiniteRealNonzero, N)], Zero),
        (
            [(FiniteRealNonzero, P), (PositiveFiniteReal, N)],
            NegativeFiniteReal,
        ),
        (
            [(FiniteRealNonzero, P), (NegativeFiniteReal, N)],
            PositiveFiniteReal,
        ),
    ] {
        let premises = premises.map(|(p, s)| lit(x, p, s));
        let root = snapshot(universe.clone(), &premises);
        let query = lit(x, property, P);
        let search::Answer::Checked(cert) = search::query(&root, query.atom, 4096).unwrap() else {
            panic!("missing partition proof");
        };
        assert_eq!(
            check(&root, &cert, search::LIMITS),
            Ok(Checked::Entails(query))
        );
        assert!(cert.steps.iter().any(|step| matches!(
            step,
            Step::Theory {
                rule: Rule::RealPartition,
                ..
            }
        )));
    }
}
