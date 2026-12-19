"""Cases of `sympy.external.ntheory` (the integer functions SymPy takes from
gmpy2 or python-flint when installed) and `importtools.version_tuple`."""

from _native_case_types import T

_N = "external_ntheory."
_PRIMES = (
    2,
    3,
    5,
    7,
    11,
    13,
    97,
    341,
    561,
    1105,
    1729,
    2047,
    5459,
    5777,
    10877,
    104729,
)

CASES = [
    *[(_N + "bit_scan1", [x], {}) for x in (1, 8, 12, -40, 0, 2**70)],
    (_N + "bit_scan1", [12, 3], {}),
    (_N + "bit_scan1", [12], {"n": 1}),
    *[(_N + "bit_scan0", [x], {}) for x in (0, 1, 7, 11, -1, -8)],
    (_N + "bit_scan0", [11, 2], {}),
    *[
        (_N + "remove", [x, f], {})
        for x, f in (
            (40, 2),
            (81, 3),
            (-40, 2),
            (7, 5),
            (0, 3),
            (8, 1),
            (8, 0),
            (8, -2),
        )
    ],
    *[(_N + "factorial", [x], {}) for x in (0, 1, 5, 25)],
    *[(_N + "sqrt", [x], {}) for x in (0, 1, 15, 16, 10**30 + 1, -1)],
    *[(_N + "sqrtrem", [x], {}) for x in (0, 17, 10**30 + 1, -4)],
    (_N + "gcdext", [12, 18], {}),
    (_N + "gcdext", [-12, 18], {}),
    (_N + "gcdext", [17, 0], {}),
    (_N + "gcdext", [0, 0], {}),
    (_N + "gcdext", [240, -46], {}),
    *[(_N + "is_square", [x], {}) for x in (0, 1, 2, 16, 10**30, 10**30 + 1, -4)],
    *[
        (_N + "invert", [x, m], {})
        for x, m in ((3, 7), (-3, 7), (3, -7), (2, 4), (5, 1), (5, 0))
    ],
    *[
        (_N + "legendre", [x, y], {})
        for x, y in ((2, 7), (3, 7), (14, 7), (-1, 13), (2, 9), (2, 2), (5, -3))
    ],
    *[
        (_N + "jacobi", [x, y], {})
        for x, y in ((2, 15), (7, 15), (5, 15), (-1, 21), (1001, 9907), (3, 8), (3, -5))
    ],
    *[
        (_N + "kronecker", [x, y], {})
        for x, y in ((2, 15), (3, 8), (5, 0), (1, 0), (-1, -1), (7, -4), (0, 1), (6, 2))
    ],
    *[
        (_N + "iroot", [y, n], {})
        for y, n in ((27, 3), (28, 3), (0, 2), (10**40, 4), (5, 1), (16, 0), (-8, 3))
    ],
    *[(_N + "is_fermat_prp", [n, a], {}) for n in (341, 561, 97, 4) for a in (2, 3)],
    (_N + "is_fermat_prp", [341, 1], {}),
    (_N + "is_fermat_prp", [0, 2], {}),
    (_N + "is_fermat_prp", [9, 3], {}),
    *[
        (_N + "is_euler_prp", [n, a], {})
        for n in (341, 561, 1105, 97, 4)
        for a in (2, 3)
    ],
    (_N + "is_euler_prp", [9, 3], {}),
    (_N + "is_euler_prp", [0, 2], {}),
    *[
        (_N + "is_strong_prp", [n, a], {})
        for n in (2047, 341, 97, 121, 4)
        for a in (2, 3)
    ],
    (_N + "is_strong_prp", [0, 2], {}),
    (_N + "is_strong_prp", [9, 1], {}),
    *[(_N + "is_fibonacci_prp", [n, 1, -1], {}) for n in _PRIMES],
    (_N + "is_fibonacci_prp", [11, 3, 1], {}),
    (_N + "is_fibonacci_prp", [11, 2, 1], {}),
    (_N + "is_fibonacci_prp", [11, 1, 2], {}),
    (_N + "is_fibonacci_prp", [0, 1, -1], {}),
    *[(_N + "is_lucas_prp", [n, 1, -1], {}) for n in _PRIMES],
    (_N + "is_lucas_prp", [323, 3, 1], {}),
    (_N + "is_lucas_prp", [11, 2, 1], {}),
    (_N + "is_lucas_prp", [0, 1, -1], {}),
    (_N + "is_lucas_prp", [15, 1, -1], {}),
    *[(_N + "is_strong_lucas_prp", [n, 1, -1], {}) for n in _PRIMES],
    (_N + "is_strong_lucas_prp", [11, 2, 1], {}),
    (_N + "is_strong_lucas_prp", [0, 1, -1], {}),
    *[(_N + "is_selfridge_prp", [n], {}) for n in (*_PRIMES, 0, 1, 4, 25, 5459 * 5459)],
    *[(_N + "is_strong_selfridge_prp", [n], {}) for n in (*_PRIMES, 0, 1, 4, 25)],
    *[(_N + "is_bpsw_prp", [n], {}) for n in (*_PRIMES, 0, 1, 4, 25, 2**61 - 1)],
    *[(_N + "is_strong_bpsw_prp", [n], {}) for n in (*_PRIMES, 0, 1, 4, 25, 2**61 - 1)],
    ("version_tuple", [T("1.2.3")], {}),
    ("version_tuple", [T("1.14.0rc1")], {}),
    ("version_tuple", [T("2.0.dev0+abc")], {}),
    ("version_tuple", [T("")], {}),
    ("version_tuple", [5], {}),
]
