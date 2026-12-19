"""The seeded random-number helpers of SymPy's ``sympy.core.random``.

``rng`` is a private ``random.Random``; an integer seed reseeds it, so a
seeded call draws the same numbers as SymPy's.
"""

import random as _random

from sympy_bela.ntheory._util import as_int
from sympy_bela.utilities.iterables import is_sequence

rng = _random.Random()
random = rng.random
randint = rng.randint
randrange = rng.randrange
choice = rng.choice
sample = rng.sample
shuffle = rng.shuffle
uniform = rng.uniform

# The order in which assumptions are tried (SymPy shuffles it), seeded
# with ``seed`` too.
_assumptions_rng = _random.Random()
_assumptions_shuffle = _assumptions_rng.shuffle


from sympy_bela import _sympy_bela as _native

random_complex_number = _native._native_function(
    "random_complex_number", __import__("sys").modules[__name__]
)
verify_numerically = _native._native_function(
    "verify_numerically", __import__("sys").modules[__name__]
)
test_derivative_numerically = _native._native_function(
    "test_derivative_numerically", __import__("sys").modules[__name__]
)
del _native


def seed(a=None, version=2):
    rng.seed(a=a, version=version)
    _assumptions_rng.seed(a=a, version=version)


def _from_sequence(seed, lo_hi, inclusive, name):
    seq = list(seed)
    seq.reverse()

    def give(a, b=None):
        a, b = lo_hi(a, b)
        a, b = as_int(a), as_int(b)
        if b - a < (0 if inclusive else 1):
            raise ValueError(f"{name} got empty range")
        while True:
            try:
                x = seq.pop()
            except IndexError:
                raise ValueError(f"{name} sequence was too short") from None
            if a <= x <= b if inclusive else a <= x < b:
                return x

    return give


def _rng_function(seed, f, lo_hi, inclusive, name):
    if seed is None:
        return f
    if isinstance(seed, int):
        rng.seed(seed)
        return f
    if is_sequence(seed):
        return _from_sequence(seed, lo_hi, inclusive, name)
    raise ValueError(f"{name} got an unexpected seed")


def _randrange(seed=None):
    """A ``randrange`` generator: randomly seeded (``None``), seeded with an
    int, or drawing in order from a list (skipping values out of range)."""
    return _rng_function(
        seed,
        randrange,
        lambda a, b: (0, a) if b is None else (a, b),
        False,
        "_randrange",
    )


def _randint(seed=None):
    """A ``randint`` generator, seeded as for :func:`_randrange`."""
    return _rng_function(seed, randint, lambda a, b: (a, b), True, "_randint")
