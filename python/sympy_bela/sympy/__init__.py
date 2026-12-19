"""The SymPy-compatible API, with its own classes over bela expression nodes."""

import sys as _sys

from sympy_bela import _naming, core
from sympy_bela._sympy_alias import (
    ALIAS_PATH as _ALIAS_PATH,
    COMPAT_VERSION as _COMPAT_VERSION,
    _publish_shadowed_children,
)

# isort: split
# The classes outside core register themselves with the engine as they load.
from sympy_bela import functions

# isort: split
from sympy_bela.concrete import Product, Sum, product, summation
from sympy_bela.series import (
    EmptySequence,
    Limit,
    O,
    Order,
    SeqAdd,
    SeqFormula,
    SeqMul,
    SeqPer,
    approximants,
    difference_delta,
    fourier_series,
    fps,
    gruntz,
    limit,
    limit_seq,
    residue,
    sequence,
    series,
)

# isort: split
from sympy_bela import (
    algebras,
    calculus,
    discrete,
    external,
    integrals,
    matrices,
    sets,
    solvers,
)
from sympy_bela._sympy_bela import __version__ as __version__
from sympy_bela._sympy_bela import _fact_names as _r_fact_names
from sympy_bela.algebras import *
from sympy_bela.assumptions import (
    AppliedPredicate,
    AssumptionsContext,
    Predicate,
    Q,
    ask,
    assuming,
    refine,
    register_handler,
    remove_handler,
)
from sympy_bela.calculus import *
from sympy_bela.containers import Dict
from sympy_bela.core import *
from sympy_bela.core import S

# sympy.logic's names that bela defines in core.
from sympy_bela.core._boolalg import (
    ITE,
    And,
    Equivalent,
    Implies,
    Not,
    Or,
    POSform,
    SOPform,
    Xor,
    simplify_logic,
    to_cnf,
    to_dnf,
    to_nnf,
)
from sympy_bela.core._registry import false, true
from sympy_bela.core.basic import _aresame, _atomic, sstr
from sympy_bela.core.exprtools import _mask_nc, factor_terms
from sympy_bela.core.sympify import _sympify
from sympy_bela.discrete import *
from sympy_bela.functions import ln
from sympy_bela.functions.combinatorial.factorials import *
from sympy_bela.functions.combinatorial.numbers import (
    andre,
    bell,
    bernoulli,
    carmichael,
    catalan,
    divisor_sigma,
    euler,
    fibonacci,
    genocchi,
    harmonic,
    jacobi_symbol,
    kronecker_symbol,
    legendre_symbol,
    lucas,
    mobius,
    motzkin,
    partition,
    primenu,
    primeomega,
    primepi,
    reduced_totient,
    totient,
    tribonacci,
)
from sympy_bela.functions.elementary.complexes import *
from sympy_bela.functions.elementary.exponential import *
from sympy_bela.functions.elementary.hyperbolic import *
from sympy_bela.functions.elementary.integers import *
from sympy_bela.functions.elementary.miscellaneous import *
from sympy_bela.functions.elementary.piecewise import *
from sympy_bela.functions.elementary.trigonometric import *
from sympy_bela.functions.special.bessel import *
from sympy_bela.functions.special.beta_functions import *
from sympy_bela.functions.special.bsplines import *
from sympy_bela.functions.special.delta_functions import *
from sympy_bela.functions.special.elliptic_integrals import *
from sympy_bela.functions.special.error_functions import *
from sympy_bela.functions.special.gamma_functions import *
from sympy_bela.functions.special.hyper import appellf1, hyper, meijerg
from sympy_bela.functions.special.mathieu_functions import *
from sympy_bela.functions.special.polynomials import *
from sympy_bela.functions.special.singularity_functions import *
from sympy_bela.functions.special.spherical_harmonics import *
from sympy_bela.functions.special.tensor_functions import (
    Eijk,
    KroneckerDelta,
    LeviCivita,
)
from sympy_bela.functions.special.zeta_functions import *
from sympy_bela.geometry import *
from sympy_bela.integrals import *
from sympy_bela.interactive import init_printing, init_session, interactive_traversal
from sympy_bela.lambda_function import Id, Lambda
from sympy_bela.logic import Nand, Nor, bool_map, satisfiable
from sympy_bela.matrices import *
from sympy_bela.matrices import srepr  # also prints matrices and containers
from sympy_bela.ntheory import (
    Sieve,
    abundance,
    binomial_coefficients,
    binomial_coefficients_list,
    composite,
    compositepi,
    continued_fraction,
    continued_fraction_convergents,
    continued_fraction_iterator,
    continued_fraction_periodic,
    continued_fraction_reduce,
    cycle_length,
    discrete_log,
    divisor_count,
    divisors,
    egyptian_fraction,
    factor_cache,
    factorint,
    factorrat,
    is_abundant,
    is_amicable,
    is_carmichael,
    is_deficient,
    is_mersenne_prime,
    is_nthpow_residue,
    is_perfect,
    is_primitive_root,
    is_quad_residue,
    isprime,
    mersenne_prime_exponent,
    multinomial_coefficients,
    multiplicity,
    n_order,
    nextprime,
    npartitions,
    nthroot_mod,
    perfect_power,
    pollard_pm1,
    pollard_rho,
    prevprime,
    prime,
    primefactors,
    primerange,
    primitive_root,
    primorial,
    proper_divisor_count,
    proper_divisors,
    quadratic_congruence,
    quadratic_residues,
    randprime,
    sieve,
    sqrt_mod,
    sqrt_mod_iter,
)
from sympy_bela.parsing import parse_expr
from sympy_bela.polys import (
    CC,
    EX,
    EXRAW,
    FF,
    GF,
    LC,
    LM,
    LT,
    QQ,
    QQ_I,
    RR,
    ZZ,
    ZZ_I,
    BasePolynomialError,
    CoercionFailed,
    ComplexRootOf,
    ComputationFailed,
    CRootOf,
    Domain,
    DomainError,
    ExactQuotientFailed,
    FiniteField,
    GeneratorsError,
    GeneratorsNeeded,
    GroebnerBasis,
    MultivariatePolynomialError,
    NotAlgebraic,
    NotInvertible,
    Poly,
    PurePoly,
    RootOf,
    RootSum,
    apart,
    cancel,
    chebyshevt_poly,
    chebyshevu_poly,
    compose,
    construct_domain,
    content,
    cyclotomic_poly,
    degree,
    degree_list,
    discriminant,
    div,
    exquo,
    factor,
    factor_list,
    galois_group,
    gcd,
    gcdex,
    groebner,
    half_gcdex,
    hermite_poly,
    hermite_prob_poly,
    invert,
    is_zero_dimensional,
    jacobi_poly,
    laguerre_poly,
    lcm,
    legendre_poly,
    minimal_polynomial,
    minpoly,
    monic,
    nroots,
    pdiv,
    pexquo,
    pquo,
    prem,
    primitive,
    quo,
    reduced,
    rem,
    resultant,
    rootof,
    roots,
    sqf,
    sqf_list,
    sqf_part,
    total_degree,
)
from sympy_bela.polys.partfrac import apart_list, assemble_partfrac_list
from sympy_bela.polys.polyerrors import PolynomialError
from sympy_bela.polys.polytools import (
    gff,
    nth_power_roots_poly,
    poly_from_expr,
    sqf_norm,
    terms_gcd,
)
from sympy_bela.polys.rationaltools import together
from sympy_bela.printing import (
    StrPrinter,
    ccode,
    cxxcode,
    fcode,
    glsl_code,
    jscode,
    julia_code,
    latex,
    maple_code,
    mathematica_code,
    multiline_latex,
    octave_code,
    pprint,
    pretty,
    pretty_print,
    print_ccode,
    print_fcode,
    print_glsl,
    print_jscode,
    print_latex,
    print_maple_code,
    print_rcode,
    pycode,
    rcode,
    rust_code,
    sstrrepr,
)
from sympy_bela.sets import *
from sympy_bela.simplify.combsimp import combsimp
from sympy_bela.simplify.cse_main import cse
from sympy_bela.simplify.epathtools import EPath, epath
from sympy_bela.simplify.fu import FU, fu
from sympy_bela.simplify.gammasimp import gammasimp
from sympy_bela.simplify.hyperexpand import hyperexpand
from sympy_bela.simplify.powsimp import powdenest, powsimp
from sympy_bela.simplify.radsimp import (
    collect,
    collect_const,
    denom,
    fraction,
    numer,
    radsimp,
    rcollect,
)
from sympy_bela.simplify.ratsimp import ratsimp, ratsimpmodprime

# Importing the ``sympy_bela.simplify`` package bound ``simplify`` to it; as in
# SymPy, the name is the function (the package stays importable).
from sympy_bela.simplify.simplify import (
    besselsimp,
    hypersimilar,
    hypersimp,
    kroneckersimp,
    logcombine,
    nfloat,
    nsimplify,
    posify,
    separatevars,
    signsimp,
    simplify,
)
from sympy_bela.simplify.sqrtdenest import (
    _sqrt_match,
    _sqrt_numeric_denest,
    _subsets,
    sqrtdenest,
)
from sympy_bela.simplify.trigsimp import exptrigsimp, trigsimp
from sympy_bela.solvers import *
from sympy_bela.utilities.iterables import numbered_symbols
from sympy_bela.utilities.lambdify import lambdify

# As in ``sympy.sets``, the singleton sets are exported as their instances.
Complexes = S.Complexes
EmptySet = S.EmptySet
Integers = S.Integers
Naturals = S.Naturals
Naturals0 = S.Naturals0
Rationals = S.Rationals
Reals = S.Reals
UniversalSet = S.UniversalSet

#: The assumption facts (``sympy.core.assumptions._assume_defined``).
_assume_defined = frozenset(_r_fact_names())

#: Complex infinity, as in SymPy.
zoo = S.ComplexInfinity
#: Not a number, as in SymPy.
nan = S.NaN
#: Infinity.
oo = S.Infinity
#: The imaginary unit.
I = S.ImaginaryUnit
#: The constant pi.
pi = S.Pi
#: Euler's number, the base of ``exp``.
E = S.Exp1
EulerGamma = S.EulerGamma
Catalan = S.Catalan
GoldenRatio = S.GoldenRatio
TribonacciConstant = S.TribonacciConstant

from sympy_bela._root_names import *
from sympy_bela.matrices.sparse import SparseMatrix
from sympy_bela.polys.numberfields.algebraicnumber import AlgebraicNumber
from sympy_bela.solvers.recurr import rsolve, rsolve_hyper, rsolve_poly, rsolve_ratio
from sympy_bela.tensor.array import (
    Array,
    ImmutableDenseNDimArray,
    ImmutableSparseNDimArray,
    MutableDenseNDimArray,
    MutableSparseNDimArray,
    NDimArray,
    derive_by_array,
    permutedims,
    tensorcontraction,
    tensordiagonal,
    tensorproduct,
)
from sympy_bela.tensor.functions import shape
from sympy_bela.tensor.indexed import Idx, Indexed, IndexedBase

# isort: split
# The array-expression classes (and ``Permutation``): matrix-by-matrix
# derivatives build them.
import sympy_bela.tensor.array.expressions

# isort: split
# SymPy's printing functions themselves (the early bindings above defer
# to them, as the printing package loads after the names using them).
from sympy_bela.printing import srepr, sstr  # noqa: F811

# isort: split
from sympy_bela.plotting import (
    plot,
    plot_backends,
    plot_implicit,
    plot_parametric,
    textplot,
)

# isort: split
# SymPy's top-level core, matrix and utility helpers.
from itertools import product as cartes

from sympy_bela.core.assumptions import check_assumptions, failing_assumptions
from sympy_bela.core.function import arity
from sympy_bela.core.intfunc import trailing
from sympy_bela.core.mul import prod
from sympy_bela.core.multidimensional import vectorize
from sympy_bela.integrals.singularityfunctions import singularityintegrate
from sympy_bela.matrices.dense import list2numpy, matrix2numpy, symarray
from sympy_bela.utilities.decorator import memoize_property, public, threaded, xthreaded
from sympy_bela.utilities.iterables import (
    capture,
    dict_merge,
    flatten,
    group,
    has_dups,
    has_variety,
    postfixes,
    prefixes,
    reshape,
    rotations,
    subsets,
    take,
    topological_sort,
    unflatten,
    variations,
)
from sympy_bela.utilities.timeutils import timed

# isort: split
# Fork handlers and pool-worker detection for the worker pool.
from sympy_bela import _parallel as _parallel
from sympy_bela import _sympy_all


def _export_sympys_names() -> list:
    """SymPy's ``__all__`` (in its order) for the names bela has, after
    removing every other public name the imports above bound: ``sympy_bela.sympy``
    star-exports the same names. Names outside SymPy's stay
    importable from their SymPy modules (``Pi`` from ``sympy_bela.sympy.core.numbers``)."""
    namespace = globals()
    # In the old facade, importlib attached these already-loaded packages
    # directly to the root. Keep those re-exports in the same star import,
    # without importing new modules or shadowing functions such as simplify.
    for name in _sympy_all.SYMPY_SUBMODULES:
        if (module := _sys.modules.get(f"sympy_bela.{name}")) is not None:
            namespace.setdefault(name, module)
    keep = set(_sympy_all.SYMPY_ALL) | _sympy_all.SYMPY_EXTRA_ATTRS
    for name in [n for n in namespace if not n.startswith("_")]:
        value = namespace[name]
        if name in keep:
            continue
        # A submodule SymPy has too (``sympy_bela.abc``) stays bound, as in SymPy.
        if (
            isinstance(value, type(_sympy_all))
            and value.__name__ == f"sympy_bela.{name}"
            and name in _sympy_all.SYMPY_SUBMODULES
        ):
            continue
        del namespace[name]
    return [n for n in _sympy_all.SYMPY_ALL if n in namespace]


# A direct alias shares this module's spec, so reload uses this file again.
if _sys.modules.get("sympy") is _sys.modules[__name__]:
    __version__ = _COMPAT_VERSION
    __path__ = [_ALIAS_PATH]

__all__ = _export_sympys_names()
del _export_sympys_names

# isort: split
# SymPy's docstrings for the package and the names only it re-exports
# (every other module is queued as it loads; see sympy_bela._naming).
_naming.finish(__name__)

_publish_shadowed_children(__name__, "sympy_bela", _sys.modules[__name__])


def __getattr__(name):
    # Some canonical implementation packages load as a side effect of
    # another import. Expose them on the dialect, not the native facade.
    if name in _sympy_all.SYMPY_SUBMODULES:
        module = _sys.modules.get(f"sympy_bela.{name}")
        if module is not None:
            return module
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
