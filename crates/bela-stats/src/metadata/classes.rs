//! The classes of `sympy.stats` that bela represents as
//! `Compound::Ext` family-92 nodes, with SymPy's
//! arguments.

macro_rules! classes {
    ($($(#[$doc:meta])* $v:ident => $module:literal,)*) => {
        /// A class of `sympy.stats`: random symbols, probability spaces,
        /// domains, distributions, processes and the symbolic probability
        /// expressions.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
        pub enum StatsClass {
            $($(#[$doc])* $v,)*
        }

        impl StatsClass {
            pub const ALL: &'static [StatsClass] = &[$(StatsClass::$v,)*];

            /// The SymPy class name.
            pub fn name(self) -> &'static str {
                match self {
                    $(StatsClass::$v => stringify!($v),)*
                }
            }

            /// The `sympy.stats` module defining the class.
            pub fn module(self) -> &'static str {
                match self {
                    $(StatsClass::$v => $module,)*
                }
            }
        }
    };
}

classes! {
    // -- random symbols (Exprs) --
    RandomSymbol => "rv",
    RandomIndexedSymbol => "rv",
    RandomMatrixSymbol => "rv",
    JointRandomSymbol => "joint_rv",
    // -- symbolic probability (Exprs) --
    Probability => "symbolic_probability",
    Expectation => "symbolic_probability",
    Variance => "symbolic_probability",
    Covariance => "symbolic_probability",
    Moment => "symbolic_probability",
    CentralMoment => "symbolic_probability",
    ExpectationMatrix => "symbolic_multivariate_probability",
    VarianceMatrix => "symbolic_multivariate_probability",
    CrossCovarianceMatrix => "symbolic_multivariate_probability",
    // -- Booleans --
    TransitionMatrixOf => "stochastic_process_types",
    GeneratorMatrixOf => "stochastic_process_types",
    StochasticStateSpaceOf => "stochastic_process_types",
    // -- domains --
    RandomDomain => "rv",
    SingleDomain => "rv",
    MatrixDomain => "rv",
    ConditionalDomain => "rv",
    ProductDomain => "rv",
    ContinuousDomain => "crv",
    SingleContinuousDomain => "crv",
    ProductContinuousDomain => "crv",
    ConditionalContinuousDomain => "crv",
    DiscreteDomain => "drv",
    SingleDiscreteDomain => "drv",
    ConditionalDiscreteDomain => "drv",
    ProductDiscreteDomain => "drv",
    FiniteDomain => "frv",
    SingleFiniteDomain => "frv",
    ProductFiniteDomain => "frv",
    ConditionalFiniteDomain => "frv",
    // -- probability spaces --
    PSpace => "rv",
    SinglePSpace => "rv",
    ProductPSpace => "rv",
    IndependentProductPSpace => "rv",
    ContinuousPSpace => "crv",
    SingleContinuousPSpace => "crv",
    DiscretePSpace => "drv",
    SingleDiscretePSpace => "drv",
    FinitePSpace => "frv",
    SingleFinitePSpace => "frv",
    ProductFinitePSpace => "frv",
    JointPSpace => "joint_rv",
    CompoundPSpace => "compound_rv",
    StochasticPSpace => "stochastic_process",
    RandomMatrixPSpace => "random_matrix",
    MatrixPSpace => "matrix_distributions",
    // -- other Basics of rv --
    Density => "rv",
    // -- distributions: the abstract bases --
    Distribution => "rv",
    ContinuousDistribution => "crv",
    SingleContinuousDistribution => "crv",
    DiscreteDistribution => "drv",
    SingleDiscreteDistribution => "drv",
    SingleFiniteDistribution => "frv",
    JointDistribution => "joint_rv",
    MarginalDistribution => "joint_rv",
    CompoundDistribution => "compound_rv",
    MatrixDistribution => "matrix_distributions",
    // -- continuous distributions --
    ContinuousDistributionHandmade => "crv_types",
    ArcsinDistribution => "crv_types",
    BeniniDistribution => "crv_types",
    BetaDistribution => "crv_types",
    BetaNoncentralDistribution => "crv_types",
    BetaPrimeDistribution => "crv_types",
    BoundedParetoDistribution => "crv_types",
    CauchyDistribution => "crv_types",
    ChiDistribution => "crv_types",
    ChiNoncentralDistribution => "crv_types",
    ChiSquaredDistribution => "crv_types",
    DagumDistribution => "crv_types",
    DavisDistribution => "crv_types",
    ExGaussianDistribution => "crv_types",
    ExponentialDistribution => "crv_types",
    ExponentialPowerDistribution => "crv_types",
    FDistributionDistribution => "crv_types",
    FisherZDistribution => "crv_types",
    FrechetDistribution => "crv_types",
    GammaDistribution => "crv_types",
    GammaInverseDistribution => "crv_types",
    GumbelDistribution => "crv_types",
    GompertzDistribution => "crv_types",
    KumaraswamyDistribution => "crv_types",
    LaplaceDistribution => "crv_types",
    LevyDistribution => "crv_types",
    LogCauchyDistribution => "crv_types",
    LogisticDistribution => "crv_types",
    LogLogisticDistribution => "crv_types",
    LogitNormalDistribution => "crv_types",
    LogNormalDistribution => "crv_types",
    LomaxDistribution => "crv_types",
    MaxwellDistribution => "crv_types",
    MoyalDistribution => "crv_types",
    NakagamiDistribution => "crv_types",
    NormalDistribution => "crv_types",
    GaussianInverseDistribution => "crv_types",
    ParetoDistribution => "crv_types",
    PowerFunctionDistribution => "crv_types",
    QuadraticUDistribution => "crv_types",
    RaisedCosineDistribution => "crv_types",
    RayleighDistribution => "crv_types",
    ReciprocalDistribution => "crv_types",
    ShiftedGompertzDistribution => "crv_types",
    StudentTDistribution => "crv_types",
    TrapezoidalDistribution => "crv_types",
    TriangularDistribution => "crv_types",
    UniformDistribution => "crv_types",
    UniformSumDistribution => "crv_types",
    VonMisesDistribution => "crv_types",
    WeibullDistribution => "crv_types",
    WignerSemicircleDistribution => "crv_types",
    // -- discrete distributions --
    DiscreteDistributionHandmade => "drv_types",
    FlorySchulzDistribution => "drv_types",
    GeometricDistribution => "drv_types",
    HermiteDistribution => "drv_types",
    LogarithmicDistribution => "drv_types",
    NegativeBinomialDistribution => "drv_types",
    PoissonDistribution => "drv_types",
    SkellamDistribution => "drv_types",
    YuleSimonDistribution => "drv_types",
    ZetaDistribution => "drv_types",
    // -- finite distributions --
    FiniteDistributionHandmade => "frv_types",
    DiscreteUniformDistribution => "frv_types",
    DieDistribution => "frv_types",
    BernoulliDistribution => "frv_types",
    BinomialDistribution => "frv_types",
    BetaBinomialDistribution => "frv_types",
    HypergeometricDistribution => "frv_types",
    RademacherDistribution => "frv_types",
    IdealSolitonDistribution => "frv_types",
    RobustSolitonDistribution => "frv_types",
    // -- joint distributions --
    JointDistributionHandmade => "joint_rv_types",
    MultivariateNormalDistribution => "joint_rv_types",
    MultivariateLaplaceDistribution => "joint_rv_types",
    MultivariateTDistribution => "joint_rv_types",
    NormalGammaDistribution => "joint_rv_types",
    MultivariateBetaDistribution => "joint_rv_types",
    MultivariateEwensDistribution => "joint_rv_types",
    GeneralizedMultivariateLogGammaDistribution => "joint_rv_types",
    MultinomialDistribution => "joint_rv_types",
    NegativeMultinomialDistribution => "joint_rv_types",
    // -- matrix distributions --
    MatrixGammaDistribution => "matrix_distributions",
    WishartDistribution => "matrix_distributions",
    MatrixNormalDistribution => "matrix_distributions",
    MatrixStudentTDistribution => "matrix_distributions",
    // -- stochastic processes --
    StochasticProcess => "stochastic_process_types",
    DiscreteTimeStochasticProcess => "stochastic_process_types",
    ContinuousTimeStochasticProcess => "stochastic_process_types",
    MarkovProcess => "stochastic_process_types",
    DiscreteMarkovChain => "stochastic_process_types",
    ContinuousMarkovChain => "stochastic_process_types",
    BernoulliProcess => "stochastic_process_types",
    CountingProcess => "stochastic_process_types",
    PoissonProcess => "stochastic_process_types",
    WienerProcess => "stochastic_process_types",
    GammaProcess => "stochastic_process_types",
    // -- random matrix models --
    RandomMatrixEnsembleModel => "random_matrix_models",
    GaussianEnsembleModel => "random_matrix_models",
    GaussianUnitaryEnsembleModel => "random_matrix_models",
    GaussianOrthogonalEnsembleModel => "random_matrix_models",
    GaussianSymplecticEnsembleModel => "random_matrix_models",
    CircularEnsembleModel => "random_matrix_models",
    CircularUnitaryEnsembleModel => "random_matrix_models",
    CircularOrthogonalEnsembleModel => "random_matrix_models",
    CircularSymplecticEnsembleModel => "random_matrix_models",
}

use StatsClass as C;

impl StatsClass {
    /// The class of a SymPy class name.
    pub fn from_name(name: &str) -> Option<StatsClass> {
        StatsClass::ALL.iter().copied().find(|c| c.name() == name)
    }

    /// Whether instances are `RandomSymbol`s (or subclasses).
    pub fn is_random_symbol(self) -> bool {
        self <= C::JointRandomSymbol
    }

    /// Matrix-valued probability expressions, including random matrix symbols.
    pub fn is_matrix(self) -> bool {
        matches!(
            self,
            C::RandomMatrixSymbol
                | C::ExpectationMatrix
                | C::VarianceMatrix
                | C::CrossCovarianceMatrix
        )
    }

    /// Whether instances are SymPy `Expr`s: the random symbols and the
    /// symbolic probability expressions.
    pub fn is_expr(self) -> bool {
        self <= C::CrossCovarianceMatrix
    }

    /// Whether instances are SymPy `Boolean`s.
    pub fn is_boolean(self) -> bool {
        matches!(
            self,
            C::TransitionMatrixOf | C::GeneratorMatrixOf | C::StochasticStateSpaceOf
        )
    }

    /// Whether this is a `RandomDomain` class.
    pub fn is_domain(self) -> bool {
        (C::RandomDomain..=C::ConditionalFiniteDomain).contains(&self)
    }

    /// Whether this is a `PSpace` class.
    pub fn is_pspace(self) -> bool {
        (C::PSpace..=C::MatrixPSpace).contains(&self)
    }

    /// Whether this is a `Distribution` class.
    pub fn is_distribution(self) -> bool {
        (C::Distribution..=C::MatrixStudentTDistribution).contains(&self)
    }

    /// Whether this is a single continuous distribution (a
    /// `SingleContinuousDistribution` subclass).
    pub fn is_single_continuous(self) -> bool {
        self == C::SingleContinuousDistribution
            || (C::ContinuousDistributionHandmade..=C::WignerSemicircleDistribution).contains(&self)
    }

    /// Whether this is a continuous distribution (`ContinuousDistribution`).
    pub fn is_continuous_distribution(self) -> bool {
        self == C::ContinuousDistribution || self.is_single_continuous()
    }

    /// Whether this is a single discrete distribution (a
    /// `SingleDiscreteDistribution` subclass).
    pub fn is_single_discrete(self) -> bool {
        self == C::SingleDiscreteDistribution
            || (C::DiscreteDistributionHandmade..=C::ZetaDistribution).contains(&self)
    }

    /// Whether this is a discrete distribution (`DiscreteDistribution`).
    pub fn is_discrete_distribution(self) -> bool {
        self == C::DiscreteDistribution || self.is_single_discrete()
    }

    /// Whether this is a single finite distribution.
    pub fn is_single_finite(self) -> bool {
        self == C::SingleFiniteDistribution
            || (C::FiniteDistributionHandmade..=C::RobustSolitonDistribution).contains(&self)
    }

    /// Whether this is a joint distribution (`JointDistribution`).
    pub fn is_joint_distribution(self) -> bool {
        self == C::JointDistribution
            || (C::JointDistributionHandmade..=C::NegativeMultinomialDistribution).contains(&self)
    }

    /// Whether this is a matrix distribution (`MatrixDistribution`).
    pub fn is_matrix_distribution(self) -> bool {
        self == C::MatrixDistribution
            || (C::MatrixGammaDistribution..=C::MatrixStudentTDistribution).contains(&self)
    }

    /// Whether this is a `StochasticProcess` class.
    pub fn is_process(self) -> bool {
        (C::StochasticProcess..=C::GammaProcess).contains(&self)
    }

    /// Whether this is a random matrix ensemble model.
    pub fn is_ensemble(self) -> bool {
        (C::RandomMatrixEnsembleModel..=C::CircularSymplecticEnsembleModel).contains(&self)
    }

    /// Whether this is a continuous domain (`ContinuousDomain`).
    pub fn is_continuous_domain(self) -> bool {
        (C::ContinuousDomain..=C::ConditionalContinuousDomain).contains(&self)
    }

    /// Whether this is a discrete domain (`DiscreteDomain`).
    pub fn is_discrete_domain(self) -> bool {
        (C::DiscreteDomain..=C::ProductDiscreteDomain).contains(&self)
    }

    /// Whether this is a finite domain (`FiniteDomain`).
    pub fn is_finite_domain(self) -> bool {
        (C::FiniteDomain..=C::ConditionalFiniteDomain).contains(&self)
    }

    /// Whether this is a `ProductDomain` (or a subclass).
    pub fn is_product_domain(self) -> bool {
        matches!(
            self,
            C::ProductDomain
                | C::ProductContinuousDomain
                | C::ProductDiscreteDomain
                | C::ProductFiniteDomain
                | C::ConditionalFiniteDomain
        )
    }

    /// Whether this is a `ConditionalDomain` (or a subclass).
    pub fn is_conditional_domain(self) -> bool {
        matches!(
            self,
            C::ConditionalDomain
                | C::ConditionalContinuousDomain
                | C::ConditionalDiscreteDomain
                | C::ConditionalFiniteDomain
        )
    }

    /// Whether this is a `SingleDomain` (or a subclass).
    pub fn is_single_domain(self) -> bool {
        matches!(
            self,
            C::SingleDomain | C::SingleContinuousDomain | C::SingleDiscreteDomain
        )
    }

    /// Whether this is a `SinglePSpace` (or a subclass).
    pub fn is_single_pspace(self) -> bool {
        matches!(
            self,
            C::SinglePSpace
                | C::SingleContinuousPSpace
                | C::SingleDiscretePSpace
                | C::SingleFinitePSpace
        )
    }

    /// Whether this is a `ContinuousPSpace` (or a subclass).
    pub fn is_continuous_pspace(self) -> bool {
        matches!(self, C::ContinuousPSpace | C::SingleContinuousPSpace)
    }

    /// Whether this is a `DiscretePSpace` (or a subclass).
    pub fn is_discrete_pspace(self) -> bool {
        matches!(self, C::DiscretePSpace | C::SingleDiscretePSpace)
    }

    /// Whether this is a `FinitePSpace` (or a subclass).
    pub fn is_finite_pspace(self) -> bool {
        matches!(
            self,
            C::FinitePSpace | C::SingleFinitePSpace | C::ProductFinitePSpace
        )
    }

    /// Whether this is an `IndependentProductPSpace` (or a subclass).
    pub fn is_independent_product_pspace(self) -> bool {
        matches!(self, C::IndependentProductPSpace | C::ProductFinitePSpace)
    }
}
