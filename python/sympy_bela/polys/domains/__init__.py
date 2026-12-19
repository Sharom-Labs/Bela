"""SymPy's ground domains (``sympy.polys.domains``). The domain classes are
shells over the native ``Domain``; the methods and the elements' arithmetic
are Rust (``sympy_bela._sympy_bela.polys.domains``)."""

from sympy_bela._sympy_bela.polys.domains import _register_domains

from .algebraicfield import AlgebraicField
from .complexfield import CC, ComplexField
from .domain import Domain
from .expressiondomain import EX, ExpressionDomain
from .expressionrawdomain import EXRAW, ExpressionRawDomain
from .finitefield import FF, GF, FiniteField
from .fractionfield import FractionField
from .gaussiandomains import QQ_I, ZZ_I, GaussianIntegerRing, GaussianRationalField
from .integerring import ZZ, IntegerRing
from .polynomialring import PolynomialRing
from .pythonrational import PythonRational
from .rationalfield import QQ, RationalField
from .realfield import RR, RealField

__all__ = [
    "CC",
    "EX",
    "EXRAW",
    "FF",
    "GF",
    "QQ",
    "QQ_I",
    "RR",
    "ZZ",
    "ZZ_I",
    "AlgebraicField",
    "ComplexField",
    "Domain",
    "ExpressionDomain",
    "FiniteField",
    "FractionField",
    "IntegerRing",
    "PolynomialRing",
    "PythonRational",
    "RationalField",
    "RealField",
]

_register_domains(
    {
        "ZZ": IntegerRing,
        "QQ": RationalField,
        "FF": FiniteField,
        "ZZ_I": GaussianIntegerRing,
        "QQ_I": GaussianRationalField,
        "RR": RealField,
        "CC": ComplexField,
        "EX": ExpressionDomain,
        "EXRAW": ExpressionRawDomain,
        "Alg": AlgebraicField,
        "Poly": PolynomialRing,
        "Frac": FractionField,
        "GlobalPoly": __import__(
            "sympy_bela.polys.domains.old_polynomialring", fromlist=["GlobalPolynomialRing"]
        ).GlobalPolynomialRing,
        "LocalPoly": __import__(
            "sympy_bela.polys.domains.old_polynomialring",
            fromlist=["GeneralizedPolynomialRing"],
        ).GeneralizedPolynomialRing,
        "OldFrac": __import__(
            "sympy_bela.polys.domains.old_fractionfield", fromlist=["FractionField"]
        ).FractionField,
        "Quot": __import__(
            "sympy_bela.polys.domains.quotientring", fromlist=["QuotientRing"]
        ).QuotientRing,
        "FinExt": __import__(
            "sympy_bela.polys.agca.extensions", fromlist=["MonogenicFiniteExtension"]
        ).MonogenicFiniteExtension,
    }
)

# The obsolete names of the ground types' domains.
PythonIntegerRing = GMPYIntegerRing = ZZ_python = ZZ_gmpy = IntegerRing
PythonRationalField = GMPYRationalField = QQ_python = QQ_gmpy = RationalField
PythonFiniteField = GMPYFiniteField = FF_python = FF_gmpy = FiniteField


def _unpickle_domain(kind, args):
    """The domain of a pickled ``(kind, args)``."""
    classes = {
        "ZZ": lambda: ZZ,
        "QQ": lambda: QQ,
        "ZZ_I": lambda: ZZ_I,
        "QQ_I": lambda: QQ_I,
        "EX": lambda: EX,
        "EXRAW": lambda: EXRAW,
        "FF": lambda: FiniteField(*args),
        "RR": lambda: RealField(*args),
        "CC": lambda: ComplexField(*args),
        "Poly": lambda: PolynomialRing(*args),
        "Frac": lambda: FractionField(*args),
        "Alg": lambda: AlgebraicField(args[0], *args[1], alias=args[2]),
    }
    return classes[kind]()


# The shared native operations SymPy's domain subclasses define themselves
# (`IntegerRing.from_sympy`, `Field.gcd`, ...).
def _install_native():
    from sympy_bela import _sympy_bela as _r

    from .characteristiczero import CharacteristicZero
    from .field import Field
    from .ring import Ring

    for cls in (
        AlgebraicField,
        CharacteristicZero,
        ComplexField,
        ExpressionDomain,
        ExpressionRawDomain,
        Field,
        FiniteField,
        FractionField,
        GaussianIntegerRing,
        GaussianRationalField,
        IntegerRing,
        PolynomialRing,
        RationalField,
        RealField,
        Ring,
    ):
        _r._native_install(cls, cls.__name__)


_install_native()
del _install_native
