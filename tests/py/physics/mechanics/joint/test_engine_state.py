"""Joint family ownership and shared PH4 attachment topology."""

import copy
import importlib
import pickle

import pytest


@pytest.fixture(params=["sympy", "sympy_bela"])
def m(request):
    return importlib.import_module(f"{request.param}.physics.mechanics")


@pytest.mark.parametrize(
    "kind",
    [
        "PinJoint",
        "PrismaticJoint",
        "CylindricalJoint",
        "PlanarJoint",
        "SphericalJoint",
        "WeldJoint",
    ],
)
def test_joint_owner_graph(m, kind):
    parent, child = m.RigidBody("parent"), m.RigidBody("child")
    obj = getattr(m, kind)("J", parent, child)
    assert obj.parent is parent and obj.child is child
    assert obj.parent_point is parent.masscenter
    assert obj.child_point is child.masscenter
    assert obj.parent_interframe is parent.frame
    assert obj.child_interframe is child.frame
    deep = copy.deepcopy(obj)
    assert deep.parent_point is deep.parent.masscenter
    assert deep.child_point is deep.child.masscenter
    assert deep.parent_interframe is deep.parent.frame
    assert deep.child_interframe is deep.child.frame
    for protocol in range(6):
        if protocol < 2:
            with pytest.raises(NotImplementedError) as error:
                pickle.dumps(obj, protocol)
            assert (
                str(error.value)
                == "Only pickle protocol 2 or higher is supported by SymPy"
            )
            continue
        restored = pickle.loads(pickle.dumps(obj, protocol))
        assert type(restored) is type(obj)
        assert restored.parent_point is restored.parent.masscenter
        assert restored.child_point is restored.child.masscenter
        assert restored.parent_interframe is restored.parent.frame
