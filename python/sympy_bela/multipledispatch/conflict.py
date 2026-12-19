"""Specificity, ambiguity and resolution order of type signatures."""

from sympy_bela._sympy_bela.multipledispatch.conflict import (
    AmbiguityWarning as AmbiguityWarning,
)
from sympy_bela._sympy_bela.multipledispatch.conflict import (
    ambiguities as ambiguities,
)
from sympy_bela._sympy_bela.multipledispatch.conflict import (
    ambiguous as ambiguous,
)
from sympy_bela._sympy_bela.multipledispatch.conflict import (
    consistent as consistent,
)
from sympy_bela._sympy_bela.multipledispatch.conflict import (
    edge as _edge,
)
from sympy_bela._sympy_bela.multipledispatch.conflict import (
    ordering as ordering,
)
from sympy_bela._sympy_bela.multipledispatch.conflict import (
    super_signature as super_signature,
)
from sympy_bela._sympy_bela.multipledispatch.conflict import (
    supercedes as supercedes,
)


def edge(a, b, tie_breaker=hash):
    """A should be checked before B.

    Tie broken by tie_breaker, defaults to ``hash``."""
    return _edge(a, b, tie_breaker)
