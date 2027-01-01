//! Structural SymPy classes (`Node::Compound` heads).

/// SymPy classes that bela represents structurally, with arguments kept
/// in the order given: `Tuple(*args)`, `Derivative(expr, Tuple(v, n),
/// ...)` and `Subs(expr, Tuple(*variables), Tuple(*points))`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Compound {
    Tuple,
    /// `ExprCondPair(expr, cond)`, the arguments of `Piecewise`.
    ExprCondPair,
    Derivative,
    Subs,
    /// `Eq(a, b)`
    Equality,
    /// `Ne(a, b)`
    Unequality,
    /// `a < b`
    StrictLessThan,
    /// `a <= b`
    LessThan,
    /// `a > b`
    StrictGreaterThan,
    /// `a >= b`
    GreaterThan,
    And,
    Or,
    Not,
    Xor,
    Implies,
    Equivalent,
    /// `Nand(*args)` built unevaluated (it evaluates to `~And(*args)`).
    Nand,
    /// `Nor(*args)` built unevaluated (it evaluates to `~Or(*args)`).
    Nor,
    /// `Xnor(*args)` built unevaluated (it evaluates to `~Xor(*args)`).
    Xnor,
    /// `ITE(a, b, c)`: if `a` then `b` else `c`.
    ITE,
    // -- sets (`sympy.sets`); the singletons have no arguments --
    EmptySet,
    UniversalSet,
    Reals,
    Naturals,
    Naturals0,
    Integers,
    Rationals,
    Complexes,
    /// `Interval(start, end, left_open, right_open)`, the flags `true` or
    /// `false`.
    Interval,
    FiniteSet,
    Union,
    Intersection,
    /// `Complement(a, b)`: `a - b`.
    Complement,
    SymmetricDifference,
    ProductSet,
    /// `Range(start, stop, step)`, canonical.
    Range,
    /// `Contains(x, s)`, a Boolean.
    Contains,
    /// `Set(*args)`: the base class instantiated directly.
    Set,
    /// `ConditionSet(sym, condition, base_set)`.
    ConditionSet,
    /// `DisjointUnion(*sets)`.
    DisjointUnion,
    /// `ImageSet(lamda, *base_sets)`: the image of the base sets under a
    /// `Lambda`.
    ImageSet,
    /// `CartesianComplexRegion(sets)`: `x + I*y` for `(x, y)` in `sets`.
    CartesianComplexRegion,
    /// `PolarComplexRegion(sets)`: `r*(cos(theta) + I*sin(theta))` for
    /// `(r, theta)` in `sets`, the angles normalized to `[0, 2*pi)`.
    PolarComplexRegion,
    /// `Lambda(signature, expr)`, the signature a `Tuple` of symbols and
    /// nested tuples of them.
    Lambda,
    /// `S.IdentityFunction`, SymPy's `Lambda(x, x)`.
    IdentityFunction,
    /// `Order(expr, Tuple(v1, p1), ...)`, SymPy's `O`.
    Order,
    /// `Limit(e, z, z0, dir)`, with `dir` the symbol `+`, `-` or `+-`.
    Limit,
    /// `Sum(function, Tuple(i, a, b), ...)`.
    Sum,
    /// `Product(function, Tuple(i, a, b), ...)`.
    Product,
    /// `Integral(function, Tuple(x[, a[, b]]), ...)` (`sympy.integrals`);
    /// a limit is `(x,)`, `(x, b)` or `(x, a, b)`.
    Integral,
    /// `NonElementaryIntegral(...)` (`sympy.integrals.risch`): an
    /// `Integral` proven to have no elementary antiderivative.
    NonElementaryIntegral,
    /// `AccumulationBounds(min, max)` (`sympy.calculus`), a real interval
    /// that is an expression.
    AccumBounds,
    // -- `sympy.vector` (see `crate::vector`) --
    /// `CoordSys3D(Str(name), transformation[, parent])`, with a trailing
    /// `Tuple` of the six base vector and scalar names when they aren't
    /// the defaults (not one of SymPy's arguments).
    CoordSys3D,
    /// `BaseScalar(index, system)`: a coordinate variable.
    BaseScalar,
    /// `BaseVector(index, system)`.
    BaseVector,
    /// A sum of vectors, its terms sorted by `Basic.compare`.
    VectorAdd,
    /// A scalar times a base vector, as the factors of the `Mul`.
    VectorMul,
    VectorZero,
    /// `BaseDyadic(vector1, vector2)`.
    BaseDyadic,
    DyadicAdd,
    DyadicMul,
    DyadicZero,
    /// `Cross(v1, v2)`, unevaluated.
    Cross,
    /// `Dot(v1, v2)`, unevaluated.
    Dot,
    Gradient,
    Divergence,
    Curl,
    Laplacian,
    /// `Del()`, the vector differential operator.
    Del,
    /// `Point(Str(name), position[, parent])`.
    Point,
    AxisOrienter,
    BodyOrienter,
    SpaceOrienter,
    QuaternionOrienter,
    /// `ParametricRegion(Tuple(definition), *bounds)`.
    ParametricRegion,
    /// `ImplicitRegion(Tuple(variables), equation)`.
    ImplicitRegion,
    // -- the new-style assumptions (`sympy.assumptions`) --
    /// A built-in predicate of `Q` (`Q.positive`), an atom.
    Predicate(crate::predicate::Pred),
    /// `Predicate(Str(name))`, a predicate without handlers.
    UndefinedPredicate,
    /// `AppliedPredicate(predicate, *args)`, as `Q.positive(x)`.
    AppliedPredicate,
    /// `TupleArg(*args)`: the `Tuple` subclass holding the parameters of
    /// `hyper` and `meijerg` (`sympy/functions/special/hyper.py`).
    TupleArg,
    /// `ComplexRootOf(expr, index)` (`sympy/polys/rootoftools.py`): the
    /// `index`-th root of an irreducible polynomial over `ZZ`, in SymPy's
    /// order (see [`crate::polys::rootof`]).
    CRootOf,
    /// `Poly(expr, *gens)` (`sympy/polys/polytools.py`), a `Basic` that
    /// is not an `Expr`. Its children are the arguments and, last, a
    /// private domain token (see [`crate::polys::poly::basic`]): the
    /// domain is part of a poly's identity but not of its `args`.
    Poly,
    /// `PurePoly(expr, *gens)`: a `Poly` compared up to renaming of its
    /// generators.
    PurePoly,
    /// `RootSum(expr, Lambda(r, f(r)), gen)`: `f` summed over the roots
    /// of the polynomial `expr` in `gen` (see [`crate::polys::rootsum`]).
    RootSum,
    /// `PowerSet(set)` (`sympy.sets.powerset`).
    PowerSet,
    /// `SetExpr(set)` (`sympy.sets.setexpr`): an expression taking the
    /// values of a set.
    SetExpr,
    /// `Ordinal(*terms)` (`sympy.sets.ordinals`): an ordinal in Cantor
    /// normal form, its terms `OmegaPower`s with decreasing exponents.
    Ordinal,
    /// `ord0`, the ordinal zero (no terms).
    OrdinalZero,
    /// `omega`, whose single term is `OmegaPower(1, 1)` (it has no
    /// arguments).
    OrdinalOmega,
    /// `OmegaPower(exp, mult)`: `w**exp*mult`, `exp` an ordinal and
    /// `mult` a positive integer.
    OmegaPower,
    /// `UnevaluatedExpr(arg)` (`sympy.core.expr`): `arg`, held from
    /// combining with the expressions around it.
    UnevaluatedExpr,
    /// Matrices of a given shape with entries in a set (`matrices.expressions.sets`).
    MatrixSet,
    /// A class of a family registered from outside the kernel (physical
    /// units, control systems, tensors, ...; see [`crate::ext`]). It hashes
    /// and sorts by its family id, the family's legacy variant index (see
    /// [`Compound::legacy_index`]).
    Ext(crate::ext::ExtHead),
}

/// As the derived `Hash` was before extension heads (`compound_golden.txt`):
/// the legacy variant index as `isize`, then the payload's discriminant; an
/// extension head writes its family id (its legacy variant index) and class
/// index.
impl std::hash::Hash for Compound {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        h.write_isize(self.legacy_index());
        match self {
            Compound::Ext(e) => h.write_isize(e.index as isize),
            Compound::Predicate(p) => p.hash(h),
            _ => {}
        }
    }
}

/// As the derived order was before extension heads (`compound_golden.txt`):
/// by legacy variant index, then by payload.
impl Ord for Compound {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.legacy_index()
            .cmp(&other.legacy_index())
            .then_with(|| match (self, other) {
                (Compound::Ext(a), Compound::Ext(b)) => a.cmp(b),
                (Compound::Predicate(a), Compound::Predicate(b)) => a.cmp(b),
                _ => std::cmp::Ordering::Equal,
            })
    }
}

impl PartialOrd for Compound {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Compound {
    /// The variant index the head had before extension heads replaced
    /// variants (`compound_golden.txt`): hash and order use it, so removing a
    /// variant shifts nothing. An extension head's is its family id; the
    /// families' ids are the removed variants' indices (94-96, 99-101).
    #[inline]
    pub const fn legacy_index(self) -> isize {
        match self {
            Compound::Tuple => 0,
            Compound::ExprCondPair => 1,
            Compound::Derivative => 2,
            Compound::Subs => 3,
            Compound::Equality => 4,
            Compound::Unequality => 5,
            Compound::StrictLessThan => 6,
            Compound::LessThan => 7,
            Compound::StrictGreaterThan => 8,
            Compound::GreaterThan => 9,
            Compound::And => 10,
            Compound::Or => 11,
            Compound::Not => 12,
            Compound::Xor => 13,
            Compound::Implies => 14,
            Compound::Equivalent => 15,
            Compound::Nand => 16,
            Compound::Nor => 17,
            Compound::Xnor => 18,
            Compound::ITE => 19,
            Compound::EmptySet => 20,
            Compound::UniversalSet => 21,
            Compound::Reals => 22,
            Compound::Naturals => 23,
            Compound::Naturals0 => 24,
            Compound::Integers => 25,
            Compound::Rationals => 26,
            Compound::Complexes => 27,
            Compound::Interval => 28,
            Compound::FiniteSet => 29,
            Compound::Union => 30,
            Compound::Intersection => 31,
            Compound::Complement => 32,
            Compound::SymmetricDifference => 33,
            Compound::ProductSet => 34,
            Compound::Range => 35,
            Compound::Contains => 36,
            Compound::Set => 37,
            Compound::ConditionSet => 38,
            Compound::DisjointUnion => 39,
            Compound::ImageSet => 40,
            Compound::CartesianComplexRegion => 41,
            Compound::PolarComplexRegion => 42,
            Compound::Lambda => 43,
            Compound::IdentityFunction => 44,
            Compound::Order => 45,
            Compound::Limit => 46,
            Compound::Sum => 47,
            Compound::Product => 48,
            Compound::Integral => 49,
            Compound::NonElementaryIntegral => 50,
            Compound::AccumBounds => 51,
            Compound::CoordSys3D => 52,
            Compound::BaseScalar => 53,
            Compound::BaseVector => 54,
            Compound::VectorAdd => 55,
            Compound::VectorMul => 56,
            Compound::VectorZero => 57,
            Compound::BaseDyadic => 58,
            Compound::DyadicAdd => 59,
            Compound::DyadicMul => 60,
            Compound::DyadicZero => 61,
            Compound::Cross => 62,
            Compound::Dot => 63,
            Compound::Gradient => 64,
            Compound::Divergence => 65,
            Compound::Curl => 66,
            Compound::Laplacian => 67,
            Compound::Del => 68,
            Compound::Point => 69,
            Compound::AxisOrienter => 70,
            Compound::BodyOrienter => 71,
            Compound::SpaceOrienter => 72,
            Compound::QuaternionOrienter => 73,
            Compound::ParametricRegion => 74,
            Compound::ImplicitRegion => 75,
            Compound::Predicate(_) => 76,
            Compound::UndefinedPredicate => 77,
            Compound::AppliedPredicate => 78,
            Compound::TupleArg => 80,
            Compound::CRootOf => 81,
            Compound::Poly => 82,
            Compound::PurePoly => 83,
            Compound::RootSum => 84,
            Compound::PowerSet => 85,
            Compound::SetExpr => 86,
            Compound::Ordinal => 87,
            Compound::OrdinalZero => 88,
            Compound::OrdinalOmega => 89,
            Compound::OmegaPower => 90,
            Compound::UnevaluatedExpr => 93,
            Compound::MatrixSet => 98,
            Compound::Ext(h) => h.family.0 as isize,
        }
    }
}

impl Compound {
    /// A number identifying the kind, for hashing.
    pub fn code(self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::hash::DefaultHasher::new();
        self.hash(&mut h);
        h.finish()
    }

    /// The SymPy class name.
    pub fn name(self) -> &'static str {
        match self {
            Compound::Tuple => "Tuple",
            Compound::ExprCondPair => "ExprCondPair",
            Compound::Derivative => "Derivative",
            Compound::Subs => "Subs",
            Compound::Equality => "Equality",
            Compound::Unequality => "Unequality",
            Compound::StrictLessThan => "StrictLessThan",
            Compound::LessThan => "LessThan",
            Compound::StrictGreaterThan => "StrictGreaterThan",
            Compound::GreaterThan => "GreaterThan",
            Compound::And => "And",
            Compound::Or => "Or",
            Compound::Not => "Not",
            Compound::Xor => "Xor",
            Compound::Implies => "Implies",
            Compound::Equivalent => "Equivalent",
            Compound::Nand => "Nand",
            Compound::Nor => "Nor",
            Compound::Xnor => "Xnor",
            Compound::ITE => "ITE",
            Compound::EmptySet => "EmptySet",
            Compound::UniversalSet => "UniversalSet",
            Compound::Reals => "Reals",
            Compound::Naturals => "Naturals",
            Compound::Naturals0 => "Naturals0",
            Compound::Integers => "Integers",
            Compound::Rationals => "Rationals",
            Compound::Complexes => "Complexes",
            Compound::Interval => "Interval",
            Compound::FiniteSet => "FiniteSet",
            Compound::Union => "Union",
            Compound::Intersection => "Intersection",
            Compound::Complement => "Complement",
            Compound::SymmetricDifference => "SymmetricDifference",
            Compound::ProductSet => "ProductSet",
            Compound::Range => "Range",
            Compound::Contains => "Contains",
            Compound::Set => "Set",
            Compound::ConditionSet => "ConditionSet",
            Compound::DisjointUnion => "DisjointUnion",
            Compound::ImageSet => "ImageSet",
            Compound::CartesianComplexRegion => "CartesianComplexRegion",
            Compound::PolarComplexRegion => "PolarComplexRegion",
            Compound::Lambda => "Lambda",
            Compound::IdentityFunction => "IdentityFunction",
            Compound::Order => "Order",
            Compound::Limit => "Limit",
            Compound::Sum => "Sum",
            Compound::Product => "Product",
            Compound::Integral => "Integral",
            Compound::NonElementaryIntegral => "NonElementaryIntegral",
            Compound::AccumBounds => "AccumulationBounds",
            Compound::CoordSys3D => "CoordSys3D",
            Compound::BaseScalar => "BaseScalar",
            Compound::BaseVector => "BaseVector",
            Compound::VectorAdd => "VectorAdd",
            Compound::VectorMul => "VectorMul",
            Compound::VectorZero => "VectorZero",
            Compound::BaseDyadic => "BaseDyadic",
            Compound::DyadicAdd => "DyadicAdd",
            Compound::DyadicMul => "DyadicMul",
            Compound::DyadicZero => "DyadicZero",
            Compound::Cross => "Cross",
            Compound::Dot => "Dot",
            Compound::Gradient => "Gradient",
            Compound::Divergence => "Divergence",
            Compound::Curl => "Curl",
            Compound::Laplacian => "Laplacian",
            Compound::Del => "Del",
            Compound::Point => "Point",
            Compound::AxisOrienter => "AxisOrienter",
            Compound::BodyOrienter => "BodyOrienter",
            Compound::SpaceOrienter => "SpaceOrienter",
            Compound::QuaternionOrienter => "QuaternionOrienter",
            Compound::ParametricRegion => "ParametricRegion",
            Compound::ImplicitRegion => "ImplicitRegion",
            Compound::Predicate(p) => p.class_name(),
            Compound::UndefinedPredicate => "UndefinedPredicate",
            Compound::AppliedPredicate => "AppliedPredicate",
            Compound::TupleArg => "TupleArg",
            Compound::CRootOf => "ComplexRootOf",
            Compound::Poly => "Poly",
            Compound::PurePoly => "PurePoly",
            Compound::RootSum => "RootSum",
            Compound::PowerSet => "PowerSet",
            Compound::MatrixSet => "MatrixSet",
            Compound::SetExpr => "SetExpr",
            Compound::UnevaluatedExpr => "UnevaluatedExpr",
            Compound::Ordinal => "Ordinal",
            Compound::OrdinalZero => "OrdinalZero",
            Compound::OrdinalOmega => "OrdinalOmega",
            Compound::OmegaPower => "OmegaPower",
            Compound::Ext(e) => e.name(),
        }
    }

    /// Whether this is a SymPy `Set`.
    pub fn is_set(self) -> bool {
        matches!(
            self,
            Compound::EmptySet
                | Compound::UniversalSet
                | Compound::Reals
                | Compound::Naturals
                | Compound::Naturals0
                | Compound::Integers
                | Compound::Rationals
                | Compound::Complexes
                | Compound::Interval
                | Compound::FiniteSet
                | Compound::Union
                | Compound::Intersection
                | Compound::Complement
                | Compound::SymmetricDifference
                | Compound::ProductSet
                | Compound::Range
                | Compound::Set
                | Compound::ConditionSet
                | Compound::DisjointUnion
                | Compound::ImageSet
                | Compound::CartesianComplexRegion
                | Compound::PolarComplexRegion
                | Compound::PowerSet
                | Compound::MatrixSet
        ) || matches!(self, Compound::Ext(h) if h.has(crate::ext::flags::SET))
    }

    /// Whether this is one of the singleton sets (`S.EmptySet`, `S.Reals`,
    /// ...).
    pub fn is_singleton_set(self) -> bool {
        self.is_set() && self >= Compound::EmptySet && self <= Compound::Complexes
    }

    /// Whether this is a relational (`Eq`, `Ne`, `<`, `<=`, `>`, `>=`).
    pub fn is_relational(self) -> bool {
        matches!(
            self,
            Compound::Equality
                | Compound::Unequality
                | Compound::StrictLessThan
                | Compound::LessThan
                | Compound::StrictGreaterThan
                | Compound::GreaterThan
        )
    }

    /// Whether this is a relational or a logic function (SymPy's `Boolean`).
    pub fn is_boolean(self) -> bool {
        !matches!(
            self,
            Compound::Tuple
                | Compound::TupleArg
                | Compound::ExprCondPair
                | Compound::Derivative
                | Compound::Subs
                | Compound::Order
                | Compound::Limit
                | Compound::Sum
                | Compound::Product
                | Compound::Integral
                | Compound::NonElementaryIntegral
                | Compound::AccumBounds
                | Compound::CRootOf
                | Compound::Poly
                | Compound::PurePoly
                | Compound::RootSum
                | Compound::SetExpr
                | Compound::UnevaluatedExpr
                | Compound::Ordinal
                | Compound::OrdinalZero
                | Compound::OrdinalOmega
                | Compound::OmegaPower
                | Compound::Lambda
                | Compound::IdentityFunction
                | Compound::Ext(_)
        ) && !self.is_set()
            && !self.is_vector()
            || matches!(self, Compound::Ext(h) if crate::ext::family(h.family).is_boolean(h))
    }

    /// Whether this is a class of `sympy.vector`.
    pub fn is_vector(self) -> bool {
        self >= Compound::CoordSys3D && self <= Compound::ImplicitRegion
    }

    /// Whether this is a `sympy.vector` class that is an `Expr` (the base
    /// scalars, vectors and dyadics, their sums, products and zeros, and
    /// the unevaluated products and operators).
    pub fn is_vector_expr(self) -> bool {
        self >= Compound::BaseScalar && self <= Compound::Laplacian
    }

    /// Whether this is a `Sum`, a `Product` or an `Integral` (SymPy's
    /// `ExprWithLimits`).
    pub fn has_limits(self) -> bool {
        matches!(
            self,
            Compound::Sum
                | Compound::Product
                | Compound::Integral
                | Compound::NonElementaryIntegral
        ) || matches!(self, Compound::Ext(h) if h.has(crate::ext::flags::SUM))
    }

    /// Whether this is an `Integral` (or the `NonElementaryIntegral`
    /// subclass).
    pub fn is_integral(self) -> bool {
        matches!(self, Compound::Integral | Compound::NonElementaryIntegral)
    }

    /// The kind that equality, hashing, and the canonical order go by. A
    /// `NonElementaryIntegral` is the `Integral` with the same arguments, and
    /// a claim about it: the two are equal, but not the same object.
    pub fn without_claim(self) -> Compound {
        match self {
            Compound::NonElementaryIntegral => Compound::Integral,
            kind => kind,
        }
    }

    /// The relation operator, SymPy's `rel_op`.
    pub fn rel_op(self) -> Option<&'static str> {
        Some(match self {
            Compound::Equality => "==",
            Compound::Unequality => "!=",
            Compound::StrictLessThan => "<",
            Compound::LessThan => "<=",
            Compound::StrictGreaterThan => ">",
            Compound::GreaterThan => ">=",
            _ => return None,
        })
    }
}
