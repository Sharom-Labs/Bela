//! The predicates of `Q` (`sympy/assumptions/ask.py`'s `AssumptionKeys`
//! and the classes of `sympy/assumptions/predicates/` and
//! `relation/equality.py`), and how predicates and applied predicates are
//! represented as expressions.
//!
//! - A built-in predicate is the atom `Compound::Predicate(p)`, with no
//!   arguments (SymPy's `Q.positive.args == ()`).
//! - `Predicate("P")` is `Compound::UndefinedPredicate` with the argument
//!   `Str("P")`.
//! - A predicate applied to arguments is `Compound::AppliedPredicate` with
//!   the predicate first (SymPy's `AppliedPredicate(Q.positive, x)`).
//!
//! A predicate of a user class (a Python subclass of `Predicate`) is an
//! opaque node; ask evaluates it through the user handler hook.

use crate::expr::{Compound, Context, Expr, Node};

macro_rules! preds {
    ($($v:ident => $name:literal, $class:literal;)*) => {
        /// A built-in predicate of `Q`.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
        pub enum Pred { $($v,)* }

        impl Pred {
            /// Every built-in predicate, in the order of SymPy's
            /// `AssumptionKeys` (which `get_known_facts_keys` follows).
            pub const ALL: &'static [Pred] = &[$(Pred::$v,)*];

            /// The attribute of `Q`: `"positive"`, `"eq"`, ...
            pub fn name(self) -> &'static str {
                match self { $(Pred::$v => $name,)* }
            }

            /// The SymPy class: `"PositivePredicate"`, ...
            pub fn class_name(self) -> &'static str {
                match self { $(Pred::$v => $class,)* }
            }

            /// The predicate for a `Q` attribute.
            pub fn from_name(name: &str) -> Option<Pred> {
                match name { $($name => Some(Pred::$v),)* _ => None }
            }

            /// The predicate of a SymPy class name.
            pub fn from_class_name(name: &str) -> Option<Pred> {
                match name { $($class => Some(Pred::$v),)* _ => None }
            }
        }
    };
}

preds! {
    Hermitian => "hermitian", "HermitianPredicate";
    Antihermitian => "antihermitian", "AntihermitianPredicate";
    Real => "real", "RealPredicate";
    ExtendedReal => "extended_real", "ExtendedRealPredicate";
    Imaginary => "imaginary", "ImaginaryPredicate";
    Complex => "complex", "ComplexPredicate";
    Algebraic => "algebraic", "AlgebraicPredicate";
    Transcendental => "transcendental", "TranscendentalPredicate";
    Integer => "integer", "IntegerPredicate";
    NonInteger => "noninteger", "NonIntegerPredicate";
    Rational => "rational", "RationalPredicate";
    Irrational => "irrational", "IrrationalPredicate";
    Finite => "finite", "FinitePredicate";
    Infinite => "infinite", "InfinitePredicate";
    PositiveInfinite => "positive_infinite", "PositiveInfinitePredicate";
    NegativeInfinite => "negative_infinite", "NegativeInfinitePredicate";
    Positive => "positive", "PositivePredicate";
    Negative => "negative", "NegativePredicate";
    Zero => "zero", "ZeroPredicate";
    ExtendedPositive => "extended_positive", "ExtendedPositivePredicate";
    ExtendedNegative => "extended_negative", "ExtendedNegativePredicate";
    NonZero => "nonzero", "NonZeroPredicate";
    NonPositive => "nonpositive", "NonPositivePredicate";
    NonNegative => "nonnegative", "NonNegativePredicate";
    ExtendedNonZero => "extended_nonzero", "ExtendedNonZeroPredicate";
    ExtendedNonPositive => "extended_nonpositive", "ExtendedNonPositivePredicate";
    ExtendedNonNegative => "extended_nonnegative", "ExtendedNonNegativePredicate";
    Even => "even", "EvenPredicate";
    Odd => "odd", "OddPredicate";
    Prime => "prime", "PrimePredicate";
    Composite => "composite", "CompositePredicate";
    Commutative => "commutative", "CommutativePredicate";
    IsTrue => "is_true", "IsTruePredicate";
    Symmetric => "symmetric", "SymmetricPredicate";
    Invertible => "invertible", "InvertiblePredicate";
    Orthogonal => "orthogonal", "OrthogonalPredicate";
    Unitary => "unitary", "UnitaryPredicate";
    PositiveDefinite => "positive_definite", "PositiveDefinitePredicate";
    UpperTriangular => "upper_triangular", "UpperTriangularPredicate";
    LowerTriangular => "lower_triangular", "LowerTriangularPredicate";
    Diagonal => "diagonal", "DiagonalPredicate";
    FullRank => "fullrank", "FullRankPredicate";
    Square => "square", "SquarePredicate";
    IntegerElements => "integer_elements", "IntegerElementsPredicate";
    RealElements => "real_elements", "RealElementsPredicate";
    ComplexElements => "complex_elements", "ComplexElementsPredicate";
    Singular => "singular", "SingularPredicate";
    Normal => "normal", "NormalPredicate";
    Triangular => "triangular", "TriangularPredicate";
    UnitTriangular => "unit_triangular", "UnitTriangularPredicate";
    Eq => "eq", "EqualityPredicate";
    Ne => "ne", "UnequalityPredicate";
    Gt => "gt", "StrictGreaterThanPredicate";
    Ge => "ge", "GreaterThanPredicate";
    Lt => "lt", "StrictLessThanPredicate";
    Le => "le", "LessThanPredicate";
}

impl Pred {
    /// Whether this is one of the binary relations (`Q.eq`, `Q.gt`, ...).
    pub fn is_binary(self) -> bool {
        matches!(
            self,
            Pred::Eq | Pred::Ne | Pred::Gt | Pred::Ge | Pred::Lt | Pred::Le
        )
    }

    /// `BinaryRelation.is_reflexive`.
    pub fn is_reflexive(self) -> Option<bool> {
        match self {
            Pred::Eq | Pred::Ge | Pred::Le => Some(true),
            Pred::Ne | Pred::Gt | Pred::Lt => Some(false),
            _ => None,
        }
    }

    /// `BinaryRelation.is_symmetric`.
    pub fn is_symmetric(self) -> Option<bool> {
        match self {
            Pred::Eq | Pred::Ne => Some(true),
            Pred::Gt | Pred::Ge | Pred::Lt | Pred::Le => Some(false),
            _ => None,
        }
    }

    /// `BinaryRelation.reversed`: the relation with its sides swapped.
    pub fn reversed(self) -> Option<Pred> {
        Some(match self {
            Pred::Eq => Pred::Eq,
            Pred::Ne => Pred::Ne,
            Pred::Gt => Pred::Lt,
            Pred::Lt => Pred::Gt,
            Pred::Ge => Pred::Le,
            Pred::Le => Pred::Ge,
            _ => return None,
        })
    }

    /// `BinaryRelation.negated`.
    pub fn negated(self) -> Option<Pred> {
        Some(match self {
            Pred::Eq => Pred::Ne,
            Pred::Ne => Pred::Eq,
            Pred::Gt => Pred::Le,
            Pred::Le => Pred::Gt,
            Pred::Ge => Pred::Lt,
            Pred::Lt => Pred::Ge,
            _ => return None,
        })
    }

    /// The binary predicate of a relational class (`Eq` is `Q.eq`).
    pub fn of_relational(k: Compound) -> Option<Pred> {
        Some(match k {
            Compound::Equality => Pred::Eq,
            Compound::Unequality => Pred::Ne,
            Compound::StrictGreaterThan => Pred::Gt,
            Compound::StrictLessThan => Pred::Lt,
            Compound::GreaterThan => Pred::Ge,
            Compound::LessThan => Pred::Le,
            _ => return None,
        })
    }

    /// The `_eval_is_<fact>` the old assumptions use for this predicate's
    /// name, when there is one (`Q.positive` is `is_positive`).
    pub fn fact(self) -> Option<crate::assume::Fact> {
        crate::assume::Fact::ALL
            .iter()
            .copied()
            .find(|f| f.name() == self.name())
    }
}

/// The predicate of an `AppliedPredicate`, or a predicate expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PredRef {
    Builtin(Pred),
    /// `Predicate("P")`: only the SAT solver (and the deprecated handlers
    /// of user code) can evaluate it.
    Undefined(Expr),
    /// An instance of a user subclass of `Predicate`.
    User(Expr),
}

/// Whether `e` is a predicate (built-in, undefined or of a user class).
pub fn as_predicate(e: &Expr) -> Option<PredRef> {
    match e.node() {
        Node::Compound(Compound::Predicate(p), _) => Some(PredRef::Builtin(*p)),
        Node::Compound(Compound::UndefinedPredicate, _) => Some(PredRef::Undefined(e.clone())),
        Node::Opaque(c, _) if c.is_predicate() => Some(PredRef::User(e.clone())),
        _ => None,
    }
}

/// The predicate and arguments of an applied predicate.
pub fn as_applied(e: &Expr) -> Option<(&Expr, &[Expr])> {
    match e.node() {
        Node::Compound(Compound::AppliedPredicate, a) => Some((&a[0], &a[1..])),
        _ => None,
    }
}

/// The built-in predicate and arguments of an applied predicate.
pub fn as_applied_builtin(e: &Expr) -> Option<(Pred, &[Expr])> {
    let (p, args) = as_applied(e)?;
    match p.node() {
        Node::Compound(Compound::Predicate(p), _) => Some((*p, args)),
        _ => None,
    }
}

/// The SymPy class of a predicate node or an applied predicate.
pub fn class_name(k: Compound, args: &[Expr]) -> &'static str {
    match k {
        Compound::Predicate(p) => p.class_name(),
        Compound::UndefinedPredicate => "UndefinedPredicate",
        Compound::AppliedPredicate => {
            let binary = match args.first().map(Expr::node) {
                Some(Node::Compound(Compound::Predicate(p), _)) => p.is_binary(),
                _ => false,
            };
            if binary {
                "AppliedBinaryRelation"
            } else {
                "AppliedPredicate"
            }
        }
        _ => k.name(),
    }
}

/// The decomposition of a composite predicate into primitive ones
/// (`facts.get_composite_predicates`).
pub fn composite(p: Pred) -> Option<&'static [Pred]> {
    use Pred::*;
    Some(match p {
        Real => &[Negative, Zero, Positive],
        Integer => &[Even, Odd],
        NonPositive => &[Negative, Zero],
        NonZero => &[Negative, Positive],
        NonNegative => &[Zero, Positive],
        ExtendedReal => &[NegativeInfinite, Negative, Zero, Positive, PositiveInfinite],
        ExtendedPositive => &[Positive, PositiveInfinite],
        ExtendedNegative => &[Negative, NegativeInfinite],
        ExtendedNonZero => &[NegativeInfinite, Negative, Positive, PositiveInfinite],
        ExtendedNonPositive => &[NegativeInfinite, Negative, Zero],
        ExtendedNonNegative => &[Zero, Positive, PositiveInfinite],
        Complex => &[Algebraic, Transcendental],
        _ => return None,
    })
}

/// The predicates with a decomposition, in SymPy's order.
pub const COMPOSITES: [Pred; 12] = [
    Pred::Real,
    Pred::Integer,
    Pred::NonPositive,
    Pred::NonZero,
    Pred::NonNegative,
    Pred::ExtendedReal,
    Pred::ExtendedPositive,
    Pred::ExtendedNegative,
    Pred::ExtendedNonZero,
    Pred::ExtendedNonPositive,
    Pred::ExtendedNonNegative,
    Pred::Complex,
];

impl Context {
    /// The built-in predicate `Q.<name>`.
    pub fn predicate(&self, p: Pred) -> Expr {
        self.intern(Node::Compound(Compound::Predicate(p), Box::new([])))
    }

    /// `Predicate(name)`, an undefined predicate.
    pub fn undefined_predicate(&self, name: &str) -> Expr {
        let s = self.intern(Node::Str(name.into()));
        self.intern(Node::Compound(Compound::UndefinedPredicate, Box::new([s])))
    }

    /// `pred(*args)`, unevaluated.
    pub fn applied(&self, pred: &Expr, args: &[Expr]) -> Expr {
        let mut a = Vec::with_capacity(args.len() + 1);
        a.push(pred.clone());
        a.extend_from_slice(args);
        self.intern(Node::Compound(Compound::AppliedPredicate, a.into()))
    }

    /// The built-in predicate `p` applied to `args`.
    pub fn q(&self, p: Pred, args: &[Expr]) -> Expr {
        self.applied(&self.predicate(p), args)
    }

    /// `Q.is_true(arg)`: an applied predicate stays itself and a
    /// relational becomes its binary predicate.
    pub fn is_true_pred(&self, arg: &Expr) -> Expr {
        if as_applied(arg).is_some() {
            return arg.clone();
        }
        if let Node::Compound(k, a) = arg.node() {
            if let Some(p) = Pred::of_relational(*k) {
                return self.q(p, a);
            }
        }
        self.q(Pred::IsTrue, std::slice::from_ref(arg))
    }

    /// A relational as its binary predicate (`Eq(x, y)` is
    /// `Q.eq(x, y)`), else `e` itself.
    pub fn binrel_pred(&self, e: &Expr) -> Expr {
        match e.node() {
            Node::Compound(k, a) => match Pred::of_relational(*k) {
                Some(p) => self.q(p, a),
                None => e.clone(),
            },
            _ => e.clone(),
        }
    }
}
