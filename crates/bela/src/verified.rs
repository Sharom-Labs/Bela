//! Opt-in evidence policy; the producer and the checker are separate.
use std::{
    cell::RefCell,
    collections::{HashSet, VecDeque},
    fmt,
    time::{Duration, Instant},
};
use bela_core::{Compound, Expr, Node};
use bela_fullsimplify::{Options, Stop, full_simplify};
use bela_native::{Ctx, NativeHost, Value, bind::run_op};
use bela_result_checkers as checks;

use crate::{Completeness, Evidence};

#[derive(Clone, Debug)]
pub enum Certificate {
    /// Certified point observations (not an identity proof) or a checked counterexample.
    Points(checks::Verdict),
    Completeness(checks::CompletenessCertificate),
    AnalyticRemainder {
        radius: String,
        exponent: usize,
        bound: String,
    },
}

#[derive(Clone, Debug)]
pub struct Detail {
    pub scope: &'static str,
    pub method: String,
    pub completeness: Completeness,
    /// Premises required for the input to be defined, not for a branch choice.
    pub definedness: Vec<Expr>,
}

#[derive(Debug)]
pub struct Envelope<T> {
    pub result: T,
    /// Predicates qualifying the rewritten branch, not the fallback.
    pub conditions: Vec<Expr>,
    pub evidence: Evidence,
    pub evidence_detail: Detail,
    pub certificate: Option<Certificate>,
}

#[derive(Debug)]
pub struct VerificationError {
    pub operation: &'static str,
    pub minimum: Evidence,
    pub achieved: Evidence,
    pub evidence_detail: Detail,
    pub certificate: Option<Box<Certificate>>,
}

impl fmt::Display for VerificationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.achieved.meets(self.minimum) {
            // The level was acceptable, but there is no result to return.
            return write!(
                f,
                "{}: no result ({}; evidence {})",
                self.operation,
                self.evidence_detail.method,
                self.achieved.as_str()
            );
        }
        write!(
            f,
            "{}: requested {}, got {} ({})",
            self.operation,
            self.minimum.as_str(),
            self.achieved.as_str(),
            self.evidence_detail.method
        )
    }
}
impl std::error::Error for VerificationError {}

pub type Result<T> = std::result::Result<Envelope<T>, VerificationError>;

type Report = (Evidence, String, Option<Certificate>);

pub(super) fn report(v: checks::Verdict) -> Report {
    match v {
        checks::Verdict::Complete {
            method,
            certificate,
        } => (
            Evidence::Proved,
            method.into(),
            Some(Certificate::Completeness(certificate)),
        ),
        checks::Verdict::AnalyticRemainder {
            method,
            radius,
            exponent,
            bound,
        } => (
            Evidence::Proved,
            method.into(),
            Some(Certificate::AnalyticRemainder {
                radius,
                exponent,
                bound,
            }),
        ),
        checks::Verdict::ProvenByExactCheck { method } => (Evidence::Proved, method.into(), None),
        checks::Verdict::CertifiedAtPoints {
            ref points,
            predicate,
            ..
        } => (
            Evidence::Inconclusive,
            format!(
                "{predicate:?} at {} admissible points is not a result certificate",
                points.len()
            ),
            Some(Certificate::Points(v)),
        ),
        checks::Verdict::Refuted { obligation, .. } => (
            Evidence::Failed,
            obligation.into(),
            Some(Certificate::Points(v)),
        ),
        checks::Verdict::Unknown { reason } => (
            if reason.starts_with("unsupported") {
                Evidence::Unsupported
            } else {
                Evidence::Inconclusive
            },
            reason.into(),
            None,
        ),
    }
}

pub(super) struct Request {
    pub(super) op: &'static str,
    pub(super) minimum: Evidence,
    pub(super) scope: &'static str,
}
impl Request {
    pub(super) fn error(&self, (achieved, method, certificate): Report) -> VerificationError {
        VerificationError {
            operation: self.op,
            minimum: self.minimum,
            achieved,
            evidence_detail: Detail {
                scope: self.scope,
                completeness: Completeness::Unknown,
                definedness: vec![],
                method,
            },
            certificate: certificate.map(Box::new),
        }
    }
    pub(super) fn no_result(
        &self,
        evidence: Evidence,
        msg: impl Into<String>,
    ) -> VerificationError {
        self.error((evidence, msg.into(), None))
    }
    pub(super) fn finish<T>(&self, result: T, conditions: Vec<Expr>, r: Report) -> Result<T> {
        if !r.0.meets(self.minimum) {
            return Err(self.error(r));
        }
        let (evidence, method, certificate) = r;
        let completeness = if matches!(certificate, Some(Certificate::Completeness(_))) {
            Completeness::CompleteCertified
        } else if evidence == Evidence::Proved
            && matches!(self.op, "dsolve" | "solve" | "solvers.solveset")
        {
            Completeness::SoundOnly
        } else {
            Completeness::Unknown
        };
        Ok(Envelope {
            result,
            conditions,
            evidence,
            evidence_detail: Detail {
                scope: self.scope,
                completeness,
                definedness: vec![],
                method,
            },
            certificate,
        })
    }
    fn run(
        &self,
        registration: &'static str,
        args: &[&Expr],
    ) -> std::result::Result<Value, VerificationError> {
        let c = args[0].context();
        if args.iter().any(|e| !args[0].same_context(e)) {
            return Err(self.no_result(Evidence::Failed, "context mismatch"));
        }
        if args.iter().any(|e| e.needs_host()) {
            return Err(self.no_result(Evidence::Unsupported, "host objects are excluded"));
        }
        bela_engine::install_all();
        let op = bela_native::find(registration)
            .ok_or_else(|| self.no_result(Evidence::Failed, "missing native registration"))?;
        run_op(
            &Ctx::new(&c, &NativeHost),
            op,
            args.iter().map(|e| Value::Expr((*e).clone())).collect(),
            vec![],
        )
        .map_err(|e| {
            use bela_core::Error::{NotImplemented, NotImplementedObject, Unsupported};
            let level = match &e {
                bela_native::NativeError::Core(
                    Unsupported(_) | NotImplemented(_) | NotImplementedObject(_),
                ) => Evidence::Unsupported,
                _ => Evidence::Failed,
            };
            self.no_result(level, format!("native kernel: {e:?}"))
        })
    }
    pub(super) fn expression(
        &self,
        registration: &'static str,
        args: &[&Expr],
    ) -> std::result::Result<Expr, VerificationError> {
        match self.run(registration, args)? {
            Value::Expr(e) => Ok(e),
            _ => Err(self.no_result(Evidence::Unsupported, "result is not a scalar expression")),
        }
    }
    fn list(&self, value: Value) -> std::result::Result<Vec<Expr>, VerificationError> {
        match value {
            Value::Expr(e) => Ok(vec![e]),
            Value::List(items) => items
                .into_iter()
                .map(|v| match v {
                    Value::Expr(e) => Ok(e),
                    _ => Err(self.no_result(Evidence::Unsupported, "not a scalar solution list")),
                })
                .collect(),
            _ => Err(self.no_result(Evidence::Unsupported, "not a scalar solution list")),
        }
    }
}

// Cache checked claims, never producer results or answers to threshold requests.
// Keep it local to the thread and invalidate alongside context settings/memos.
struct Claim {
    id: &'static str,
    input: Expr,
    value: Expr,
    report: Report,
}
thread_local! {
    static CLAIMS: RefCell<(u64, VecDeque<Claim>)> = const { RefCell::new((0, VecDeque::new())) };
}
fn cached_claim(
    id: &'static str,
    input: &Expr,
    value: &Expr,
    check: impl FnOnce() -> Report,
) -> Report {
    let epoch = bela_core::build::memo_epoch();
    let cached = CLAIMS.with_borrow_mut(|(stored, entries)| {
        if *stored != epoch {
            entries.clear();
            *stored = epoch;
        }
        let i = entries.iter().position(|e| {
            e.id == id && e.input.same_context(input) && e.input == *input && e.value == *value
        })?;
        let item = entries.remove(i)?;
        let r = item.report.clone();
        entries.push_back(item);
        Some(r)
    });
    if let Some(r) = cached {
        return r;
    }
    let r = check();
    if matches!(r.0, Evidence::Proved | Evidence::Checked) {
        CLAIMS.with_borrow_mut(|(stored, entries)| {
            if *stored != epoch || bela_core::build::memo_epoch() != epoch {
                return;
            }
            if entries.len() >= 64 {
                entries.pop_front();
            }
            entries.push_back(Claim {
                id,
                input: input.clone(),
                value: value.clone(),
                report: r.clone(),
            });
        });
    }
    r
}

fn replay_trace(trace: &bela_result_traces::Trace, input: &Expr, value: &Expr) -> bool {
    if trace.original != *input || trace.result != *value || trace.truncated {
        return false;
    }
    let mut reached = HashSet::from([input.clone()]);
    // Local events aren't a chain. Connect only independently proven edges.
    for _ in 0..3 {
        for s in trace.steps.iter().take(128) {
            if reached.contains(&s.before)
                && !reached.contains(&s.after)
                && checks::check_exact_simplify(&s.before, &s.after)
            {
                reached.insert(s.after.clone());
            }
        }
        if reached.contains(value) {
            return true;
        }
    }
    false
}

type ClaimChecker = fn(&[&Expr], &Expr) -> Report;

fn declared_checker(d: &bela_operation_schema::Declaration) -> (&'static str, ClaimChecker) {
    use bela_operation_schema::{Checker, Unknown};
    match (d.checker, d.unknown) {
        (Checker::Greatestness, _) => ("greatest common divisor", |a, b| {
            match checks::check_gcd(a[0], a[1], b) {
                checks::Verdict::Unknown { reason } if reason.ends_with("claim contradicted") => {
                    (Evidence::Failed, reason.into(), None)
                }
                verdict => report(verdict),
            }
        }),
        (Checker::Reconstruct, Unknown::RejectOutsideDomain) => {
            ("factor reconstruction (not irreducibility)", |a, b| {
                report(checks::check_factor(a[0], b))
            })
        }
        (Checker::Differentiate, _) => ("local antiderivative", |a, b| {
            report(checks::check_integrate(a[0], a[1], b))
        }),
        (Checker::Reconstruct, Unknown::KeepInput) => ("equivalence", |a, b| equivalence(a[0], b)),
        // Extension declarations are dispatched before selecting a pilot checker.
        (Checker::None | Checker::ExtensionExact, _) => ("unspecified", |_, _| {
            (Evidence::Unsupported, "no checker declared".into(), None)
        }),
    }
}

/// Produce or independently check a candidate within the manifest's declared
/// domain. A supplied claim never launches the operation producer.
pub fn declared_evidence(
    operation: &str,
    args: &[&Expr],
    claim: Option<&Expr>,
    minimum: Evidence,
) -> Result<Expr> {
    let d = bela_operation_schema::declaration(operation).ok_or_else(|| {
        Request {
            op: "unknown",
            minimum,
            scope: "unspecified",
        }
        .no_result(Evidence::Unsupported, "unknown declaration")
    })?;
    if let Some(extension) = d.extension {
        return self::extension(d, extension, args, claim, minimum);
    }
    let (scope, check) = declared_checker(d);
    let req = Request {
        op: d.id,
        minimum,
        scope,
    };
    if d.id == "calculus.integrate"
        && let [input, x] = args
        && matches!(crate::admit(d, args), Err(crate::Error::UnsupportedDomain))
        && checks::admits_entire_integral(input, x)
    {
        let candidate = match claim {
            Some(r) => r.clone(),
            None => req.expression(d.legacy, args)?,
        };
        // `finish` compares the verdict with the requested minimum.
        let verdict = report(checks::check_diff(&candidate, x, input));
        return req.finish(candidate, vec![], verdict);
    }
    let (mut symbol, admitted) = crate::admit(d, args).map_err(|err| {
        let evidence = match err {
            crate::Error::UnsupportedDomain => Evidence::Unsupported,
            crate::Error::Budget => Evidence::Inconclusive,
            _ => Evidence::Failed,
        };
        req.no_result(evidence, err.to_string())
    })?;
    if !admitted {
        return if claim.is_none_or(|candidate| candidate == args[0]) {
            req.finish(
                args[0].clone(),
                vec![],
                (Evidence::Proved, "unchanged expression".into(), None),
            )
        } else {
            Err(req.no_result(Evidence::Unsupported, "outside the declaration domain"))
        };
    }
    if let Some(candidate) = claim {
        if !args[0].same_context(candidate) {
            return Err(req.no_result(Evidence::Failed, "context mismatch"));
        }
        let mut fuel = crate::NODES;
        let degree = crate::DEGREE
            + u32::from(d.domain == bela_operation_schema::Domain::PolynomialInSymbol);
        crate::polynomial(candidate, &mut symbol, &mut fuel, degree).map_err(|err| {
            let level = if matches!(err, crate::Error::Budget) {
                Evidence::Inconclusive
            } else {
                Evidence::Unsupported
            };
            req.no_result(level, err.to_string())
        })?;
        req.finish(candidate.clone(), vec![], check(args, candidate))
    } else {
        pilot(d.id, args, minimum)
    }
}

/// Reproduce the original `verified=True` producer, then derive receipt
/// evidence using the current independent checker rather than its old label.
pub fn legacy_verified_evidence(
    operation: &str,
    args: &[&Expr],
    minimum: Evidence,
) -> Result<Expr> {
    let d = bela_operation_schema::declaration(operation).ok_or_else(|| {
        Request {
            op: "unknown",
            minimum,
            scope: "unspecified",
        }
        .no_result(Evidence::Unsupported, "unknown declaration")
    })?;
    let (scope, _) = declared_checker(d);
    let request = Request {
        op: d.id,
        minimum,
        scope,
    };
    if args.len() != d.parameters.len() || args.is_empty() {
        return Err(request.no_result(Evidence::Failed, "incorrect argument count"));
    }
    if args.iter().any(|e| e.needs_host()) {
        return Err(request.no_result(Evidence::Unsupported, "host objects are excluded"));
    }
    let (value, _) = crate::execute(d.id, args, true).map_err(|err| {
        use crate::Error;
        let level = match err {
            Error::UnsupportedDomain => Evidence::Unsupported,
            Error::Budget => Evidence::Inconclusive,
            Error::Verification(level) => level,
            _ => Evidence::Failed,
        };
        request.no_result(level, err.to_string())
    })?;
    if d.id == "simplify.simplify" {
        check_equivalence_with_evidence(args[0], &value, minimum)
    } else {
        declared_evidence(d.id, args, Some(&value), minimum)
    }
}

pub(super) fn pilot(id: &'static str, args: &[&Expr], minimum: Evidence) -> Result<Expr> {
    let d = bela_operation_schema::declaration(id).expect("typed pilot operation");
    if let Some(extension) = d.extension {
        return self::extension(d, extension, args, None, minimum);
    }
    let (scope, check) = declared_checker(d);
    let request = Request {
        op: id,
        minimum,
        scope,
    };
    let value = request.expression(d.legacy, args)?;
    let r = if id == "polys.factor" || (id == "simplify.simplify" && args[0] != &value) {
        cached_claim(id, args[0], &value, || {
            // Don't run a traced producer on unsupported/sampled fragments.
            if id == "simplify.simplify"
                && checks::check_exact_simplify(args[0], &value)
                && let Ok(t) = bela_simplify::traces::simplify(&args[0].context(), args[0])
                && replay_trace(&t, args[0], &value)
            {
                return (
                    Evidence::Proved,
                    "exact-connected-result-trace".into(),
                    None,
                );
            }
            check(args, &value)
        })
    } else {
        check(args, &value)
    };
    request.finish(value, vec![], r)
}

// The extension seam accepts only canonical signed i64 expressions, not
// host callbacks, approximation, symbolic coercions or condition inference.
pub(super) fn extension(
    d: &bela_operation_schema::Declaration,
    hooks: bela_operation_schema::Extension,
    args: &[&Expr],
    claim: Option<&Expr>,
    minimum: Evidence,
) -> Result<Expr> {
    let request = Request {
        op: d.id,
        minimum,
        scope: hooks.claim,
    };
    let mut words = [0; bela_operation_schema::MAX_EXTENSION_ARGS];
    if args.is_empty() || args.len() != d.parameters.len() || args.len() > words.len() {
        return Err(request.no_result(Evidence::Failed, "invalid extension arity"));
    }
    if args
        .iter()
        .copied()
        .chain(claim)
        .any(|e| !args[0].same_context(e))
    {
        return Err(request.no_result(Evidence::Failed, "context mismatch"));
    }
    let as_word = |e: &Expr| {
        e.as_number()
            .and_then(|n| n.as_integer())
            .and_then(|n| n.to_i64())
    };
    let words = &mut words[..args.len()];
    for (slot, expr) in words.iter_mut().zip(args) {
        *slot = as_word(expr).ok_or_else(|| {
            request.no_result(
                Evidence::Unsupported,
                "expected exact signed 64-bit integer",
            )
        })?;
    }
    if !(hooks.admit)(words) {
        return Err(request.no_result(Evidence::Unsupported, hooks.condition));
    }
    let candidate = match claim {
        Some(value) => as_word(value).ok_or_else(|| {
            request.no_result(
                Evidence::Failed,
                "claim is not an exact signed 64-bit integer",
            )
        })?,
        None => (hooks.produce)(words)
            .ok_or_else(|| request.no_result(Evidence::Failed, "extension returned no result"))?,
    };
    if !(hooks.check)(words, candidate) {
        return Err(request.no_result(
            Evidence::Failed,
            "exact extension checker refuted the claim",
        ));
    }
    request.finish(
        args[0].context().integer(candidate),
        vec![],
        (
            Evidence::Proved,
            "exact fixed-width extension checker".into(),
            None,
        ),
    )
}

fn equivalence(input: &Expr, output: &Expr) -> Report {
    if input == output {
        return (Evidence::Proved, "unchanged expression".into(), None);
    }
    if checks::check_exact_simplify(input, output) {
        return (
            Evidence::Proved,
            "exact arithmetic and trigonometric normalization".into(),
            None,
        );
    }
    report(checks::check_simplify(input, output))
}

/// Independently verify scalar equivalence; does not run a simplifier.
pub fn check_equivalence_with_evidence(
    input: &Expr,
    claim: &Expr,
    minimum: Evidence,
) -> Result<Expr> {
    let req = Request {
        op: "equivalence",
        minimum,
        scope: "scalar equivalence",
    };
    if !input.same_context(claim) || input.needs_host() || claim.needs_host() {
        return Err(req.no_result(
            Evidence::Unsupported,
            "expected same-context native expressions",
        ));
    }
    req.finish(claim.clone(), vec![], equivalence(input, claim))
}

const DSOLVE_INPUT_NODES: usize = 256;
const DSOLVE_CLAIM_NODES: usize = 1024;
const DSOLVE_SEARCH_STEPS: usize = 256;
const DSOLVE_SAFETY_TIMEOUT: Duration = Duration::from_secs(60);

/// Additional operation-specific budgets for offline verification receipts.
/// Transport limits are set independently by the replay host.
pub fn verification_limits(operation: &str, producer: bool) -> Vec<(&'static str, u64)> {
    match operation {
        "simplify.full_simplify" if producer => {
            let o = Options::default();
            vec![
                ("full_simplify_nodes", o.nodes as u64),
                ("full_simplify_ms", o.timeout.as_millis() as u64),
            ]
        }
        "solvers.dsolve" => {
            let mut limits = vec![
                ("dsolve_input_nodes", DSOLVE_INPUT_NODES as u64),
                ("dsolve_claim_nodes", DSOLVE_CLAIM_NODES as u64),
            ];
            if producer {
                limits.push(("dsolve_search_steps", DSOLVE_SEARCH_STEPS as u64));
            }
            limits
        }
        "polys.gcd" | "polys.factor" | "calculus.integrate" | "simplify.simplify" => vec![
            ("pilot_polynomial_nodes", crate::NODES as u64),
            ("pilot_polynomial_degree", crate::DEGREE.into()),
            ("pilot_polynomial_coefficient_bits", crate::BITS),
        ],
        _ => vec![],
    }
}

/// Run native FullSimplify from the original expression, not from an unverified dialect seed.
pub fn full_simplify_with_evidence(input: &Expr, minimum: Evidence) -> Result<Expr> {
    let request = Request {
        op: "full_simplify",
        minimum,
        scope: "equivalence (including any Piecewise fallback)",
    };
    if input.needs_host() {
        return Err(request.no_result(Evidence::Unsupported, "host objects are excluded"));
    }
    bela_engine::install_all();
    let outcome = full_simplify(input, Options::default());
    if outcome.stop == Stop::Timeout {
        return Err(request.no_result(Evidence::Inconclusive, "emergency watchdog expired"));
    }
    let mut r = equivalence(input, &outcome.value);
    if r.0 == Evidence::Unsupported {
        // The producer found a rewrite, but no checker decided the complete
        // equivalence obligation. A partial trace is not a certificate.
        r.0 = Evidence::Inconclusive;
    }
    request.finish(outcome.value, vec![], r)
}

pub(super) fn residual(e: &Expr) -> Option<Expr> {
    if let Node::Compound(Compound::Equality, sides) = e.node() {
        let [l, r] = sides.as_ref() else {
            return None;
        };
        let c = e.context();
        let neg = c.intern(Node::Mul(vec![c.integer(-1), r.clone()].into()));
        Some(c.intern(Node::Add(vec![l.clone(), neg].into())))
    } else {
        Some(e.clone())
    }
}

/// Run native scalar solve. A proof covers the entire returned root set.
pub fn solve_with_evidence(
    equation: &Expr,
    variable: &Expr,
    minimum: Evidence,
) -> Result<Vec<Expr>> {
    solve_impl(equation, variable, None, minimum, false)
}

/// Check a claimed complete root set without running the solve producer.
pub fn check_solve_with_evidence(
    equation: &Expr,
    variable: &Expr,
    claims: &[Expr],
    minimum: Evidence,
) -> Result<Vec<Expr>> {
    solve_impl(equation, variable, Some(claims), minimum, false)
}

/// Return a native root candidate when the caller accepts incomplete evidence.
pub fn solve_candidate_with_evidence(
    equation: &Expr,
    variable: &Expr,
    minimum: Evidence,
) -> Result<Vec<Expr>> {
    solve_impl(equation, variable, None, minimum, true)
}

/// Produce a candidate directly for small affine equations over finite
/// parameters. The independent checker proves both domain and uniqueness;
/// this trial never publishes an unchecked root or a generic exceptional case.
fn native_affine_candidate(e: &Expr, x: &Expr) -> Option<Vec<Expr>> {
    let mut pending = vec![e];
    let mut fuel = 64usize;
    let mut symbolic = false;
    while let Some(part) = pending.pop() {
        fuel = fuel.checked_sub(1)?;
        match part.node() {
            Node::Symbol(_) => symbolic |= part != x,
            Node::Number(n) if n.is_exact() => {
                let q = n.to_big_rational()?;
                if q.numer().bits().max(q.denom().bits()) > 256 {
                    return None;
                }
            }
            Node::Add(_) | Node::Mul(_) => pending.extend(part.args()),
            _ => return None,
        }
    }
    if !symbolic {
        return None;
    }
    let c = x.context();
    let [a, b]: [Expr; 2] = c
        .linear_coeffs(e, std::slice::from_ref(x))?
        .try_into()
        .ok()?;
    if bela_core::assume::facts(&a).zero() != Some(false) {
        return None;
    }
    Some(vec![c.div(&c.neg(&b).ok()?, &a).ok()?])
}

fn solve_impl(
    equation: &Expr,
    variable: &Expr,
    claims: Option<&[Expr]>,
    minimum: Evidence,
    provisional: bool,
) -> Result<Vec<Expr>> {
    let request = Request {
        op: "solve",
        minimum,
        scope: "complete scalar root set",
    };
    if !matches!(variable.node(), Node::Symbol(_)) {
        return Err(request.no_result(Evidence::Unsupported, "expected a scalar solving symbol"));
    }
    if !equation.same_context(variable)
        || equation.needs_host()
        || variable.needs_host()
        || claims.is_some_and(|roots| {
            roots
                .iter()
                .any(|root| !root.same_context(variable) || root.needs_host())
        })
    {
        return Err(request.no_result(
            Evidence::Unsupported,
            "expected same-context native expressions",
        ));
    }
    let eq = residual(equation)
        .ok_or_else(|| request.no_result(Evidence::Unsupported, "expected a scalar equation"))?;
    if claims.is_none()
        && let Some(roots) = native_affine_candidate(&eq, variable)
        && let proof @ checks::Verdict::Complete {
            method: "finite-affine-nonzero-coefficient",
            ..
        } = checks::check_solve_set(&eq, variable, &roots)
    {
        return request.finish(roots, vec![], report(proof));
    }
    let roots = match claims {
        Some(roots) => roots.to_vec(),
        None => request.list(request.run("sympy.solvers.solvers.solve", &[equation, variable])?)?,
    };
    let real = checks::solving_domain(variable) == Some(checks::SolvingDomain::Real);
    let c = equation.context();
    let definedness =
        bela_solvers::solve::affine_denominator_conditions(&c, equation, variable, &[])
            .map_err(|e| request.no_result(Evidence::Unsupported, e.to_string()))?;
    let verdict = checks::check_solve_set(&eq, variable, &roots);
    let verdict = if matches!(verdict, checks::Verdict::Unknown { .. })
        && let Some(numerator) = remove_parameter_reciprocals(&c, &eq, variable, &definedness)
    {
        checks::check_solve_set(&numerator, variable, &roots)
    } else {
        verdict
    };
    let verdict = if real && matches!(verdict, checks::Verdict::Unknown { .. }) {
        checks::check_scalar_solveset(&eq, variable, &roots, true)
    } else {
        verdict
    };
    let r = report(verdict);
    // A list that is not provably complete is never a result, whatever the
    // requested minimum: `minimum_evidence` is a floor on the soundness of a
    // returned answer, not permission to return an incomplete one.
    if !provisional && r.0 != Evidence::Proved {
        let (achieved, method, certificate) = r;
        return Err(request.error((
            achieved,
            format!("the root list may be incomplete: {method}"),
            certificate,
        )));
    }
    let mut envelope = request.finish(roots, definedness.clone(), r)?;
    envelope.evidence_detail.definedness = definedness;
    Ok(envelope)
}

/// A reciprocal of a parameter symbol is finite and nonzero on the stated
/// finite-scalar input domain once its nonzero premise is in the envelope.
/// Remove only top-level factors with this exact proof; the checker still
/// independently checks the entire returned root set of the numerator.
fn remove_parameter_reciprocals(
    c: &bela_core::Context,
    eq: &Expr,
    variable: &Expr,
    premises: &[Expr],
) -> Option<Expr> {
    if premises.is_empty() || !matches!(eq.node(), Node::Mul(_)) {
        return None;
    }
    let mut factors = vec![];
    for f in eq.args() {
        if let Node::Pow([parameter, power]) = f.node()
            && matches!(parameter.node(), Node::Symbol(_))
            && parameter != variable
            && *power == c.int(-1)
            && let Ok(premise) = c.relational(Compound::Unequality, parameter, &c.zero())
            && premises.contains(&premise)
        {
            continue;
        }
        factors.push(f.clone());
    }
    (factors.len() != eq.args().len()).then(|| c.mul_(factors))
}

/// Run native scalar dsolve. Proof requires an exact derivative-only first-order
/// equation and an unrestricted additive integration constant.
pub fn dsolve_with_evidence(
    equation: &Expr,
    function: &Expr,
    minimum: Evidence,
) -> Result<Vec<Expr>> {
    dsolve_impl(equation, function, None, minimum)
}

/// Check supplied scalar ODE solutions without starting the solver.
pub fn check_dsolve_with_evidence(
    equation: &Expr,
    function: &Expr,
    claims: &[Expr],
    minimum: Evidence,
) -> Result<Vec<Expr>> {
    dsolve_impl(equation, function, Some(claims), minimum)
}

fn dsolve_impl(
    equation: &Expr,
    function: &Expr,
    claims: Option<&[Expr]>,
    minimum: Evidence,
) -> Result<Vec<Expr>> {
    let request = Request {
        op: "dsolve",
        minimum,
        scope: "general additive family for a derivative-only first-order ODE",
    };
    let Node::Apply(head, args) = function.node() else {
        return Err(request.no_result(
            Evidence::Unsupported,
            "expected an applied undefined function",
        ));
    };
    let [x] = args.as_ref() else {
        return Err(request.no_result(Evidence::Unsupported, "expected a scalar ODE"));
    };
    if !head.is_undefined() || !matches!(x.node(), Node::Symbol(_)) {
        return Err(request.no_result(
            Evidence::Unsupported,
            "expected an undefined function of a scalar symbol",
        ));
    }
    let exhausted =
        || request.no_result(Evidence::Inconclusive, "verified ODE work budget exhausted");
    if !equation.same_context(function)
        || equation.needs_host()
        || function.needs_host()
        || claims.is_some_and(|claims| {
            claims
                .iter()
                .any(|e| !e.same_context(function) || e.needs_host())
        })
    {
        return Err(request.no_result(
            Evidence::Unsupported,
            "expected same-context native expressions",
        ));
    }
    let c = x.context();
    let eq = residual(equation)
        .ok_or_else(|| request.no_result(Evidence::Unsupported, "expected an ODE residual"))?;
    // Don't launch open-ended classification on transcendental functions of
    // a dependent variable. This includes y' = cos(y). Constant/independent
    // transcendental coefficients remain eligible.
    if !ode_fragment_within_work(&eq, Some(function), DSOLVE_INPUT_NODES) {
        return Err(exhausted());
    }
    let solutions = if let Some(claims) = claims {
        claims.to_vec()
    } else {
        use bela_core::interrupt::{with_deadline, with_work_limit};
        // The clock is an emergency stop at native checkpoints only. It
        // neither downgrades a completed proof nor budgets the checker.
        let (produced, spent) = with_work_limit(DSOLVE_SEARCH_STEPS, || {
            with_deadline(Instant::now() + DSOLVE_SAFETY_TIMEOUT, || {
                request.run("sympy.solvers.ode.ode.dsolve", &[equation, function])
            })
        });
        if spent {
            return Err(exhausted());
        }
        request.list(produced?)?
    };
    let mut pairs = vec![(
        function.clone(),
        c.dummy(Some("verified_y"), &[], None)
            .expect("no assumptions"),
    )];
    let mut highest = 0;
    for order in 1..=6 {
        let Ok(d) = c.derivative(function, &[(x.clone(), c.integer(order))], false) else {
            break;
        };
        if bela_core::traverse::has(&eq, &d) {
            highest = order as usize;
        }
        pairs.push((
            d,
            c.dummy(Some("verified_jet"), &[], None)
                .expect("no assumptions"),
        ));
    }
    let r = if highest == 0 || solutions.is_empty() {
        (
            Evidence::Unsupported,
            "no explicit supported ODE solution or derivative order".into(),
            None,
        )
    } else {
        pairs.truncate(highest + 1);
        let eq = c.xreplace_pairs_pub(&eq, &pairs);
        let jet: Vec<_> = pairs.into_iter().map(|(_, j)| j).collect();
        let [solution] = solutions.as_slice() else {
            return Err(request.no_result(
                Evidence::Inconclusive,
                "expected one general additive family",
            ));
        };
        if !ode_fragment_within_work(solution, None, DSOLVE_CLAIM_NODES) {
            return Err(exhausted());
        }
        match solution.node() {
            Node::Compound(Compound::Equality, args) if args.len() == 2 && &args[0] == function => {
                let rhs = &args[1];
                let r = report(checks::check_dsolve(&eq, x, &jet, rhs, &[]));
                if r.0 == Evidence::Proved && !additive_family(&eq, x, &jet, rhs) {
                    (
                        Evidence::Inconclusive,
                        "exact residual does not establish an unrestricted general family".into(),
                        None,
                    )
                } else {
                    r
                }
            }
            _ => (
                Evidence::Inconclusive,
                "implicit or unsupported ODE family".into(),
                None,
            ),
        }
    };
    request.finish(solutions, vec![], r)
}

// Count expanded expression occurrences (not unique DAG nodes), without
// constructing a traversal stack larger than the budget.
fn ode_fragment_within_work(root: &Expr, dependent: Option<&Expr>, limit: usize) -> bool {
    let mut pending = vec![(root, false)];
    let mut fuel = limit;
    while let Some((expr, in_function)) = pending.pop() {
        fuel -= 1;
        if expr.args().len() > fuel - pending.len() || (in_function && dependent == Some(expr)) {
            return false;
        }
        let nested = in_function || matches!(expr.node(), Node::Func(..));
        pending.extend(expr.args().iter().map(|arg| (arg, nested)));
    }
    true
}

// A normalized y' = f(x) on an entire fragment fixes the derivative but
// leaves one additive constant. Verify that the candidate exposes precisely
// that freedom, without adding a constrained or multiplicative parameter.
fn additive_family(eq: &Expr, x: &Expr, jet: &[Expr], rhs: &Expr) -> bool {
    let [y, dy] = jet else { return false };
    let c = x.context();
    if bela_core::traverse::has(eq, y) {
        return false;
    }
    let forcing = c.xreplace_pairs_pub(eq, &[(dy.clone(), c.zero())]);
    if !checks::check_exact_simplify(eq, &(&forcing + dy)) {
        return false;
    }
    let bound = c.free_symbols(eq);
    let free = c.free_symbols(rhs);
    let mut added = free.iter().filter(|s| *s != x && !bound.contains(*s));
    let Some(k) = added.next() else { return false };
    let Node::Symbol(sym) = k.node() else {
        return false;
    };
    if added.next().is_some() || *k != c.symbol(sym.name()) {
        return false;
    }
    let base = c.xreplace_pairs_pub(rhs, &[(k.clone(), c.zero())]);
    checks::check_exact_simplify(rhs, &(&base + k))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bela_core::{Context, assume::Fact};

    #[test]
    fn cached_claim_reuses_only_bound_verified_endpoints() {
        let c = Context::new();
        let x = c.symbol("x");
        let y = c.symbol("y");
        let cold = || (Evidence::Checked, "sampled".into(), None);
        assert_eq!(cached_claim("test", &x, &y, cold).0, Evidence::Checked);
        assert_eq!(
            cached_claim("test", &x, &y, || panic!("cache miss")).0,
            Evidence::Checked
        );
        assert_eq!(
            cached_claim("test", &y, &x, || (
                Evidence::Inconclusive,
                "unknown".into(),
                None
            ))
            .0,
            Evidence::Inconclusive
        );
    }

    #[test]
    fn trace_replay_rejects_false_and_disconnected_edges() {
        use bela_result_traces::{Step, Trace};
        let c = Context::new();
        let x = c.symbol("x");
        let result = c.integer(1);
        let step = |before| Step {
            before,
            after: result.clone(),
            rule: "untrusted".into(),
            pass: "test".into(),
            conditions: vec![],
            parameters: vec![],
        };
        let mut trace = Trace {
            original: x.clone(),
            result: result.clone(),
            steps: vec![step(result.clone())],
            truncated: false,
        };
        assert!(!replay_trace(&trace, &x, &result));
        trace.steps.push(step(x.clone()));
        assert!(!replay_trace(&trace, &x, &result));
    }

    #[test]
    fn threshold_matrix_and_refutations_never_escape() {
        let request = |minimum| Request {
            op: "test",
            scope: "test",
            minimum,
        };
        for (i, achieved) in Evidence::ALL.into_iter().enumerate() {
            for (j, minimum) in Evidence::ALL.into_iter().enumerate() {
                let report = (achieved, "test".into(), None);
                let result = request(minimum).finish(42, vec![], report);
                assert_eq!(result.is_ok(), i != 4 && i <= j);
                if let Err(error) = result {
                    assert_eq!(error.achieved, achieved);
                    assert_eq!(error.minimum, minimum);
                }
            }
        }
        let c = Context::new();
        let x = c.symbol("x");
        let r = report(checks::check_factor(&x, &x.powi(2)));
        let e = request(Evidence::Failed).finish(x, vec![], r).unwrap_err();
        assert_eq!(e.achieved, Evidence::Failed);
        assert!(matches!(
            e.certificate.as_deref(),
            Some(Certificate::Points(checks::Verdict::Refuted { .. }))
        ));
    }

    #[test]
    fn checker_and_threshold_integration() {
        let c = Context::new();
        let x = c.symbol_with("x", &[(Fact::Positive, true)]).unwrap();
        assert_eq!(
            crate::factor::with_minimum_evidence(&(x.powi(2) - 1), Evidence::Proved)
                .unwrap()
                .evidence,
            Evidence::Proved
        );
        // A positive symbol does not bring a reciprocal into the admitted
        // polynomial or entire-function grammars. No audited integration
        // checker applies, so the request is unsupported, not inconclusive.
        let recip = c.one() / &x;
        assert_eq!(
            crate::integrate::with_minimum_evidence(&recip, &x, Evidence::Checked)
                .unwrap_err()
                .achieved,
            Evidence::Unsupported
        );
        let t = c.symbol("t");
        assert_eq!(
            solve_with_evidence(&(t.powi(2) - 1), &t, Evidence::Proved)
                .unwrap()
                .result
                .len(),
            2
        );
        assert_eq!(
            solve_with_evidence(&(t.powi(2) - 2), &t, Evidence::Proved)
                .unwrap()
                .result
                .len(),
            2
        );
    }
}
