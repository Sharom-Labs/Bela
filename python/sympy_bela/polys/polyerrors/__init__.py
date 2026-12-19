"""The exceptions of ``sympy.polys.polyerrors``."""

from sympy_bela._sympy_bela import (
    BasePolynomialError,
    CoercionFailed,
    DomainError,
    ExactQuotientFailed,
    GeneratorsError,
    GeneratorsNeeded,
    MultivariatePolynomialError,
    NotAlgebraic,
    NotInvertible,
    OptionError,
    PolynomialError,
    RefinementFailed,
)
from sympy_bela._sympy_bela.polys.polyerrors import (
    EvaluationFailed,
    ExtraneousFactors,
    FlagError,
    HeuristicGCDFailed,
    HomomorphismFailed,
    IsomorphismFailed,
    ModularGCDFailed,  # noqa: F401
    NotReversible,
    OperationNotSupported,
    PolificationFailed,
    PolynomialDivisionFailed,
    UnificationFailed,
    UnivariatePolynomialError,
)

__all__ = [
    "BasePolynomialError",
    "CoercionFailed",
    "DomainError",
    "EvaluationFailed",
    "ExactQuotientFailed",
    "ExtraneousFactors",
    "FlagError",
    "GeneratorsError",
    "GeneratorsNeeded",
    "HeuristicGCDFailed",
    "HomomorphismFailed",
    "IsomorphismFailed",
    "MultivariatePolynomialError",
    "NotAlgebraic",
    "NotInvertible",
    "NotReversible",
    "OperationNotSupported",
    "OptionError",
    "PolificationFailed",
    "PolynomialDivisionFailed",
    "PolynomialError",
    "RefinementFailed",
    "UnificationFailed",
    "UnivariatePolynomialError",
]


def __getattr__(name):
    # Defined with ``Poly`` in ``sympy_bela.polys``, which imports this module.
    if name in ("ComputationFailed", "UnsolvableFactorError"):
        import sympy_bela.polys as _polys

        return getattr(_polys, name)
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


def _new(self, *args):
    raise NotImplementedError("abstract base class")


# SymPy's `BasePolynomialError.new`, inherited by every polynomial error.
BasePolynomialError.new = _new
