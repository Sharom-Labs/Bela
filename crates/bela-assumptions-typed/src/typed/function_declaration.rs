//! Native abstract functions: validate lower bounds and retain declared facts.
//!
//! No symmetry, periodicity or other fact rewrites live here. A head carries
//! its domain, codomain, regularity and other declarations independently of
//! its arguments, so an application can retain its input obligations without
//! printing them or confusing them with mathematical operands.
use std::any::Any;
use std::collections::BTreeSet;

use bela_core::assume::{Fact, ask};
use bela_core::function::{FunctionDef, FunctionHead};
use bela_core::{Compound, Context, Error, Expr, Integer, Node, Result};

use super::domain_facts;

macro_rules! names {
    ($enum:ident { $($variant:ident => $name:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
        pub enum $enum { $($variant),+ }
        impl $enum {
            pub fn parse(s: &str) -> Result<Self> {
                match s {
                    $($name => Ok(Self::$variant),)+
                    _ => Err(Error::InvalidArgument(format!("invalid {} value {s:?}", stringify!($enum)))),
                }
            }
            pub fn name(self) -> &'static str {
                match self { $(Self::$variant => $name,)+ }
            }
        }
    };
}

names! { RegularityLevel {
    Any => "any", Measurable => "measurable", LocallyIntegrable => "locally_integrable",
    PiecewiseContinuous => "piecewise_continuous", BoundedVariation => "bounded_variation",
    Continuous => "continuous", Lipschitz => "lipschitz", LocallyLipschitz => "locally_lipschitz",
    AbsolutelyContinuous => "absolutely_continuous", Differentiable => "differentiable",
    PiecewiseSmooth => "piecewise_smooth", Smooth => "smooth", Analytic => "analytic",
    Holomorphic => "holomorphic", Meromorphic => "meromorphic", Entire => "entire",
} }

names! { Symmetry { Even => "even", Odd => "odd" } }
names! { Monotonicity {
    NonDecreasing => "non_decreasing", StrictlyIncreasing => "strictly_increasing",
    NonIncreasing => "non_increasing", StrictlyDecreasing => "strictly_decreasing",
} }
names! { Convexity {
    Convex => "convex", StrictlyConvex => "strictly_convex", Concave => "concave",
    StrictlyConcave => "strictly_concave",
} }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegularityBound {
    Level(RegularityLevel),
    ContinuousOrder(Integer),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Regularity {
    declared: Vec<RegularityBound>,
    levels: BTreeSet<RegularityLevel>,
    continuous_order: Option<Integer>,
}

impl Regularity {
    pub fn new(declared: Vec<RegularityBound>) -> Result<Self> {
        use RegularityLevel as R;
        let mut levels = BTreeSet::from([R::Any]);
        let mut order = None;
        for bound in &declared {
            match bound {
                RegularityBound::Level(level) => {
                    levels.insert(*level);
                }
                RegularityBound::ContinuousOrder(k) => {
                    if k.is_negative() {
                        return Err(Error::InvalidArgument(
                            "regularity order must be nonnegative".into(),
                        ));
                    }
                    order =
                        Some(order.map_or_else(|| k.clone(), |old: Integer| old.max(k.clone())));
                }
            }
        }
        if let Some(k) = &order {
            levels.insert(R::Continuous);
            if !k.is_zero() {
                levels.extend([R::Differentiable, R::LocallyLipschitz]);
            }
        }
        let implications: &[(R, &[R])] = &[
            (R::Entire, &[R::Holomorphic]),
            (R::Holomorphic, &[R::Meromorphic, R::Analytic]),
            (R::Analytic, &[R::Smooth]),
            (
                R::Smooth,
                &[R::PiecewiseSmooth, R::Differentiable, R::LocallyLipschitz],
            ),
            (R::PiecewiseSmooth, &[R::PiecewiseContinuous]),
            (
                R::Lipschitz,
                &[R::LocallyLipschitz, R::AbsolutelyContinuous],
            ),
            (R::Differentiable, &[R::Continuous]),
            (R::LocallyLipschitz, &[R::Continuous]),
            (R::AbsolutelyContinuous, &[R::Continuous]),
            (R::Continuous, &[R::PiecewiseContinuous]),
            (
                R::PiecewiseContinuous,
                &[R::Measurable, R::LocallyIntegrable],
            ),
            (R::BoundedVariation, &[R::Measurable, R::LocallyIntegrable]),
            (R::LocallyIntegrable, &[R::Measurable]),
        ];
        loop {
            let previous = levels.len();
            for (given, implied) in implications {
                if levels.contains(given) {
                    levels.extend(*implied);
                }
            }
            if previous == levels.len() {
                break;
            }
        }
        Ok(Self {
            declared,
            levels,
            continuous_order: order,
        })
    }

    pub fn declared(&self) -> &[RegularityBound] {
        &self.declared
    }
    pub fn levels(&self) -> impl Iterator<Item = RegularityLevel> + '_ {
        self.levels.iter().copied()
    }
    /// Largest explicitly known finite differentiability order; `None` also
    /// covers declarations that do not even imply continuity. `Smooth` in
    /// `levels()` expresses all orders rather than a finite bound.
    pub fn continuous_order(&self) -> Option<Integer> {
        self.continuous_order.clone().or_else(|| {
            self.levels
                .contains(&RegularityLevel::Continuous)
                .then(|| Integer::from(0))
        })
    }
    pub fn guarantees_continuous_order(&self, k: &Integer) -> bool {
        !k.is_negative()
            && (self.levels.contains(&RegularityLevel::Smooth)
                || (k.is_zero() && self.levels.contains(&RegularityLevel::Continuous))
                || self.continuous_order.as_ref().is_some_and(|m| m >= k))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FunctionFacts {
    pub symmetry: Option<Symmetry>,
    pub period: Option<Expr>,
    pub antiperiod: Option<Expr>,
    pub monotonicity: Option<Monotonicity>,
    pub convexity: Option<Convexity>,
    pub injective: Option<bool>,
    pub support: Option<Expr>,
    pub bounded: Option<bool>,
    pub conjugate_symmetric: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunctionDeclaration {
    pub domain: Expr,
    pub codomain: Expr,
    pub regularity: Regularity,
    pub facts: FunctionFacts,
    factors: Vec<Expr>,
    induced_period: Option<Expr>,
}

fn contradiction(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}

fn zero_element(c: &Context, set: &Expr) -> Expr {
    if matches!(set.node(), Node::Compound(Compound::ProductSet, _)) {
        c.tuple_(
            set.args()
                .iter()
                .map(|factor| zero_element(c, factor))
                .collect(),
        )
    } else {
        c.zero()
    }
}

fn contains(c: &Context, set: &Expr, value: &Expr) -> Result<Option<bool>> {
    match c.set_contains(set, value) {
        Ok(cnd) if bela_core::set_node::is_true(&cnd) => return Ok(Some(true)),
        Ok(cnd) if bela_core::set_node::is_false(&cnd) => return Ok(Some(false)),
        Ok(_) | Err(Error::NotImplemented(_) | Error::Unsupported(_)) => (),
        Err(err) => return Err(err),
    }
    if let Node::Symbol(symbol) = value.node()
        && let Some(declared) = symbol.declared_domain()
        && let Ok(overlap) = c.intersect2(&c.import(declared)?, set)
        && c.set_is_empty(&overlap) == Ok(Some(true))
    {
        return Ok(Some(false));
    }
    Ok(None)
}

// One distinct pair x, -x is sufficient to refute even + injective.
// Require a certificate for a pair; never reject just because symmetry is
// possible. The midpoint-to-boundary witness also covers tiny intervals.
fn nonzero_pair(c: &Context, set: &Expr) -> Result<bool> {
    if matches!(set.node(), Node::Compound(Compound::ProductSet, _)) {
        let mut distinct = false;
        for factor in set.args() {
            let pair = nonzero_pair(c, factor)?;
            if !pair && contains(c, factor, &zero_element(c, factor))? != Some(true) {
                return Ok(false);
            }
            distinct |= pair;
        }
        return Ok(distinct);
    }
    let mut points = vec![c.one(), c.half()];
    let mut pending = vec![set];
    for _ in 0..64 {
        let Some(part) = pending.pop() else { break };
        if let Some(i) = c.iv(part) {
            points.push(c.div_(&i.end, &c.integer(2)));
            points.push(c.div_(&i.start, &c.integer(2)));
            points.push(c.div_(&c.add_(vec![i.start, i.end]), &c.integer(2)));
        }
        match part.node() {
            Node::Compound(Compound::FiniteSet, xs) => points.extend(xs.iter().take(64).cloned()),
            Node::Compound(Compound::Union | Compound::Intersection | Compound::Complement, xs) => {
                pending.extend(xs.iter().take(64));
            }
            _ => (),
        }
    }
    for value in points {
        if ask(&value, Fact::Zero) != Some(false) || ask(&value, Fact::Finite) != Some(true) {
            continue;
        }
        if contains(c, set, &value)? == Some(true)
            && contains(c, set, &c.neg_(&value))? == Some(true)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn validate_set(c: &Context, name: &str, set: &Expr) -> Result<()> {
    c.check(set)?;
    if !bela_core::set_node::is_set(set) || set.needs_host() {
        return Err(Error::Type(format!("{name} must be a native set")));
    }
    Ok(())
}

fn nonempty_set(c: &Context, name: &str, set: &Expr) -> Result<Vec<(Fact, bool)>> {
    validate_set(c, name, set)?;
    match c.set_is_empty(set) {
        Ok(Some(true)) => return Err(contradiction(format!("empty function {name}: {set}"))),
        Ok(_) | Err(Error::NotImplemented(_) | Error::Unsupported(_)) => (),
        Err(err) => return Err(err),
    }
    // The scalar projection can prove additional empty intersections or
    // infer codomain facts. Nonprojectable sets are still valid declarations.
    match domain_facts(c, set) {
        Ok(facts) => Ok(facts),
        Err(Error::Unsupported(_) | Error::NotImplemented(_)) => Ok(Vec::new()),
        Err(Error::InvalidArgument(_)) => {
            Err(contradiction(format!("empty function {name}: {set}")))
        }
        Err(err) => Err(err),
    }
}

impl FunctionDeclaration {
    pub fn declare(
        c: &Context,
        name: &str,
        domain: Expr,
        codomain: Expr,
        regularity: Regularity,
        facts: FunctionFacts,
    ) -> Result<FunctionHead> {
        if name.trim().is_empty() {
            return Err(contradiction("Function needs a nonempty name"));
        }
        nonempty_set(c, "domain", &domain)?;
        let factors = if matches!(domain.node(), Node::Compound(Compound::ProductSet, _)) {
            for factor in domain.args() {
                nonempty_set(c, "domain factor", factor)?;
            }
            domain.args().to_vec()
        } else {
            vec![domain.clone()]
        };
        let given = nonempty_set(c, "codomain", &codomain)?;
        for (name, value) in [("period", &facts.period), ("antiperiod", &facts.antiperiod)] {
            if let Some(value) = value {
                c.check(value)?;
                if value.needs_host() || ask(value, Fact::Commutative) != Some(true) {
                    return Err(Error::Type(format!("{name} must be a native scalar")));
                }
                if ask(value, Fact::Zero) == Some(true)
                    || ask(value, Fact::Complex) == Some(false)
                    || ask(value, Fact::Finite) == Some(false)
                {
                    return Err(contradiction(format!(
                        "{name} must be a finite nonzero scalar"
                    )));
                }
            }
        }
        if let Some(support) = &facts.support {
            validate_set(c, "support", support)?
        }
        if (facts.period.is_some() || facts.antiperiod.is_some())
            && matches!(
                facts.monotonicity,
                Some(Monotonicity::StrictlyIncreasing | Monotonicity::StrictlyDecreasing)
            )
        {
            return Err(contradiction("period contradicts strict monotonicity"));
        }
        let codomain_excludes_zero = (facts.symmetry == Some(Symmetry::Odd)
            || facts.support.is_some())
            && contains(c, &codomain, &zero_element(c, &codomain))? == Some(false);
        if facts.symmetry == Some(Symmetry::Odd) && codomain_excludes_zero {
            let mut contains_origin = true;
            for part in &factors {
                contains_origin &= contains(c, part, &zero_element(c, part))? == Some(true);
            }
            if contains_origin {
                return Err(contradiction(
                    "odd symmetry requires 0 in the codomain when 0 is in the domain",
                ));
            }
        }
        if facts.symmetry == Some(Symmetry::Even)
            && facts.injective == Some(true)
            && nonzero_pair(c, &domain)?
        {
            return Err(contradiction(
                "even symmetry and injective contradict on a domain with opposite inputs",
            ));
        }
        if codomain_excludes_zero
            && let Some(support) = &facts.support
            && c.set_is_subset(&domain, support)? == Some(false)
        {
            return Err(contradiction(
                "support requires 0 in the codomain outside the support",
            ));
        }
        let induced_period = facts
            .antiperiod
            .as_ref()
            .map(|p| c.mul_(vec![c.integer(2), p.clone()]));
        let arity = factors.len();
        let spec = Self {
            domain,
            codomain,
            regularity,
            facts,
            factors,
            induced_period,
        };
        let head = FunctionHead::undefined_with_def(name, Some(&[arity]), &given, Box::new(spec))?;
        c.register_native_function(
            head,
            |a, b| Self::of(a) == Self::of(b),
            |h| format!("user function {:?}", Self::of(h)),
        )
    }

    pub fn of(head: &FunctionHead) -> Option<&Self> {
        head.native_declaration()?.downcast_ref()
    }
    pub fn induced_period(&self) -> Option<&Expr> {
        self.induced_period.as_ref()
    }
}

impl FunctionDef for FunctionDeclaration {
    fn is_native(&self) -> bool {
        true
    }
    fn native_declaration(&self) -> Option<&(dyn Any + Send + Sync)> {
        Some(self)
    }

    fn input_conditions(&self, c: &Context, args: &[Expr]) -> Result<Vec<Expr>> {
        if args.len() != self.factors.len() {
            return Err(contradiction(
                "argument count does not match the declared domain",
            ));
        }
        let mut conditions = Vec::new();
        for (i, (arg, domain)) in args.iter().zip(&self.factors).enumerate() {
            let domain = c.import(domain)?;
            match contains(c, &domain, arg)? {
                Some(true) => (),
                Some(false) => {
                    return Err(contradiction(format!(
                        "argument {} ({arg}) is outside the function domain {domain}",
                        i + 1
                    )));
                }
                None => conditions
                    .push(c.logic_unevaluated(Compound::Contains, vec![arg.clone(), domain])?),
            }
        }
        Ok(conditions)
    }
}

/// Recover input-definedness from the recorded application heads and terms.
/// Imported and substituted expressions use their actual current arguments.
pub fn declaration_conditions(c: &Context, e: &Expr) -> Result<Vec<Expr>> {
    c.check(e)?;
    let mut out = Vec::new();
    let mut seen = bela_core::hash::ExprSet::default();
    for node in bela_core::traverse::post_order(std::slice::from_ref(e)) {
        if let Node::Apply(head, args) = node.node()
            && FunctionDeclaration::of(head).is_some()
        {
            for condition in head.input_conditions(c, args)? {
                if seen.insert(condition.clone()) {
                    out.push(condition);
                }
            }
        }
    }
    Ok(out)
}
