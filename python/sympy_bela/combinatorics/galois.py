"""The transitive subgroups of the symmetric groups of degree at most 6
(``sympy.combinatorics.galois``); the groups and the search for their
representatives are in Rust."""

import sys
from enum import Enum

import sympy_bela._sympy_bela as _r
import sympy_bela.combinatorics.perm_groups  # noqa: F401  (registers the classes)

__all__ = [
    "S1TransitiveSubgroups",
    "S2TransitiveSubgroups",
    "S3TransitiveSubgroups",
    "S4TransitiveSubgroups",
    "S5TransitiveSubgroups",
    "S6TransitiveSubgroups",
    "find_transitive_subgroups_of_S6",
]


class S1TransitiveSubgroups(Enum):
    """The transitive subgroups of S1."""

    S1 = "S1"


class S2TransitiveSubgroups(Enum):
    """The transitive subgroups of S2."""

    S2 = "S2"


class S3TransitiveSubgroups(Enum):
    """The transitive subgroups of S3."""

    A3 = "A3"
    S3 = "S3"


class S4TransitiveSubgroups(Enum):
    """The transitive subgroups of S4."""

    C4 = "C4"
    V = "V"
    D4 = "D4"
    A4 = "A4"
    S4 = "S4"


class S5TransitiveSubgroups(Enum):
    """The transitive subgroups of S5."""

    C5 = "C5"
    D5 = "D5"
    M20 = "M20"
    A5 = "A5"
    S5 = "S5"


class S6TransitiveSubgroups(Enum):
    """The transitive subgroups of S6."""

    C6 = "C6"
    S3 = "S3"
    D6 = "D6"
    A4 = "A4"
    G18 = "G18"
    A4xC2 = "A4 x C2"
    S4m = "S4-"
    S4p = "S4+"
    G36m = "G36-"
    G36p = "G36+"
    S4xC2 = "S4 x C2"
    PSL2F5 = "PSL2(F5)"
    G72 = "G72"
    PGL2F5 = "PGL2(F5)"
    A6 = "A6"
    S6 = "S6"


_M = sys.modules[__name__]
_search_s6 = _r._native_function("_slim_cb1_galois_search", _M)

four_group = _r._native_function("four_group", _M)
M20 = _r._native_function("M20", _M)
S3_in_S6 = _r._native_function("S3_in_S6", _M)
A4_in_S6 = _r._native_function("A4_in_S6", _M)
S4m = _r._native_function("S4m", _M)
S4p = _r._native_function("S4p", _M)
A4xC2 = _r._native_function("A4xC2", _M)
S4xC2 = _r._native_function("S4xC2", _M)
G18 = _r._native_function("G18", _M)
G36m = _r._native_function("G36m", _M)
G36p = _r._native_function("G36p", _M)
G72 = _r._native_function("G72", _M)
PSL2F5 = _r._native_function("PSL2F5", _M)
PGL2F5 = _r._native_function("PGL2F5", _M)

for _cls in (
    S1TransitiveSubgroups,
    S2TransitiveSubgroups,
    S3TransitiveSubgroups,
    S4TransitiveSubgroups,
    S5TransitiveSubgroups,
    S6TransitiveSubgroups,
):
    _r._native_install(_cls, _cls.__name__)


def find_transitive_subgroups_of_S6(*targets, print_report=False):
    """Search ``S6`` for representatives of the given transitive
    subgroups: a dict from each found target to its group."""
    found = _search_s6([t.value for t in targets])
    out = {}
    for value, G in found:
        name = S6TransitiveSubgroups(value)
        out[name] = G
        if print_report:
            print("=" * 40)
            print(f"{name}:")
            print(G.generators)
    return out
