"""Classify one item from its SymPy reference and bela outputs (pure data).

Classes:
  identical      at least one value compared and every recorded output matches
  no-output      no comparable values
  equivalent     every difference is proven equal (exact or numeric check)
  different      a difference that is not proven equal (candidate wrong answer,
                 ours or SymPy's, or a printing difference)
  bela-error   bela raised, crashed, timed out or ran out of memory where
                 SymPy produced output
  sympy-error    SymPy failed where bela produced output
  unverified-error  bela raised in a cell SymPy did not complete
  corpus-error   a cell contains invalid Python or uses an undefined name
  both-fail      both failed at the first unresolved cell, with either error
  skipped        not comparable (missing dependency, needs input or a display,
                 SymPy reference unavailable)

The first divergence that is not proven equivalent decides the class (later
divergences are usually its consequences); counts of all divergent cells are
kept. Cells whose SymPy output differs between two SymPy runs are
nondeterministic and never count as differences.
"""

from __future__ import annotations

import re

CLASSES = (
    "identical",
    "equivalent",
    "no-output",
    "different",
    "bela-error",
    "sympy-error",
    "unverified-error",
    "corpus-error",
    "both-fail",
    "skipped",
)
ADDRESS = re.compile(r" at 0x[0-9a-fA-F]+")
MODULE = re.compile(r"<module '([\w.]+)' from '[^']*'>")
VERSION = re.compile(r"(\d+\.\d+(?:\.\d+)?)\+bela")
ERROR_MODULE = re.compile(
    r"(?P<prefix>\bmodule ['\"]|\bmodule named ['\"]|\bfrom ['\"])(?:sympy_bela\.sympy|sympy_bela)"
    r"(?=(?:\.[A-Za-z_]\w*)*['\"])"
)
SESSION_HEADER = re.compile(
    r"(?m)^(?:Python|IPython) console for (?:SymPy|bela) \d[\w.+-]* "
    r"\(Python [^\n()]+\) \(ground types: [^\n()]+\)\n"
)
SESSION_DETAILS = re.compile(
    r"\nThese commands were executed:\n(?:>>> [^\n]*\n|\n)*"
    r"Documentation can be found at https://docs\.sympy\.org/[^\s]+\n"
    r"\n(?:>>> (?=\n|\Z)\n?)?"
)
VERSION_LINE = re.compile(
    r"(?m)^(?:SymPy|bela) version(?:[:=][ \t]*|[ \t]+)\d+\.\d+[\w.+-]*[ \t]*(?:\n|\Z)"
)
DISPLAY = ("TclError", "no display name", "_tkinter", "cannot connect to X server")
CORPUS_ERRORS = {"NameError", "UnboundLocalError", "SyntaxError", "IndentationError", "TabError"}


def normal(text: str) -> str:
    text = ADDRESS.sub(" at 0x?", text)
    text = MODULE.sub(r"<module '\1'>", text)
    return VERSION.sub(r"\1", text)


def normal_stdout(text: str) -> str:
    # Match the known init_session header and optional transcript as a block;
    # a printed expression, or a standalone prompt/docs line, still counts.
    chunks = []
    start = 0
    for header in SESSION_HEADER.finditer(text):
        chunks.append(text[start:header.start()])
        details = SESSION_DETAILS.match(text, header.end())
        start = details.end() if details else header.end()
    chunks.append(text[start:])
    return normal(VERSION_LINE.sub("", "".join(chunks)))


def normal_error(err: dict) -> tuple[str, str]:
    return err["type"], ERROR_MODULE.sub(r"\g<prefix>sympy", normal(err["message"]))


def run_cells(run: dict | None) -> list:
    return [e for e in (run or {}).get("events", []) if e.get("event") == "cell"]


def process_failure(run: dict) -> str | None:
    """A process-level failure: timeout, memory, crash (no 'done' event)."""
    if run["status"] in ("timeout", "memory", "launch-error"):
        return run["status"]
    if not any(e.get("event") == "done" for e in run.get("events", [])):
        return f"crash (exit {run.get('returncode')})"
    return None


def observed(value: dict) -> str | None:
    if "repr" not in value or ("repr_len" in value and "repr_sha256" not in value):
        return None  # a broken repr or old, unhashed prefix is not a value
    text = normal(value["repr"])
    digest = value.get("repr_sha256")
    return f"{text} [sha256:{digest}]" if digest else text


def view(cell: dict) -> dict:
    """The compared content of one cell (stderr is excluded: warnings and
    tracebacks carry engine-specific paths)."""
    err = cell.get("error")
    return {
        "stdout": normal_stdout(cell.get("stdout", "")),
        "stdout_truncated": cell.get("stdout_truncated", False),
        "values": [observed(v) for v in cell.get("values", [])],
        "displays": [observed(v) for v in cell.get("displays", [])],
        "bound": {k: observed(v) for k, v in cell["bound"].items()} if "bound" in cell else None,
        "error": None if err is None else normal_error(err),
    }


def blocker(err: dict | None) -> str | None:
    if not err:
        return None
    module = (err.get("module") or "").split(".")[0]
    if err["type"] == "ModuleNotFoundError" and module and module not in ("sympy", "sympy_bela", "mpmath"):
        return f"missing dependency: {module}"
    if err["type"] == "EOFError":
        return "needs input"
    if any(d in err["type"] + err["message"] for d in DISPLAY):
        return "needs a display"
    return None


def blockers(ref: dict) -> list:
    """Environment problems in the SymPy reference: dependencies, input, or display."""
    return list(dict.fromkeys(note for c in run_cells(ref) if (note := blocker(c.get("error")))))


def skip_reason(ref: dict) -> str | None:
    """Why an item cannot be compared at all. A blocker only skips the item
    when at least half of its cells fail in SymPy; otherwise the rest of the
    program still runs identically on both sides and is compared (the item
    carries a `partial` note)."""
    cells = run_cells(ref)
    failure = process_failure(ref)
    if failure and not cells and failure not in ("timeout", "memory"):
        # A SymPy kill in the first cell is a result (sympy-error or
        # both-fail), not a missing reference.
        return f"SymPy reference unavailable: {failure}"
    found = blockers(ref)
    errored = sum(1 for c in cells if c.get("error"))
    if found and 2 * errored >= len(cells):
        return found[0]
    return None


def paired_views(ref_cell, cand_cell):
    a, b = view(ref_cell), view(cand_cell)
    if a["bound"] is None or b["bound"] is None:
        # v2 references predate bindings. Do not compare a new observation
        # against an absent old one, or let it masquerade as agreement.
        a["bound"] = b["bound"] = None
    return a, b


def pairs_for(ref_view: dict, cand_view: dict, cell: int) -> list | None:
    """Text pairs whose equivalence would make these two cells agree, or None
    if they cannot agree (structure or error differs)."""
    if ref_view["error"] != cand_view["error"]:
        return None
    if ref_view["stdout_truncated"] or cand_view["stdout_truncated"]:
        return None
    out = []
    for kind in ("values", "displays"):
        a, b = ref_view[kind], cand_view[kind]
        if len(a) != len(b):
            return None
        if any(x != y and (x is None or y is None) for x, y in zip(a, b)):
            return None
        out += [(f"{cell}:{kind}:{i}", x, y) for i, (x, y) in enumerate(zip(a, b)) if x != y]
    a, b = ref_view["bound"] or {}, cand_view["bound"] or {}
    if a.keys() != b.keys() or any(a[k] != b[k] and (a[k] is None or b[k] is None) for k in a):
        return None
    out += [(f"{cell}:bound:{k}", a[k], b[k]) for k in sorted(a) if a[k] != b[k]]
    if ref_view["stdout"] != cand_view["stdout"]:
        a, b = ref_view["stdout"].splitlines(), cand_view["stdout"].splitlines()
        if len(a) != len(b):
            return None
        out += [(f"{cell}:stdout:{i}", x, y) for i, (x, y) in enumerate(zip(a, b)) if x != y]
    # A digest compares exact text only; a capped prefix is not parseable
    # evidence for an equivalence verdict.
    return None if any(" [sha256:" in x or " [sha256:" in y for _, x, y in out) else out


def corpus_error(cell):
    error = cell.get("error")
    return error if error and error["type"] in CORPUS_ERRORS else None


def divergences(ref: dict, cand: dict, ref2: dict | None):
    """Per-cell comparison. Yields (index, kind, detail, pairs)."""
    ref_cells, cand_cells = run_cells(ref), run_cells(cand)
    ref2_cells = run_cells(ref2) if ref2 else []
    noisy = {
        i
        for i, (a, b) in enumerate(zip(ref_cells, ref2_cells))
        if (views := paired_views(a, b))[0] != views[1]
    }
    if ref2 and len(ref2_cells) != len(ref_cells):
        noisy |= set(range(min(len(ref_cells), len(ref2_cells)), len(ref_cells)))
    cand_failure = process_failure(cand)
    ref_failure = process_failure(ref)
    for i, rc in enumerate(ref_cells):
        if i >= len(cand_cells):
            yield i, "bela-error", {"process": cand_failure or "missing cells"}, None
            return
        cc = cand_cells[i]
        a, b = paired_views(rc, cc)
        if error := corpus_error(cc) or corpus_error(rc):
            yield i, "corpus-error", {"error": error}, None
            continue
        both_raised = a["error"] is not None and b["error"] is not None
        if a == b and not a["stdout_truncated"] and (not both_raised or blocker(rc.get("error"))):
            # In a partial run, a shared environmental blocker is a note;
            # the successfully completed cells still provide evidence.
            continue
        if i in noisy:
            yield i, "nondeterministic", None, None
            continue
        if both_raised:
            same_error = a["error"] == b["error"]
            # A matching failure is not a divergence. Retain it as
            # evidence of failure without hiding a later real difference.
            kind = "shared-fail" if a == b and not a["stdout_truncated"] else "both-fail"
            yield i, kind, {"sympy": rc["error"], "sympy_bela": cc["error"], "same_error": same_error}, None
        elif b["error"]:
            yield i, "bela-error", {"error": cc["error"]}, None
        elif a["error"]:
            yield i, "sympy-error", {"error": rc["error"]}, None
        else:
            yield i, "differs", {"sympy": a, "sympy_bela": b}, pairs_for(a, b, i)
    if len(cand_cells) > len(ref_cells):
        for i in range(len(ref_cells), len(cand_cells)):
            cc = cand_cells[i]
            if error := cc.get("error"):
                kind = "corpus-error" if corpus_error(cc) else "unverified-error"
                yield i, kind, {"error": error, "sympy_process": ref_failure}, None
                return
        kind = "both-fail" if cand_failure else "sympy-error"
        yield len(ref_cells), kind, {"process": ref_failure}, None


def classify(ref: dict, cand: dict, ref2: dict | None, verdicts: dict) -> dict:
    """The item's class; `verdicts` maps pair keys to equivalence verdicts."""
    ref_cells, cand_cells = run_cells(ref), run_cells(cand)
    found = list(divergences(ref, cand, ref2))
    ignored = {index for index, kind, _, _ in found if kind == "nondeterministic"}
    compared = 0
    for i, (rc, cc) in enumerate(zip(ref_cells, cand_cells)):
        if i in ignored:
            continue
        a, b = paired_views(rc, cc)
        compared += sum(bool(x) and bool(y) for x, y in zip(a["values"], b["values"]))
        compared += sum(bool(x) and bool(y) for x, y in zip(a["displays"], b["displays"]))
        bound_a, bound_b = a["bound"] or {}, b["bound"] or {}
        compared += sum(bool(bound_a[k]) and bool(bound_b[k]) for k in bound_a.keys() & bound_b.keys())
        if not (a["stdout_truncated"] or b["stdout_truncated"]):
            compared += sum(bool(x) and bool(y) for x, y in zip(a["stdout"].splitlines(), b["stdout"].splitlines()))
    result = {
        "compared_values": compared,
        "bound_capture_both": sum("bound" in a and "bound" in b for a, b in zip(ref_cells, cand_cells)),
        "sympy_completed_cells": [c.get("index", i) for i, c in enumerate(ref_cells) if not c.get("error")],
        "bela_completed_cells": [c.get("index", i) for i, c in enumerate(cand_cells) if not c.get("error")],
        "partial": blockers(ref),
        "divergent_cells": sum(1 for d in found if d[1] not in ("nondeterministic", "shared-fail")),
        "nondeterministic_cells": sum(1 for d in found if d[1] == "nondeterministic"),
        "sympy_error_cells": sum(1 for c in run_cells(ref) if c.get("error")),
    }
    if reason := skip_reason(ref):
        return {**result, "class": "skipped", "reason": reason}
    proven = set()
    shared_failure = None
    for index, kind, detail, pairs in found:
        if kind == "nondeterministic":
            continue
        if kind == "shared-fail":
            if shared_failure is None:
                shared_failure = {"class": "both-fail", "cell": index, "detail": detail}
            continue
        if kind == "differs":
            got = [verdicts.get(key, "unknown") for key, _, _ in pairs or []]
            if pairs and all(v in ("exact", "numeric") for v in got):
                proven.update(got)
                result["equivalent_cells"] = result.get("equivalent_cells", 0) + 1
                # Equal maths, different text: a strict-dialect printing
                # deviation worth triage even though the answer is right.
                result.setdefault("first_equivalent", {"cell": index, "pair": list(pairs[0])})
                continue
            refuted = "refuted" in got
            return {
                **result,
                "class": "different",
                "cell": index,
                "refuted": refuted,
                "detail": detail,
                "verdicts": dict(zip([k for k, _, _ in pairs or []], got)),
            }
        return {**result, "class": kind, "cell": index, "detail": detail}
    # Same outputs as far as both got, but a process was killed or crashed.
    ref_failure, cand_failure = process_failure(ref), process_failure(cand)
    progress = {"sympy_cells": len(run_cells(ref)), "bela_cells": len(run_cells(cand))}
    if ref_failure and cand_failure:
        detail = {"sympy": ref_failure, "sympy_bela": cand_failure, **progress}
        return {**result, "class": "both-fail", "cell": progress["sympy_cells"], "detail": detail}
    if cand_failure:
        detail = {"process": cand_failure, **progress}
        return {**result, "class": "bela-error", "cell": progress["bela_cells"], "detail": detail}
    if ref_failure:
        detail = {"process": ref_failure, **progress}
        return {**result, "class": "sympy-error", "cell": progress["sympy_cells"], "detail": detail}
    if shared_failure:
        return {**result, **shared_failure}
    if proven:
        return {**result, "class": "equivalent", "methods": sorted(proven)}
    return {**result, "class": "identical" if compared else "no-output"}


def pending_pairs(ref: dict, cand: dict, ref2: dict | None) -> list:
    """All text pairs an equivalence check could resolve for this item."""
    out = []
    for _, kind, _, pairs in divergences(ref, cand, ref2):
        if kind == "differs" and pairs:
            out.extend(pairs)
    return out
