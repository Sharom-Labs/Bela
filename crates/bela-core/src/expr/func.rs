//! Built-in functions (`Node::Func` heads).

/// Built-in functions.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
#[repr(u8)]
pub enum Func {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Sinh,
    Cosh,
    Tanh,
    Exp,
    Log,
    Abs,
    Asinh,
    Acosh,
    Atanh,
    Re,
    Im,
    Conjugate,
    Arg,
    Sign,
    Cot,
    Coth,
    Acot,
    Acoth,
    Sec,
    Csc,
    Sech,
    Csch,
    Asec,
    Acsc,
    Asech,
    Acsch,
    Heaviside,
    DiracDelta,
    Min,
    Max,
    Piecewise,
    Floor,
    Ceiling,
    Frac,
    Mod,
    Factorial,
    Factorial2,
    Binomial,
    RisingFactorial,
    FallingFactorial,
    Gamma,
    LogGamma,
    Polygamma,
    Zeta,
    Beta,
    Catalan,
    Harmonic,
    Jacobi,
    Gegenbauer,
    ChebyshevT,
    ChebyshevU,
    ChebyshevTRoot,
    ChebyshevURoot,
    Legendre,
    AssocLegendre,
    Hermite,
    HermiteProb,
    Laguerre,
    AssocLaguerre,
    Adjoint,
    Transpose,
    Fibonacci,
    Lucas,
    Tribonacci,
    Bernoulli,
    Bell,
    Euler,
    Genocchi,
    Andre,
    Partition,
    Motzkin,
    Totient,
    ReducedTotient,
    Mobius,
    Primenu,
    Primeomega,
    Primepi,
    DivisorSigma,
    UdivisorSigma,
    LegendreSymbol,
    JacobiSymbol,
    KroneckerSymbol,
    KroneckerDelta,
    Erf,
    Erfc,
    Erfi,
    Erf2,
    Erfinv,
    Erfcinv,
    Erf2inv,
    Ei,
    Expint,
    LogIntegral,
    OffsetLogIntegral,
    Si,
    Ci,
    Shi,
    Chi,
    Fresnels,
    Fresnelc,
    Erfs,
    Eis,
    Lowergamma,
    Uppergamma,
    Betainc,
    BetaincRegularized,
    Polylog,
    Lerchphi,
    DirichletEta,
    Stieltjes,
    Hyper,
    Meijerg,
    Appellf1,
    ExpPolar,
    PolarLift,
    PeriodicArgument,
    PrincipalBranch,
    Sinc,
    RiemannXi,
    LambertW,
    Besselj,
    Bessely,
    Besseli,
    Besselk,
    Hankel1,
    Hankel2,
    Jn,
    Yn,
    Hn1,
    Hn2,
    Airyai,
    Airybi,
    Airyaiprime,
    Airybiprime,
    Marcumq,
    BesseliTractable,
    BesselkTractable,
    EllipticK,
    EllipticF,
    EllipticE,
    EllipticPi,
    Rem,
    Subfactorial,
    Multigamma,
    Mathieus,
    Mathieuc,
    Mathieusprime,
    Mathieucprime,
    SingularityFunction,
    LeviCivita,
    Ynm,
    Znm,
    Digamma,
    Trigamma,
    // -- `sympy.codegen`: cfunctions, numpy_nodes, scipy_nodes, fnodes --
    Expm1,
    Log1p,
    Exp2,
    Log2,
    Fma,
    Log10,
    CSqrt,
    CCbrt,
    Hypot,
    Isnan,
    Isinf,
    Logaddexp,
    Logaddexp2,
    NpMinimum,
    NpMaximum,
    Cosm1,
    Powm1,
    FFunction,
    F95Function,
    Isign,
    Dsign,
    Cmplx,
    FKind,
    Merge,
    // -- `sympy.integrals.transforms`, `sympy.integrals.laplace` --
    MellinTransform,
    InverseMellinTransform,
    FourierTransform,
    InverseFourierTransform,
    SineTransform,
    InverseSineTransform,
    CosineTransform,
    InverseCosineTransform,
    HankelTransform,
    InverseHankelTransform,
    LaplaceTransform,
    InverseLaplaceTransform,
    JacobiSn,
    JacobiCn,
    JacobiDn,
    JacobiAmplitude,
    TruncatedFrac,
    OwensT,
}

impl Func {
    pub const ALL: [Func; 203] = [
        Func::Sin,
        Func::Cos,
        Func::Tan,
        Func::Asin,
        Func::Acos,
        Func::Atan,
        Func::Atan2,
        Func::Sinh,
        Func::Cosh,
        Func::Tanh,
        Func::Exp,
        Func::Log,
        Func::Abs,
        Func::Asinh,
        Func::Acosh,
        Func::Atanh,
        Func::Re,
        Func::Im,
        Func::Conjugate,
        Func::Arg,
        Func::Sign,
        Func::Cot,
        Func::Coth,
        Func::Acot,
        Func::Acoth,
        Func::Sec,
        Func::Csc,
        Func::Sech,
        Func::Csch,
        Func::Asec,
        Func::Acsc,
        Func::Asech,
        Func::Acsch,
        Func::Heaviside,
        Func::DiracDelta,
        Func::Min,
        Func::Max,
        Func::Piecewise,
        Func::Floor,
        Func::Ceiling,
        Func::Frac,
        Func::Mod,
        Func::Factorial,
        Func::Factorial2,
        Func::Binomial,
        Func::RisingFactorial,
        Func::FallingFactorial,
        Func::Gamma,
        Func::LogGamma,
        Func::Polygamma,
        Func::Zeta,
        Func::Beta,
        Func::Catalan,
        Func::Harmonic,
        Func::Jacobi,
        Func::Gegenbauer,
        Func::ChebyshevT,
        Func::ChebyshevU,
        Func::ChebyshevTRoot,
        Func::ChebyshevURoot,
        Func::Legendre,
        Func::AssocLegendre,
        Func::Hermite,
        Func::HermiteProb,
        Func::Laguerre,
        Func::AssocLaguerre,
        Func::Adjoint,
        Func::Transpose,
        Func::Fibonacci,
        Func::Lucas,
        Func::Tribonacci,
        Func::Bernoulli,
        Func::Bell,
        Func::Euler,
        Func::Genocchi,
        Func::Andre,
        Func::Partition,
        Func::Motzkin,
        Func::KroneckerDelta,
        Func::Erf,
        Func::Erfc,
        Func::Erfi,
        Func::Erf2,
        Func::Erfinv,
        Func::Erfcinv,
        Func::Erf2inv,
        Func::Ei,
        Func::Expint,
        Func::LogIntegral,
        Func::OffsetLogIntegral,
        Func::Si,
        Func::Ci,
        Func::Shi,
        Func::Chi,
        Func::Fresnels,
        Func::Fresnelc,
        Func::Erfs,
        Func::Eis,
        Func::Lowergamma,
        Func::Uppergamma,
        Func::Betainc,
        Func::BetaincRegularized,
        Func::Polylog,
        Func::Lerchphi,
        Func::DirichletEta,
        Func::Stieltjes,
        Func::Hyper,
        Func::Meijerg,
        Func::Appellf1,
        Func::ExpPolar,
        Func::PolarLift,
        Func::PeriodicArgument,
        Func::PrincipalBranch,
        Func::Sinc,
        Func::RiemannXi,
        Func::LambertW,
        Func::Besselj,
        Func::Bessely,
        Func::Besseli,
        Func::Besselk,
        Func::Hankel1,
        Func::Hankel2,
        Func::Jn,
        Func::Yn,
        Func::Hn1,
        Func::Hn2,
        Func::Airyai,
        Func::Airybi,
        Func::Airyaiprime,
        Func::Airybiprime,
        Func::Marcumq,
        Func::BesseliTractable,
        Func::BesselkTractable,
        Func::EllipticK,
        Func::EllipticF,
        Func::EllipticE,
        Func::EllipticPi,
        Func::Rem,
        Func::Subfactorial,
        Func::Multigamma,
        Func::Mathieus,
        Func::Mathieuc,
        Func::Mathieusprime,
        Func::Mathieucprime,
        Func::SingularityFunction,
        Func::LeviCivita,
        Func::Ynm,
        Func::Znm,
        Func::Digamma,
        Func::Trigamma,
        Func::Expm1,
        Func::Log1p,
        Func::Exp2,
        Func::Log2,
        Func::Fma,
        Func::Log10,
        Func::CSqrt,
        Func::CCbrt,
        Func::Hypot,
        Func::Isnan,
        Func::Isinf,
        Func::Logaddexp,
        Func::Logaddexp2,
        Func::NpMinimum,
        Func::NpMaximum,
        Func::Cosm1,
        Func::Powm1,
        Func::FFunction,
        Func::F95Function,
        Func::Isign,
        Func::Dsign,
        Func::Cmplx,
        Func::FKind,
        Func::Merge,
        Func::MellinTransform,
        Func::InverseMellinTransform,
        Func::FourierTransform,
        Func::InverseFourierTransform,
        Func::SineTransform,
        Func::InverseSineTransform,
        Func::CosineTransform,
        Func::InverseCosineTransform,
        Func::HankelTransform,
        Func::InverseHankelTransform,
        Func::LaplaceTransform,
        Func::InverseLaplaceTransform,
        Func::Totient,
        Func::ReducedTotient,
        Func::Mobius,
        Func::Primenu,
        Func::Primeomega,
        Func::Primepi,
        Func::DivisorSigma,
        Func::UdivisorSigma,
        Func::LegendreSymbol,
        Func::JacobiSymbol,
        Func::KroneckerSymbol,
        Func::JacobiSn,
        Func::JacobiCn,
        Func::JacobiDn,
        Func::JacobiAmplitude,
        Func::TruncatedFrac,
        Func::OwensT,
    ];

    /// The SymPy name of the function.
    pub fn name(self) -> &'static str {
        match self {
            Func::Sin => "sin",
            Func::Cos => "cos",
            Func::Tan => "tan",
            Func::Asin => "asin",
            Func::Acos => "acos",
            Func::Atan => "atan",
            Func::Atan2 => "atan2",
            Func::Sinh => "sinh",
            Func::Cosh => "cosh",
            Func::Tanh => "tanh",
            Func::Exp => "exp",
            Func::Log => "log",
            Func::Abs => "Abs",
            Func::Asinh => "asinh",
            Func::Acosh => "acosh",
            Func::Atanh => "atanh",
            Func::Re => "re",
            Func::Im => "im",
            Func::Conjugate => "conjugate",
            Func::Arg => "arg",
            Func::Sign => "sign",
            Func::Cot => "cot",
            Func::Coth => "coth",
            Func::Acot => "acot",
            Func::Acoth => "acoth",
            Func::Sec => "sec",
            Func::Csc => "csc",
            Func::Sech => "sech",
            Func::Csch => "csch",
            Func::Asec => "asec",
            Func::Acsc => "acsc",
            Func::Asech => "asech",
            Func::Acsch => "acsch",
            Func::Heaviside => "Heaviside",
            Func::DiracDelta => "DiracDelta",
            Func::Min => "Min",
            Func::Max => "Max",
            Func::Piecewise => "Piecewise",
            Func::Floor => "floor",
            Func::Ceiling => "ceiling",
            Func::Frac => "frac",
            Func::Mod => "Mod",
            Func::Factorial => "factorial",
            Func::Factorial2 => "factorial2",
            Func::Binomial => "binomial",
            Func::RisingFactorial => "RisingFactorial",
            Func::FallingFactorial => "FallingFactorial",
            Func::Gamma => "gamma",
            Func::LogGamma => "loggamma",
            Func::Polygamma => "polygamma",
            Func::Zeta => "zeta",
            Func::Beta => "beta",
            Func::Catalan => "catalan",
            Func::Harmonic => "harmonic",
            Func::Jacobi => "jacobi",
            Func::Gegenbauer => "gegenbauer",
            Func::ChebyshevT => "chebyshevt",
            Func::ChebyshevU => "chebyshevu",
            Func::ChebyshevTRoot => "chebyshevt_root",
            Func::ChebyshevURoot => "chebyshevu_root",
            Func::Legendre => "legendre",
            Func::AssocLegendre => "assoc_legendre",
            Func::Hermite => "hermite",
            Func::HermiteProb => "hermite_prob",
            Func::Laguerre => "laguerre",
            Func::AssocLaguerre => "assoc_laguerre",
            Func::Adjoint => "adjoint",
            Func::Transpose => "transpose",
            Func::Fibonacci => "fibonacci",
            Func::Lucas => "lucas",
            Func::Tribonacci => "tribonacci",
            Func::Bernoulli => "bernoulli",
            Func::Bell => "bell",
            Func::Euler => "euler",
            Func::Genocchi => "genocchi",
            Func::Andre => "andre",
            Func::Partition => "partition",
            Func::Motzkin => "motzkin",
            Func::Totient => "totient",
            Func::ReducedTotient => "reduced_totient",
            Func::Mobius => "mobius",
            Func::Primenu => "primenu",
            Func::Primeomega => "primeomega",
            Func::Primepi => "primepi",
            Func::DivisorSigma => "divisor_sigma",
            Func::UdivisorSigma => "udivisor_sigma",
            Func::LegendreSymbol => "legendre_symbol",
            Func::JacobiSymbol => "jacobi_symbol",
            Func::KroneckerSymbol => "kronecker_symbol",
            Func::KroneckerDelta => "KroneckerDelta",
            Func::Erf => "erf",
            Func::Erfc => "erfc",
            Func::Erfi => "erfi",
            Func::Erf2 => "erf2",
            Func::Erfinv => "erfinv",
            Func::Erfcinv => "erfcinv",
            Func::Erf2inv => "erf2inv",
            Func::Ei => "Ei",
            Func::Expint => "expint",
            Func::LogIntegral => "li",
            Func::OffsetLogIntegral => "Li",
            Func::Si => "Si",
            Func::Ci => "Ci",
            Func::Shi => "Shi",
            Func::Chi => "Chi",
            Func::Fresnels => "fresnels",
            Func::Fresnelc => "fresnelc",
            Func::Erfs => "_erfs",
            Func::Eis => "_eis",
            Func::Lowergamma => "lowergamma",
            Func::Uppergamma => "uppergamma",
            Func::Betainc => "betainc",
            Func::BetaincRegularized => "betainc_regularized",
            Func::Polylog => "polylog",
            Func::Lerchphi => "lerchphi",
            Func::DirichletEta => "dirichlet_eta",
            Func::Stieltjes => "stieltjes",
            Func::Hyper => "hyper",
            Func::Meijerg => "meijerg",
            Func::Appellf1 => "appellf1",
            Func::ExpPolar => "exp_polar",
            Func::PolarLift => "polar_lift",
            Func::PeriodicArgument => "periodic_argument",
            Func::PrincipalBranch => "principal_branch",
            Func::Sinc => "sinc",
            Func::RiemannXi => "riemann_xi",
            Func::LambertW => "LambertW",
            Func::Besselj => "besselj",
            Func::Bessely => "bessely",
            Func::Besseli => "besseli",
            Func::Besselk => "besselk",
            Func::Hankel1 => "hankel1",
            Func::Hankel2 => "hankel2",
            Func::Jn => "jn",
            Func::Yn => "yn",
            Func::Hn1 => "hn1",
            Func::Hn2 => "hn2",
            Func::Airyai => "airyai",
            Func::Airybi => "airybi",
            Func::Airyaiprime => "airyaiprime",
            Func::Airybiprime => "airybiprime",
            Func::Marcumq => "marcumq",
            Func::BesseliTractable => "_besseli",
            Func::BesselkTractable => "_besselk",
            Func::EllipticK => "elliptic_k",
            Func::EllipticF => "elliptic_f",
            Func::EllipticE => "elliptic_e",
            Func::EllipticPi => "elliptic_pi",
            Func::Rem => "Rem",
            Func::Subfactorial => "subfactorial",
            Func::Multigamma => "multigamma",
            Func::Mathieus => "mathieus",
            Func::Mathieuc => "mathieuc",
            Func::Mathieusprime => "mathieusprime",
            Func::Mathieucprime => "mathieucprime",
            Func::SingularityFunction => "SingularityFunction",
            Func::LeviCivita => "LeviCivita",
            Func::Ynm => "Ynm",
            Func::Znm => "Znm",
            Func::Digamma => "digamma",
            Func::Trigamma => "trigamma",
            Func::Expm1 => "expm1",
            Func::Log1p => "log1p",
            Func::Exp2 => "exp2",
            Func::Log2 => "log2",
            Func::Fma => "fma",
            Func::Log10 => "log10",
            Func::CSqrt => "Sqrt",
            Func::CCbrt => "Cbrt",
            Func::Hypot => "hypot",
            Func::Isnan => "isnan",
            Func::Isinf => "isinf",
            Func::Logaddexp => "logaddexp",
            Func::Logaddexp2 => "logaddexp2",
            Func::NpMinimum => "minimum",
            Func::NpMaximum => "maximum",
            Func::Cosm1 => "cosm1",
            Func::Powm1 => "powm1",
            Func::FFunction => "FFunction",
            Func::F95Function => "F95Function",
            Func::Isign => "isign",
            Func::Dsign => "dsign",
            Func::Cmplx => "cmplx",
            Func::FKind => "kind",
            Func::Merge => "merge",
            Func::MellinTransform => "MellinTransform",
            Func::InverseMellinTransform => "InverseMellinTransform",
            Func::FourierTransform => "FourierTransform",
            Func::InverseFourierTransform => "InverseFourierTransform",
            Func::SineTransform => "SineTransform",
            Func::InverseSineTransform => "InverseSineTransform",
            Func::CosineTransform => "CosineTransform",
            Func::InverseCosineTransform => "InverseCosineTransform",
            Func::HankelTransform => "HankelTransform",
            Func::InverseHankelTransform => "InverseHankelTransform",
            Func::LaplaceTransform => "LaplaceTransform",
            Func::InverseLaplaceTransform => "InverseLaplaceTransform",
            Func::JacobiSn => "jacobi_sn",
            Func::JacobiCn => "jacobi_cn",
            Func::JacobiDn => "jacobi_dn",
            Func::JacobiAmplitude => "jacobi_amplitude",
            Func::TruncatedFrac => "TruncatedFrac",
            Func::OwensT => "owens_t",
        }
    }

    pub fn from_name(name: &str) -> Option<Func> {
        Func::ALL.into_iter().find(|f| f.name() == name)
    }

    /// The (least) number of arguments.
    pub fn arity(self) -> usize {
        match self {
            Func::Atan2
            | Func::Heaviside
            | Func::Mod
            | Func::Binomial
            | Func::RisingFactorial
            | Func::FallingFactorial
            | Func::Polygamma
            | Func::JacobiSn
            | Func::JacobiCn
            | Func::JacobiDn
            | Func::JacobiAmplitude
            | Func::ChebyshevT
            | Func::ChebyshevU
            | Func::ChebyshevTRoot
            | Func::ChebyshevURoot
            | Func::Legendre
            | Func::Hermite
            | Func::HermiteProb
            | Func::Laguerre
            | Func::KroneckerDelta
            | Func::Erf2
            | Func::Erf2inv
            | Func::OwensT
            | Func::Expint
            | Func::Lowergamma
            | Func::Uppergamma
            | Func::Polylog
            | Func::PeriodicArgument
            | Func::PrincipalBranch
            | Func::Rem
            | Func::Multigamma
            | Func::Hypot
            | Func::Logaddexp
            | Func::Logaddexp2
            | Func::Powm1
            | Func::Isign
            | Func::Dsign
            | Func::Cmplx
            | Func::LegendreSymbol
            | Func::JacobiSymbol
            | Func::KroneckerSymbol => 2,
            Func::Fma | Func::Merge => 3,
            Func::InverseMellinTransform => 5,
            Func::HankelTransform
            | Func::InverseHankelTransform
            | Func::InverseLaplaceTransform => 4,
            f if f.is_transform() => 3,
            f if f.is_bessel() || matches!(f, Func::EllipticF | Func::EllipticPi) => 2,
            Func::BesseliTractable | Func::BesselkTractable => 2,
            Func::Marcumq
            | Func::Mathieus
            | Func::Mathieuc
            | Func::Mathieusprime
            | Func::Mathieucprime
            | Func::SingularityFunction => 3,
            Func::Gegenbauer
            | Func::AssocLegendre
            | Func::AssocLaguerre
            | Func::Lerchphi
            | Func::Hyper
            | Func::Meijerg => 3,
            Func::Jacobi | Func::Betainc | Func::BetaincRegularized | Func::Ynm | Func::Znm => 4,
            Func::Appellf1 => 6,
            Func::Min | Func::Max | Func::Piecewise | Func::LeviCivita => 0,
            Func::NpMinimum | Func::NpMaximum | Func::FFunction | Func::F95Function => 0,
            _ => 1,
        }
    }

    /// The greatest number of arguments (`DiracDelta(x, k)` takes one or
    /// two).
    pub fn max_arity(self) -> usize {
        match self {
            Func::DiracDelta
            | Func::Zeta
            | Func::Beta
            | Func::Harmonic
            | Func::Fibonacci
            | Func::Tribonacci
            | Func::Bernoulli
            | Func::Euler
            | Func::Genocchi
            | Func::DirichletEta
            | Func::Stieltjes
            | Func::LambertW
            | Func::Log
            | Func::EllipticE
            | Func::DivisorSigma
            | Func::UdivisorSigma => 2,
            Func::EllipticPi => 3,
            Func::Bell | Func::KroneckerDelta => 3,
            Func::Min | Func::Max | Func::Piecewise | Func::LeviCivita => usize::MAX,
            Func::NpMinimum | Func::NpMaximum | Func::FFunction | Func::F95Function => usize::MAX,
            f => f.arity(),
        }
    }

    /// The number sequences of `sympy/functions/combinatorial/numbers.py`
    /// beyond `catalan` and `harmonic` (`build/numbers`).
    pub fn is_comb_number(self) -> bool {
        matches!(
            self,
            Func::Fibonacci
                | Func::Lucas
                | Func::Tribonacci
                | Func::Bernoulli
                | Func::Bell
                | Func::Euler
                | Func::Genocchi
                | Func::Andre
                | Func::Partition
                | Func::Motzkin
        )
    }

    /// The number-theory classes of `sympy/functions/combinatorial/
    /// numbers.py` (`build/numbers/ntfunc`).
    pub fn is_nt_func(self) -> bool {
        matches!(
            self,
            Func::Totient
                | Func::ReducedTotient
                | Func::Mobius
                | Func::Primenu
                | Func::Primeomega
                | Func::Primepi
                | Func::DivisorSigma
                | Func::UdivisorSigma
                | Func::LegendreSymbol
                | Func::JacobiSymbol
                | Func::KroneckerSymbol
        )
    }

    /// F1 payloads preceding the legacy special-function range.
    /// Tags, arity and hashing stay kernel-owned; no ordinal is changed.
    pub fn is_function_payload(self) -> bool {
        self.is_comb_number()
            || self.is_nt_func()
            || matches!(
                self,
                Func::Factorial
                    | Func::Factorial2
                    | Func::Binomial
                    | Func::RisingFactorial
                    | Func::FallingFactorial
                    | Func::Gamma
                    | Func::LogGamma
                    | Func::Polygamma
                    | Func::Zeta
                    | Func::Beta
                    | Func::Catalan
                    | Func::Harmonic
                    | Func::Heaviside
                    | Func::DiracDelta
            )
    }

    /// Functions of Bela that SymPy doesn't have.
    pub fn is_native_special(self) -> bool {
        matches!(
            self,
            Func::JacobiSn
                | Func::JacobiCn
                | Func::JacobiDn
                | Func::JacobiAmplitude
                | Func::TruncatedFrac
                | Func::OwensT
        )
    }

    /// The special functions of `build/special` (`error_functions.py`,
    /// `hyper.py`, `zeta_functions.py`, `beta_functions.py`, the incomplete
    /// gamma functions), and the polar helpers `exp_polar`, `polar_lift`,
    /// `periodic_argument`, `principal_branch` and `sinc`.
    pub fn is_special_fn(self) -> bool {
        (self as u8) >= (Func::Erf as u8)
            && !self.is_codegen_fn()
            && !self.is_transform()
            && self != Func::TruncatedFrac
    }

    /// The functions of `sympy.codegen` (`cfunctions`, `numpy_nodes`,
    /// `scipy_nodes`, `fnodes`; see `crate::codegen::functions`).
    pub fn is_codegen_fn(self) -> bool {
        matches!(
            self,
            Func::Expm1
                | Func::Log1p
                | Func::Exp2
                | Func::Log2
                | Func::Fma
                | Func::Log10
                | Func::CSqrt
                | Func::CCbrt
                | Func::Hypot
                | Func::Isnan
                | Func::Isinf
                | Func::Logaddexp
                | Func::Logaddexp2
                | Func::NpMinimum
                | Func::NpMaximum
                | Func::Cosm1
                | Func::Powm1
                | Func::FFunction
                | Func::F95Function
                | Func::Isign
                | Func::Dsign
                | Func::Cmplx
                | Func::FKind
                | Func::Merge
        )
    }

    /// The integral transforms of `sympy/integrals/transforms.py` and
    /// `laplace.py` (subclasses of `IntegralTransform`).
    pub fn is_transform(self) -> bool {
        (Func::MellinTransform as u8..=Func::InverseLaplaceTransform as u8).contains(&(self as u8))
    }

    /// The Fortran functions of `sympy.codegen.fnodes` (`FFunction` and
    /// its subclasses), and the Fortran standard each requires.
    pub fn fortran_standard(self) -> Option<i64> {
        match self {
            Func::FFunction | Func::Isign | Func::Dsign | Func::Cmplx | Func::FKind => Some(77),
            Func::F95Function | Func::Merge => Some(95),
            _ => None,
        }
    }

    /// The subclasses of `BesselBase` (`sympy/functions/special/bessel.py`).
    pub fn is_bessel(self) -> bool {
        matches!(
            self,
            Func::Besselj
                | Func::Bessely
                | Func::Besseli
                | Func::Besselk
                | Func::Hankel1
                | Func::Hankel2
                | Func::Jn
                | Func::Yn
                | Func::Hn1
                | Func::Hn2
        )
    }

    /// The classes of `sympy/functions/special/polynomials.py`.
    pub fn is_orthopoly(self) -> bool {
        matches!(
            self,
            Func::Jacobi
                | Func::Gegenbauer
                | Func::ChebyshevT
                | Func::ChebyshevU
                | Func::ChebyshevTRoot
                | Func::ChebyshevURoot
                | Func::Legendre
                | Func::AssocLegendre
                | Func::Hermite
                | Func::HermiteProb
                | Func::Laguerre
                | Func::AssocLaguerre
        )
    }
}
