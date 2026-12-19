"""Shared physics descriptors retain signatures, result families and C parity."""

import importlib
import inspect

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

MODULES = {
    "wigner": "wigner_3j clebsch_gordan racah wigner_6j gaunt real_gaunt wigner_d_small wigner_d",
    "hydrogen": "R_nl Psi_nlm E_nl E_nl_dirac",
    "sho": "R_nl E_nl",
    "pring": "wavefunction",
    "qho_1d": "coherent_state",
    "matrices": "msigma mgamma pat_matrix mdft",
    "optics.polarization": "jones_vector stokes_vector jones_2_stokes linear_polarizer phase_retarder half_wave_retarder quarter_wave_retarder transmissive_filter reflective_filter mueller_matrix polarizing_beam_splitter",
    "optics.gaussopt": "waist2rayleigh rayleigh2waist gaussian_conj conjugate_gauss_beams",
    "optics.utils": "lens_formula mirror_formula hyperfocal_distance transverse_magnification",
}
TARGETS = [
    (module, name) for module, names in MODULES.items() for name in names.split()
]


@pytest.mark.parametrize(("module", "name"), TARGETS)
def test_signature(module, name):
    function = getattr(importlib.import_module("sympy_bela.sympy.physics." + module), name)
    reference = getattr(importlib.import_module("sympy.physics." + module), name)
    assert str(inspect.signature(function)) == str(inspect.signature(reference))


def test_dirac_default_is_a_symbolic_float():
    from sympy_bela.sympy.physics.hydrogen import E_nl_dirac

    default = inspect.signature(E_nl_dirac).parameters["c"].default
    assert isinstance(default, sympy_bela.Float)
    assert default == sympy_bela.Float("137.035999037")
    assert E_nl_dirac(2, 1) == E_nl_dirac(2, 1, c=default)


def test_mdft_keeps_deprecation_warning():
    from sympy_bela.sympy.physics.matrices import mdft
    from sympy_bela.sympy.utilities.exceptions import SymPyDeprecationWarning

    with pytest.warns(
        SymPyDeprecationWarning, match="deprecated-physics-mdft"
    ) as records:
        value = mdft(2)
    line = inspect.currentframe().f_lineno - 1
    assert records[0].filename == __file__
    assert records[0].lineno == line
    assert isinstance(value, sympy_bela.MutableDenseMatrix)
    assert str(value) == str(
        sympy.matrices.dense.MutableDenseMatrix([[1, 1], [1, -1]]) / sympy.sqrt(2)
    )
