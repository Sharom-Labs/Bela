"""One fresh process per problem; stdout is a phase/result JSON protocol."""

import ast
import json
import operator
import os
import sys
import time

if __package__:
    from .verify import verify
else:
    from verify import verify

PREFIX = "CAS_EVENT "
# Arithmetic-only parser: never eval/exec downloaded Python or integrand text.
FUNCTIONS = set(
    """
sqrt exp log ln sin cos tan cot sec csc asin acos atan acot asec acsc atan2
sinh cosh tanh coth sech csch asinh acosh atanh acoth asech acsch Abs abs sign
floor ceiling erf erfc erfi Ei Si Ci Shi Chi li gamma loggamma lowergamma
uppergamma polygamma digamma beta zeta polylog LambertW hyper meijerg
elliptic_f elliptic_e elliptic_pi elliptic_k fresnels fresnelc besselj bessely
besseli besselk airyai airybi conjugate re im factorial rf ff
""".split()  # noqa: SIM905 -- compact, auditable function allowlist
)
CONSTANTS = {"E", "I", "pi", "oo", "EulerGamma", "Catalan"}
OPS = {
    ast.Add: operator.add,
    ast.Sub: operator.sub,
    ast.Mult: operator.mul,
    ast.Div: operator.truediv,
    ast.Pow: operator.pow,
}


def parse_expression(source, backend):
    """Preserve exact rationals and generic symbols (no positivity assumptions)."""

    def visit(node):
        if isinstance(node, ast.Constant) and type(node.value) is int:
            return backend.Integer(node.value)
        if isinstance(node, ast.Constant) and type(node.value) is float:
            return backend.Float(ast.get_source_segment(source, node))
        if isinstance(node, ast.Name):
            return (
                getattr(backend, node.id)
                if node.id in CONSTANTS
                else backend.Symbol(node.id)
            )
        if isinstance(node, ast.BinOp) and type(node.op) in OPS:
            return OPS[type(node.op)](visit(node.left), visit(node.right))
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, (ast.UAdd, ast.USub)):
            v = visit(node.operand)
            return -v if isinstance(node.op, ast.USub) else v
        if isinstance(node, (ast.Tuple, ast.List)):
            return tuple(visit(v) for v in node.elts)
        if (
            isinstance(node, ast.Call)
            and isinstance(node.func, ast.Name)
            and node.func.id in FUNCTIONS
            and not node.keywords
        ):
            name = {"ln": "log", "abs": "Abs"}.get(node.func.id, node.func.id)
            return getattr(backend, name)(*(visit(v) for v in node.args))
        raise ValueError(f"unsupported input syntax: {ast.dump(node)[:160]}")

    return visit(ast.parse(source, mode="eval").body)


def emit(**event):
    print(PREFIX + json.dumps(event), flush=True)


def phase(name, **values):
    emit(event="phase", phase=name, process_cpu_seconds=time.process_time(), **values)


def tree_size(expr):
    """Expanded expression-tree nodes; repeated DAG children are counted again."""
    nodes, leaves, stack = 0, 0, [expr]
    while stack:
        obj = stack.pop()
        args = obj if isinstance(obj, (tuple, list)) else getattr(obj, "args", ())
        nodes += 1
        if not args:
            leaves += 1
        stack.extend(args)
    return nodes, leaves


def main():
    record = {"worker_pid": os.getpid()}
    stage = "startup"
    try:
        request = json.loads(sys.stdin.readline())
        import sympy_bela as _native_root
        import sympy_bela.sympy as s

        stage = "parse"
        phase(
            stage,
            engine_version=_native_root.__version__,
            engine_file=getattr(_native_root, "__file__", None),
            extension_file=getattr(
                getattr(_native_root, "_sympy_bela", None), "__file__", None
            ),
            worker_python=sys.executable,
        )
        f = parse_expression(request["integrand"], s)
        x = s.Symbol(request["variable"])
        stage = "integrate"
        phase(stage)
        cpu, wall = time.process_time(), time.perf_counter()
        result = s.integrate(f, x)
        record.update(
            integration_cpu_seconds=time.process_time() - cpu,
            integration_wall_seconds=time.perf_counter() - wall,
        )
        stage = "analyze"
        phase(stage, **record)
        record["leaf_size"], record["atomic_leaf_count"] = tree_size(result)
        record["result"] = str(result)
        if result.has(s.Integral):
            record.update(status="unevaluated", verification="not_attempted")
        else:
            stage = "verify"
            phase(stage, **record)
            cpu, wall = time.process_time(), time.perf_counter()
            record.update(
                verify(
                    result,
                    f,
                    x,
                    s,
                    str(request.get("verification_seed", "1729")),
                    progress=lambda branches: emit(
                        event="progress", verification_branches=branches
                    ),
                )
            )
            record.update(
                verification_cpu_seconds=time.process_time() - cpu,
                verification_wall_seconds=time.perf_counter() - wall,
            )
        emit(
            event="done",
            **record,
            process_cpu_seconds=time.process_time(),
            imported_sympy=any(
                n == "sympy" or n.startswith("sympy.") for n in sys.modules
            ),
        )
    # Even SystemExit from a backend must leave a diagnostic in this child.
    except BaseException as exc:  # noqa: BLE001
        if stage in {"integrate", "verify"}:
            prefix = "integration" if stage == "integrate" else "verification"
            record[f"{prefix}_cpu_seconds"] = time.process_time() - cpu
            record[f"{prefix}_wall_seconds"] = time.perf_counter() - wall
        record.update(
            status="unverifiable" if stage == "verify" else "error",
            error=f"{type(exc).__name__}: {exc}"[:2000],
            error_phase=stage,
        )
        if stage == "verify":
            record["verification"] = "error"
        emit(event="done", **record, process_cpu_seconds=time.process_time())


if __name__ == "__main__":
    main()
