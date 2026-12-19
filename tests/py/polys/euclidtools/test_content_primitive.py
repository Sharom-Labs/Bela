"""dmp_content / dmp_primitive read source trees before converting their
coefficients (raw, canonical and non-positive-level inputs) as SymPy does."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

FORMS = [
    [],
    [[]],
    [1],
    [True],
    [[1]],
    [[True]],
    [[True, 2], [3]],
    [[1], [2]],
    [[1], None],
    [[[1]], None],
    [[0]],
    [[[]]],
    [[[True, 2]], [[3]]],
    [[[1]], [[None]]],
    [[[]], [[True]]],
]


def signature(value):
    if isinstance(value, (list, tuple)):
        return type(value).__name__, tuple(map(signature, value))
    name = type(value).__name__
    if "ModularInteger" in name:
        name = "ModularInteger"
    return name, repr(value)


def outcome(module, op, f, level, domain):
    k = module.GF(5) if domain == "GF" else getattr(module, domain)
    try:
        result = getattr(
            importlib.import_module(module.__name__ + ".polys.euclidtools"), op
        )(f, level, k)
        return "ok", signature(result)
    except BaseException as error:  # noqa: BLE001 - also turn native panic into regression failure
        return type(error).__name__, str(error)


@pytest.mark.parametrize("op", ["dmp_content", "dmp_primitive"])
@pytest.mark.parametrize("domain", ["ZZ", "QQ", "GF"])
@pytest.mark.parametrize("level", [1, 2, 3])
@pytest.mark.parametrize("f", FORMS)
def test_source_content_and_primitive(op, domain, level, f):
    assert outcome(sympy_bela, op, f, level, domain) == outcome(sympy, op, f, level, domain)


@pytest.mark.parametrize("op", ["dmp_content", "dmp_primitive"])
@pytest.mark.parametrize("domain", ["ZZ", "QQ", "GF"])
@pytest.mark.parametrize(
    "coefficients", [[[4, 6], [2, 8]], [[2, 2], [4, 4]], [[1, 0], []]]
)
def test_canonical_coefficients_keep_the_kernel_result(op, domain, coefficients):
    results = []
    for module in (sympy_bela, sympy):
        k = module.GF(5) if domain == "GF" else getattr(module, domain)
        f = [[k(c) for c in row] for row in coefficients]
        results.append(outcome(module, op, f, 1, domain))
    assert results[0] == results[1]


@pytest.mark.parametrize("op", ["dmp_content", "dmp_primitive"])
@pytest.mark.parametrize("domain", ["ZZ", "QQ", "GF"])
@pytest.mark.parametrize(
    "level,f",
    [(0, [])]
    + [
        (u, f)
        for u in (-3, -1, 0)
        for f in ([1], [[1]], [1, 2], [[1], [2]], [[1], None])
    ],
)
def test_nonpositive_levels_use_multivariate_protocols(op, domain, level, f):
    assert outcome(sympy_bela, op, f, level, domain) == outcome(sympy, op, f, level, domain)
