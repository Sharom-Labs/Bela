"""Fresh FSM fixtures use the general constructor, never class codecs."""

from _native_case_types import OB, T

STATE = "sympy.combinatorics.rewritingsystem_fsm.State"
MACHINE = "sympy.combinatorics.rewritingsystem_fsm.StateMachine"


def state():
    return OB(STATE, T("q"), None, T("dead"))


def machine():
    return OB(MACHINE, T("M"), [T("a")])


CASES = [
    ("State.__init__", [state(), T("r"), None, T("s")], {}),
    ("State.__init__", [state(), T("r"), None], {}),
    ("State.__init__", [state(), T("r"), None, T("")], {}),
    ("State.add_transition", [state(), T("a"), state()], {}),
    ("StateMachine.__init__", [machine(), T("new"), []], {}),
    ("StateMachine.__repr__", [machine()], {}),
    ("StateMachine.add_state", [machine(), T("r"), T("accept")], {}),
    ("StateMachine.add_state", [machine(), T("r")], {}),
    ("StateMachine.add_state", [machine(), T("r"), []], {}),
]
