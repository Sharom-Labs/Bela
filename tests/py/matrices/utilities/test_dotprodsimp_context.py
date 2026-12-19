"""The dotprodsimp context manager: state lifecycle and its effect on matrix
arithmetic, against live SymPy."""

import gc
import importlib
import threading
from concurrent.futures import ThreadPoolExecutor

import pytest
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


def utilities(lib):
    return importlib.import_module(f"{lib}.matrices.utilities")


@pytest.mark.parametrize("outer", [None, False, True])
@pytest.mark.parametrize("inner", [None, False, True])
@pytest.mark.parametrize("exceptional", [False, True])
def test_nested_contexts(outer, inner, exceptional):
    def state(lib):
        M = utilities(lib)
        out = []
        original = M._dotprodsimp_state.state
        try:
            M._dotprodsimp_state.state = None
            with M.dotprodsimp(outer) as value:
                out.append(
                    (value, M._dotprodsimp_state.state, M._get_intermediate_simp_bool())
                )
                try:
                    with M.dotprodsimp(inner) as nested:
                        out.append(
                            (
                                nested,
                                M._dotprodsimp_state.state,
                                M._get_intermediate_simp_bool(),
                            )
                        )
                        if exceptional:
                            raise ValueError("sentinel")
                except ValueError as error:
                    out.append(str(error))
                out.append(M._dotprodsimp_state.state)
            out.append(M._dotprodsimp_state.state)
        finally:
            M._dotprodsimp_state.state = original
        return out

    assert state("sympy_bela") == state("sympy")


@pytest.mark.parametrize("action", ["close", "delete", "exit", "exception"])
def test_generator_cleanup(action):
    def state(lib):
        M = utilities(lib)
        original = M._dotprodsimp_state.state
        gc_enabled = gc.isenabled()
        if action == "delete":
            # The new manager and generator can be collected without tracing
            # objects from earlier tests in the worker.
            gc.disable()
        try:
            M._dotprodsimp_state.state = None
            manager = M.dotprodsimp(True)
            assert M._dotprodsimp_state.state is None
            assert manager.__enter__() is None
            assert M._dotprodsimp_state.state is True
            if action == "close":
                manager.gen.close()
            elif action == "delete":
                del manager
                gc.collect(0)
            elif action == "exit":
                assert manager.__exit__(None, None, None) is False
            else:
                error = ValueError("sentinel")
                assert manager.__exit__(ValueError, error, None) is False
            return M._dotprodsimp_state.state
        finally:
            M._dotprodsimp_state.state = original
            if action == "delete" and gc_enabled:
                gc.enable()

    assert state("sympy_bela") == state("sympy")


def test_decorator_recreates_context_each_call():
    def state(lib):
        M = utilities(lib)
        original = M._dotprodsimp_state.state
        try:
            M._dotprodsimp_state.state = None

            @M.dotprodsimp(True)
            def decorated(value):
                """A wrapped callable."""
                return value, M._dotprodsimp_state.state

            return (
                decorated(1),
                decorated(2),
                decorated.__name__,
                decorated.__doc__,
                M._dotprodsimp_state.state,
            )
        finally:
            M._dotprodsimp_state.state = original

    assert state("sympy_bela") == state("sympy")


def test_thread_isolation():
    M = utilities("sympy_bela")
    barrier = threading.Barrier(2)

    def worker(value):
        with M.dotprodsimp(value):
            barrier.wait(timeout=10)
            actual = M._dotprodsimp_state.state
            barrier.wait(timeout=10)
        return actual, M._dotprodsimp_state.state

    with ThreadPoolExecutor(max_workers=2) as pool:
        a = pool.submit(worker, True)
        b = pool.submit(worker, False)
        assert a.result(timeout=20) == (True, None)
        assert b.result(timeout=20) == (False, None)


def test_existing_simplifier_is_not_replaced():
    x = sympy_bela.Symbol("x")
    module = importlib.import_module("sympy_bela.sympy.simplify.simplify")
    assert module.dotprodsimp((x + 1) ** 2 - x**2) == 2 * x + 1


@pytest.mark.parametrize("setting", [None, False, True])
def test_matrix_arithmetic_observes_context(setting):
    def state(lib):
        M = import_compat(lib)
        U = utilities(lib)
        x = M.Symbol("x")
        a = M.Matrix([[(x + 1) ** 2, -(x**2)]])
        b = M.Matrix([[1], [1]])
        with U.dotprodsimp(setting):
            return M.srepr(a * b)

    assert state("sympy_bela") == state("sympy")
