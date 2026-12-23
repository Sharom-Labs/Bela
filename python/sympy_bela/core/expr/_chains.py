"""Recognize CPython's short-circuit protocol for symbolic comparisons.

Only a comparison instruction's own operand may bypass its intermediate
truth test. A short-lived instruction watch makes the handoff fail closed: the
next comparison might be entirely in Python (``x < 1 < 2``), raise while
loading its operand, or use another type's comparison protocol. Never let
an unfinished symbolic chain fall through to a native Python truth value.
"""

import dis
import sys

_COMPARE = dis.opmap.get("COMPARE_OP")
_ORDER = {"<": ">", "<=": ">=", ">": "<", ">=": "<="}
_HINT = "Use ask(0 < x, x < 1) to query whether inequalities hold."
_VERSION = sys.version_info[:2]
_SUPPORTED = sys.implementation.name == "cpython" and (3, 11) <= _VERSION <= (3, 15)


def _op(instruction):
    return instruction.argrepr.removeprefix("bool(").removesuffix(")")


def _skip_not_taken(instructions, index):
    if instructions[index].opname == "NOT_TAKEN":
        return index + 1
    return index


def _continuation(code, index):
    """The offset checked for truth, and the short-circuit cleanup target."""
    swap, copy = code[index - 2 : index]
    if (swap.opname, swap.arg, copy.opname, copy.arg) != ("SWAP", 2, "COPY", 2):
        return None
    compare = code[index]
    following = code[index + 1]
    if _VERSION == (3, 11):
        if following.opname == "JUMP_IF_FALSE_OR_POP":
            return following.offset, following.argval, True
        if following.opname == "POP_JUMP_FORWARD_IF_FALSE":
            return following.offset, following.argval, False
    else:
        if following.opname == "POP_JUMP_IF_FALSE" and (
            _VERSION == (3, 12) or compare.argrepr.startswith("bool(")
        ):
            return (
                following.offset if _VERSION == (3, 12) else compare.offset,
                following.argval,
                False,
            )
        if (following.opname, following.arg) == ("COPY", 1):
            check = code[index + 2]
            if _VERSION == (3, 12):
                jump_index = index + 2
            elif check.opname == "TO_BOOL":
                jump_index = index + 3
            else:
                return None
            jump = code[jump_index]
            after = _skip_not_taken(code, jump_index + 1)
            if jump.opname == "POP_JUMP_IF_FALSE" and code[after].opname == "POP_TOP":
                return check.offset, jump.argval, True
    return None


def _truth_use(code, index, offsets):
    if code[index].argrepr.startswith("bool("):
        return True
    index = _skip_not_taken(code, index + 1)
    if code[index].opname == "JUMP_FORWARD":
        index = offsets[code[index].argval]
    # A named expression saves a copy and tests the original. On 3.12,
    # `and`/`or` can also copy the value before testing it.
    if (code[index].opname, code[index].arg) == ("COPY", 1):
        index += 1
        if code[index].opname in {
            "STORE_FAST",
            "STORE_NAME",
            "STORE_GLOBAL",
            "STORE_DEREF",
        }:
            index += 1
    op = code[index].opname
    return (
        "JUMP" in op
        and ("IF_TRUE" in op or "IF_FALSE" in op)
        or op
        in {
            "TO_BOOL",
            "UNARY_NOT",
        }
    )


def _steps(code_object):
    # Source spans distinguish the comparisons of one chain from comparisons
    # in its operands. They are not sufficient: verify the stack and jump
    # pattern, including the common false-branch stack cleanup, as well.
    if dis.opmap["SWAP"] not in code_object.co_code[::2]:
        return {}
    code = tuple(dis.get_instructions(code_object))
    offsets = {op.offset: i for i, op in enumerate(code)}
    groups = {}
    for i, instruction in enumerate(code):
        if instruction.opname in {"COMPARE_OP", "IS_OP", "CONTAINS_OP"} and (
            instruction.positions.col_offset is not None
        ):
            groups.setdefault(instruction.positions, []).append(i)
    result = {}
    for links in groups.values():
        if len(links) < 2 or links[0] < 2:
            continue
        continuations = [_continuation(code, i) for i in links[:-1]]
        if any(part is None for part in continuations):
            continue
        _, target, keeps_value = continuations[0]
        if target <= code[links[-1]].offset or any(
            part[1:] != (target, keeps_value) for part in continuations
        ):
            continue
        cleanup = offsets[target]
        if keeps_value:
            if (code[cleanup].opname, code[cleanup].arg) != ("SWAP", 2):
                continue
            cleanup += 1
        if code[cleanup].opname != "POP_TOP":
            continue
        ops = [_op(code[i]) for i in links]
        if any(
            code[i].opname != "COMPARE_OP" or op not in _ORDER
            for i, op in zip(links, ops, strict=True)
        ):
            problem = (
                "Structural equality, identity and membership cannot be linked to a symbolic inequality. "
                + _HINT
            )
        elif len({op[0] for op in ops}) != 1:
            problem = "Symbolic comparison chains must point in one direction; use the < form, for example 0 < x < 1."
        else:
            problem = None
        for i, index in enumerate(links):
            last = i == len(links) - 1
            next_offset = None if last else code[links[i + 1]].offset
            bool_offset = None if last else continuations[i][0]
            truth_use = last and _truth_use(code, index, offsets)
            result[code[index].offset] = (
                ops[i],
                bool_offset,
                next_offset,
                truth_use,
                problem,
            )
    return result


# The steps of the last code objects compared in, by identity: hashing a code
# object hashes all of its bytecode, on every comparison. Each entry keeps its
# code object alive, so its id isn't reused while the entry is there.
_STEPS = {}


def _steps_of(code):
    entry = _STEPS.get(id(code))
    if entry is None or entry[0] is not code:
        if len(_STEPS) >= 256:
            _STEPS.clear()
        entry = _STEPS[id(code)] = (code, _steps(code))
    return entry[1]


def _inactive_trace(frame, event, arg):
    return None  # trace only the frame explicitly armed below


class _Handoff:
    interrupted_message = "Symbolic comparison chain was interrupted. " + _HINT
    missing_message = (
        "Symbolic comparison chain did not reach its next symbolic comparison. " + _HINT
    )

    def __init__(self, frame, middle, terms, edges, result, check, next_offset):
        self.middle = middle
        self.terms = terms
        self.edges = edges
        self.result = result
        self.check = check
        self.next_offset = next_offset
        self.passed = check is None  # an already-true comparison needs no override
        self.start = frame.f_lasti
        self.interrupted = False


class _TraceHandoff(_Handoff):
    def arm(self, frame):
        self.old_flags = frame.f_trace_lines, frame.f_trace_opcodes
        frame.f_trace = self
        frame.f_trace_lines = False
        frame.f_trace_opcodes = True
        try:
            sys.settrace(_inactive_trace)
        except BaseException:
            self.clear(frame)
            raise

    def clear(self, frame):
        frame.f_trace = None
        frame.f_trace_lines, frame.f_trace_opcodes = self.old_flags
        if sys.gettrace() is _inactive_trace:
            sys.settrace(None)

    def __call__(self, frame, event, arg):
        if event == "exception":
            # An exception can be handled by the interpreter itself (e.g.
            # iterator exhaustion). Do not disarm and let execution continue
            # inside the handoff window with the prefix silently lost.
            self.interrupted = True
            return self
        if self.interrupted:
            self.clear(frame)
            if event == "return" or not self.start <= frame.f_lasti <= self.next_offset:
                return None  # propagate the original operand exception
            raise TypeError(self.interrupted_message)
        if event == "return" or (
            event == "opcode"
            and (
                not self.start <= frame.f_lasti <= self.next_offset
                or frame.f_code.co_code[frame.f_lasti] == dis.opmap["YIELD_VALUE"]
            )
        ):
            self.clear(frame)
            raise TypeError(self.missing_message)
        return self


def _pending(frame):
    if _VERSION >= (3, 12):
        from . import _chain_monitor

        return _chain_monitor.get(frame)
    trace = frame.f_trace
    return trace if type(trace) is _TraceHandoff else None


def _clear(frame, handoff):
    if _VERSION >= (3, 12):
        from . import _chain_monitor

        _chain_monitor.clear(frame)
    else:
        handoff.clear(frame)


def allow_intermediate_truth(relation, frame):
    handoff = _pending(frame) if _SUPPORTED and frame is not None else None
    if (
        handoff is not None
        and not handoff.passed
        and handoff.result is relation
        and frame.f_lasti == handoff.check
    ):
        handoff.passed = True
        return True
    return False


def _describe(edges):
    if edges[0][1].startswith(">"):
        edges = [(right, _ORDER[op], left) for left, op, right in reversed(edges)]
    return " ".join([str(edges[0][0]), *(f"{op} {right}" for _, op, right in edges)])


def comparison(result, lhs, op, rhs, frame):
    if not _SUPPORTED or result is NotImplemented or frame.f_lasti < 0:
        return result
    code = frame.f_code
    if code.co_code[frame.f_lasti] != _COMPARE:
        return result
    step = _steps_of(code).get(frame.f_lasti)
    if step is None:
        return result
    lexical_op, check, next_offset, truth_use, problem = step
    if problem is not None:
        raise TypeError(problem)
    if op != lexical_op:
        if _ORDER[op] != lexical_op:
            return result
        lhs, rhs = rhs, lhs  # Python used the reflected comparison method.

    from sympy_bela.core._boolalg import And
    from sympy_bela.core._registry import false, true
    from sympy_bela.core.relational import Relational

    handoff = _pending(frame)
    if handoff is not None and frame.f_lasti == handoff.next_offset:
        _clear(frame, handoff)
        if not handoff.passed or lhs is not handoff.middle:
            raise TypeError(
                "Symbolic comparison chain lost its shared operand. " + _HINT
            )
        terms, edges = handoff.terms, handoff.edges
    else:
        handoff = None
        terms, edges = [], []
    if isinstance(result, Relational):
        terms.append(result)
    elif handoff is None:
        return result
    elif result is False or result is false:
        return false
    elif result is not True and result is not true:
        raise TypeError(
            "Symbolic comparison chain received a nonrelational result. " + _HINT
        )
    edges.append((lhs, lexical_op, rhs))
    if next_offset is None:
        if truth_use and (handoff is not None or isinstance(result, Relational)):
            raise TypeError(
                f"Cannot determine truth value of symbolic chain: {_describe(edges)}. {_HINT}"
            )
        return And(*terms) if handoff is not None else result
    if not isinstance(result, Relational):
        check = None
    args = (frame, rhs, terms, edges, result, check, next_offset)
    if _VERSION >= (3, 12):
        from . import _chain_monitor

        if not _chain_monitor.arm(frame, _Handoff(*args)):
            raise TypeError("Cannot monitor this symbolic comparison chain. " + _HINT)
    else:
        if sys.gettrace() is not None or frame.f_trace is not None:
            raise TypeError(
                "Cannot start a symbolic comparison chain in a traced frame. " + _HINT
            )
        _TraceHandoff(*args).arm(frame)
    return result
