"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md) in physics:
bela gives SymPy's result or raises its exception."""

import pytest
from stored_compare import assert_same_as_sympy


def _gamma_trace(lib, factors):
    hep = __import__(f"{lib.__name__}.physics.hep.gamma_matrices", fromlist=["x"])
    tensor = __import__(f"{lib.__name__}.tensor.tensor", fromlist=["x"])
    i, j = tensor.tensor_indices("i j", hep.LorentzIndex)
    p = tensor.TensorHead("p", [hep.LorentzIndex])
    G = hep.GammaMatrix
    names = {"G": G, "p": p, "i": i, "j": j}
    try:
        return str(hep.gamma_trace(eval(factors, names)))
    except Exception as e:  # noqa: BLE001 - the exception class is the outcome
        return type(e).__name__


@pytest.mark.parametrize(
    "factors",
    [
        "G(i)*G(-i)*p(j)",
        "G(i)*G(-i)*p(-j)",
        "G(i)*G(j)",
        "G(i)*G(-i)",
        "G(i)*p(-i)*G(j)*p(-j)",
    ],
)
def test_gamma_trace_of_a_matrix_factor(factors, stored_sympy_reference):
    # The simplified line keeps a matrix coefficient: TensMul.nocoeff's
    # 1/coeff is MatrixExpr.__rtruediv__'s NotImplementedError.
    assert_same_as_sympy(
        stored_sympy_reference,
        "str(gamma_trace(eval(factors))) with G, p, i, j, or the exception class",
        {"factors": factors},
        lambda lib: _gamma_trace(lib, factors),
    )


def _snippet_outcome(lib, code):
    """Run `code` (with `LIB` naming the library) and return `r`'s srepr,
    or the exception class and message."""
    ns = {"LIB": lib}
    try:
        exec(f"from {lib.__name__} import *\n" + code.replace("LIB", lib.__name__), ns)  # noqa: S102 - trusted regression programs
    except Exception as e:  # noqa: BLE001 - the exception is the outcome
        return (type(e).__name__, str(e))
    r = ns["r"]
    return repr(r) if isinstance(r, (list, tuple, int)) else lib.srepr(r)


@pytest.mark.parametrize(
    "code",
    [
        # Function.__new__ evaluates a characteristic curve whose arguments
        # are all Floats (its `_eval_evalf`), as for a built-in function
        # (was left unevaluated).
        "from LIB.physics.biomechanics import TendonForceLengthDeGroote2016 as T; r = T.with_defaults(Float(1.5))",
        "from LIB.physics.biomechanics import TendonForceLengthInverseDeGroote2016 as T; r = T.with_defaults(Float(1.5))",
        "from LIB.physics.biomechanics import FiberForceVelocityDeGroote2016 as T; r = T(*[Float(0.5)]*5)",
        "from LIB.physics.biomechanics import FiberForceLengthPassiveDeGroote2016 as T; r = T.with_defaults(Symbol('x')).subs(Symbol('x'), Float(1.5))",
        "from LIB.physics.biomechanics import TendonForceLengthDeGroote2016 as T; r = T.with_defaults(Integer(1))",
        "r = Function('f')(1.0, 2.0)",
        # Wavefunction.norm integrates over each coordinate: a number is
        # not a variable (`_process_limits`' ValueError; was
        # `Wavefunction(zoo, (1, 0, 1))`).
        "from LIB.physics.quantum.state import Wavefunction; r = Wavefunction(2, (1, 0, 1)).normalize()",
        "from LIB.physics.quantum.state import Wavefunction; r = Wavefunction(2, (1, 0, 1)).norm",
        "from LIB.physics.quantum.state import Wavefunction; x = Symbol('x'); r = Wavefunction(2, (x, 0, 1)).normalize()",
        # TensorHead(..., comm=None) keeps Python's None in srepr (was
        # Symbol('None')), including hep's GammaMatrix head.
        "from LIB.physics.hep.gamma_matrices import GammaMatrix; r = GammaMatrix",
        "from LIB.physics.hep.gamma_matrices import GammaMatrix as G, LorentzIndex, simplify_gpgp; from LIB.tensor.tensor import tensor_indices, TensorHead; p, q = TensorHead('p', [LorentzIndex]), TensorHead('q', [LorentzIndex]); i0, i1 = tensor_indices('i0 i1', LorentzIndex); r = simplify_gpgp(G(i0)*p(-i0)*q(i1)*G(-i1))",
    ],
)
def test_physics_snippet_matches_sympy(code, stored_sympy_reference):
    assert_same_as_sympy(
        stored_sympy_reference,
        "repr or srepr of r after exec(code), or (exception, message)",
        {"code": code},
        lambda lib: _snippet_outcome(lib, code),
    )


@pytest.mark.parametrize(
    "src",
    [
        # `(1-exp(I*delta))*cos(theta)*sin(theta)` multiplies left to right:
        # `(1 - I)*(1/2)` distributes first.
        "phase_retarder(pi/3, pi/2)",
        "quarter_wave_retarder(pi/3)",
        "half_wave_retarder(pi/6)",
        "phase_retarder(x, y)",
    ],
)
def test_pass11_retarder_forms(src, stored_sympy_reference):
    def outcome(lib):
        pol = __import__(f"{lib.__name__}.physics.optics.polarization", fromlist=["x"])
        names = vars(lib) | vars(pol) | {"x": lib.Symbol("x"), "y": lib.Symbol("y")}
        return lib.srepr(eval(src, names))

    assert_same_as_sympy(
        stored_sympy_reference,
        "srepr(eval(src)) with the polarization functions and x, y",
        {"src": src},
        outcome,
    )
