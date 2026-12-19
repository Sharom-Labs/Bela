"""Per-item harness: runs inside the sandbox, before any untrusted cell.

    python -B -s -P _child.py ENGINE program.json LIMITS_JSON --events-fd N

ENGINE is "sympy" (real SymPy) or "sympy_bela" (`sympy_bela.install_as_sympy()` first).
Cells run in order in one `__main__` namespace, like a notebook's "run all"
that continues past errors. Each top-level expression statement's value is
recorded as its repr (Jupyter displays only a cell's last one; recording all
gives more comparison points). Events go to a private pipe, one JSON line each:
startup, one per cell, and done. Counters follow
just/benchmarks/speed_counters.py (copied into the box: the repository itself
is unreadable from the sandbox).
"""

import ast
import builtins
import hashlib
import io
import json
import os
import resource
import symtable
import sys
import traceback
import warnings

REPR_CAP = 20_000
STREAM_CAP = 64_000


class Capped(io.TextIOBase):
    def __init__(self, cap):
        self.parts, self.size, self.cap, self.truncated = [], 0, cap, False

    def writable(self):
        return True

    def write(self, text):
        text = str(text)
        if self.size < self.cap:
            self.parts.append(text[: self.cap - self.size])
        self.size += len(text)
        self.truncated = self.size > self.cap
        return len(text)

    def value(self):
        return "".join(self.parts)


def shown(value, format_value=repr):
    try:
        text = format_value(value)
    except BaseException as exc:  # noqa: BLE001 - a failing repr is an outcome
        return {"repr_error": f"{type(exc).__name__}: {str(exc)[:500]}"}
    out = {"repr": text[:REPR_CAP], "type": type(value).__name__}
    if len(text) > REPR_CAP:
        out["repr_len"] = len(text)
        out["repr_sha256"] = hashlib.sha256(text.encode("utf-8", errors="surrogatepass")).hexdigest()
    return out


def assigned_names(source, filename):
    """Module-scope stores (including conditional stores and destructuring).

    An import alone is not an observed answer, even if it binds a Basic
    instance such as pi. A store in a nested scope is not top-level either.
    """
    try:
        table = symtable.symtable(source, filename, "exec")
    except (SyntaxError, ValueError, RecursionError, MemoryError):
        return ()
    return sorted(symbol.get_name() for symbol in table.get_symbols() if symbol.is_assigned())


def unconditional_names(tree):
    """Direct stores can rebind to the same object (e.g. cached Integers)."""
    def names(target):
        if isinstance(target, ast.Name):
            yield target.id
        elif isinstance(target, (ast.Tuple, ast.List)):
            for entry in target.elts:
                yield from names(entry)
        elif isinstance(target, ast.Starred):
            yield from names(target.value)

    out = {}
    for node in tree.body:
        if isinstance(node, ast.Assign):
            targets = node.targets
        elif isinstance(node, (ast.AnnAssign, ast.AugAssign)) and node.value is not None:
            targets = [node.target]
        else:
            continue
        out[node.lineno, node.col_offset] = {name for target in targets for name in names(target)}
    return out


def contains_cas(value, cas_types, seen):
    if isinstance(value, cas_types):
        return True
    kind = type(value)
    if kind not in (tuple, list, dict, set, frozenset) or id(value) in seen:
        return False
    seen.add(id(value))
    if kind is dict:
        return any(contains_cas(obj, cas_types, seen) for pair in value.items() for obj in pair)
    return any(contains_cas(obj, cas_types, seen) for obj in value)


def observation_fits(value, basic, matrix):
    """Avoid printing an enormous DAG as a tree after the measured cell."""
    stack = [iter((value,))]
    left = 4096
    end = object()
    while stack and left:
        item = next(stack[-1], end)
        if item is end:
            stack.pop()
            continue
        left -= 1
        kind = type(item)
        if kind in (tuple, list, set, frozenset):
            stack.append(iter(item))
        elif kind is dict:
            stack.append(iter(item.items()))
        elif isinstance(item, matrix):
            if item.rows * item.cols > left:
                return False
            stack.append(iter(item))
        elif isinstance(item, basic):
            stack.append(iter(item.args))
    return not stack


def bound_values(namespace, before, rebound, cas_types, srepr):
    result = {}
    for name, old in before.items():
        if name not in namespace:
            continue
        value = namespace[name]
        if name not in rebound and old == id(value):
            continue
        try:
            if not observation_fits(value, *cas_types):
                result[name] = {"repr_error": "binding too large to observe"}
            elif contains_cas(value, cas_types, set()):
                result[name] = shown(value, repr if type(value) in (tuple, list, dict, set, frozenset) else srepr)
        except Exception:  # noqa: BLE001 - observation must not interrupt the notebook
            result[name] = {"repr_error": "could not observe binding"}
    return result


def error_record(exc, filename):
    line = None
    for frame in traceback.extract_tb(exc.__traceback__):
        if frame.filename == filename:
            line = frame.lineno
    record = {"type": type(exc).__name__, "message": str(exc)[:2000], "line": line}
    if isinstance(exc, ModuleNotFoundError):
        record["module"] = exc.name
    if isinstance(exc, SyntaxError):
        record["line"] = exc.lineno
    return record


class IPythonStub:
    """`get_ipython()` for notebooks: magics and shell calls do nothing."""

    def __getattr__(self, name):
        return lambda *a, **k: None


def limits(spec):
    # Hard limits, set before untrusted code and never raisable again.
    for name, value in spec.items():
        which = getattr(resource, name, None)
        if which is None:
            continue
        try:
            resource.setrlimit(which, (value, value))
        except (ValueError, OSError):
            pass


def main():
    argv = sys.argv[1:]
    fd = int(argv[argv.index("--events-fd") + 1])
    engine, program_path, limit_spec = argv[0], argv[1], json.loads(argv[2])
    box = os.getcwd()
    limits(limit_spec)
    sink = os.fdopen(fd, "w", encoding="utf-8", buffering=1)
    os.set_inheritable(fd, False)

    def send(**event):
        sink.write(json.dumps(event) + "\n")
        sink.flush()

    import importlib.util

    spec = importlib.util.spec_from_file_location(
        "speed_counters", os.path.join(box, "speed_counters.py")
    )
    counters = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(counters)
    read = counters.reader()
    begin = counters.stamp(read)
    program = json.load(open(program_path, encoding="utf-8"))

    if engine == "sympy_bela":
        import sympy_bela

        sympy_bela.install_as_sympy()
    import sympy

    capture = program.get("observe_bindings", True)
    cas_types = (sympy.Basic, sympy.MatrixBase)
    srepr = sympy.srepr
    meta = {"version": getattr(sympy, "__version__", None)}
    try:
        from sympy.external.gmpy import GROUND_TYPES

        meta["ground_types"] = GROUND_TYPES
    except Exception:  # noqa: BLE001 - optional metadata
        meta["ground_types"] = None
    if engine == "sympy_bela":
        meta["bela_version"] = getattr(sympy_bela, "__version__", None)
    import random

    random.seed(0)
    if program.get("numpy"):
        try:
            import numpy

            numpy.random.seed(0)
        except Exception:  # noqa: BLE001 - numpy may be missing
            pass
    send(event="startup", engine=engine, **meta, **counters.delta(begin, read))

    namespace = {"__name__": "__main__", "__builtins__": builtins}
    builtins.get_ipython = IPythonStub
    sys.path.insert(0, box)  # like Jupyter: the working directory imports
    real_out, real_err = sys.stdout, sys.stderr
    # Parse once, before either timing variant. Alias discovery sees imports
    # used by a function defined in one cell and called in a later cell.
    trees, assigned, unconditional = [], [], []
    for index, source in enumerate(program["cells"]):
        filename = f"<cell {index}>"
        try:
            tree = ast.parse(source, filename)
        except (SyntaxError, ValueError) as exc:
            tree = exc
        trees.append(tree)
        assigned.append(assigned_names(source, filename) if capture and isinstance(tree, ast.Module) else ())
        unconditional.append(unconditional_names(tree) if capture and isinstance(tree, ast.Module) else {})
    attribution = None
    if program.get("cas_attribution", True):
        spec = importlib.util.spec_from_file_location("_cas", os.path.join(box, "_cas.py"))
        cas = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cas)
        attribution = cas.Attribution(read)
        namespace[cas.EXTERNAL] = attribution.external
        namespace[cas.IMPORT] = attribution.import_statement
        calls = cas.LibraryCalls(tree for tree in trees if isinstance(tree, ast.Module))
        for tree in trees:
            if isinstance(tree, ast.Module):
                ast.fix_missing_locations(calls.visit(tree))
        attribution.__enter__()
    probe = None
    if program.get("probe"):
        # just/result_cache: the result-cache hit-rate probe, installed after
        # the engine import and before any untrusted cell.
        spec = importlib.util.spec_from_file_location("_probe", os.path.join(box, "_probe.py"))
        probe_module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(probe_module)
        from time import perf_counter_ns

        probe = probe_module.Probe(
            lambda: read()[0], perf_counter_ns,
            excluded=(lambda: attribution.excluded[1]) if attribution else None,
        )
        probe.install([namespace])
        probe.take()
    program_start = counters.stamp(read)
    passes = [(p, i, t) for p in range(program.get("passes", 1)) for i, t in enumerate(trees)]
    for pass_index, index, tree in passes:
        filename = f"<cell {index}>"
        if probe:
            probe.patch_modules([namespace])
            probe.cell, probe.pass_index, probe.overhead = index, pass_index, 0
        out, err = Capped(STREAM_CAP), Capped(STREAM_CAP)
        values, displays, error = [], [], None
        # IDs avoid keeping a possibly large value alive across its rebind.
        before = {name: id(namespace[name]) if name in namespace else None for name in assigned[index]}
        rebound = set()

        def display(*objects, **_):
            displays.extend(shown(o) for o in objects)

        builtins.display = attribution.boundary(display) if attribution else display
        send(event="cell-start", index=index)  # names the cell a kill interrupts
        if attribution:
            attribution.start_cell()
        cell_start = counters.stamp(read, reset_peak=True)
        sys.stdout, sys.stderr = out, err
        try:
            with warnings.catch_warnings():
                warnings.simplefilter("default")
                if isinstance(tree, Exception):
                    raise tree
                for node in tree.body:
                    if isinstance(node, ast.Expr):
                        code = compile(ast.Expression(node.value), filename, "eval")
                        value = eval(code, namespace)  # noqa: S307 - sandboxed
                        if value is not None:
                            values.append({"line": node.lineno, **shown(value)})
                            namespace["_"] = value
                    else:
                        module = ast.Module(body=[node], type_ignores=[])
                        if attribution and isinstance(node, (ast.Import, ast.ImportFrom)):
                            with attribution.import_statement():
                                exec(compile(module, filename, "exec"), namespace)  # noqa: S102
                        else:
                            exec(compile(module, filename, "exec"), namespace)  # noqa: S102
                        if capture:
                            rebound.update(unconditional[index].get((node.lineno, node.col_offset), ()))
        except BaseException as exc:  # noqa: BLE001 - every failure is an outcome
            error = error_record(exc, filename)
        finally:
            sys.stdout, sys.stderr = real_out, real_err
        cost = counters.delta(cell_start, read)
        cas_cost = attribution.finish_cell(cost) if attribution else None
        bound = bound_values(namespace, before, rebound, cas_types, srepr) if capture else None
        send(
            event="cell",
            index=index,
            stdout=out.value(),
            stdout_truncated=out.truncated,
            stderr=err.value()[-4000:],
            values=values,
            displays=displays,
            error=error,
            **({"bound": bound} if capture else {}),
            cas=cas_cost,
            **({"pass": pass_index, "probe": probe.take()} if probe else {}),
            **cost,
        )
        if probe and index == len(trees) - 1:
            send(event="retention", **{"pass": pass_index}, **probe.retention([namespace]))
    cost = counters.delta(program_start, read)
    if attribution:
        attribution.__exit__()
    send(event="done", cas=attribution.total if attribution else None, **cost)
    sink.close()
    os._exit(0)  # skip atexit handlers registered by untrusted code


if __name__ == "__main__":
    main()
