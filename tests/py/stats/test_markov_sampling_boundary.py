"""Lazy Markov sampling validation and the stdlib-RNG first draw."""

import importlib.util
import random

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("matrix", ["symbolic", "empty", "numeric"])
@pytest.mark.parametrize("draws", [1, 2])
def test_markov_sampling_boundary_matches_sympy(matrix, draws):
    if draws > 1 and importlib.util.find_spec("scipy") is not None:
        pytest.skip("later draws use an unseeded NumPy generator")

    def run(M):
        stats = __import__(M.__name__ + ".stats", fromlist=["DiscreteMarkovChain"])
        kwargs = (
            {}
            if matrix == "symbolic"
            else {
                "trans_probs": M.Matrix([])
                if matrix == "empty"
                else M.Matrix([[M.S.Half, M.S.Half], [M.S.Half, M.S.Half]])
            }
        )
        X = stats.DiscreteMarkovChain("X", **kwargs)
        generator = stats.sample_stochastic_process(X)
        result = []
        saved = random.getstate()
        try:
            random.seed(123)
            for _ in range(draws + int(importlib.util.find_spec("scipy") is None)):
                try:
                    result.append(M.srepr(next(generator)))
                except (ValueError, TypeError, IndexError, StopIteration) as error:
                    result.append((type(error).__name__, str(error)))
        finally:
            random.setstate(saved)
        return result

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("continuous", [False, True])
@pytest.mark.parametrize("labels", ["named", "duplicated"])
@pytest.mark.parametrize("method", ["index_of", "decompose()"])
def test_markov_state_index_matches_sympy(continuous, labels, method):
    if continuous and method == "decompose()":
        pytest.skip("continuous chains do not expose discrete decomposition")

    def run(M):
        stats = __import__(M.__name__ + ".stats", fromlist=["DiscreteMarkovChain"])
        names = M.Tuple(1, 1) if labels == "duplicated" else M.symbols("foo bar")
        cls = stats.ContinuousMarkovChain if continuous else stats.DiscreteMarkovChain
        X = cls("X", names, M.eye(2))
        result = eval("X." + method, {"X": X})

        def normalize(value):
            if isinstance(value, (tuple, list)):
                return [normalize(v) for v in value]
            return M.srepr(value) if hasattr(value, "args") else repr(value)

        return normalize(result)

    assert run(sympy_bela) == run(sympy)
