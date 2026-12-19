use super::context::*;
use super::facts::*;
use super::language::*;
use super::proof::*;
use num_rational::BigRational;
use std::sync::Arc;
use bela_core::expr::Context;

fn fixture() -> (Arc<Universe>, Subject, Subject, Subject) {
    let context = Context::new();
    let (x, y, f) = (
        context.symbol("x"),
        context.symbol("y"),
        context.symbol("f"),
    );
    let universe = Arc::new(Universe::new([x.clone(), y.clone(), f.clone()]));
    let ids = (
        universe.subject(&x).unwrap(),
        universe.subject(&y).unwrap(),
        universe.subject(&f).unwrap(),
    );
    (universe, ids.0, ids.1, ids.2)
}
fn rational(n: i64) -> BigRational {
    BigRational::from_integer(n.into())
}
fn revisions() -> Revisions {
    Revisions {
        theory: THEORY_VERSION,
        registry: 1,
        evaluation: 1,
        global: 1,
    }
}
fn interval() -> Interval {
    Interval {
        domain: Domain::Real,
        lower: Endpoint::Exact(rational(-1)),
        upper: Endpoint::Exact(rational(1)),
        lower_closed: false,
        upper_closed: false,
    }
}
fn function(f: Subject) -> Function {
    Function {
        identity: f,
        arguments: vec![Domain::Real],
        result: Domain::Real,
    }
}
fn relation(left: Term, right: Term, op: Relation, domain: Domain) -> Formula {
    Formula::atom(FactAtom::Relation {
        relation: op,
        left,
        right,
        domain,
    })
}

#[test]
fn relation_magnitude_bounds_integer_parity_and_divisibility_are_structured() {
    let (universe, x, y, _) = fixture();
    let facts = vec![
        relation(
            Term::Subject(y),
            Term::Subject(x),
            Relation::Less,
            Domain::Real,
        ),
        Formula::atom(FactAtom::Bounds {
            term: Term::Abs(Box::new(Term::Subject(x))),
            interval: interval(),
        }),
        Formula::atom(FactAtom::Member {
            term: Term::Subject(x),
            domain: Domain::Integer,
        }),
        Formula::atom(FactAtom::Congruent {
            left: Term::Subject(x),
            right: Term::Rational(rational(0)),
            modulus: Term::Rational(rational(2)),
        }),
        Formula::atom(FactAtom::Divides {
            divisor: Term::Subject(x),
            dividend: Term::Subject(y),
        }),
    ];
    assert_eq!(Formula::And(facts).validate(&universe), Ok(()));
    assert_eq!(
        relation(
            Term::Subject(x),
            Term::Subject(y),
            Relation::Less,
            Domain::Complex
        )
        .validate(&universe),
        Err(SyntaxError::UnorderedDomain)
    );
}

#[test]
fn function_facts_bindings_and_ordered_argument_tuples_are_capture_safe() {
    let (universe, x, _, f) = fixture();
    let signature = function(f);
    let applied = Term::Apply {
        function: signature.clone(),
        arguments: vec![Term::Bound(0)],
    };
    let body = relation(
        applied.clone(),
        Term::Bound(0),
        Relation::LessEqual,
        Domain::Real,
    );
    assert_eq!(body.validate(&universe), Err(SyntaxError::UnboundVariable));
    assert_eq!(
        Formula::ForAll {
            domain: Domain::Real,
            body: Box::new(body)
        }
        .validate(&universe),
        Ok(())
    );
    let nested = Formula::ForAll {
        domain: Domain::Real,
        body: Box::new(Formula::ForAll {
            domain: Domain::Real,
            body: Box::new(relation(
                Term::Bound(1),
                Term::Bound(0),
                Relation::Equal,
                Domain::Real,
            )),
        }),
    };
    assert_eq!(nested.validate(&universe), Ok(()));
    for fact in [
        FunctionFact::Monotone {
            direction: Monotonicity::Nondecreasing,
            on: interval(),
        },
        FunctionFact::Periodic {
            period: Term::Subject(x),
            on: Domain::Real,
        },
        FunctionFact::Bounded {
            on: Region::Domain(Domain::Real),
            image: interval(),
        },
    ] {
        assert_eq!(
            Formula::atom(FactAtom::Function {
                function: signature.clone(),
                fact
            })
            .validate(&universe),
            Ok(())
        );
    }
    let malformed = Formula::atom(FactAtom::Member {
        term: Term::Apply {
            function: signature,
            arguments: vec![],
        },
        domain: Domain::Real,
    });
    assert_eq!(malformed.validate(&universe), Err(SyntaxError::Arity));
}

#[test]
fn scope_domains_and_branch_conventions_are_captured_not_ambient() {
    let (universe, x, y, _) = fixture();
    let root = Snapshot::root(universe, revisions(), [], []).unwrap();
    let fact = relation(
        Term::Subject(x),
        Term::Subject(y),
        Relation::LessEqual,
        Domain::Real,
    );
    let domains = DomainContext {
        preferred: Domain::Real,
        branch: BranchConvention::RealOnly,
    };
    let child = root
        .push_context([], [fact.clone()], Some(domains))
        .unwrap();
    assert!(root.structured_facts(8, 8).unwrap().is_empty());
    assert_eq!(root.domains(), DomainContext::default());
    assert_eq!(child.domains(), domains);
    assert_eq!(
        child.structured_facts(8, 8).unwrap(),
        [StructuredFact {
            formula: fact,
            origin: Origin::Local
        }]
        .into()
    );
    assert_ne!(root.id(), child.id());
    assert_eq!(child.push([]).unwrap().domains(), domains);
    assert!(matches!(
        child.structured_facts(0, 8),
        Err(ContextError::ResourceLimit)
    ));
    assert!(matches!(
        child.structured_facts(8, 0),
        Err(ContextError::ResourceLimit)
    ));
}

#[test]
fn extended_domains_can_include_infinite_endpoints_without_finite_promotion() {
    let (universe, x, _, _) = fixture();
    let extended = Interval {
        domain: Domain::ExtendedReal,
        lower: Endpoint::PositiveInfinity,
        upper: Endpoint::PositiveInfinity,
        lower_closed: true,
        upper_closed: true,
    };
    let fact = |interval| {
        Formula::atom(FactAtom::Bounds {
            term: Term::Subject(x),
            interval,
        })
    };
    assert_eq!(fact(extended.clone()).validate(&universe), Ok(()));
    assert_eq!(
        fact(Interval {
            domain: Domain::Real,
            ..extended
        })
        .validate(&universe),
        Err(SyntaxError::InvalidInterval)
    );
    let context = Snapshot::root_with_context(
        universe,
        revisions(),
        [],
        [],
        DomainContext {
            preferred: Domain::ExtendedComplex,
            branch: BranchConvention::PrincipalComplex,
        },
        [],
    )
    .unwrap();
    // Preferred domain is metadata, not a fabricated Member(x, ExtendedComplex).
    assert!(context.facts(8, 8).unwrap().is_empty());
    assert!(context.structured_facts(8, 8).unwrap().is_empty());
}

#[test]
fn conditional_results_preserve_guards_obligations_and_unknown_completeness() {
    let (universe, x, _, _) = fixture();
    let context = Snapshot::root(universe, revisions(), [], []).unwrap();
    let guard = Formula::And(vec![
        Formula::atom(FactAtom::Member {
            term: Term::Subject(x),
            domain: Domain::Complex,
        }),
        relation(
            Term::Subject(x),
            Term::Rational(rational(0)),
            Relation::NotEqual,
            Domain::Complex,
        ),
    ]);
    let result = ConditionalResult::pending(
        Term::Rational(rational(1)),
        &context,
        Formula::True,
        guard.clone(),
        vec![Formula::False],
    )
    .unwrap();
    assert_eq!(result.guard, guard);
    assert_eq!(result.obligations, vec![Formula::False]);
    assert_eq!(result.snapshot, context.id());
    assert_eq!(result.revisions, context.revisions());
    assert_eq!(result.feasibility, ObligationStatus::Unresolved);
    assert_eq!(result.completeness, ObligationStatus::Unresolved);
    assert!(result.dependencies.is_empty());
    let id = context.id();
    drop(context);
    assert_eq!(result.context.id(), id);
    assert_eq!(result.context.universe().len(), 3);
}

#[test]
fn foreign_subjects_invalid_exact_numbers_and_bad_bounds_are_rejected() {
    let (universe, x, _, _) = fixture();
    let (_, foreign, _, _) = fixture();
    let bad = relation(
        Term::Subject(foreign),
        Term::Subject(x),
        Relation::Equal,
        Domain::Real,
    );
    assert_eq!(bad.validate(&universe), Err(SyntaxError::ForeignSubject));
    assert!(matches!(
        Snapshot::root(universe.clone(), revisions(), [], [])
            .unwrap()
            .push_context([], [bad], None),
        Err(ContextError::Syntax(SyntaxError::ForeignSubject))
    ));
    for value in [
        BigRational::new_raw(1.into(), 0.into()),
        BigRational::new_raw(2.into(), 4.into()),
        BigRational::new_raw(1.into(), (-2).into()),
    ] {
        assert_eq!(
            relation(
                Term::Subject(x),
                Term::Rational(value),
                Relation::Equal,
                Domain::Real
            )
            .validate(&universe),
            Err(SyntaxError::InvalidNumber)
        );
    }
    let invalid = Interval {
        lower: Endpoint::Exact(rational(2)),
        ..interval()
    };
    assert_eq!(
        Formula::atom(FactAtom::Bounds {
            term: Term::Subject(x),
            interval: invalid
        })
        .validate(&universe),
        Err(SyntaxError::InvalidInterval)
    );
    let mut deep = Formula::True;
    for _ in 0..65 {
        deep = Formula::Not(Box::new(deep));
    }
    assert_eq!(deep.validate(&universe), Err(SyntaxError::ResourceLimit));
}

#[test]
fn richer_contexts_are_not_silently_erased_by_the_unary_checker() {
    let (universe, x, y, _) = fixture();
    let q = Literal::new(x, Property::Defined, Sign::Positive);
    let context = Snapshot::root(universe, revisions(), [q], []).unwrap();
    let mut rows = vec![[false; Property::ALL.len()]; 3];
    rows[0][Property::Defined as usize] = true;
    let mut proof = Certificate {
        format_version: CERTIFICATE_VERSION,
        snapshot: context.id(),
        revisions: context.revisions(),
        goal: Goal::Entails {
            query: q,
            base_model: Model(rows),
        },
        steps: vec![
            Step::Fact(Fact {
                literal: q,
                origin: Origin::Symbol,
            }),
            Step::OppositeQuery,
            Step::Resolve {
                left: 0,
                right: 1,
                pivot: q.atom,
            },
        ],
    };
    let limits = Limits {
        subjects: 8,
        facts: 8,
        depth: 8,
        steps: 8,
        clause_width: 8,
    };
    assert_eq!(check(&context, &proof, limits), Ok(Checked::Entails(q)));
    let dependency = ProofDependency {
        context: context.clone(),
        certificate: proof.clone(),
    };
    for rich in [
        context
            .push_context(
                [],
                [relation(
                    Term::Subject(x),
                    Term::Subject(y),
                    Relation::Less,
                    Domain::Real,
                )],
                None,
            )
            .unwrap(),
        context
            .push_context(
                [],
                [],
                Some(DomainContext {
                    preferred: Domain::Real,
                    ..DomainContext::default()
                }),
            )
            .unwrap(),
    ] {
        proof.snapshot = rich.id();
        assert_eq!(
            check(&rich, &proof, limits),
            Err(CheckError::UnsupportedTheory)
        );
    }
    proof.snapshot = context.id();
    proof.format_version += 1;
    assert_eq!(
        check(&context, &proof, limits),
        Err(CheckError::WrongFormat)
    );
    drop(context);
    assert_eq!(dependency.replay(limits), Ok(Checked::Entails(q)));
}
