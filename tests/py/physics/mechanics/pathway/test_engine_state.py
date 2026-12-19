"""Pathway aliases: immutable setters do not freeze the real instance dict."""

import copy
import importlib
import pickle

import pytest


@pytest.fixture(params=["sympy", "sympy_bela"])
def m(request):
    return importlib.import_module(f"{request.param}.physics.mechanics")


@pytest.mark.parametrize(
    "kind", ["LinearPathway", "ObstacleSetPathway", "WrappingPathway"]
)
def test_attachment_graph(m, kind):
    p, q, o = [m.Point(name) for name in ("P", "Q", "O")]
    cls = getattr(m, kind)
    if kind == "WrappingPathway":
        path = cls(p, q, m.WrappingSphere(2, o))
    else:
        path = cls(p, q, o) if kind == "ObstacleSetPathway" else cls(p, q)
    assert path.attachments[0] is p and path.attachments[1] is q
    assert type(copy.deepcopy(path)) is cls
    with pytest.raises(AttributeError, match="immutable"):
        path.attachments = (q, p)
    for protocol in range(6):
        restored = pickle.loads(pickle.dumps(path, protocol))
        assert type(restored) is cls
        assert [str(point) for point in restored.attachments[:2]] == ["P", "Q"]
