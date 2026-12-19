//! Structural proofs for formula matrices. No result is inferred from samples.
use super::*;
use bela_core::build::piecewise::pair;

#[derive(Clone, Copy)]
pub(super) struct Window {
    pub low: i64,
    pub high: i64,
}

impl Window {
    // Offsets of matrices with machine-sized dimensions never reach either
    // endpoint; this also makes strict comparisons safe at the extremes.
    pub const ALL: Self = Self {
        low: i64::MIN + 1,
        high: i64::MAX - 1,
    };
    const EMPTY: Self = Self { low: 1, high: 0 };

    pub fn contains(self, k: i64) -> bool {
        self.low <= k && k <= self.high
    }

    fn union(self, other: Self) -> Self {
        if self.low > self.high {
            return other;
        }
        if other.low > other.high {
            return self;
        }
        Self {
            low: self.low.min(other.low),
            high: self.high.max(other.high),
        }
    }

    fn clip(self, kind: Compound, k: i64, yes: bool) -> Self {
        use Compound::*;
        match (kind, yes) {
            (Equality, true) | (Unequality, false) => {
                if self.contains(k) {
                    Self { low: k, high: k }
                } else {
                    Self::EMPTY
                }
            }
            (Equality, false) | (Unequality, true) if k == self.low => Self {
                low: k.saturating_add(1),
                ..self
            },
            (Equality, false) | (Unequality, true) if k == self.high => Self {
                high: k.saturating_sub(1),
                ..self
            },
            (StrictLessThan, true) | (GreaterThan, false) => Self {
                high: self.high.min(k.saturating_sub(1)),
                ..self
            },
            (LessThan, true) | (StrictGreaterThan, false) => Self {
                high: self.high.min(k),
                ..self
            },
            (StrictGreaterThan, true) | (LessThan, false) => Self {
                low: self.low.max(k.saturating_add(1)),
                ..self
            },
            (GreaterThan, true) | (StrictLessThan, false) => Self {
                low: self.low.max(k),
                ..self
            },
            _ => self,
        }
    }
}

fn integer(e: &Expr) -> Option<i64> {
    match e.as_number()? {
        Number::Integer(i) => i.to_i64(),
        _ => None,
    }
}

fn reverse(kind: Compound) -> Compound {
    use Compound::*;
    match kind {
        StrictLessThan => StrictGreaterThan,
        LessThan => GreaterThan,
        StrictGreaterThan => StrictLessThan,
        GreaterThan => LessThan,
        k => k,
    }
}

#[derive(Clone, Copy)]
enum Test {
    Constant(bool),
    Offset(Compound, i64),
    Magnitude(Compound, i64),
    Unknown,
}

impl Test {
    fn clip(self, window: Window, yes: bool) -> Window {
        use Compound::*;
        match self {
            Self::Constant(value) if value != yes => Window::EMPTY,
            Self::Offset(kind, k) => window.clip(kind, k, yes),
            Self::Magnitude(kind, k) => {
                // Outside a magnitude bound is generally two disjoint
                // intervals; keep the conservative hull on that branch.
                let radius = match (kind, yes) {
                    (StrictLessThan, true) | (GreaterThan, false) => Some(k.saturating_sub(1)),
                    (LessThan, true)
                    | (StrictGreaterThan, false)
                    | (Equality, true)
                    | (Unequality, false) => Some(k),
                    _ => None,
                };
                match radius {
                    Some(r) if r < 0 => Window::EMPTY,
                    Some(r) => Window {
                        low: window.low.max(-r),
                        high: window.high.min(r),
                    },
                    None => window,
                }
            }
            _ => window,
        }
    }
}

fn test(c: &Context, predicate: &Expr, offset: &Expr) -> Result<Test> {
    if *predicate == c.boolean(true) {
        return Ok(Test::Constant(true));
    }
    if *predicate == c.boolean(false) {
        return Ok(Test::Constant(false));
    }
    let Node::Compound(kind, args) = predicate.node() else {
        return Ok(Test::Unknown);
    };
    if !kind.is_relational() {
        return Ok(Test::Unknown);
    }
    let [left, right] = args.as_ref() else {
        return Ok(Test::Unknown);
    };
    for (lhs, rhs, kind) in [(left, right, *kind), (right, left, reverse(*kind))] {
        if let Node::Func(bela_core::Func::Abs, arg) = lhs.node()
            && let [value] = arg.as_ref()
            && (*value == *offset || *value == c.neg(offset)?)
            && let Some(bound) = integer(rhs)
        {
            return Ok(Test::Magnitude(kind, bound));
        }
        let diff = c.sub(lhs, rhs)?;
        if let Some(k) = integer(&c.sub(offset, &diff)?) {
            return Ok(Test::Offset(kind, k));
        }
    }
    Ok(Test::Unknown)
}

fn analyze(
    c: &Context,
    body: &Expr,
    vars: &[Expr],
    offset: &Expr,
    domain: Window,
    budget: &mut usize,
) -> Result<(Window, bool)> {
    if domain.low > domain.high || body.is_zero() {
        return Ok((Window::EMPTY, true));
    }
    if *budget == 0 {
        return Ok((domain, false));
    }
    *budget -= 1;
    let Node::Func(bela_core::Func::Piecewise, arms) = body.node() else {
        let symbols = c.free_symbols(body);
        return Ok((domain, vars.iter().all(|x| !symbols.contains(x))));
    };
    let mut rest = domain;
    let mut support = Window::EMPTY;
    let mut diagonal_constants = true;
    for arm in arms.iter() {
        let Some((value, cond)) = pair(arm) else {
            return Ok((domain, false));
        };
        let predicate = test(c, cond, offset)?;
        let (window, constants) =
            analyze(c, value, vars, offset, predicate.clip(rest, true), budget)?;
        support = support.union(window);
        diagonal_constants &= constants && !matches!(predicate, Test::Unknown);
        rest = predicate.clip(rest, false);
        if rest.low > rest.high {
            break;
        }
    }
    // An uncovered branch is undefined, not a structural zero.
    Ok((
        support.union(rest),
        diagonal_constants && rest.low > rest.high,
    ))
}

pub(super) fn support(c: &Context, body: &Expr, vars: &[Expr]) -> (Window, bool) {
    if body.has_opaque() {
        return (Window::ALL, false);
    }
    c.sub(&vars[1], &vars[0])
        .and_then(|offset| analyze(c, body, vars, &offset, Window::ALL, &mut 128))
        .unwrap_or((Window::ALL, false))
}

#[derive(Clone, Copy)]
pub(super) enum Axis {
    Difference,
    Sum,
}

impl Axis {
    pub fn key(self, c: &Context, i: &Expr, j: &Expr) -> Result<Expr> {
        match self {
            Self::Difference => c.sub(j, i),
            Self::Sum => c.add([i.clone(), j.clone()]),
        }
    }
    pub fn tag(self) -> i64 {
        match self {
            Self::Difference => -1,
            Self::Sum => 1,
        }
    }
    pub fn from_tag(tag: &Expr) -> Option<Self> {
        match integer(tag) {
            Some(-1) => Some(Self::Difference),
            Some(1) => Some(Self::Sum),
            _ => None,
        }
    }
}

// Rewrite j in terms of i and the candidate axis, then prove i has
// disappeared. Check an exact structural round trip to reject rewrites that
// rely on assumptions about the eliminated index or change a branch.
pub(super) fn axis_kernel(
    c: &Context,
    lambda: &Expr,
    vars: &[Expr],
    body: &Expr,
) -> Option<(Axis, Expr)> {
    if body.has_opaque() {
        return None;
    }
    for axis in [Axis::Difference, Axis::Sum] {
        let attempt = || -> Result<Option<Expr>> {
            let assumptions: &[(Fact, bool)] = match axis {
                Axis::Difference => &[(Fact::Integer, true)],
                Axis::Sum => &[(Fact::Integer, true), (Fact::Nonnegative, true)],
            };
            let k = c.dummy(Some("k"), assumptions, None)?;
            let [i, j] = vars else {
                return Ok(None);
            };
            let other = match axis {
                Axis::Difference => c.add([i.clone(), k.clone()])?,
                Axis::Sum => c.sub(&k, i)?,
            };
            let reduced = c.lambda_call(lambda, &[i.clone(), other])?;
            let symbols = c.free_symbols(&reduced);
            if symbols.contains(i) || symbols.contains(j) {
                return Ok(None);
            }
            let kernel = c.lambda1(&k, &reduced)?;
            Ok((c.lambda_call1(&kernel, &axis.key(c, i, j)?)? == *body).then_some(kernel))
        };
        if let Ok(Some(kernel)) = attempt() {
            return Some((axis, kernel));
        }
    }
    None
}

pub(super) fn bounds(low: &Expr, high: &Expr) -> Result<Window> {
    match (integer(low), integer(high)) {
        (Some(low), Some(high)) => Ok(Window { low, high }),
        _ => Err(Error::Shape("invalid formula support bounds".into())),
    }
}
