"""Density operators: exact entropy and fidelity, matrix_to_density, against
SymPy, beyond the guarded upstream sympy/physics/quantum/tests/test_density.py
and test_qubit.py; matrix_to_density deliberately fixes SymPy 1.14's
non-normalized eigenvectors."""

import importlib

import pytest
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_entropy_of_matrix_without_mutation(lib):
    root = import_compat(lib)
    module = importlib.import_module(f"{lib}.physics.quantum.density")
    quarter, half = root.Rational(1, 4), root.Rational(1, 2)
    matrix = root.Matrix([[half, quarter], [quarter, half]])
    before = matrix.copy()
    expected = 2 * root.log(2) - 3 * root.log(3) / 4
    assert module.Density.entropy(matrix).expand() == expected
    assert matrix == before


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_entropy_rejects_immutable_matrix(lib):
    root = import_compat(lib)
    module = importlib.import_module(f"{lib}.physics.quantum.density")
    with pytest.raises(
        ValueError, match="numpy.ndarray, scipy.sparse or SymPy matrix expected"
    ):
        module.Density.entropy(root.ImmutableMatrix([[1, 0], [0, 1]]))


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_exact_fidelity_of_pure_states(lib):
    root = import_compat(lib)
    module = importlib.import_module(f"{lib}.physics.quantum.density")
    spin = importlib.import_module(f"{lib}.physics.quantum.spin")
    half = root.Rational(1, 2)
    up, down = spin.JzKet(half, half), spin.JzKet(half, -half)
    first, second = module.Density((up, root.S.One)), module.Density((down, root.S.One))
    assert module.fidelity(first, first) == 1
    assert module.fidelity(first, second) == 0


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_matrix_to_density_diagonal_spectrum(lib):
    root = import_compat(lib)
    qubit = importlib.import_module(f"{lib}.physics.quantum.qubit")
    quantum = importlib.import_module(f"{lib}.physics.quantum")
    rho = root.diag(root.Rational(1, 3), root.Rational(2, 3))
    assert quantum.represent(qubit.matrix_to_density(rho)) == rho


def _projector(sign):
    return sympy_bela.Matrix([[1, sign], [sign, 1]]) / 2


def _degenerate():
    u = sympy_bela.ones(4, 1) / 2
    return (sympy_bela.eye(4) - u * u.H) / 3


@pytest.mark.parametrize(
    "rho",
    [_projector(1), _projector(-1), _degenerate()],
    ids=["projector+", "projector-", "degenerate"],
)
def test_matrix_to_density_reconstructs_the_density(rho):
    # Independent oracle: a trace-one Hermitian matrix is rebuilt exactly
    # (unit eigenvectors; a degenerate eigenspace is orthonormalized).
    from sympy_bela.sympy.physics.quantum import represent
    from sympy_bela.sympy.physics.quantum.qubit import matrix_to_density

    assert rho.H == rho and rho.trace() == 1
    result = represent(matrix_to_density(rho))
    assert result == rho
    assert result.trace() == 1
