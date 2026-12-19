"""Exact reference-only code expectations, frozen from pinned upstream sources.

Actual bela output is never transformed. Old reference values must match
literally before a reviewed replacement is accepted. See the adjacent data's
upstream revision and source hashes; runtime tests never patch SymPy methods.
"""

import ast
import hashlib
import json
import sys
from pathlib import Path

import sympy

DATA_PATH = (
    Path(__file__).parents[1] / "printing/data/mod_codegen_master_expectations.json"
)
DATA = json.loads(DATA_PATH.read_text())
FORTRAN_PATH = DATA_PATH.with_name("fortran_fold_master_expectations.json")
FORTRAN_DATA = json.loads(FORTRAN_PATH.read_text())
FORTRAN_LOGIC_PATH = DATA_PATH.with_name("fortran_logic_expectations.json")
FORTRAN_LOGIC_DATA = json.loads(FORTRAN_LOGIC_PATH.read_text())
RUST_CAST_PATH = DATA_PATH.with_name("rust_cast_expectations.json")
RUST_CAST_DATA = json.loads(RUST_CAST_PATH.read_text())
CONJUGATE_PATH = DATA_PATH.with_name("conjugate_codegen_expectations.json")
CONJUGATE_DATA = json.loads(CONJUGATE_PATH.read_text())
DIGEST = hashlib.sha256(
    DATA_PATH.read_bytes()
    + FORTRAN_PATH.read_bytes()
    + FORTRAN_LOGIC_PATH.read_bytes()
    + RUST_CAST_PATH.read_bytes()
    + CONJUGATE_PATH.read_bytes()
).hexdigest()


def _versioned_expected(record):
    suffix = (
        "_py313" if (3, 11) <= sys.version_info[:2] <= (3, 13)
        and "before_py313" in record else ""
    )
    return record["before" + suffix], record["after" + suffix]


def _replace(section, key, value, *, literal=True):
    record = DATA[section].get(key)
    if record is None:
        return value
    before = repr(value) if literal else value
    old, new = _versioned_expected(record)
    if before != old:
        raise ValueError(f"Unreviewed #30428 reference drift: {section}: {key}")
    return ast.literal_eval(new) if literal else new


def expected_code(expression, printer, settings, value):
    key = repr(
        (
            sympy.srepr(expression),
            printer,
            sorted((name, str(value)) for name, value in settings.items()),
        )
    )
    # Match these narrow corrections against original 1.14, not an earlier
    # replacement. Folded-function records already include #30428's fix.
    record = FORTRAN_DATA["code"].get(key) or FORTRAN_LOGIC_DATA["code"].get(key)
    if record is None:
        return _rust_cast_replace("code", key, _replace("code", key, value))
    if repr(value) != record["before"]:
        raise ValueError(f"Unreviewed Fortran reference drift: {key}")
    return ast.literal_eval(record["after"])


def _rust_cast_replace(section, key, value):
    record = RUST_CAST_DATA[section].get(key)
    if record is None:
        return value
    if repr(value) != record["before"]:
        raise ValueError(f"Unreviewed Rust cast reference drift: {section}: {key}")
    return ast.literal_eval(record["after"])


def expected_rust(case, value):
    return _rust_cast_replace("rust", case, _replace("rust", case, value))


def expected_lambdify(case, value):
    value = _replace("lambdify", repr(case), value)
    record = CONJUGATE_DATA["lambdify"].get(repr(case))
    if record is None:
        return value
    old, new = _versioned_expected(record)
    if repr(value) != old:
        raise ValueError(f"Unreviewed conjugate reference drift: {case}")
    return ast.literal_eval(new)


def expected_biomechanics(case, value):
    return _replace("biomechanics", case, value, literal=False)
