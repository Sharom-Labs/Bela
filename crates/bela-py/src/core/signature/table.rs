//! SymPy's signatures of the classes whose `inspect.signature` bela can't
//! derive from a native constructor: those SymPy reads from `eval` (the
//! built-in functions, `Mod`, the Boolean functions), and those whose
//! native constructor is shared or generic (the domains, ...); by bela
//! home `module.qualname`. Generated from SymPy's `inspect.signature`.

/// The parameter list of the class at `home`, if listed.
pub(super) fn lookup(home: &str) -> Option<&'static str> {
    SIGNATURES
        .iter()
        .find(|(_, homes)| homes.contains(&home))
        .map(|(sig, _)| *sig)
}

const SIGNATURES: &[(&str, &[&str])] = &[
    (
        "(arg)",
        &[
            "codegen.cfunctions.exp2",
            "codegen.cfunctions.expm1",
            "codegen.cfunctions.isinf",
            "codegen.cfunctions.isnan",
            "codegen.cfunctions.log10",
            "codegen.cfunctions.log1p",
            "codegen.cfunctions.log2",
            "core._boolalg.Not",
            "functions.combinatorial.factorials.factorial2",
            "functions.combinatorial.factorials.subfactorial",
            "functions.elementary.complexes.Abs",
            "functions.elementary.complexes.adjoint",
            "functions.elementary.complexes.arg",
            "functions.elementary.complexes.conjugate",
            "functions.elementary.complexes.im",
            "functions.elementary.complexes.polar_lift",
            "functions.elementary.complexes.re",
            "functions.elementary.complexes.sign",
            "functions.elementary.complexes.transpose",
            "functions.elementary.exponential.exp",
            "functions.elementary.hyperbolic.ReciprocalHyperbolicFunction",
            "functions.elementary.hyperbolic.acosh",
            "functions.elementary.hyperbolic.acoth",
            "functions.elementary.hyperbolic.acsch",
            "functions.elementary.hyperbolic.asech",
            "functions.elementary.hyperbolic.asinh",
            "functions.elementary.hyperbolic.atanh",
            "functions.elementary.hyperbolic.cosh",
            "functions.elementary.hyperbolic.coth",
            "functions.elementary.hyperbolic.csch",
            "functions.elementary.hyperbolic.sech",
            "functions.elementary.hyperbolic.sinh",
            "functions.elementary.hyperbolic.tanh",
            "functions.elementary.integers.RoundFunction",
            "functions.elementary.integers.ceiling",
            "functions.elementary.integers.floor",
            "functions.elementary.integers.frac",
            "functions.elementary.trigonometric.ReciprocalTrigonometricFunction",
            "functions.elementary.trigonometric.acos",
            "functions.elementary.trigonometric.acot",
            "functions.elementary.trigonometric.acsc",
            "functions.elementary.trigonometric.asec",
            "functions.elementary.trigonometric.asin",
            "functions.elementary.trigonometric.atan",
            "functions.elementary.trigonometric.cos",
            "functions.elementary.trigonometric.cot",
            "functions.elementary.trigonometric.csc",
            "functions.elementary.trigonometric.sec",
            "functions.elementary.trigonometric.sin",
            "functions.elementary.trigonometric.sinc",
            "functions.elementary.trigonometric.tan",
            "functions.special.bessel.airyai",
            "functions.special.bessel.airyaiprime",
            "functions.special.bessel.airybi",
            "functions.special.bessel.airybiprime",
            "functions.special.error_functions.erf",
            "functions.special.error_functions.erfc",
            "functions.special.gamma_functions.gamma",
            "physics.quantum.dagger.Dagger",
            "printing.rust.float_ceiling",
            "printing.rust.float_floor",
        ],
    ),
    (
        "()",
        &[
            "core.numbers.IntegerConstant",
            "core.numbers.NumberSymbol",
            "core.numbers.RationalConstant",
            "physics.biomechanics.curve.CharacteristicCurveFunction",
            "polys.domains.characteristiczero.CharacteristicZero",
            "polys.domains.compositedomain.CompositeDomain",
            "polys.domains.domain.Domain",
            "polys.domains.expressiondomain.ExpressionDomain",
            "polys.domains.expressionrawdomain.ExpressionRawDomain",
            "polys.domains.field.Field",
            "polys.domains.gaussiandomains.GaussianIntegerRing",
            "polys.domains.gaussiandomains.GaussianRationalField",
            "polys.domains.integerring.IntegerRing",
            "polys.domains.rationalfield.RationalField",
            "polys.domains.ring.Ring",
            "polys.domains.simpledomain.SimpleDomain",
        ],
    ),
    (
        "(z)",
        &[
            "functions.special.error_functions.Chi",
            "functions.special.error_functions.Ci",
            "functions.special.error_functions.Ei",
            "functions.special.error_functions.FresnelIntegral",
            "functions.special.error_functions.Li",
            "functions.special.error_functions.Shi",
            "functions.special.error_functions.Si",
            "functions.special.error_functions.TrigonometricIntegral",
            "functions.special.error_functions.erfcinv",
            "functions.special.error_functions.erfi",
            "functions.special.error_functions.erfinv",
            "functions.special.error_functions.fresnelc",
            "functions.special.error_functions.fresnels",
            "functions.special.error_functions.li",
            "functions.special.gamma_functions.digamma",
            "functions.special.gamma_functions.loggamma",
            "functions.special.gamma_functions.trigamma",
        ],
    ),
    (
        "(nu, z)",
        &[
            "functions.special.bessel.BesselBase",
            "functions.special.bessel.SphericalBesselBase",
            "functions.special.bessel.SphericalHankelBase",
            "functions.special.bessel.besseli",
            "functions.special.bessel.besselj",
            "functions.special.bessel.besselk",
            "functions.special.bessel.bessely",
            "functions.special.bessel.hankel1",
            "functions.special.bessel.hankel2",
            "functions.special.bessel.hn1",
            "functions.special.bessel.hn2",
            "functions.special.bessel.jn",
            "functions.special.bessel.yn",
            "functions.special.error_functions.expint",
        ],
    ),
    (
        "(*args)",
        &[
            "core._boolalg.And",
            "core._boolalg.BooleanFunction",
            "core._boolalg.Equivalent",
            "core._boolalg.ITE",
            "core._boolalg.Implies",
            "core._boolalg.Or",
            "core._boolalg.Xor",
            "functions.elementary.miscellaneous.Max",
            "functions.elementary.miscellaneous.Min",
            "logic.boolalg.Exclusive",
            "logic.boolalg.Nand",
            "logic.boolalg.Nor",
            "logic.boolalg.Xnor",
        ],
    ),
    (
        "(n)",
        &[
            "functions.combinatorial._number_theory.mobius",
            "functions.combinatorial._number_theory.primenu",
            "functions.combinatorial._number_theory.primeomega",
            "functions.combinatorial._number_theory.primepi",
            "functions.combinatorial._number_theory.reduced_totient",
            "functions.combinatorial._number_theory.totient",
            "functions.combinatorial.factorials.factorial",
            "functions.combinatorial.numbers.andre",
            "functions.combinatorial.numbers.catalan",
            "functions.combinatorial.numbers.lucas",
            "functions.combinatorial.numbers.motzkin",
            "functions.combinatorial.numbers.partition",
        ],
    ),
    (
        "(n, x)",
        &[
            "functions.special.polynomials.chebyshevt",
            "functions.special.polynomials.chebyshevu",
            "functions.special.polynomials.hermite",
            "functions.special.polynomials.hermite_prob",
            "functions.special.polynomials.laguerre",
            "functions.special.polynomials.legendre",
        ],
    ),
    (
        "(a, q, z)",
        &[
            "functions.special.mathieu_functions.mathieuc",
            "functions.special.mathieu_functions.mathieucprime",
            "functions.special.mathieu_functions.mathieus",
            "functions.special.mathieu_functions.mathieusprime",
        ],
    ),
    (
        "(mod, symmetric=True)",
        &["polys.domains.finitefield.FiniteField"],
    ),
    (
        "(n, k)",
        &[
            "functions.combinatorial.factorials.binomial",
            "functions.special.polynomials.chebyshevt_root",
            "functions.special.polynomials.chebyshevu_root",
        ],
    ),
    (
        "(n, x=None)",
        &[
            "functions.combinatorial.numbers.bernoulli",
            "functions.combinatorial.numbers.euler",
            "functions.combinatorial.numbers.genocchi",
        ],
    ),
    (
        "(dom, *gens, **opts)",
        &[
            "polys.domains.old_polynomialring.GlobalPolynomialRing",
            "polys.domains.old_polynomialring.PolynomialRingBase",
        ],
    ),
    (
        "(n, k=1)",
        &[
            "functions.combinatorial._number_theory.divisor_sigma",
            "functions.combinatorial._number_theory.udivisor_sigma",
        ],
    ),
    (
        "(n, m, theta, phi)",
        &[
            "functions.special.spherical_harmonics.Ynm",
            "functions.special.spherical_harmonics.Znm",
        ],
    ),
    (
        "(n, sym=None)",
        &[
            "functions.combinatorial.numbers.fibonacci",
            "functions.combinatorial.numbers.tribonacci",
        ],
    ),
    (
        "(p, q)",
        &["core.mod.Mod", "functions.elementary.miscellaneous.Rem"],
    ),
    (
        "(prec=None, dps=None, tol=None)",
        &[
            "polys.domains.complexfield.ComplexField",
            "polys.domains.realfield.RealField",
        ],
    ),
    (
        "(s, a=None)",
        &[
            "functions.special.zeta_functions.dirichlet_eta",
            "functions.special.zeta_functions.zeta",
        ],
    ),
    (
        "(x, k)",
        &[
            "functions.combinatorial.factorials.FallingFactorial",
            "functions.combinatorial.factorials.RisingFactorial",
        ],
    ),
    (
        "(x, y)",
        &[
            "functions.special.error_functions.erf2",
            "functions.special.error_functions.erf2inv",
        ],
    ),
    ("(*_args)", &["functions.elementary.piecewise.Piecewise"]),
    (
        "(*args, **assumptions)",
        &["functions.elementary.miscellaneous.MinMaxBase"],
    ),
    ("(a, b)", &["physics.secondquant.Commutator"]),
    (
        "(a, b1, b2, c, x, y)",
        &["functions.special.hyper.appellf1"],
    ),
    (
        "(a, n)",
        &["functions.combinatorial._number_theory.kronecker_symbol"],
    ),
    (
        "(a, p)",
        &["functions.combinatorial._number_theory.legendre_symbol"],
    ),
    ("(a, x)", &["functions.special.gamma_functions.lowergamma"]),
    ("(h, a)", &["functions.special.error_functions.owens_t"]),
    ("(a, z)", &["functions.special.gamma_functions.uppergamma"]),
    ("(ap, bq, z)", &["functions.special.hyper.hyper"]),
    (
        "(ar, period)",
        &["functions.elementary.complexes.periodic_argument"],
    ),
    (
        "(arg, H0=1/2)",
        &["functions.special.delta_functions.Heaviside"],
    ),
    (
        "(arg, base=None)",
        &["functions.elementary.exponential.log"],
    ),
    (
        "(arg, k=0)",
        &["functions.special.delta_functions.DiracDelta"],
    ),
    (
        "(dom, *ext, alias=None)",
        &["polys.domains.algebraicfield.AlgebraicField"],
    ),
    (
        "(dom, *gens)",
        &["polys.domains.old_fractionfield.FractionField"],
    ),
    (
        "(domain_or_field, symbols=None, order=None)",
        &["polys.domains.fractionfield.FractionField"],
    ),
    (
        "(domain_or_ring, symbols=None, order=None)",
        &["polys.domains.polynomialring.PolynomialRing"],
    ),
    (
        "(fl_M_pas, c0, c1)",
        &["physics.biomechanics.curve.FiberForceLengthPassiveInverseDeGroote2016"],
    ),
    (
        "(fl_T, c0, c1, c2, c3)",
        &["physics.biomechanics.curve.TendonForceLengthInverseDeGroote2016"],
    ),
    (
        "(fv_M, c0, c1, c2, c3)",
        &["physics.biomechanics.curve.FiberForceVelocityInverseDeGroote2016"],
    ),
    (
        "(i, j, delta_range=None)",
        &["functions.special.tensor_functions.KroneckerDelta"],
    ),
    ("(k)", &["combinatorics.schur_number.SchurNumber"]),
    (
        "(l_M_tilde, c0, c1)",
        &["physics.biomechanics.curve.FiberForceLengthPassiveDeGroote2016"],
    ),
    (
        "(l_M_tilde, c0, c1, c2, c3, c4, c5, c6, c7, c8, c9, c10, c11)",
        &["physics.biomechanics.curve.FiberForceLengthActiveDeGroote2016"],
    ),
    (
        "(l_T_tilde, c0, c1, c2, c3)",
        &["physics.biomechanics.curve.TendonForceLengthDeGroote2016"],
    ),
    ("(m)", &["functions.special.elliptic_integrals.elliptic_k"]),
    ("(m, a, b)", &["functions.special.bessel.marcumq"]),
    (
        "(m, n)",
        &["functions.combinatorial._number_theory.jacobi_symbol"],
    ),
    (
        "(m, z=None)",
        &["functions.special.elliptic_integrals.elliptic_e"],
    ),
    ("(mod)", &["polys.agca.extensions.MonogenicFiniteExtension"]),
    ("(n, a, b, x)", &["functions.special.polynomials.jacobi"]),
    ("(n, a, x)", &["functions.special.polynomials.gegenbauer"]),
    (
        "(n, a=None)",
        &["functions.special.zeta_functions.stieltjes"],
    ),
    (
        "(n, alpha, x)",
        &["functions.special.polynomials.assoc_laguerre"],
    ),
    (
        "(n, k_sym=None, symbols=None)",
        &["functions.combinatorial.numbers.bell"],
    ),
    (
        "(n, m, x)",
        &["functions.special.polynomials.assoc_legendre"],
    ),
    (
        "(n, m, z=None)",
        &["functions.special.elliptic_integrals.elliptic_pi"],
    ),
    ("(n, m=None)", &["functions.combinatorial.numbers.harmonic"]),
    ("(n, z)", &["functions.special.gamma_functions.polygamma"]),
    ("(p, x, n)", &["series.formal.Coeff"]),
    ("(s)", &["functions.special.zeta_functions.riemann_xi"]),
    ("(s, z)", &["functions.special.zeta_functions.polylog"]),
    (
        "(sym, condition, base_set=UniversalSet)",
        &["sets.conditionset.ConditionSet"],
    ),
    (
        "(v_M_tilde, c0, c1, c2, c3)",
        &["physics.biomechanics.curve.FiberForceVelocityDeGroote2016"],
    ),
    (
        "(variable, offset, exponent)",
        &["functions.special.singularity_functions.SingularityFunction"],
    ),
    (
        "(x, k=None)",
        &["functions.elementary.exponential.LambertW"],
    ),
    ("(x, p)", &["functions.special.gamma_functions.multigamma"]),
    (
        "(x, period)",
        &["functions.elementary.complexes.principal_branch"],
    ),
    ("(x, y=None)", &["functions.special.beta_functions.beta"]),
    ("(y, x)", &["functions.elementary.trigonometric.atan2"]),
    (
        "(z, m)",
        &["functions.special.elliptic_integrals.elliptic_f"],
    ),
];
