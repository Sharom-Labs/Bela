"""Symbolic order chains follow Python's operand order, not truthiness."""

import asyncio
import operator
import sys
from itertools import product
from threading import Barrier, Thread

import pytest
from sympy_bela.sympy import And, Piecewise, Symbol, ask, symbols

_OPS = {"<": operator.lt, "<=": operator.le, ">": operator.gt, ">=": operator.ge}


@pytest.mark.parametrize("length", [2, 3, 4, 5, 9])
@pytest.mark.parametrize("descending", [False, True])
def test_order_chain_equals_the_conjunction_of_its_comparisons(length, descending):
    patterns = (
        product((False, True), repeat=length)
        if length < 9
        else [(False, True, False) * 3]
    )
    for inclusive in patterns:
        check_chain(inclusive, descending)


def check_chain(inclusive, descending):
    direction = ">" if descending else "<"
    ops = [direction + ("=" if weak else "") for weak in inclusive]
    names = [f"x{i}" for i in range(len(ops) - 1)]
    middle = [Symbol(name, real=True) for name in names]
    lower, upper = (2, 0) if descending else (0, 2)
    tokens = [str(lower), *names, str(upper)]
    args = [lower, *middle, upper]
    source = tokens[0] + "".join(
        f" {op} {name}" for op, name in zip(ops, tokens[1:], strict=True)
    )
    chain = eval(source, dict(zip(names, middle, strict=True)))
    expected = And(*(_OPS[op](a, b) for op, a, b in zip(ops, args, args[1:])))
    assert chain == expected


def test_chain_is_a_piecewise_condition_and_an_assumption_query():
    x = Symbol("x", real=True)
    inside = 0 < x < 1
    value = Piecewise((3, inside), (7, True))
    assert value.subs(x, 0) == value.subs(x, 1) == 7
    assert value.subs(x, 0.5) == 3
    assert ask(inside.subs(x, 0.5)) is True


def test_reflected_middle_operand_and_evaluated_true_link():
    x, y, z = symbols("x y z", real=True)
    reflected = x < 1 <= y
    reduced = x < y < y + 1 < z
    assert reflected == And(x < 1, 1 <= y)
    assert reduced == And(x < y, y + 1 < z)


def test_if_and_not_do_not_assign_a_truth_value_to_a_chain():
    x = Symbol("x")
    with pytest.raises(TypeError, match="0 < x < 1"):
        if 1 > x > 0:
            pytest.fail("entered branch for an undecidable symbolic chain")
    with pytest.raises(TypeError, match="0 < x < 1"):
        if condition := (0 < x < 1):
            pytest.fail(f"entered branch for {condition}")
    with pytest.raises(TypeError, match="0 < x < 1"):
        _ = not (0 < x < 1)
    with pytest.raises(TypeError) as error:
        if 0 < x:
            pytest.fail("entered branch for an undecidable relation")
    assert any("ask(0 < x, x < 1)" in note for note in error.value.__notes__)
    with pytest.raises(TypeError):
        _ = (0 < x) and (x < 1)  # noqa: PLR1716 - not a chain


def test_mixed_directions_refuse_and_equality_is_still_structural():
    x, y = symbols("x y")
    with pytest.raises(TypeError, match="use the < form"):
        0 < x > 1  # noqa: B015 - construction itself must raise
    with pytest.raises(TypeError, match="use the < form"):
        upper, lower = 1, 0
        _ = upper > lower < x
    with pytest.raises(TypeError, match="Structural equality"):
        0 < x == y  # noqa: B015 - construction itself must raise
    same = Symbol("x")
    assert (x == same == x) is True
    assert (x == y) is False


def test_lost_continuation_does_not_return_a_python_truth_value():
    x = Symbol("x")
    with pytest.raises(TypeError, match="next symbolic comparison"):
        middle, upper = 1, 2
        _ = x < middle < upper
    inside = 0 < x < 1
    assert inside == And(0 < x, x < 1)


def test_order_chain_under_a_debugger_trace():
    x = Symbol("x")
    expected = And(0 < x, x < 1)

    def chain():
        return 0 < x < 1

    def trace(frame, event, arg):
        return trace

    previous = sys.gettrace()
    sys.settrace(trace)
    try:
        if not hasattr(sys, "monitoring"):
            with pytest.raises(TypeError, match="traced frame"):
                chain()
        else:
            assert chain() == expected
        assert sys.gettrace() is trace
    finally:
        sys.settrace(previous)


@pytest.mark.skipif(not hasattr(sys, "monitoring"), reason="requires sys.monitoring")
def test_order_chain_with_a_coverage_tool():
    monitoring = sys.monitoring
    tool = monitoring.COVERAGE_ID
    event = monitoring.events.INSTRUCTION
    x = Symbol("x")
    upper = 2
    expected = And(0 < x, x < 1)

    def chain():
        return 0 < x < 1

    def native_tail():
        return x < 1 < upper

    observed = set()

    def record(code, offset):
        observed.add(code)

    monitoring.use_tool_id(tool, "coverage test")
    try:
        monitoring.register_callback(tool, event, record)
        for fn in (chain, native_tail):
            monitoring.set_local_events(tool, fn.__code__, event)
        assert chain() == expected
        with pytest.raises(TypeError, match="next symbolic comparison"):
            native_tail()
        assert chain() == expected
        assert observed == {chain.__code__, native_tail.__code__}
    finally:
        for fn in (chain, native_tail):
            monitoring.set_local_events(tool, fn.__code__, 0)
        monitoring.register_callback(tool, event, None)
        monitoring.free_tool_id(tool)


@pytest.mark.skipif(not hasattr(sys, "monitoring"), reason="requires sys.monitoring")
def test_debugger_expression_fails_closed_if_monitoring_is_suppressed():
    x = Symbol("x")
    upper = 2
    failures = []

    def chain():
        return x < 1 < upper

    def debugged():
        pass

    def trace(frame, event, arg):
        if event == "call" and frame.f_code is debugged.__code__:
            try:
                chain()
            except TypeError as error:
                failures.append(str(error))
        return trace

    previous = sys.gettrace()
    sys.settrace(trace)
    try:
        debugged()
    finally:
        sys.settrace(previous)
    assert len(failures) == 1 and "symbolic comparison chain" in failures[0]


def test_exception_and_mismatched_continuations_do_not_leak():
    x = Symbol("x")

    def stopped():
        raise LookupError("could not read the bound")

    initial_trace = sys.gettrace()
    with pytest.raises(LookupError, match="the bound"):
        0 < x < stopped()  # noqa: B015 - raises evaluating its right operand
    inside = 0 < x < 2
    assert inside == And(0 < x, x < 2)
    assert sys.gettrace() is initial_trace


def test_threads_can_interleave_the_same_chain_site():
    rendezvous = Barrier(2, timeout=3)
    outputs = [None, None]

    def upper(bound):
        rendezvous.wait()
        return bound

    def compute(index):
        x = Symbol(f"x{index}")
        outputs[index] = index < x < upper(index + 2)

    threads = [Thread(target=compute, args=(i,)) for i in range(2)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join(timeout=5)
    for i, result in enumerate(outputs):
        x = Symbol(f"x{i}")
        assert result == And(i < x, x < i + 2)


def test_async_tasks_do_not_share_a_chain():
    async def compute(i):
        x = Symbol(f"x{i}")
        await asyncio.sleep(0)
        condition = i < x < i + 2
        await asyncio.sleep(0)
        assert condition == And(i < x, x < i + 2)

    async def unsafe_handoff():
        x = Symbol("x")
        with pytest.raises(TypeError, match="next symbolic comparison"):
            _ = 0 < x < await asyncio.sleep(0, result=1)

    async def main():
        await asyncio.gather(compute(0), unsafe_handoff(), compute(1))

    asyncio.run(main())
