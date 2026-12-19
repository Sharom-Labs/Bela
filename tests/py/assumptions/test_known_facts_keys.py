"""`get_known_facts_keys`: signature, ordered result and process cache settings."""

import importlib
import inspect
import os
import subprocess
import sys

import pytest


def facts(lib):
    return importlib.import_module(f"{lib}.assumptions.facts")


@pytest.fixture(autouse=True)
def clear_keys_cache():
    for lib in ["sympy_bela", "sympy"]:
        facts(lib).get_known_facts_keys.cache_clear()
    yield
    for lib in ["sympy_bela", "sympy"]:
        facts(lib).get_known_facts_keys.cache_clear()


def test_table_and_signature():
    assert (
        facts("sympy_bela").get_known_facts_keys.__doc__
        == facts("sympy").get_known_facts_keys.__doc__
    )
    assert str(inspect.signature(facts("sympy_bela").get_known_facts_keys)) == str(
        inspect.signature(facts("sympy").get_known_facts_keys)
    )


def test_full_ordered_default_result_and_predicate_identity():
    values = []
    for lib in ["sympy_bela", "sympy"]:
        m = facts(lib)
        result = m.get_known_facts_keys()
        assert type(result) is list
        assert all(
            value is getattr(m.Q, str(value).removeprefix("Q.")) for value in result
        )
        assert not any(
            value in [m.Q.eq, m.Q.ne, m.Q.gt, m.Q.lt, m.Q.ge, m.Q.le]
            for value in result
        )
        values.append([str(value) for value in result])
    assert values[0] == values[1]
    assert len(values[0]) == 50


@pytest.mark.parametrize(
    ("use_cache", "size"), [("yes", "1000"), ("no", "1000"), ("yes", "0")]
)
def test_process_cache_settings(use_cache, size):
    code = """import importlib
import os
from sympy_bela import _sympy_bela
same = os.environ['SYMPY_USE_CACHE'] != 'no' and os.environ['SYMPY_CACHE_SIZE'] != '0'
for lib in ['sympy_bela', 'sympy']:
    f = importlib.import_module(f'{lib}.assumptions.facts').get_known_facts_keys
    first = f()
    first.append('mutation')
    second = f()
    assert (first is second) == same, lib
    assert ('mutation' in second) == same, lib
first = _sympy_bela._native_call_as_c('get_known_facts_keys', (), {})
first.append('mutation')
second = _sympy_bela._native_call_as_c('get_known_facts_keys', (), {})
assert ('mutation' in second) == same
"""
    environment = {**os.environ, "SYMPY_USE_CACHE": use_cache, "SYMPY_CACHE_SIZE": size}
    result = subprocess.run(
        [sys.executable, "-c", code],
        env=environment,
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stdout + result.stderr
