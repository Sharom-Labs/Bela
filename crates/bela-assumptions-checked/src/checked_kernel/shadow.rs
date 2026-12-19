//! Temporary migration references. Never linked into production dispatch.
//! The replays need the legacy engine (feature `shadow-reference`); the
//! producer and classification tests run without it.
#![cfg_attr(not(feature = "shadow-reference"), allow(dead_code, unused_imports))]
use super::context::*;
use super::facts::*;
use super::proof::*;
use super::search::{self, Answer};
use crate::ask::AskContext;
use serde_json::{Value, json};
use std::sync::Arc;
use bela_core::{
    assume,
    expr::{Context, Expr},
    predicate::Pred,
};

const PROPERTIES: [Property; 7] = [
    Property::FiniteComplex,
    Property::FiniteReal,
    Property::FiniteRealNonzero,
    Property::Zero,
    Property::PositiveFiniteReal,
    Property::NegativeFiniteReal,
    Property::Infinite,
];
const FUZZ_SEEDS: [u64; 4] = [1, 0x2545f4914f6cdd1d, 0xdeadbeef, 0x5eed1234];
type InputFact = (Property, bool);
#[derive(Clone, Debug)]
struct Case {
    id: String,
    seed: Option<u64>,
    symbol: Vec<InputFact>,
    global: Vec<InputFact>,
    local: Vec<InputFact>,
}
fn mapping(property: Property) -> (assume::Fact, Pred) {
    use Property::*;
    match property {
        FiniteComplex => (assume::Fact::Complex, Pred::Complex),
        FiniteReal => (assume::Fact::Real, Pred::Real),
        FiniteRealNonzero => (assume::Fact::Nonzero, Pred::NonZero),
        Zero => (assume::Fact::Zero, Pred::Zero),
        PositiveFiniteReal => (assume::Fact::Positive, Pred::Positive),
        NegativeFiniteReal => (assume::Fact::Negative, Pred::Negative),
        Infinite => (assume::Fact::Infinite, Pred::Infinite),
        _ => unreachable!("shadow corpus has an explicit projection vocabulary"),
    }
}
fn revisions() -> Revisions {
    Revisions {
        theory: THEORY_VERSION,
        registry: 1,
        evaluation: 1,
        global: 1,
    }
}
fn literal(subject: Subject, (property, positive): InputFact) -> Literal {
    Literal::new(
        subject,
        property,
        if positive {
            Sign::Positive
        } else {
            Sign::Negative
        },
    )
}
fn legacy_fact(ctx: &Context, x: &Expr, (property, positive): InputFact) -> Expr {
    let q = ctx.q(mapping(property).1, std::slice::from_ref(x));
    if positive { q } else { ctx.not(&q).unwrap() }
}
fn corpus(fuzz: bool) -> Vec<Case> {
    let mut cases = vec![Case {
        id: "unconstrained".into(),
        seed: None,
        symbol: vec![],
        global: vec![],
        local: vec![],
    }];
    for property in PROPERTIES {
        cases.push(Case {
            id: format!("symbol-{property:?}"),
            symbol: vec![(property, true)],
            ..cases[0].clone()
        });
    }
    for (id, global, local) in [
        (
            "local-real-nonzero",
            vec![],
            vec![(Property::FiniteReal, true), (Property::Zero, false)],
        ),
        (
            "global-positive",
            vec![(Property::PositiveFiniteReal, true)],
            vec![],
        ),
        (
            "direct-inconsistency",
            vec![(Property::Zero, true)],
            vec![(Property::Zero, false)],
        ),
        (
            "real-partition-gap",
            vec![],
            vec![
                (Property::FiniteReal, true),
                (Property::Zero, false),
                (Property::FiniteRealNonzero, false),
            ],
        ),
    ] {
        cases.push(Case {
            id: id.into(),
            global,
            local,
            ..cases[0].clone()
        });
    }
    if fuzz {
        extend_fuzz(&mut cases, &FUZZ_SEEDS, 8);
    }
    cases
}

fn expanded_corpus() -> Vec<Case> {
    let mut cases = corpus(true);
    let empty = cases[0].clone();
    // Cross every symbol fact with every signed predicate, rotating scope.
    for (i, symbol) in PROPERTIES.into_iter().enumerate() {
        for (j, premise) in PROPERTIES.into_iter().enumerate() {
            for positive in [false, true] {
                let mut case = Case {
                    id: format!("suite-{symbol:?}-{premise:?}-{positive}"),
                    symbol: vec![(symbol, true)],
                    ..empty.clone()
                };
                if (i + j) % 2 == 0 {
                    case.local.push((premise, positive));
                } else {
                    case.global.push((premise, positive));
                }
                cases.push(case);
            }
        }
    }
    extend_fuzz(
        &mut cases,
        &[
            0x9e3779b97f4a7c15,
            0xbf58476d1ce4e5b9,
            0x94d049bb133111eb,
            0xd1b54a32d192ed03,
            0x2545f4914f6cdd1c,
            0x61c8864680b583eb,
            0x6a09e667f3bcc909,
            0xbb67ae8584caa73b,
            0x3c6ef372fe94f82b,
            0xa54ff53a5f1d36f1,
            0x510e527fade682d1,
            0x1f83d9abfb41bd6b,
        ],
        32,
    );
    cases
}

fn extend_fuzz(cases: &mut Vec<Case>, seeds: &[u64], size: usize) {
    let choose = |draw: u64, len: usize| (draw % len as u64) as usize;
    for &seed in seeds {
        let mut state = seed;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for index in 0..size {
            let base = choose(next(), PROPERTIES.len() + 1);
            let symbol = PROPERTIES
                .get(base)
                .map_or_else(Vec::new, |&p| vec![(p, true)]);
            let mut local = Vec::new();
            let mut global = Vec::new();
            for _ in 0..(next() % 4) {
                let fact = (
                    PROPERTIES[choose(next(), PROPERTIES.len())],
                    next() & 1 != 0,
                );
                if next() & 1 != 0 {
                    local.push(fact);
                } else {
                    global.push(fact);
                }
            }
            cases.push(Case {
                id: format!("fuzz-{seed:016x}-{index}"),
                seed: Some(seed),
                symbol,
                global,
                local,
            });
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Legacy {
    Truth(bool),
    Unknown,
    Error(String),
    Panic,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Classification {
    Agreement,
    CoverageGap,
    CheckedStronger,
    InconsistencyPolicy,
    LegacyException,
    ConflictingDefinitives,
    InconsistencyMismatch,
    ReferencePanic,
    NativeValidationFailure,
}
impl Classification {
    fn review(self) -> bool {
        !matches!(self, Self::Agreement | Self::InconsistencyPolicy)
    }
    fn failure(self) -> bool {
        matches!(
            self,
            Self::ConflictingDefinitives
                | Self::InconsistencyMismatch
                | Self::ReferencePanic
                | Self::NativeValidationFailure
        )
    }
    fn fatal(self) -> bool {
        matches!(
            self,
            Self::ConflictingDefinitives | Self::ReferencePanic | Self::NativeValidationFailure
        )
    }
    fn reason(self) -> &'static str {
        match self {
            Self::Agreement => "same projected result",
            Self::CoverageGap => {
                "legacy-only claim; bounded native vocabulary/rules incomplete; not independently adjudicated"
            }
            Self::CheckedStronger => {
                "native theorem replayed; front-end admission still requires review"
            }
            Self::InconsistencyPolicy => {
                "legacy inconsistent-assumptions exception versus replayed inconsistent core"
            }
            Self::LegacyException => {
                "legacy exception not established as native inconsistency; requires review"
            }
            Self::ConflictingDefinitives => {
                "opposite definitive truths; blocker, never auto-approved"
            }
            Self::InconsistencyMismatch => {
                "consistency/result mismatch; blocker, never auto-approved"
            }
            Self::ReferencePanic => "reference panicked; blocker",
            Self::NativeValidationFailure => {
                "native search/replay rejected; unchecked output forbidden"
            }
        }
    }
}
type Observed = (Legacy, Option<bela_core::error::foreign::ExceptionKind>);

fn observe(f: impl FnOnce() -> crate::Result<Option<bool>>) -> Observed {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match f() {
        Ok(Some(b)) => (Legacy::Truth(b), None),
        Ok(None) => (Legacy::Unknown, None),
        Err(e) => (Legacy::Error(e.to_string()), Some(e.exception_kind())),
    }))
    .unwrap_or((Legacy::Panic, None))
}

fn dialect_class(old: &Observed, candidate: &Observed) -> &'static str {
    match (&old.0, &candidate.0) {
        (Legacy::Panic, _) => "ReferencePanic",
        (_, Legacy::Panic) => "CandidatePanic",
        (a, b) if a == b && old.1 == candidate.1 => "Agreement",
        (Legacy::Error(_), Legacy::Error(_)) => "ExceptionMismatch",
        (Legacy::Error(_), _) => "LegacyOnlyException",
        (_, Legacy::Error(_)) => "CandidateOnlyException",
        (Legacy::Truth(_), Legacy::Truth(_)) => "ConflictingDefinitives",
        (Legacy::Unknown, Legacy::Truth(_)) => "CandidateOnlyAnswer",
        (Legacy::Truth(_), Legacy::Unknown) => "LegacyOnlyAnswer",
        (Legacy::Unknown, Legacy::Unknown) => "Agreement",
    }
}

fn classify(old: &Legacy, new: &Answer) -> Classification {
    if *old == Legacy::Panic {
        return Classification::ReferencePanic;
    }
    if new.inconsistent() {
        return if matches!(old, Legacy::Error(e) if e.to_lowercase().contains("inconsistent")) {
            Classification::InconsistencyPolicy
        } else {
            Classification::InconsistencyMismatch
        };
    }
    match (old, new.value()) {
        (Legacy::Truth(a), Some(b)) if *a == b => Classification::Agreement,
        (Legacy::Truth(_), Some(_)) => Classification::ConflictingDefinitives,
        (Legacy::Truth(_), None) => Classification::CoverageGap,
        (Legacy::Unknown, Some(_)) => Classification::CheckedStronger,
        (Legacy::Unknown, None) => Classification::Agreement,
        (Legacy::Error(_), _) => Classification::LegacyException,
        (Legacy::Panic, _) => unreachable!(),
    }
}
fn facts_json(facts: &[InputFact]) -> Value {
    json!(
        facts
            .iter()
            .map(|(p, b)| json!({"property":format!("{p:?}"),"positive":b}))
            .collect::<Vec<_>>()
    )
}
#[cfg(feature = "shadow-reference")]
fn run(cases: &[Case]) -> Vec<Value> {
    crate::test_support::install_subsystems();
    let ctx = Context::new();
    let mut records = Vec::new();
    for case in cases {
        let symbol_facts: Vec<_> = case
            .symbol
            .iter()
            .map(|&(p, b)| (mapping(p).0, b))
            .collect();
        let x = ctx.symbol_with("shadow_x", &symbol_facts).unwrap();
        let universe = Arc::new(Universe::new([x.clone()]));
        let subject = universe.subject(&x).unwrap();
        let structural = Snapshot::root(
            universe.clone(),
            revisions(),
            case.symbol.iter().map(|&f| literal(subject, f)),
            [],
        )
        .unwrap();
        let root = Snapshot::root(
            universe,
            revisions(),
            case.symbol.iter().map(|&f| literal(subject, f)),
            case.global.iter().map(|&f| literal(subject, f)),
        )
        .unwrap();
        let scoped = root
            .push(case.local.iter().map(|&f| literal(subject, f)))
            .unwrap();
        let local = ctx
            .and_or(
                true,
                case.local
                    .iter()
                    .map(|&f| legacy_fact(&ctx, &x, f))
                    .collect(),
            )
            .unwrap();
        let global: Vec<_> = case
            .global
            .iter()
            .map(|&f| legacy_fact(&ctx, &x, f))
            .collect();
        for property in PROPERTIES {
            for path in ["structural", "ask"] {
                let snapshot = if path == "structural" {
                    &structural
                } else {
                    &scoped
                };
                let query = Literal::new(subject, property, Sign::Positive);
                let (native, mut validation_error) = match search::query(snapshot, query.atom, 4096)
                {
                    Ok(answer) => (answer, None),
                    Err(error) => (
                        Answer::Unknown("producer-rejected"),
                        Some(format!("{error:?}")),
                    ),
                };
                // Recheck independently at the report boundary, even though producer
                // also replays. An unchecked claim never reaches classification.
                let proof_steps = match &native {
                    Answer::Checked(c) => {
                        if let Err(error) = check(snapshot, c, search::LIMITS) {
                            validation_error = Some(format!("{error:?}"));
                        }
                        c.steps.len()
                    }
                    Answer::Unknown(_) => 0,
                };
                let proposition = ctx.q(mapping(property).1, std::slice::from_ref(&x));
                let old = observe(|| {
                    if path == "structural" {
                        Ok(assume::ask(&x, mapping(property).0))
                    } else {
                        crate::shadow_reference::run(|| {
                            ctx.ask(&proposition, &local, &global, &global)
                        })
                    }
                });
                let dialect = (path == "ask")
                    .then(|| observe(|| ctx.ask(&proposition, &local, &global, &global)));
                let (local_justified, scope) = if path == "structural" {
                    (ctx.boolean(true), &[][..])
                } else {
                    (local.clone(), global.as_slice())
                };
                let justified =
                    crate::ask_justified(&ctx, &proposition, &local_justified, scope, scope)
                        .unwrap_or_else(|error| panic!("{} {property:?} {path}: {error}", case.id));
                match justified {
                    crate::justified::Justified::Proved {
                        answer,
                        justification,
                    } => {
                        assert!(justification.replay());
                        if let Some((Legacy::Truth(expected), _)) = &dialect {
                            assert_eq!(answer, *expected, "{} {property:?}", case.id);
                        }
                    }
                    crate::justified::Justified::Inconsistent { justification } => {
                        assert!(justification.replay());
                    }
                    crate::justified::Justified::Unjustified { .. } => (),
                }
                let dialect_class = dialect
                    .as_ref()
                    .map(|candidate| dialect_class(&old, candidate));
                let class = if validation_error.is_some() {
                    Classification::NativeValidationFailure
                } else {
                    classify(&old.0, &native)
                };
                records.push(json!({"format":1,"case":case.id,"seed":case.seed,"path":path,"query":format!("{property:?}"),
                "input":{"symbol":facts_json(&case.symbol),"global":facts_json(&case.global),"local":facts_json(&case.local)},
                "legacy":format!("{:?}",old.0),"legacy_exception":old.1.map(|kind| format!("{kind:?}")),"dialect_exception":dialect.as_ref().and_then(|outcome| outcome.1).map(|kind| format!("{kind:?}")),"dialect":dialect.map(|outcome| format!("{:?}",outcome.0)),"dialect_classification":dialect_class,"native":if validation_error.is_some(){"rejected"}else if native.inconsistent(){"inconsistent"}else{match native.value(){Some(true)=>"true",Some(false)=>"false",None=>"unknown"}},
                "native_reason":match &native{Answer::Unknown(reason)=>*reason,_=>"replayed-resolution"},"proof_steps":proof_steps,
                "classification":format!("{class:?}"),"reason":class.reason(),"review_required":class.review(),"blocker":class.failure(),"fatal":class.fatal(),"native_error":validation_error}));
            }
        }
    }
    records
}

#[test]
#[cfg(feature = "shadow-reference")]
#[ignore = "shadow run: just/assumptions_shadow.py"]
fn expanded_suite_and_fuzzer_shadow() {
    let cases = expanded_corpus();
    let records = run(&cases);
    assert_eq!(records.len(), 7364);
    assert_eq!(records.len(), cases.len() * PROPERTIES.len() * 2);
    if let Ok(path) = std::env::var("BELA_ASSUMPTIONS_SHADOW_REPORT") {
        let text = records
            .iter()
            .map(|r| serde_json::to_string(r).unwrap())
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        std::fs::write(path, text).unwrap();
    }
    let mut counts = BTreeCounts::new();
    for record in &records {
        *counts
            .entry(record["classification"].as_str().unwrap().to_owned())
            .or_default() += 1;
    }
    println!("expanded shadow classifications={counts:?}");
    let mut dialect_counts = BTreeCounts::new();
    for record in &records {
        if let Some(class) = record["dialect_classification"].as_str() {
            *dialect_counts.entry(class.to_owned()).or_default() += 1;
        }
    }
    println!("dialect shadow classifications={dialect_counts:?}");
    assert_eq!(
        dialect_counts,
        BTreeCounts::from([("Agreement".into(), 3682)])
    );
    assert!(!counts.contains_key("CoverageGap"));
    assert!(
        !records.iter().any(|r| r["fatal"] == true),
        "fatal expanded findings: {:?}",
        records
            .iter()
            .filter(|r| r["fatal"] == true)
            .take(5)
            .collect::<Vec<_>>()
    );
}

type BTreeCounts = std::collections::BTreeMap<String, usize>;

#[test]
#[cfg(feature = "shadow-reference")]
#[ignore = "shadow run: just/assumptions_shadow.py"]
fn deterministic_replay_and_cache_clear() {
    let cases = corpus(false);
    let cold = run(&cases);
    let warm = run(&cases);
    crate::memo::clear();
    assert_eq!(cold, warm);
    assert_eq!(cold, run(&cases));
    // The child-context fixture must not leak into the structural path.
    let global = cold
        .iter()
        .filter(|r| r["case"] == "global-positive" && r["query"] == "PositiveFiniteReal")
        .collect::<Vec<_>>();
    assert_eq!(global[0]["native"], "unknown");
    assert_eq!(global[1]["native"], "true");
}

#[test]
fn producer_budgets_revisions_and_certificate_corruption_fail_closed() {
    let ctx = Context::new();
    let x = ctx.symbol("producer_x");
    let universe = Arc::new(Universe::new([x.clone()]));
    let subject = universe.subject(&x).unwrap();
    let fact = Literal::new(subject, Property::PositiveFiniteReal, Sign::Positive);
    let root = Snapshot::root(universe.clone(), revisions(), [fact], []).unwrap();
    let q = Literal::new(subject, Property::FiniteReal, Sign::Positive);
    assert!(matches!(
        search::query(&root, q.atom, 0).unwrap(),
        Answer::Unknown("model-budget")
    ));
    let Answer::Checked(mut certificate) = search::query(&root, q.atom, 4096).unwrap() else {
        panic!("retry must prove")
    };
    assert_eq!(
        check(&root, &certificate, search::LIMITS),
        Ok(Checked::Entails(q))
    );
    certificate.format_version += 1;
    assert_eq!(
        check(&root, &certificate, search::LIMITS),
        Err(CheckError::WrongFormat)
    );
    certificate.format_version -= 1;
    certificate.revisions.registry += 1;
    assert_eq!(
        check(&root, &certificate, search::LIMITS),
        Err(CheckError::WrongRevision)
    );
    let changed = Snapshot::root(
        universe,
        Revisions {
            registry: 2,
            ..revisions()
        },
        [fact],
        [],
    )
    .unwrap();
    assert_eq!(
        check(&changed, &certificate, search::LIMITS),
        Err(CheckError::WrongSnapshot)
    );
}

#[test]
fn classification_conflicts_are_blockers_not_whitelisted_corrections() {
    assert!(classify(&Legacy::Panic, &Answer::Unknown("budget")).failure());
    assert!(Classification::NativeValidationFailure.fatal());
    assert!(Classification::InconsistencyMismatch.failure());
    assert!(!Classification::InconsistencyMismatch.fatal());
    assert_eq!(
        classify(&Legacy::Truth(true), &Answer::Unknown("budget")),
        Classification::CoverageGap
    );
    // Exhaust every finite truth pair using a genuine checked certificate.
    let ctx = Context::new();
    let x = ctx.symbol("classification_x");
    let universe = Arc::new(Universe::new([x.clone()]));
    let subject = universe.subject(&x).unwrap();
    for sign in [Sign::Positive, Sign::Negative] {
        let q = Literal::new(subject, Property::Zero, sign);
        let root = Snapshot::root(universe.clone(), revisions(), [q], []).unwrap();
        let new = search::query(&root, q.atom, 4096).unwrap();
        assert_eq!(
            classify(&Legacy::Truth(sign == Sign::Positive), &new),
            Classification::Agreement
        );
        assert_eq!(
            classify(&Legacy::Truth(sign != Sign::Positive), &new),
            Classification::ConflictingDefinitives
        );
        assert_eq!(
            classify(&Legacy::Unknown, &new),
            Classification::CheckedStronger
        );
        assert_eq!(
            classify(&Legacy::Error("oops".into()), &new),
            Classification::LegacyException
        );
    }
}

#[test]
fn producer_handles_cycles_and_unsupported_contexts_without_fallback() {
    use super::language::{Domain, DomainContext};
    let ctx = Context::new();
    let x = ctx.symbol("cycle_x");
    let universe = Arc::new(Universe::new([x.clone()]));
    let subject = universe.subject(&x).unwrap();
    let fact = Literal::new(subject, Property::FiniteRealNonzero, Sign::Positive);
    let root = Snapshot::root(universe, revisions(), [fact], []).unwrap();
    // Nonzero -> finite & unequal -> nonzero forms a catalogue cycle. Search
    // eliminates a fixed variable order instead of recursively chasing it.
    for property in [
        Property::FiniteComplexNonzero,
        Property::FiniteReal,
        Property::NotEqualZero,
    ] {
        let query = Literal::new(subject, property, Sign::Positive);
        let answer = search::query(&root, query.atom, 4096).unwrap();
        assert_eq!(answer.value(), Some(true));
    }
    let query = Literal::new(subject, Property::FiniteReal, Sign::Positive);
    let rich = root
        .push_context(
            [],
            [],
            Some(DomainContext {
                preferred: Domain::Real,
                ..DomainContext::default()
            }),
        )
        .unwrap();
    assert!(matches!(
        search::query(&rich, query.atom, 4096).unwrap(),
        Answer::Unknown("unsupported-theory")
    ));
    assert_eq!(
        search::query(&root, query.atom, 4096).unwrap().value(),
        Some(true)
    );
}

#[test]
#[cfg(feature = "shadow-reference")]
#[ignore = "shadow run: just/assumptions_shadow.py"]
fn minimize_original_cutover_blockers() {
    let cases = corpus(true);
    let baseline: Value =
        serde_json::from_str(include_str!("../../tests/data/shadow_findings.json")).unwrap();
    let mut checked = 0;
    for case in &cases {
        let blockers: Vec<_> = baseline["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["blocker"] == true && r["case"] == case.id)
            .collect();
        if blockers.is_empty() {
            continue;
        }
        let width = case.symbol.len() + case.global.len() + case.local.len();
        let subsets: Vec<_> = (0..1u32 << width)
            .map(|mask| {
                let mut position = 0;
                let mut retain = |facts: &[InputFact]| -> Vec<_> {
                    facts
                        .iter()
                        .copied()
                        .filter(|_| {
                            let keep = mask & (1 << position) != 0;
                            position += 1;
                            keep
                        })
                        .collect()
                };
                Case {
                    id: mask.to_string(),
                    symbol: retain(&case.symbol),
                    global: retain(&case.global),
                    local: retain(&case.local),
                    ..case.clone()
                }
            })
            .collect();
        let outcomes = run(&subsets);
        for blocker in blockers {
            let candidates: Vec<_> = outcomes
                .iter()
                .filter(|r| {
                    r["path"] == "ask"
                        && r["query"] == blocker["query"]
                        && r["classification"] == "InconsistencyMismatch"
                })
                .collect();
            let mask = |r: &Value| r["case"].as_str().unwrap().parse::<u32>().unwrap();
            let best = |same_value: bool| {
                candidates
                    .iter()
                    .copied()
                    .filter(|r| !same_value || r["legacy"] == blocker["legacy"])
                    .min_by_key(|r| (mask(r).count_ones(), mask(r)))
                    .unwrap()
            };
            let minimal = best(false);
            let exact = best(true);
            assert_eq!(mask(minimal).count_ones(), 2);
            assert_eq!(mask(exact).count_ones(), 2);
            println!(
                "minimum {} {} {} class={} exact={}",
                case.id,
                blocker["query"],
                minimal["legacy"],
                mask(minimal),
                mask(exact)
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 42);
}

/// Keep construction, cache clearing and assertions outside the timed region.
/// Alternate execution order to reduce systematic warm-up bias.
#[test]
#[cfg(feature = "shadow-reference")]
#[ignore = "explicit timing run; no timing assertions"]
fn dialect_timings() {
    use std::time::{Duration, Instant};

    crate::test_support::install_subsystems();
    let ctx = Context::new();
    let mut queries = Vec::new();
    for case in expanded_corpus() {
        let facts: Vec<_> = case
            .symbol
            .iter()
            .map(|&(p, b)| (mapping(p).0, b))
            .collect();
        let x = ctx.symbol_with("timing_x", &facts).unwrap();
        let local = ctx
            .and_or(
                true,
                case.local
                    .iter()
                    .map(|&f| legacy_fact(&ctx, &x, f))
                    .collect(),
            )
            .unwrap();
        let global: Vec<_> = case
            .global
            .iter()
            .map(|&f| legacy_fact(&ctx, &x, f))
            .collect();
        for property in PROPERTIES {
            let prop = ctx.q(mapping(property).1, std::slice::from_ref(&x));
            queries.push((prop, local.clone(), global.clone()));
        }
    }
    for cold in [true, false] {
        let mut total = [Duration::ZERO; 2];
        for round in 0..4 {
            for (index, (prop, local, global)) in queries.iter().enumerate() {
                let mut outcomes = [(Legacy::Panic, None), (Legacy::Panic, None)];
                for path in [(index + round) % 2, (index + round + 1) % 2] {
                    if cold {
                        bela_core::clear_memos();
                        crate::memo::clear();
                    }
                    let start = Instant::now();
                    let result = if path == 0 {
                        crate::shadow_reference::run(|| ctx.ask(prop, local, global, global))
                    } else {
                        ctx.ask(prop, local, global, global)
                    };
                    total[path] += start.elapsed();
                    outcomes[path] = observe(|| result);
                }
                assert_eq!(outcomes[0], outcomes[1]);
            }
        }
        let n = (queries.len() * 4) as f64;
        println!(
            "dialect timing {}: {n:.0} queries/engine; legacy {:.1} ns, candidate {:.1} ns per query",
            if cold { "cold" } else { "warm" },
            total[0].as_secs_f64() * 1e9 / n,
            total[1].as_secs_f64() * 1e9 / n
        );
    }
}
