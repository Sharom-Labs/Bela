"""Opt-in reconstruction of reviewed published input defects, not a solver gain."""

import hashlib
import re

# Each impulse argument was checked against the printed equation and the
# Maple command in the pinned report; "Dirac" is not a SymPy constructor.
DIRAC_ROWS = {
    564,
    565,
    566,
    567,
    568,
    569,
    570,
    571,
    1506,
    1507,
    1508,
    1509,
    1510,
    1511,
    1512,
    1514,
    1515,
    1518,
    2694,
    2695,
    2696,
    2697,
    3977,
    3978,
    3979,
    3980,
    3981,
    3982,
    3983,
    3984,
    3985,
}
# The printed equations use unspecified forcing functions; only their
# constructors were omitted from the Python transcription.
MISSING_FUNCTIONS = {2590: "f", 3767: "F"}

# Checked against the printed equations and initial data, PDF pages
# 9790, 10528, 11944, 11960, and 13225 of the pinned October 2025 report.
LINEAR_SYMMETRY_DECLARATIONS = {
    1386: ('a__0, a__1 = symbols("a__0 a__1")', "a__0", "a__1"),
    1848: ('a__0, a__1 = symbols("a__0 a__1")', "a__0", "a__1"),
    2670: ('p, q = Function("p"), Function("q")', "p(t)", "q(t)"),
    2678: ('t__0 = symbols("t__0")', "y(t__0)"),
    3487: ('lambda_ = symbols("lambda_")', "lambda_"),
}


def reconstruct(row):
    orig = row["source"]
    i = row["id"]
    if i in DIRAC_ROWS:
        source, n = re.subn(r"\bDirac(?=\()", "DiracDelta", orig)
        if not n:
            raise ValueError(f"missing reviewed Dirac spelling for {i}")
        rule = "published_dirac_spelling"
    elif i in MISSING_FUNCTIONS:
        name = MISSING_FUNCTIONS[i]
        imports, rest = orig.split("\n", 1)
        if imports.strip() != "from sympy import *" or f"{name}(" not in rest:
            raise ValueError(f"missing reviewed forcing function for {i}")
        source = f'{imports}\n{name} = Function("{name}")\n{rest}'
        rule = "published_undefined_forcing_function"
    elif i in LINEAR_SYMMETRY_DECLARATIONS:
        declaration, *required = LINEAR_SYMMETRY_DECLARATIONS[i]
        imports, rest = orig.split("\n", 1)
        if imports.strip() != "from sympy import *" or not all(
            token in rest for token in required
        ):
            raise ValueError(f"missing reviewed declarations for {i}")
        source = f"{imports}\n{declaration}\n{rest}"
        rule = "published_linear_symmetry_declarations"
    else:
        return orig, None
    return source, {
        "rule": rule,
        "original_sha256": row["source_sha256"],
        "constructed_sha256": hashlib.sha256(source.encode()).hexdigest(),
    }
