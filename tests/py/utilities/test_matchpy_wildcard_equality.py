"""MatchPy's wildcards (``Symbol`` subclasses whose ``_hashable_content``
reads attributes set after construction) compare as in SymPy: a copy is
equal to the original until MatchPy renames it, sums collect equal ones,
and each object keeps its own attributes."""

import copy

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

pytest.importorskip("matchpy")


CASES = [
    "a == b",
    "a + b",
    "(a + b).args",
    "hash(a) == hash(b)",
    "a == renamed",
    "a + renamed",
    "renamed.variable_name",
    "[getattr(t, 'variable_name', None) for t in (a + renamed).args]",
    "a == WildDot('w', optional=1)",
    "WildDot('w', optional=1) == WildDot('w', optional=1)",
    "WildDot('w', optional=1) + WildDot('w', optional=1)",
    "a == WildPlus('w')",
    "x + a + b",
    "a is b",
]


def _wildcards(M):
    """SymPy's ``matchpy_connector`` wildcards (``_WildAbstract``) over
    the ``Symbol`` of ``M``."""
    from matchpy import Wildcard

    class _WildAbstract(Wildcard, M.Symbol):
        def __init__(self, variable_name=None, optional=None, **assumptions):
            if optional is not None:
                optional = M.sympify(optional)
            Wildcard.__init__(
                self, self.min_length, self.fixed_size, str(variable_name), optional
            )

        def __new__(cls, variable_name=None, optional=None, **assumptions):
            return M.Symbol.__xnew__(cls, variable_name, **assumptions)

        def _hashable_content(self):
            content = super()._hashable_content() + (
                self.min_count,
                self.fixed_size,
                self.variable_name,
            )
            return content + (self.optional,) if self.optional else content

        def __copy__(self):
            return type(self)(variable_name=self.variable_name, optional=self.optional)

        def __repr__(self):
            return str(self)

        def __str__(self):
            return self.name

    class WildDot(_WildAbstract):
        min_length = 1
        fixed_size = True

    class WildPlus(_WildAbstract):
        min_length = 1
        fixed_size = False

    return WildDot, WildPlus


WILDCARDS = {M: _wildcards(M) for M in (sympy, sympy_bela)}


def run(M, src):
    WildDot, WildPlus = WILDCARDS[M]
    a = WildDot("w")
    b = copy.copy(a)
    renamed = copy.copy(a)
    renamed.variable_name = "w_1"
    ns = {"a": a, "b": b, "renamed": renamed, "WildDot": WildDot, "WildPlus": WildPlus}
    ns["x"] = M.Symbol("x")
    try:
        return repr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
