//! The `_print_<name>` methods each printer class defines itself, as
//! space-separated names (the data of [`super::classes`]), listed from
//! SymPy 1.14's classes.

/// SymPy 1.14's `StrPrinter`.
pub const STR: &str = "\
    AccumulationBounds Add AlgebraicNumber And AppliedBinaryRelation AppliedPredicate \
    ArrayElement ArraySymbol BaseScalarField BaseVectorField Basic BlockMatrix \
    BooleanFalse BooleanTrue Catalan Category ComplexInfinity ComplexRootOf Complexes \
    ConditionSet CoordSystem Cycle DMF DMP DeferredVector Derivative Dict Differential \
    Dimension Dummy ElementwiseApplyFunction EmptySequence EmptySet EulerGamma Exp1 \
    ExprCondPair FiniteSet Float FracElement FracField Fraction FreeGroupElement \
    Function GaussianElement GoldenRatio GroebnerBasis Heaviside Identity \
    IdentityMorphism ImaginaryUnit Infinity Integer Integers Integral Interval Inverse \
    Lambda LatticeOp Limit List Manifold MatMul MatPow MatrixBase MatrixElement \
    MatrixSlice MatrixSymbol Mul NaN NamedMorphism Naturals Naturals0 NegativeInfinity \
    Not Object OneMatrix Or Order Ordinal Partition Patch Permutation PermutationGroup \
    Pi Poly PolyElement PolyRing Pow Predicate PythonRational Quantity Quaternion \
    RandomDomain RandomSymbol Rational Rationals Reals Relational RootSum Str Subs Sum \
    Symbol TensAdd TensMul Tensor TensorHead TensorIndex Tr Transpose TribonacciConstant \
    Tuple UnevaluatedExpr Uniform UniversalSet Wild WildDot WildFunction WildPlus \
    WildStar Xor Zero ZeroMatrix dict frozenset int list mpq mpz set str tuple";

/// SymPy 1.14's `ReprPrinter`.
pub const REPR: &str = "\
    Add AlgebraicNumber AppliedPredicate AtomicExpr BooleanFalse BooleanTrue Complexes \
    CoordinateSymbol Cycle DMP EmptySequence EmptySet ExtensionElement Float FracElement \
    FracField Fraction FractionField Function FunctionClass Half Heaviside Integer \
    Integers MatrixBase MonogenicFiniteExtension Mul NaN Naturals Naturals0 NumberSymbol \
    Permutation PolyElement PolyRing PolynomialRingBase Predicate PythonRational \
    Rational RationalConstant Rationals Reals Str Sum2 Symbol UniversalSet WildFunction \
    dict list set str tuple";

/// SymPy 1.14's `PythonPrinter`, with the methods it copies from
/// `StrPrinter`.
pub const PYTHON_PRINTER: &str =
    "Add Function Infinity Integer Mul NegativeInfinity Pow Symbol module";

/// SymPy 1.14's `CodePrinter` (its `_print_Heaviside` is `None`).
pub const CODE: &str = "\
    AccumulationBounds And Assignment AugmentedAssignment Basic BooleanFunction Catalan \
    CodeBlock Comment ComplexInfinity DeferredVector Derivative Dummy Equivalent \
    EulerGamma Exp1 Expr ExprCondPair Function FunctionCall GeometryEntity GoldenRatio \
    Idx Infinity Integral Interval Limit MatrixBase Mul NaN NegativeInfinity Not \
    NumberSymbol Or Order Pi QuotedString Relational RootOf RootSum RootsOf String \
    Symbol TribonacciConstant Uniform Unit Variable Wild WildFunction Xor isinf isnan \
    not_supported";

/// SymPy's `AbstractPythonCodePrinter`, with the adopted #28371 assignment fix.
pub const ABSTRACT_PYTHON: &str = "\
    Assignment BreakToken ComplexInfinity Declaration DenseMatrix FunctionDefinition ITE \
    ImaginaryUnit ImmutableDenseMatrix ImmutableMatrix ImmutableSparseMatrix Infinity \
    KroneckerDelta Matrix MatrixBase Mod MutableDenseMatrix MutableSparseMatrix NaN \
    NegativeInfinity NoneToken Piecewise Print Raise Relational Return RuntimeError_ \
    SparseRepMatrix Stream Sum While conjugate";

/// SymPy 1.14's `PythonCodePrinter`.
pub const PYTHON: &str = "\
    Abs ComplexInfinity E Exp1 Half Indexed IndexedBase Infinity Max Min NaN Not Pi Pow \
    Rational Sqrt Symbol acos acosh asin asinh atan atan2 atanh ceiling cos cosh erf \
    erfc exp expm1 factorial floor frac fresnelc fresnels gamma hypot isinf isnan ln log \
    log10 log1p log2 loggamma lowergamma sign sin sinh tan tanh uppergamma";

/// SymPy 1.14's `MpmathPrinter`.
pub const MPMATH: &str = "\
    Abs Catalan Derivative_zeta EulerGamma Exp1 Float GoldenRatio Half Infinity Integral \
    Max Min NaN NegativeInfinity Pi Pow Rational Sqrt acos acosh asin asinh atan atan2 \
    atanh besseli besselj besselk bessely beta ceiling cos cosh erf erfc exp expm1 \
    factorial floor frac fresnelc fresnels gamma hyper hypot isinf isnan ln log log10 \
    log1p log2 loggamma lowergamma meijerg sign sin sinh tan tanh uppergamma";

/// CmathPrinter after upstream 4ae9d76 (inherits Python float literals).
pub const CMATH: &str = "\
    E Infinity NegativeInfinity Pi Pow acos acosh asin asinh atan atanh cos cosh \
    exp im known_const known_func log re sin sinh sqrt tan tanh";

/// SymPy 1.14's `SymPyPrinter`.
pub const SYMPY: &str = "Function Pow";

/// SymPy 1.14's `LambdaPrinter`.
pub const LAMBDA: &str = "And BooleanFalse BooleanTrue ITE Not NumberSymbol Or Pow";

/// SymPy 1.14's `NumExprPrinter`.
pub const NUMEXPR: &str = "\
    Abs Assignment CodeBlock DenseMatrix Dict Function ITE ImaginaryUnit \
    ImmutableDenseMatrix ImmutableMatrix ImmutableSparseMatrix Matrix MutableDenseMatrix \
    MutableSparseMatrix NumExprEvaluate Piecewise Return SparseRepMatrix Tuple acos \
    acosh asin asinh atan atan2 atanh complex conjugate contains cos cosh dict exp im \
    list ln log re seq sin sinh sqrt tan tanh tuple where";

/// SymPy 1.14's `ArrayPrinter`.
pub const ARRAY: &str = "\
    ArrayAdd ArrayContraction ArrayDiagonal ArrayTensorProduct Assignment IndexedBase \
    OneArray PermuteDims ZeroArray";

/// SymPy 1.14's `NumPyPrinter`, with pinned master's `_print_conjugate`.
pub const NUMPY: &str = "\
    Adjoint And BlockMatrix DiagMatrix DiagonalMatrix DiagonalOf DotProduct EulerGamma \
    Exp1 FunctionMatrix HadamardProduct Identity Infinity Inverse KroneckerProduct \
    MatMul MatPow MatrixBase MatrixSolve Max Min Mod NDimArray NaN NegativeInfinity Not \
    OneMatrix Or Pi Piecewise Pow Relational Sqrt ZeroMatrix acos acosh amax amin arg \
    asin asinh atan atan2 atanh ceiling conjugate cos cosh exp exp2 expm1 floor fresnelc fresnels \
    hypot im isinf isnan ln log log10 log1p log2 logaddexp logaddexp2 lowergamma maximum \
    minimum re seq sign sin sinc sinh tan tanh uppergamma";

/// SymPy 1.14's `SciPyPrinter`.
pub const SCIPY: &str = "\
    Ci Ei GoldenRatio ImmutableSparseMatrix Integral LambertW Pi RisingFactorial Si \
    SparseRepMatrix airyai airyaiprime airybi airybiprime assoc_laguerre assoc_legendre \
    bernoulli besseli besselj besselk bessely beta betainc betainc_regularized \
    chebyshevt chebyshevu cosm1 digamma erf erfc factorial fresnelc fresnels gamma \
    gegenbauer harmonic hermite jacobi laguerre legendre loggamma lowergamma polygamma \
    powm1 owens_t uppergamma";

/// SymPy 1.14's `CuPyPrinter`.
pub const CUPY: &str = "\
    EulerGamma Exp1 Infinity NaN Pi Sqrt acos acosh asin asinh atan atan2 atanh ceiling \
    cos cosh exp exp2 expm1 floor hypot isinf isnan ln log log10 log1p log2 logaddexp \
    logaddexp2 sign sin sinh tan tanh";

/// SymPy 1.14's `C89CodePrinter`.
pub const C89: &str = "\
    BooleanFalse BooleanTrue BreakToken CodeBlock CommaOperator ContinueToken \
    Declaration Element Float For FunctionDefinition FunctionPrototype ITE Indexed \
    Infinity Label List MatrixElement Max Min Mod Mul NegativeInfinity NumberSymbol \
    Piecewise PostDecrement PostIncrement Pow PreDecrement PreIncrement Print Rational \
    Relational Return Scope Stream Symbol Tuple Type While goto sign struct union";

/// SymPy 1.14's `C99CodePrinter`.
pub const C99: &str = "\
    Abs Cbrt Infinity Max Min NaN NegativeInfinity Sqrt acos acosh asin asinh atan atan2 \
    atanh ceiling cos cosh erf erfc exp exp2 expm1 floor fma gamma hypot log log10 log1p \
    log2 loggamma math_func sin sinh tan tanh";

/// SymPy 1.14's `FCodePrinter`.
pub const FORTRAN: &str = "\
    Add ArrayConstructor ArrayElement AugmentedAssignment BooleanFalse BooleanTrue \
    BreakToken ContinueToken Declaration Do Element Extent Float For FortranReturn \
    Function FunctionDefinition FunctionPrototype GoTo ImaginaryUnit ImpliedDoLoop \
    Indexed Infinity MatrixElement Mod Module Mul NumberSymbol Piecewise Pow Print \
    Program Rational Relational Return Stream Subroutine SubroutineCall Symbol Type \
    While int product_ sign sum_ use use_rename";

/// SymPy 1.14's `OctaveCodePrinter`.
pub const OCTAVE: &str = "\
    Assignment BooleanFalse BooleanTrue DiracDelta Exp1 GoldenRatio HadamardPower \
    HadamardProduct Identity ImaginaryUnit Indexed Infinity KroneckerDelta LambertW List \
    MatPow MatrixBase MatrixElement MatrixSlice MatrixSolve Max Min Mul NaN \
    NegativeInfinity Pi Piecewise Pow Relational SparseRepMatrix Tuple airyai \
    airyaiprime airybi airybiprime bool expint hankel1 hankel2 jn list lowergamma sinc \
    tuple uppergamma yn zeta";

/// SymPy 1.14's `JuliaCodePrinter`.
pub const JULIA: &str = "\
    Assignment BooleanFalse BooleanTrue Catalan EulerGamma Exp1 GoldenRatio \
    HadamardPower HadamardProduct Identity ImaginaryUnit Indexed Infinity MatMul MatPow \
    MatrixBase MatrixElement MatrixSlice Mul NaN NegativeInfinity Pi Piecewise Pow \
    Rational Relational SparseRepMatrix Tuple bool jn list sinc tuple yn";

/// SymPy 1.14's `JavascriptCodePrinter`.
pub const JS: &str = "\
    Exp1 Indexed Infinity MatrixElement Mod NegativeInfinity Pi Piecewise Pow Rational \
    Relational";

/// SymPy 1.14's `RCodePrinter`.
pub const R: &str = "\
    Assignment AugmentedAssignment Exp1 For ITE Indexed Infinity MatrixElement \
    NegativeInfinity Pi Piecewise Pow Rational Relational Symbol";

/// SymPy 1.14's `RustCodePrinter`.
pub const RUST: &str = "\
    Add Assignment BooleanFalse BooleanTrue Dummy Exp1 Float Function ITE Idx Indexed \
    Infinity Integer MatrixBase MatrixElement Mul NaN NegativeInfinity Pi Piecewise Pow \
    Rational Relational SparseRepMatrix Symbol TypeCast bool caller_var sign";

/// SymPy 1.14's `GLSLPrinter`.
pub const GLSL: &str = "\
    Add Function_with_args Indexed MatrixBase MatrixElement Mul Piecewise Pow Rational \
    Relational SparseRepMatrix Tuple int list tuple";

/// SymPy 1.14's `MapleCodePrinter`.
pub const MAPLE: &str = "\
    Assignment BooleanFalse BooleanTrue Derivative HadamardProduct Identity Infinity \
    MatMul MatPow MatrixBase MatrixElement NaN NegativeInfinity NumberSymbol Piecewise \
    Pow Rational Relational SparseRepMatrix Tuple bool tuple";

/// SymPy 1.14's `MCodePrinter`.
pub const MATHEMATICA: &str = "\
    Catalan ComplexInfinity Derivative EulerGamma Exp1 Function GoldenRatio Half \
    ImaginaryUnit ImmutableDenseMatrix ImmutableDenseNDimArray ImmutableSparseMatrix \
    ImmutableSparseNDimArray Infinity Integral LambertW MinMaxBase Mul NaN \
    NegativeInfinity NegativeOne One Pi Pow Relational Sum TribonacciConstant Tuple Zero \
    atan2 list tuple";

/// SymPy 1.14's `_CXXCodePrinterBase`.
pub const CXX_BASE: &str = "Max Min Raise RuntimeError_ using";

/// SymPy 1.14's `JaxPrinter`.
pub const JAX: &str = "\
    And EulerGamma Exp1 Infinity NaN Or Pi Sqrt acos acosh asin asinh atan atan2 atanh \
    ceiling cos cosh exp exp2 expm1 floor hypot isinf isnan ln log log10 log1p log2 \
    logaddexp logaddexp2 sign sin sinh tan tanh";

/// SymPy 1.14's `TensorflowPrinter`.
pub const TENSORFLOW: &str = "\
    And Application CodeBlock Derivative Determinant Expr Function HadamardProduct \
    Inverse MatMul MatPow MatrixBase MatrixExpr Not Or Piecewise Pow Relational Trace \
    Transpose conjugate isinf isnan";

/// SymPy 1.14's `TorchPrinter`.
pub const TORCH: &str = "\
    And Application Derivative Determinant Expr Function HadamardProduct Heaviside \
    Identity ImaginaryUnit Inverse MatMul MatPow MatrixBase MatrixExpr Not OneMatrix Or \
    PermuteDims Piecewise Pow Relational Trace Transpose ZeroMatrix conjugate gamma \
    isinf isnan polygamma";
