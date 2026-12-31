"""Literal, input-scoped corrections; never transform an actual result.

Tables retain 1.14, full pinned-master output, and the corrected expression
printed with 1.14 conventions (master's unsorted srepr is not adopted).
"""

import json
from pathlib import Path

_PY = Path(__file__).resolve().parents[1]

# Keep shared callers' lookup keys while their fixtures move with owners.
_TABLES = {
    "airy_rewrite_adoptions.json": "core/expr/data/airy_rewrite_adoptions.json",
    "data/comparable_integer_backlog.json": "fuzz/core/data/comparable_integer_backlog.json",
    "data/noncommutative_derivative_backlog.json": "fuzz/core/data/noncommutative_derivative_backlog.json",
    "evalf_digits_adoptions.json": "core/evalf/data/evalf_digits_adoptions.json",
    "finite_ratint_adoptions.json": "fuzz/core/data/finite_ratint_adoptions.json",
    "finite_solver_domain_adoptions.json": "fuzz/core/data/finite_solver_domain_adoptions.json",
    "nan_matrix_adoptions.json": "core/numbers/data/nan_matrix_adoptions.json",
    "nan_simplification_safety_adoptions.json": "core/sorting/data/nan_simplification_safety_adoptions.json",
    "nc_derivative_adoptions.json": "core/function/data/nc_derivative_adoptions.json",
    "nc_matrix_adoptions.json": "core/expr/data/nc_matrix_adoptions.json",
    "nc_simplification_adoptions.json": "core/expr/data/nc_simplification_adoptions.json",
    "polygamma_relational_adoptions.json": "fuzz/core/data/polygamma_relational_adoptions.json",
    "power_exp_extensions.json": "fuzz/core/data/power_exp_extensions.json",
    "relational_infinite_adoptions.json": "fuzz/core/data/relational_infinite_adoptions.json",
    "shared_kernel_alias_adoptions.json": "core/exprtools/data/shared_kernel_alias_adoptions.json",
    "spherical_bessel_adoptions.json": "functions/special/bessel/data/spherical_bessel_adoptions.json",
    "sinc_fuzz_adoptions.json": "fuzz/core/data/sinc_fuzz_adoptions.json",
}


def load_adoptions(name):
    return json.loads((_PY / _TABLES.get(name, "core/" + name)).read_text())


def adopted_expected(table, key, old):
    if key not in table:
        return old
    item = table[key]
    assert old == item["old"], (key, "1.14 outcome drift", old, item["old"])
    return item["expected"]
