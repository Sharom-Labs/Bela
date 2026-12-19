"""Subtract known library work without losing callbacks or double-counting imports."""

import ast
import builtins
import importlib
import time

import pytest

from just.realworld._cas import EXTERNAL, IMPORT, Attribution, LibraryCalls


@pytest.mark.parametrize("engine", ["sympy", "sympy_bela"])
def test_cas_attribution_in_mixed_program(engine, tmp_path, monkeypatch):
    numpy = pytest.importorskip("numpy")
    basic = importlib.import_module(f"{engine}.core").Basic
    ticks = 0

    def work(amount):
        nonlocal ticks
        ticks += amount

    monkeypatch.setattr(builtins, "_realworld_test_work", work, raising=False)
    monkeypatch.syspath_prepend(str(tmp_path))
    for label in ("outer", "library", "callback"):
        (tmp_path / f"test_import_{engine}_{label}.py").write_text(
            "_realworld_test_work(1000)\n"
        )

    def load(label):
        importlib.import_module(f"test_import_{engine}_{label}")

    class Expression(basic):
        def __float__(self):
            load("callback")
            work(16)
            return 2.0

        def __array__(self, dtype=None, copy=None):
            work(8)
            return numpy.array(3.0, dtype=dtype)

    def plot_like(expression, f):
        load("library")
        work(128)
        return float(expression) + f(2) + numpy.array(expression).item()

    def generated(x):
        work(32)
        return x**2

    generated.__code__ = generated.__code__.replace(
        co_filename="<lambdifygenerated-42>"
    )
    # The library shim deliberately mixes its own work with calls into the CAS.
    plot_like.__module__ = "numpy"
    monkeypatch.setattr(numpy, "plot_like", plot_like, raising=False)
    monkeypatch.setattr(time, "sleep", work)
    tree = ast.parse("""
import numpy as np
import time as clock
load('outer')
clock.sleep(2048)
work(4)
assert np.plot_like(expression, generated) == 9
work(64)
""")
    tree = ast.fix_missing_locations(LibraryCalls([tree]).visit(tree))
    code = compile(tree, "<mixed example>", "exec")
    ns = {
        "load": load,
        "work": work,
        "expression": Expression(),
        "generated": generated,
    }
    with Attribution(
        lambda: (ticks * 2, ticks * 3, None, None), lambda: ticks
    ) as measure:
        ns[EXTERNAL] = measure.external
        ns[IMPORT] = measure.import_statement
        measure.start_cell()
        exec(code, ns)  # noqa: S102 - fixed synthetic notebook
        cost = {"wall_ns": ticks, "instructions": ticks * 2, "cycles": ticks * 3}
        assert measure.finish_cell(cost) == {
            "wall_ns": 124,
            "instructions": 248,
            "cycles": 372,
        }
    assert ticks == 5300
    assert float(ns["expression"]) == 2.0
    assert ticks == 5316
