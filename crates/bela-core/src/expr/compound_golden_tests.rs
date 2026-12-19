//! Golden test: `Compound::code()` (the structural hash input of every
//! compound head) and the derived order of heads must not change when heads
//! move between crates (`docs/design/core-architecture.md`, 3.1). Argument
//! storage order depends on these codes. Regenerate only deliberately:
//! `BELA_BLESS_COMPOUND=1 cargo test -p bela-core compound_golden`.

use super::Compound;

/// Every head, with a stable label.
pub(crate) fn all_heads() -> Vec<(String, Compound)> {
    let mut v: Vec<(String, Compound)> = Vec::new();

    for (n, k) in [
        ("Tuple", Compound::Tuple),
        ("ExprCondPair", Compound::ExprCondPair),
        ("Derivative", Compound::Derivative),
        ("Subs", Compound::Subs),
        ("Equality", Compound::Equality),
        ("Unequality", Compound::Unequality),
        ("StrictLessThan", Compound::StrictLessThan),
        ("LessThan", Compound::LessThan),
        ("StrictGreaterThan", Compound::StrictGreaterThan),
        ("GreaterThan", Compound::GreaterThan),
        ("And", Compound::And),
        ("Or", Compound::Or),
        ("Not", Compound::Not),
        ("Xor", Compound::Xor),
        ("Implies", Compound::Implies),
        ("Equivalent", Compound::Equivalent),
        ("Nand", Compound::Nand),
        ("Nor", Compound::Nor),
        ("Xnor", Compound::Xnor),
        ("ITE", Compound::ITE),
        ("EmptySet", Compound::EmptySet),
        ("UniversalSet", Compound::UniversalSet),
        ("Reals", Compound::Reals),
        ("Naturals", Compound::Naturals),
        ("Naturals0", Compound::Naturals0),
        ("Integers", Compound::Integers),
        ("Rationals", Compound::Rationals),
        ("Complexes", Compound::Complexes),
        ("Interval", Compound::Interval),
        ("FiniteSet", Compound::FiniteSet),
        ("Union", Compound::Union),
        ("Intersection", Compound::Intersection),
        ("Complement", Compound::Complement),
        ("SymmetricDifference", Compound::SymmetricDifference),
        ("ProductSet", Compound::ProductSet),
        ("Range", Compound::Range),
        ("Contains", Compound::Contains),
        ("Set", Compound::Set),
        ("ConditionSet", Compound::ConditionSet),
        ("DisjointUnion", Compound::DisjointUnion),
        ("ImageSet", Compound::ImageSet),
        ("CartesianComplexRegion", Compound::CartesianComplexRegion),
        ("PolarComplexRegion", Compound::PolarComplexRegion),
        ("Lambda", Compound::Lambda),
        ("IdentityFunction", Compound::IdentityFunction),
        ("Order", Compound::Order),
        ("Limit", Compound::Limit),
        ("Sum", Compound::Sum),
        ("Product", Compound::Product),
        ("Integral", Compound::Integral),
        ("NonElementaryIntegral", Compound::NonElementaryIntegral),
        ("AccumBounds", Compound::AccumBounds),
        ("CoordSys3D", Compound::CoordSys3D),
        ("BaseScalar", Compound::BaseScalar),
        ("BaseVector", Compound::BaseVector),
        ("VectorAdd", Compound::VectorAdd),
        ("VectorMul", Compound::VectorMul),
        ("VectorZero", Compound::VectorZero),
        ("BaseDyadic", Compound::BaseDyadic),
        ("DyadicAdd", Compound::DyadicAdd),
        ("DyadicMul", Compound::DyadicMul),
        ("DyadicZero", Compound::DyadicZero),
        ("Cross", Compound::Cross),
        ("Dot", Compound::Dot),
        ("Gradient", Compound::Gradient),
        ("Divergence", Compound::Divergence),
        ("Curl", Compound::Curl),
        ("Laplacian", Compound::Laplacian),
        ("Del", Compound::Del),
        ("Point", Compound::Point),
        ("AxisOrienter", Compound::AxisOrienter),
        ("BodyOrienter", Compound::BodyOrienter),
        ("SpaceOrienter", Compound::SpaceOrienter),
        ("QuaternionOrienter", Compound::QuaternionOrienter),
        ("ParametricRegion", Compound::ParametricRegion),
        ("ImplicitRegion", Compound::ImplicitRegion),
        ("UndefinedPredicate", Compound::UndefinedPredicate),
        ("AppliedPredicate", Compound::AppliedPredicate),
        ("TupleArg", Compound::TupleArg),
        ("CRootOf", Compound::CRootOf),
        ("Poly", Compound::Poly),
        ("PurePoly", Compound::PurePoly),
        ("RootSum", Compound::RootSum),
        ("PowerSet", Compound::PowerSet),
        ("SetExpr", Compound::SetExpr),
        ("Ordinal", Compound::Ordinal),
        ("OrdinalZero", Compound::OrdinalZero),
        ("OrdinalOmega", Compound::OrdinalOmega),
        ("OmegaPower", Compound::OmegaPower),
        ("UnevaluatedExpr", Compound::UnevaluatedExpr),
        ("MatrixSet", Compound::MatrixSet),
    ] {
        v.push((n.to_string(), k));
    }
    for c in crate::predicate::Pred::ALL {
        v.push((format!("Predicate::{c:?}"), Compound::Predicate(*c)));
    }
    // Mat was the legacy family at index 79. Keep this payload order frozen.
    for (i, c) in [
        "ImmutableDenseMatrix",
        "ImmutableSparseMatrix",
        "MatrixSymbol",
        "Identity",
        "GenericIdentity",
        "ZeroMatrix",
        "GenericZeroMatrix",
        "OneMatrix",
        "MatrixUnit",
        "MatAdd",
        "MatMul",
        "MatPow",
        "Inverse",
        "Transpose",
        "Adjoint",
        "HadamardProduct",
        "HadamardPower",
        "KroneckerProduct",
        "BlockMatrix",
        "BlockDiagMatrix",
        "DiagonalMatrix",
        "DiagonalOf",
        "DiagMatrix",
        "FunctionMatrix",
        "MatrixSlice",
        "ElementwiseApplyFunction",
        "DFT",
        "IDFT",
        "Factorization",
        "LofLU",
        "UofLU",
        "LofCholesky",
        "UofCholesky",
        "QofQR",
        "RofQR",
        "EigenVectors",
        "EigenValues",
        "UofSVD",
        "SofSVD",
        "VofSVD",
        "PermutationMatrix",
        "MatrixPermute",
        "CompanionMatrix",
        "MatrixSolve",
        "MatrixElement",
        "Trace",
        "Determinant",
        "Permanent",
        "DotProduct",
    ]
    .into_iter()
    .enumerate()
    {
        let h = crate::ext::ExtHead::new(crate::ext::FamilyId(79), i as u16, 0);
        v.push((format!("Mat::{c}"), Compound::Ext(h)));
    }
    for (i, c) in [
        "EmptySequence",
        "SeqExpr",
        "SeqPer",
        "SeqFormula",
        "RecursiveSeq",
        "SeqExprOp",
        "SeqAdd",
        "SeqMul",
        "FourierSeries",
        "FiniteFourierSeries",
        "FormalPowerSeries",
        "FiniteFormalPowerSeries",
        "FormalPowerSeriesProduct",
        "FormalPowerSeriesCompose",
        "FormalPowerSeriesInverse",
    ]
    .into_iter()
    .enumerate()
    {
        let h = crate::ext::ExtHead::new(crate::ext::FamilyId(91), i as u16, 0);
        v.push((format!("Series::{c}"), Compound::Ext(h)));
    }
    for (i, c) in [
        "RandomSymbol",
        "RandomIndexedSymbol",
        "RandomMatrixSymbol",
        "JointRandomSymbol",
        "Probability",
        "Expectation",
        "Variance",
        "Covariance",
        "Moment",
        "CentralMoment",
        "ExpectationMatrix",
        "VarianceMatrix",
        "CrossCovarianceMatrix",
        "TransitionMatrixOf",
        "GeneratorMatrixOf",
        "StochasticStateSpaceOf",
        "RandomDomain",
        "SingleDomain",
        "MatrixDomain",
        "ConditionalDomain",
        "ProductDomain",
        "ContinuousDomain",
        "SingleContinuousDomain",
        "ProductContinuousDomain",
        "ConditionalContinuousDomain",
        "DiscreteDomain",
        "SingleDiscreteDomain",
        "ConditionalDiscreteDomain",
        "ProductDiscreteDomain",
        "FiniteDomain",
        "SingleFiniteDomain",
        "ProductFiniteDomain",
        "ConditionalFiniteDomain",
        "PSpace",
        "SinglePSpace",
        "ProductPSpace",
        "IndependentProductPSpace",
        "ContinuousPSpace",
        "SingleContinuousPSpace",
        "DiscretePSpace",
        "SingleDiscretePSpace",
        "FinitePSpace",
        "SingleFinitePSpace",
        "ProductFinitePSpace",
        "JointPSpace",
        "CompoundPSpace",
        "StochasticPSpace",
        "RandomMatrixPSpace",
        "MatrixPSpace",
        "Density",
        "Distribution",
        "ContinuousDistribution",
        "SingleContinuousDistribution",
        "DiscreteDistribution",
        "SingleDiscreteDistribution",
        "SingleFiniteDistribution",
        "JointDistribution",
        "MarginalDistribution",
        "CompoundDistribution",
        "MatrixDistribution",
        "ContinuousDistributionHandmade",
        "ArcsinDistribution",
        "BeniniDistribution",
        "BetaDistribution",
        "BetaNoncentralDistribution",
        "BetaPrimeDistribution",
        "BoundedParetoDistribution",
        "CauchyDistribution",
        "ChiDistribution",
        "ChiNoncentralDistribution",
        "ChiSquaredDistribution",
        "DagumDistribution",
        "DavisDistribution",
        "ExGaussianDistribution",
        "ExponentialDistribution",
        "ExponentialPowerDistribution",
        "FDistributionDistribution",
        "FisherZDistribution",
        "FrechetDistribution",
        "GammaDistribution",
        "GammaInverseDistribution",
        "GumbelDistribution",
        "GompertzDistribution",
        "KumaraswamyDistribution",
        "LaplaceDistribution",
        "LevyDistribution",
        "LogCauchyDistribution",
        "LogisticDistribution",
        "LogLogisticDistribution",
        "LogitNormalDistribution",
        "LogNormalDistribution",
        "LomaxDistribution",
        "MaxwellDistribution",
        "MoyalDistribution",
        "NakagamiDistribution",
        "NormalDistribution",
        "GaussianInverseDistribution",
        "ParetoDistribution",
        "PowerFunctionDistribution",
        "QuadraticUDistribution",
        "RaisedCosineDistribution",
        "RayleighDistribution",
        "ReciprocalDistribution",
        "ShiftedGompertzDistribution",
        "StudentTDistribution",
        "TrapezoidalDistribution",
        "TriangularDistribution",
        "UniformDistribution",
        "UniformSumDistribution",
        "VonMisesDistribution",
        "WeibullDistribution",
        "WignerSemicircleDistribution",
        "DiscreteDistributionHandmade",
        "FlorySchulzDistribution",
        "GeometricDistribution",
        "HermiteDistribution",
        "LogarithmicDistribution",
        "NegativeBinomialDistribution",
        "PoissonDistribution",
        "SkellamDistribution",
        "YuleSimonDistribution",
        "ZetaDistribution",
        "FiniteDistributionHandmade",
        "DiscreteUniformDistribution",
        "DieDistribution",
        "BernoulliDistribution",
        "BinomialDistribution",
        "BetaBinomialDistribution",
        "HypergeometricDistribution",
        "RademacherDistribution",
        "IdealSolitonDistribution",
        "RobustSolitonDistribution",
        "JointDistributionHandmade",
        "MultivariateNormalDistribution",
        "MultivariateLaplaceDistribution",
        "MultivariateTDistribution",
        "NormalGammaDistribution",
        "MultivariateBetaDistribution",
        "MultivariateEwensDistribution",
        "GeneralizedMultivariateLogGammaDistribution",
        "MultinomialDistribution",
        "NegativeMultinomialDistribution",
        "MatrixGammaDistribution",
        "WishartDistribution",
        "MatrixNormalDistribution",
        "MatrixStudentTDistribution",
        "StochasticProcess",
        "DiscreteTimeStochasticProcess",
        "ContinuousTimeStochasticProcess",
        "MarkovProcess",
        "DiscreteMarkovChain",
        "ContinuousMarkovChain",
        "BernoulliProcess",
        "CountingProcess",
        "PoissonProcess",
        "WienerProcess",
        "GammaProcess",
        "RandomMatrixEnsembleModel",
        "GaussianEnsembleModel",
        "GaussianUnitaryEnsembleModel",
        "GaussianOrthogonalEnsembleModel",
        "GaussianSymplecticEnsembleModel",
        "CircularEnsembleModel",
        "CircularUnitaryEnsembleModel",
        "CircularOrthogonalEnsembleModel",
        "CircularSymplecticEnsembleModel",
    ]
    .iter()
    .enumerate()
    {
        let h = crate::ext::ExtHead::new(crate::ext::families::STATS, i as u16, 0);
        v.push((format!("Stats::{c}"), Compound::Ext(h)));
    }
    // The geometry family was the legacy variant `Geom`.
    for (i, c) in [
        "GeometryEntity",
        "Point",
        "Point2D",
        "Point3D",
        "Line",
        "Ray",
        "Segment",
        "Line2D",
        "Ray2D",
        "Segment2D",
        "Line3D",
        "Ray3D",
        "Segment3D",
        "LinearEntity",
        "LinearEntity2D",
        "LinearEntity3D",
        "Ellipse",
        "Circle",
        "Polygon",
        "RegularPolygon",
        "Triangle",
        "Curve",
        "Parabola",
        "Plane",
    ]
    .into_iter()
    .enumerate()
    {
        let h = crate::ext::ExtHead::new(crate::ext::FamilyId(94), i as u16, 0);
        v.push((format!("Geom::{c}"), Compound::Ext(h)));
    }
    // The tensor families were the legacy variants `ArrExpr` and `Tens`.
    for (i, c) in [
        "ArraySymbol",
        "ArrayElement",
        "ZeroArray",
        "OneArray",
        "ArrayTensorProduct",
        "ArrayAdd",
        "ArraySum",
        "PermuteDims",
        "ArrayDiagonal",
        "ArrayContraction",
        "ArrayElementwiseApplyFunc",
        "Reshape",
        "TensorProduct",
    ]
    .into_iter()
    .enumerate()
    {
        let h = crate::ext::ExtHead::new(crate::ext::FamilyId(95), i as u16, 0);
        v.push((format!("ArrExpr::{c}"), Compound::Ext(h)));
    }
    for (i, c) in [
        "TensorIndexType",
        "TensorIndex",
        "WildTensorIndex",
        "TensorSymmetry",
        "TensorType",
        "TensorHead",
        "WildTensorHead",
        "Tensor",
        "WildTensor",
        "TensMul",
        "TensAdd",
        "TensorElement",
        "PartialDerivative",
        "WildTensExpr",
    ]
    .into_iter()
    .enumerate()
    {
        let h = crate::ext::ExtHead::new(crate::ext::FamilyId(96), i as u16, 0);
        v.push((format!("Tens::{c}"), Compound::Ext(h)));
    }
    for (i, c) in [
        "CodegenAST",
        "Token",
        "BreakToken",
        "ContinueToken",
        "NoneToken",
        "Assignment",
        "AddAugmentedAssignment",
        "SubAugmentedAssignment",
        "MulAugmentedAssignment",
        "DivAugmentedAssignment",
        "ModAugmentedAssignment",
        "CodeBlock",
        "For",
        "String",
        "QuotedString",
        "Comment",
        "Node",
        "Type",
        "IntBaseType",
        "SizedIntType",
        "SignedIntType",
        "UnsignedIntType",
        "FloatBaseType",
        "FloatType",
        "ComplexBaseType",
        "ComplexType",
        "Attribute",
        "Variable",
        "Pointer",
        "Element",
        "Declaration",
        "While",
        "Scope",
        "Stream",
        "Print",
        "FunctionPrototype",
        "FunctionDefinition",
        "Return",
        "FunctionCall",
        "Raise",
        "RuntimeError",
        "CommaOperator",
        "Label",
        "Goto",
        "PreDecrement",
        "PostDecrement",
        "PreIncrement",
        "PostIncrement",
        "Struct",
        "Union",
        "Using",
        "Program",
        "UseRename",
        "Use",
        "Module",
        "Subroutine",
        "SubroutineCall",
        "Do",
        "ArrayConstructor",
        "ImpliedDoLoop",
        "Extent",
        "GoTo",
        "FortranReturn",
        "SumF",
        "ProductF",
        "Literal",
        "LiteralSp",
        "LiteralDp",
        "List",
        "PyList",
        "NumExprEvaluate",
        "Amin",
        "Amax",
        "MatrixSolve",
    ]
    .iter()
    .enumerate()
    {
        let h = crate::ext::ExtHead::new(crate::ext::families::CODEGEN, i as u16, 0);
        v.push((format!("Codegen::{c}"), Compound::Ext(h)));
    }
    // Extension families (crate::ext), by family id and class index: the
    // physics families were the legacy variants `Units`, `Control` and
    // `SecondQuant`.
    for (i, c) in [
        "Dimension",
        "DimensionSystem",
        "Prefix",
        "Quantity",
        "PhysicalConstant",
    ]
    .into_iter()
    .enumerate()
    {
        let h = crate::ext::ExtHead::new(crate::ext::FamilyId(99), i as u16, 0);
        v.push((format!("Units::{c}"), Compound::Ext(h)));
    }
    for (i, c) in [
        "Siso",
        "Mimo",
        "TransferFunction",
        "TransferFunctionMatrix",
        "MIMOSeries",
        "MIMOParallel",
        "MIMOFeedback",
        "PIDController",
        "Series",
        "Parallel",
        "Feedback",
        "StateSpace",
    ]
    .into_iter()
    .enumerate()
    {
        let h = crate::ext::ExtHead::new(crate::ext::FamilyId(100), i as u16, 0);
        v.push((format!("Control::{c}"), Compound::Ext(h)));
    }
    for (i, c) in [
        "Dagger",
        "AntiSymmetricTensor",
        "SqOperator",
        "BosonicOperator",
        "Annihilator",
        "Creator",
        "FermionicOperator",
        "AnnihilateBoson",
        "CreateBoson",
        "AnnihilateFermion",
        "CreateFermion",
        "FockState",
        "BosonState",
        "FermionState",
        "FockStateKet",
        "FockStateBra",
        "FockStateBosonKet",
        "FockStateBosonBra",
        "FockStateFermionKet",
        "FockStateFermionBra",
        "Commutator",
        "NO",
        "PermutationOperator",
    ]
    .into_iter()
    .enumerate()
    {
        let h = crate::ext::ExtHead::new(crate::ext::FamilyId(101), i as u16, 0);
        v.push((format!("SecondQuant::{c}"), Compound::Ext(h)));
    }
    v
}

#[test]
fn compound_golden_codes_and_order() {
    let heads = all_heads();
    let mut sorted: Vec<&(String, Compound)> = heads.iter().collect();
    sorted.sort_by_key(|h| h.1);
    let rank: std::collections::HashMap<&str, usize> = sorted
        .iter()
        .enumerate()
        .map(|(i, (n, _))| (n.as_str(), i))
        .collect();
    let mut out = String::new();
    for (n, k) in &heads {
        out.push_str(&format!("{n}\t{:016x}\t{}\n", k.code(), rank[n.as_str()]));
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/expr/compound_golden.txt");
    if std::env::var_os("BELA_BLESS_COMPOUND").is_some() {
        std::fs::write(path, &out).unwrap();
        return;
    }
    let golden = include_str!("compound_golden.txt");
    for (want, got) in golden.lines().zip(out.lines()) {
        assert_eq!(want, got, "compound head code or order changed");
    }
    assert_eq!(golden.lines().count(), out.lines().count());
}

#[test]
fn vector_heads_keep_unit_hash_bytes() {
    use std::hash::{Hash, Hasher};
    #[derive(Default)]
    struct Bytes(Vec<u8>);
    impl Hasher for Bytes {
        fn write(&mut self, bytes: &[u8]) {
            self.0.extend_from_slice(bytes);
        }
        fn finish(&self) -> u64 {
            0
        }
    }
    for (i, head) in [
        Compound::CoordSys3D,
        Compound::BaseScalar,
        Compound::BaseVector,
        Compound::VectorAdd,
        Compound::VectorMul,
        Compound::VectorZero,
        Compound::BaseDyadic,
        Compound::DyadicAdd,
        Compound::DyadicMul,
        Compound::DyadicZero,
        Compound::Cross,
        Compound::Dot,
        Compound::Gradient,
        Compound::Divergence,
        Compound::Curl,
        Compound::Laplacian,
        Compound::Del,
        Compound::Point,
        Compound::AxisOrienter,
        Compound::BodyOrienter,
        Compound::SpaceOrienter,
        Compound::QuaternionOrienter,
        Compound::ParametricRegion,
        Compound::ImplicitRegion,
    ]
    .into_iter()
    .enumerate()
    {
        let legacy = 52isize + i as isize;
        let mut bytes = Bytes::default();
        head.hash(&mut bytes);
        assert_eq!(head.legacy_index(), legacy);
        assert_eq!(bytes.0, legacy.to_ne_bytes());
    }
}
