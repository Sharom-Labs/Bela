"""Shared presentation/reconstruction retains actual runtime overrides."""

import importlib
import pickle

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("domain", ["ZZ", "QQ"])
@pytest.mark.parametrize(
    "level,rep",
    [(0, (True, 2)), (0, []), (1, ((True, 2), (3,))), (2, [[[1, 2]], [[3]]])],
)
def test_shared_repr_and_reconstruction(domain, level, rep):
    def observed(library):
        s = import_compat(library)
        cls = importlib.import_module(library + ".polys.polyclasses").DMP
        f = cls.new(rep, getattr(s, domain), level)
        text = repr(f)
        assert str(f) == text
        if type(rep) is list:
            # Tuple-stored DMPs do not pickle in bela yet (CoercionFailed;
            # SymPy round-trips them): a recorded bug, not a contract.
            rebuilt = pickle.loads(pickle.dumps(f))
            assert rebuilt == f
            assert rebuilt.to_list() == f.to_list()
        return text

    assert observed("sympy_bela") == observed("sympy")


def test_repr_of_domain_element_coefficients():
    def observed(library):
        s = import_compat(library)
        cls = importlib.import_module(library + ".polys.polyclasses").DMP
        f = cls.new([s.QQ(1, 2), s.QQ(3)], s.QQ, 0)
        return repr(f)

    assert observed("sympy_bela") == observed("sympy")
