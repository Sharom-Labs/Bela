"""Real matrix dot domains accepted by the unbound source scalar method."""

from _native_case_types import E, M

CASES = [
    ("PhysicsVector.magnitude", [M("((3,), (4,), (0,))")], {}),
    ("PhysicsVector.magnitude", [M("((3, 4, 0),)")], {}),
    ("PhysicsVector.magnitude", [M("((x,), (y,), (z,))")], {}),
    ("PhysicsVector.magnitude", [M("((I,),)")], {}),
    ("PhysicsVector.magnitude", [M("((0,), (0,), (0,))")], {}),
    ("PhysicsVector.magnitude", [E("x")], {}),
    ("PhysicsVector.magnitude", [None], {}),
    ("PhysicsVector.magnitude", [], {}),
    ("PhysicsVector.magnitude", [None, None], {}),
    ("PhysicsVector.magnitude", [None], {"unexpected": True}),
]
