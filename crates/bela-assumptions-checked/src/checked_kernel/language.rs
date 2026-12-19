//! Rich fact syntax, independent of inference support. No strings, callbacks,
//! floating-point endpoints or host addresses occur in logical statements.
//! Bound variables use de Bruijn indices (zero is the innermost binder), as in
//! a Lean expression. Expression/function subjects are arena-local binders.

use super::context::{Origin, Revisions, Snapshot, SnapshotId};
use super::facts::{Literal, Subject, Universe};
use num_rational::BigRational;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Domain {
    #[default]
    Unspecified,
    Integer,
    Rational,
    Real,
    Complex,
    ExtendedReal,
    ExtendedComplex,
}
impl Domain {
    fn ordered(self) -> bool {
        matches!(
            self,
            Self::Integer | Self::Rational | Self::Real | Self::ExtendedReal
        )
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum BranchConvention {
    #[default]
    Unspecified,
    PrincipalComplex,
    RealOnly,
}
/// Preferences are not membership assertions about every term in the context.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct DomainContext {
    pub(crate) preferred: Domain,
    pub(crate) branch: BranchConvention,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Function {
    pub(crate) identity: Subject,
    pub(crate) arguments: Vec<Domain>,
    pub(crate) result: Domain,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Term {
    Subject(Subject),
    Bound(u32),
    Rational(BigRational),
    Apply {
        function: Function,
        arguments: Vec<Term>,
    },
    Abs(Box<Term>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Relation {
    Equal,
    NotEqual,
    Less,
    LessEqual,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Endpoint {
    NegativeInfinity,
    Exact(BigRational),
    /// Algebraic/symbolic endpoints retain a term; ordering needs a certificate.
    Term(Term),
    PositiveInfinity,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Interval {
    pub(crate) domain: Domain,
    pub(crate) lower: Endpoint,
    pub(crate) upper: Endpoint,
    pub(crate) lower_closed: bool,
    pub(crate) upper_closed: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Region {
    Domain(Domain),
    Interval(Interval),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Monotonicity {
    Increasing,
    Decreasing,
    Nondecreasing,
    Nonincreasing,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum FunctionFact {
    Monotone {
        direction: Monotonicity,
        on: Interval,
    },
    Periodic {
        period: Term,
        on: Domain,
    },
    Bounded {
        on: Region,
        image: Interval,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum FactAtom {
    Scalar(Literal),
    Member {
        term: Term,
        domain: Domain,
    },
    Relation {
        relation: Relation,
        left: Term,
        right: Term,
        domain: Domain,
    },
    Bounds {
        term: Term,
        interval: Interval,
    },
    /// Integrality is a separate obligation; syntax never silently asserts it.
    Divides {
        divisor: Term,
        dividend: Term,
    },
    Congruent {
        left: Term,
        right: Term,
        modulus: Term,
    },
    Function {
        function: Function,
        fact: FunctionFact,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Formula {
    True,
    False,
    Atom(Box<FactAtom>),
    Not(Box<Formula>),
    And(Vec<Formula>),
    Or(Vec<Formula>),
    Implies {
        premise: Box<Formula>,
        conclusion: Box<Formula>,
    },
    ForAll {
        domain: Domain,
        body: Box<Formula>,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct StructuredFact {
    pub(crate) formula: Formula,
    pub(crate) origin: Origin,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SyntaxError {
    ForeignSubject,
    UnboundVariable,
    Arity,
    UnorderedDomain,
    UnspecifiedDomain,
    InvalidInterval,
    InvalidNumber,
    ResourceLimit,
}

/// Validation checks ownership, binding and well-formedness, NOT mathematical
/// truth. In particular a period/modulus still needs nonzero/integer obligations.
struct Validator<'a> {
    universe: &'a Universe,
    remaining: usize,
}
impl Validator<'_> {
    fn tick(&mut self, depth: usize) -> Result<(), SyntaxError> {
        if depth > 64 || self.remaining == 0 {
            return Err(SyntaxError::ResourceLimit);
        }
        self.remaining -= 1;
        Ok(())
    }
    fn subject(&self, subject: Subject) -> Result<(), SyntaxError> {
        if self.universe.owns(subject) {
            Ok(())
        } else {
            Err(SyntaxError::ForeignSubject)
        }
    }
    fn rational(&self, value: &BigRational) -> Result<(), SyntaxError> {
        if value.numer().bits() > 16384 || value.denom().bits() > 16384 {
            return Err(SyntaxError::ResourceLimit);
        }
        if value.denom() <= &0.into() {
            return Err(SyntaxError::InvalidNumber);
        }
        let reduced = value.reduced();
        if reduced.numer() != value.numer() || reduced.denom() != value.denom() {
            return Err(SyntaxError::InvalidNumber);
        }
        Ok(())
    }
    fn function(&mut self, function: &Function) -> Result<(), SyntaxError> {
        self.subject(function.identity)?;
        if function.arguments.len() > 4096 {
            return Err(SyntaxError::ResourceLimit);
        }
        if function
            .arguments
            .iter()
            .chain([&function.result])
            .any(|d| *d == Domain::Unspecified)
        {
            return Err(SyntaxError::UnspecifiedDomain);
        }
        Ok(())
    }
    fn term(&mut self, term: &Term, bound: u32, depth: usize) -> Result<(), SyntaxError> {
        self.tick(depth)?;
        match term {
            Term::Subject(s) => self.subject(*s),
            Term::Bound(index) if *index >= bound => Err(SyntaxError::UnboundVariable),
            Term::Bound(_) => Ok(()),
            Term::Rational(value) => self.rational(value),
            Term::Abs(t) => self.term(t, bound, depth + 1),
            Term::Apply {
                function,
                arguments,
            } => {
                self.function(function)?;
                if arguments.len() != function.arguments.len() {
                    return Err(SyntaxError::Arity);
                }
                for argument in arguments {
                    self.term(argument, bound, depth + 1)?;
                }
                Ok(())
            }
        }
    }
    fn interval(
        &mut self,
        interval: &Interval,
        bound: u32,
        depth: usize,
    ) -> Result<(), SyntaxError> {
        if !interval.domain.ordered() {
            return Err(SyntaxError::UnorderedDomain);
        }
        if interval.domain != Domain::ExtendedReal
            && (matches!(interval.lower, Endpoint::PositiveInfinity)
                || matches!(interval.upper, Endpoint::NegativeInfinity)
                || (matches!(interval.lower, Endpoint::NegativeInfinity) && interval.lower_closed)
                || (matches!(interval.upper, Endpoint::PositiveInfinity) && interval.upper_closed))
        {
            return Err(SyntaxError::InvalidInterval);
        }
        if (matches!(interval.lower, Endpoint::PositiveInfinity)
            && !matches!(interval.upper, Endpoint::PositiveInfinity))
            || (matches!(interval.upper, Endpoint::NegativeInfinity)
                && !matches!(interval.lower, Endpoint::NegativeInfinity))
            || (interval.lower == interval.upper
                && (!interval.lower_closed || !interval.upper_closed))
        {
            return Err(SyntaxError::InvalidInterval);
        }
        if let (Endpoint::Exact(a), Endpoint::Exact(b)) = (&interval.lower, &interval.upper)
            && (a > b || (a == b && (!interval.lower_closed || !interval.upper_closed)))
        {
            return Err(SyntaxError::InvalidInterval);
        }
        for endpoint in [&interval.lower, &interval.upper] {
            match endpoint {
                Endpoint::Term(term) => self.term(term, bound, depth + 1)?,
                Endpoint::Exact(value) => self.rational(value)?,
                _ => (),
            }
        }
        Ok(())
    }
    fn formula(&mut self, formula: &Formula, bound: u32, depth: usize) -> Result<(), SyntaxError> {
        self.tick(depth)?;
        match formula {
            Formula::True | Formula::False => Ok(()),
            Formula::Not(f) => self.formula(f, bound, depth + 1),
            Formula::And(fs) | Formula::Or(fs) => {
                for f in fs {
                    self.formula(f, bound, depth + 1)?;
                }
                Ok(())
            }
            Formula::Implies {
                premise,
                conclusion,
            } => {
                self.formula(premise, bound, depth + 1)?;
                self.formula(conclusion, bound, depth + 1)
            }
            Formula::ForAll { domain, body } => {
                if *domain == Domain::Unspecified {
                    return Err(SyntaxError::UnspecifiedDomain);
                }
                self.formula(body, bound + 1, depth + 1)
            }
            Formula::Atom(atom) => match atom.as_ref() {
                FactAtom::Scalar(l) => self.subject(l.atom.subject),
                FactAtom::Member { term, domain } => {
                    if *domain == Domain::Unspecified {
                        return Err(SyntaxError::UnspecifiedDomain);
                    }
                    self.term(term, bound, depth + 1)
                }
                FactAtom::Relation {
                    relation,
                    left,
                    right,
                    domain,
                } => {
                    if *domain == Domain::Unspecified {
                        return Err(SyntaxError::UnspecifiedDomain);
                    }
                    if matches!(relation, Relation::Less | Relation::LessEqual) && !domain.ordered()
                    {
                        return Err(SyntaxError::UnorderedDomain);
                    }
                    self.term(left, bound, depth + 1)?;
                    self.term(right, bound, depth + 1)
                }
                FactAtom::Divides {
                    divisor: left,
                    dividend: right,
                }
                | FactAtom::Congruent { left, right, .. } => {
                    self.term(left, bound, depth + 1)?;
                    self.term(right, bound, depth + 1)?;
                    if let FactAtom::Congruent { modulus, .. } = atom.as_ref() {
                        self.term(modulus, bound, depth + 1)?;
                    }
                    Ok(())
                }
                FactAtom::Bounds { term, interval } => {
                    self.term(term, bound, depth + 1)?;
                    self.interval(interval, bound, depth + 1)
                }
                FactAtom::Function { function, fact } => {
                    self.function(function)?;
                    if function.arguments.len() != 1 {
                        return Err(SyntaxError::Arity);
                    }
                    match fact {
                        FunctionFact::Monotone { on, .. } => {
                            if !function.arguments[0].ordered() || !function.result.ordered() {
                                return Err(SyntaxError::UnorderedDomain);
                            }
                            self.interval(on, bound, depth + 1)
                        }
                        FunctionFact::Periodic { period, on } => {
                            if *on == Domain::Unspecified {
                                return Err(SyntaxError::UnspecifiedDomain);
                            }
                            self.term(period, bound, depth + 1)
                        }
                        FunctionFact::Bounded { on, image } => {
                            if let Region::Interval(i) = on {
                                self.interval(i, bound, depth + 1)?;
                            }
                            if matches!(on, Region::Domain(Domain::Unspecified)) {
                                return Err(SyntaxError::UnspecifiedDomain);
                            }
                            if !function.result.ordered() {
                                return Err(SyntaxError::UnorderedDomain);
                            }
                            self.interval(image, bound, depth + 1)
                        }
                    }
                }
            },
        }
    }
}
impl Formula {
    pub(crate) fn atom(atom: FactAtom) -> Self {
        Self::Atom(Box::new(atom))
    }
    pub(crate) fn validate(&self, universe: &Universe) -> Result<(), SyntaxError> {
        Validator {
            universe,
            remaining: 4096,
        }
        .formula(self, 0, 0)
    }
}

/// Statuses are separate: local validity never implies existence or completeness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ObligationStatus {
    Unresolved,
    Established,
    Refuted,
}
#[derive(Clone, Debug)]
pub(crate) struct ProofDependency {
    pub(crate) context: Snapshot,
    pub(crate) certificate: super::proof::Certificate,
}
impl ProofDependency {
    pub(crate) fn replay(
        &self,
        limits: super::proof::Limits,
    ) -> Result<super::proof::Checked, super::proof::CheckError> {
        super::proof::check(&self.context, &self.certificate, limits)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ConditionalResult<T> {
    pub(crate) value: T,
    pub(crate) statement: Formula,
    pub(crate) guard: Formula,
    pub(crate) obligations: Vec<Formula>,
    pub(crate) snapshot: SnapshotId,
    /// Keep the arena/premises alive after lexical scope exit for later replay.
    pub(crate) context: Snapshot,
    pub(crate) revisions: Revisions,
    pub(crate) domains: DomainContext,
    /// Candidate dependencies are retained for replay, not trusted proof-ID promises.
    /// They do NOT certify statement/guard until a matching theorem checker is added.
    pub(crate) dependencies: Vec<ProofDependency>,
    pub(crate) feasibility: ObligationStatus,
    pub(crate) completeness: ObligationStatus,
}
impl<T> ConditionalResult<T> {
    pub(crate) fn pending(
        value: T,
        snapshot: &Snapshot,
        statement: Formula,
        guard: Formula,
        obligations: Vec<Formula>,
    ) -> Result<Self, SyntaxError> {
        for formula in [&statement, &guard].into_iter().chain(&obligations) {
            formula.validate(snapshot.universe())?;
        }
        Ok(Self {
            value,
            statement,
            guard,
            obligations,
            snapshot: snapshot.id(),
            context: snapshot.clone(),
            revisions: snapshot.revisions(),
            domains: snapshot.domains(),
            dependencies: Vec::new(),
            feasibility: ObligationStatus::Unresolved,
            completeness: ObligationStatus::Unresolved,
        })
    }
    // Deliberately no `is_proven`/unchecked validity flag. Rich syntax is not an
    // admitted theorem. The present checker only verifies its unary fragment.
}
