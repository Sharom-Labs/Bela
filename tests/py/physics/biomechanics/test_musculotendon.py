"""MusculotendonDeGroote2016 over a linear pathway: the formulations'
states and errors, defaults, curves, rhs, repr and str."""

import pytest
from sympy_bela.physics.biomechanics import (
    FirstOrderActivationDeGroote2016,
    MusculotendonBase,
    MusculotendonDeGroote2016,
    MusculotendonFormulation,
    TendonForceLengthDeGroote2016,
)
from sympy_bela.physics.mechanics import (
    LinearPathway,
    Point,
    ReferenceFrame,
    dynamicsymbols,
)
from sympy_bela.sympy import Float, Matrix, Symbol, simplify

EXPLICIT = (
    MusculotendonFormulation.FIBER_LENGTH_EXPLICIT,
    MusculotendonFormulation.TENDON_FORCE_EXPLICIT,
)


def pathway():
    q = dynamicsymbols("q")
    origin, insertion = Point("pO"), Point("pI")
    insertion.set_pos(origin, q * ReferenceFrame("N").x)
    return LinearPathway(origin, insertion)


def muscle(**kwargs):
    act = FirstOrderActivationDeGroote2016("m")
    return MusculotendonDeGroote2016("m", pathway(), act, **kwargs)


def test_musculotendon_init():
    for formulation in EXPLICIT:
        m = muscle(musculotendon_dynamics=formulation)
        assert m.x.shape == (2, 1) and m.x[1] == m.activation_dynamics.a
        assert m.r == Matrix([m.activation_dynamics.e])
    rigid = muscle()
    assert rigid.force == -rigid._F_T
    assert rigid.x == rigid.activation_dynamics.x
    # The implicit formulations are not implemented, as in SymPy.
    for formulation in (3, 4):
        with pytest.raises(NotImplementedError):
            muscle(musculotendon_dynamics=formulation)
    with pytest.raises(TypeError, match="must be <enum 'MusculotendonFormulation'>"):
        muscle(musculotendon_dynamics="rigid")
    with pytest.raises(TypeError, match="must be of type `ActivationBase`"):
        MusculotendonDeGroote2016("m", pathway(), None)


def test_musculotendon_with_defaults():
    act = FirstOrderActivationDeGroote2016.with_defaults("m")
    m = MusculotendonDeGroote2016.with_defaults("m", pathway(), act)
    assert (m.v_M_max, m.alpha_opt, m.beta) == (
        Float("10.0"),
        Float("0.0"),
        Float("0.1"),
    )
    assert m.l_T_slack == Symbol("l_T_slack_m")


def test_musculotendon_curves():
    assert MusculotendonDeGroote2016.curves.tendon_force_length is (
        TendonForceLengthDeGroote2016
    )
    with pytest.raises(TypeError, match="abstract"):
        MusculotendonBase("m", pathway(), FirstOrderActivationDeGroote2016("m"))
    m = muscle(musculotendon_dynamics=EXPLICIT[0])
    # Tendon 4, passive fiber 2, active fiber 12, inverse force-velocity 4
    # curve constants follow the 6 model and 3 activation constants.
    assert m.p.shape == (31, 1)
    assert m.p[9] == Symbol("c_0_fl_T_m")


def test_musculotendon_rhs():
    for formulation in EXPLICIT:
        m = muscle(musculotendon_dynamics=formulation)
        assert m.M.shape == (2, 2)
        assert simplify(m.rhs() - m.M.solve(m.F)) == Matrix([0, 0])
        assert m.rhs()[1] == m.activation_dynamics.rhs()[0]
    rigid = muscle()
    assert rigid.rhs() == rigid.activation_dynamics.rhs()


def test_musculotendon_repr():
    text = repr(muscle())
    assert text.startswith(
        "MusculotendonDeGroote2016('m', pathway=LinearPathway(pO, pI), "
        "activation_dynamics=FirstOrderActivationDeGroote2016('m', "
    )
    assert ", musculotendon_dynamics=0, tendon_slack_length=l_T_slack_m, " in text
    assert text.endswith(", fiber_damping_coefficient=beta_m)")


def test_musculotendon_str():
    m = muscle()
    assert str(m) == str(m.force)
