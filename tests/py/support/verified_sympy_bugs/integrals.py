"""Reviewed verified-bug data: integrals. Pure-moved from the shared ledger."""

import json
import os

DROPPED_PIECE = {
    (
        "test_meijer_indefinite_polar_powdenest",
        "x**Rational(1,3)*(x + pi)",
        "integrate",
    ): ("665ba6d3389420068444123d49f4ddf0cebe33482d62ac6f6f2e85779eb444f9", 0),
    (
        "test_meijer_indefinite_polar_powdenest",
        "x**Rational(1,3)*(x + pi)",
        "meijerint_indefinite",
    ): ("665ba6d3389420068444123d49f4ddf0cebe33482d62ac6f6f2e85779eb444f9", 0),
    (
        "test_meijer_indefinite_polar_powdenest",
        "x**Rational(2,3)*(x + pi)",
        "meijerint_indefinite",
    ): ("ad0d452d20a5af7e83329538cea6c684c9caa43da73d88e748b1ee2a0ad003d3", 0),
    (
        "test_meijer_indefinite_polar_powdenest",
        "(I*x - 1)**Rational(1,3)",
        "meijerint_indefinite",
    ): ("c5f29afc64eba5720e54a528c89f9dfc3e705ba4faa009828ca280672adf9423", 0),
    (
        "test_meijer_result_polar_projection",
        "(x+1)*sqrt(x)",
        "integrate",
    ): ("c5d06a139e1cdc6692daf5f3b78ea959ac5aad8db98c26f3b39811e70e9a60e9", 0),
    (
        "test_meijer_result_polar_projection",
        "(x+1)*sqrt(x)",
        "meijerint_indefinite",
    ): ("c5d06a139e1cdc6692daf5f3b78ea959ac5aad8db98c26f3b39811e70e9a60e9", 0),
    (
        "test_meijer_result_polar_projection",
        "(x+1)*x**Rational(1,3)",
        "integrate",
    ): ("ca4bc618a6412a391b727cc17c6914f11260f85111d8833ceea3b2094539ec37", 0),
    (
        "test_meijer_result_polar_projection",
        "(x+1)*x**Rational(1,3)",
        "meijerint_indefinite",
    ): ("ca4bc618a6412a391b727cc17c6914f11260f85111d8833ceea3b2094539ec37", 0),
    (
        "test_meijer_result_polar_projection",
        "(x+1)*x**Rational(2,3)",
        "meijerint_indefinite",
    ): ("ffc3b2acc9c7a4e54272fc2fb763fa8f04ac266937eeb0afda0e169600ca43a2", 0),
}

# The same, for tests whose reference is the `srepr` string of SymPy's result:
# key -> (sha256 of the srepr string, index of the piece bela keeps).
DROPPED_PIECE_SREPR = {
    ("test_hyperexpand_formulae", "integrate(x**2*sqrt(5 - x**2), x)"): (
        "8431b9492e629f7dd77bfc9f35d5261f8a7abf3f4e6ab5a6304da91340e7855f",
        1,
    ),
    ("test_hyperexpand_formulae", "integrate(x**4*sqrt(1 - x**2), x)"): (
        "255b6161acc1bac2a566e0949060706da8e4f9b972c8d616e364612c9ee374e8",
        1,
    ),
    ("test_hyperexpand_formulae", "integrate(sqrt(x)*(1 + x), x)"): (
        "790a5680128c61d5a09bccd4afadddad79fbfb5d81c5d149456bd2f664506793",
        0,
    ),
    ("test_hyperexpand_formulae", "integrate(sqrt(sqrt(x) - 1), x)"): (
        "3a7341df0b9196605a07de2dd72db9ccb5d24c1584a856555a6726791d101d3e",
        0,
    ),
}

# Bug 27: live upstream LazyExceptionMessage crashes; each pinned native
# result is independently differentiated in test_verified_branch_fixes.py.
MELLIN_STRIP_CRASHES = {
    (
        "test_fuzz_exceptions",
        "integrate(exp(x)*(x+1)**(1/Symbol('y')),x)",
    ): "Integral(Mul(Pow(Add(Symbol('x'), Integer(1)), Pow(Symbol('y'), Integer(-1))), exp(Symbol('x'))), Tuple(Symbol('x')))",
    (
        "test_fuzz_exceptions",
        "integrate(x+exp(x)*(x+100)**(Symbol('k',integer=True)/Symbol('y')),x)",
    ): "Integral(Add(Symbol('x'), Mul(Pow(Add(Symbol('x'), Integer(100)), Mul(Symbol('k', integer=True), Pow(Symbol('y'), Integer(-1)))), exp(Symbol('x')))), Tuple(Symbol('x')))",
    (
        "test_fuzz_exceptions",
        "integrate(Rational(209,2)*Float('0.1',60)/-2*Symbol('r',real=True)+exp(x-7)*(x+100)**(Symbol('k',integer=True)/Symbol('y')),x)",
    ): "Add(Mul(Integer(-1), Float('5.22499999999999999999999999999999999999999999999999999999999963', precision=203), Symbol('r', real=True), Symbol('x')), Mul(Pow(Add(Mul(Integer(-1), Symbol('x')), Integer(-100)), Mul(Integer(-1), Symbol('k', integer=True), Pow(Symbol('y'), Integer(-1)))), Pow(Add(Symbol('x'), Integer(100)), Mul(Symbol('k', integer=True), Pow(Symbol('y'), Integer(-1)))), exp(Integer(-107)), uppergamma(Add(Mul(Symbol('k', integer=True), Pow(Symbol('y'), Integer(-1))), Integer(1)), Add(Mul(Integer(-1), Symbol('x')), Integer(-100)))))",
}

# DECLINED (docs/known-differences-index.md, bug 8): SymPy's Meijer-G result is wrong
# inside its own region with no piece to keep; bela declines it, so the
# outcome is integrate's next method, an unevaluated integral, or (for a
# result right only for positive parameters) that result under the added
# condition. Bug 27 also pins the three fuzz outcomes changed by declining
# an unorderable Mellin strip: two formal integrals and an independently
# differentiated upper-gamma antiderivative. See test_verified_mellin_references.
# Each entry maps the test's key to (sha256 of SymPy's reviewed
# outcome, sha256 of bela's reviewed outcome); both are pinned, and the
# bela outcomes are listed in docs/known-differences-index.md and checked in
# tests/py/integrals/integrals/test_verified_branch_fixes.py. Digests are taken of
# `repr(outcome)` (tuples) or the string itself (srepr references).
DECLINED = {}

_DECLINED_FILE = os.path.join(
    os.path.dirname(os.path.dirname(__file__)), "verified_sympy_bugs_declined.json"
)

if os.path.exists(_DECLINED_FILE):
    with open(_DECLINED_FILE, encoding="utf-8") as fh:
        for row in json.load(fh):
            DECLINED[tuple(row["key"])] = (row["sympy_sha256"], row["bela_sha256"])
