# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0", "sympy_bela"]
# ///
"""Measured matrix replay with two-second kill-and-restart deadlines."""

import argparse
import importlib.util
import json
import os
import queue
import subprocess
import sys
import threading
from dataclasses import asdict, dataclass
from pathlib import Path
from random import Random
from time import monotonic

import sympy as S
from cert import Unknown, check, det

OPS = (
    "det",
    "inv",
    "rank",
    "rref",
    "nullspace",
    "columnspace",
    "eigenvals",
    "eigenvects",
    "charpoly",
    "LUdecomposition",
    "QRdecomposition",
    "cholesky",
    "solve_linear_system",
    "exp",
    "singular_values",
)


@dataclass(frozen=True)
class Case:
    op: str
    text: str
    domain: str = "real"
    tag: str = ""

    def matrix(self, m):
        x = m.Symbol("x", **({self.domain: True} if self.domain else {}))
        ns = {
            n: getattr(m, n)
            for n in ("I", "Float", "Rational", "sqrt", "exp", "Matrix")
        }
        return m.Matrix(eval(self.text, ns | {"x": x}))

    def produce(self, m, a):
        if self.op == "solve_linear_system":
            return m.solve_linear_system(a, *m.symbols(f"u0:{a.cols - 1}"))
        z = getattr(a, self.op)()
        if self.op == "charpoly":
            return z.all_coeffs()
        if self.op == "eigenvals":
            return list(z.items())
        return z


def controls():
    yield Case("QRdecomposition", "[[0,0],[1+x,2]]", "", "qr-support")
    yield Case("QRdecomposition", "[[x, 3, 2],[5,0,exp(100)]]", "", "qr-full")
    yield Case(
        "eigenvals",
        "[[1,0,2],[1,0,x],[1/Float('1e-20'),0,5]]",
        "",
        "eigen-conditioning",
    )
    yield Case(
        "eigenvals",
        "[[0,-(Float(1)-Float(2)**-50),0],[1,2,0],[x,0,7]]",
        "",
        "eigen-close",
    )
    yield Case("singular_values", "[[x**Rational(-1,2),1,3]]", "", "singular-adjoint")


def generate(seed, size, hard):
    r = Random(seed)
    for i in range(size):
        op = OPS[i % len(OPS)]
        a, b, c = (r.randint(1, 7) for _ in range(3))
        if hard and i // len(OPS) % 3 == 0:
            if op == "QRdecomposition":
                yield Case(op, f"[[0,0],[{a}+x,{b}]]", "", "qr-support")
                continue
            if op == "eigenvals":
                yield Case(
                    op,
                    f"[[{a},0,{b}],[1,0,x],[1/Float('1e-{14 + c}'),0,{c}]]",
                    "",
                    "eigen-conditioning",
                )
                continue
            if op == "singular_values":
                yield Case(op, f"[[x**Rational(-1,2),{a},{b}]]", "", "singular-adjoint")
                continue
        t = (i // len(OPS)) % 4
        x = [str(a), f"({a}+x)", f"Float({a})/4", f"I*{a}"][t]
        domain = "positive" if (i // len(OPS)) % 2 else "real"
        if op == "cholesky":
            text = f"[[{x if t != 3 else a}+{b * b},{b}],[{b},1]]"
        elif op == "solve_linear_system":
            text = r.choice(
                [f"[[{x},{b},{c}],[0,1,{a}]]", f"[[{x},0,{a}],[0,0,{c % 2}]]"]
            )
        elif op in (
            "rank",
            "rref",
            "columnspace",
            "nullspace",
            "QRdecomposition",
            "singular_values",
            "LUdecomposition",
        ):
            text = r.choice(
                [
                    f"[[{x},{b},0],[0,{c},1]]",
                    f"[[{x},{x},0],[{b},{b},0],[0,0,{c}]]",
                    f"[[0,0],[{x},{b}]]",
                ]
            )
        elif op == "exp":
            text = r.choice(
                [f"[[{x},{b}],[0,{x}]]", f"[[{x},0],[0,{b}]]", f"[[0,-{b}],[{b},0]]"]
            )
        else:
            text = r.choice(
                [
                    f"[[{x},{b}],[0,{c}]]",
                    f"[[{x},{b}],[{b},{x}]]",
                    f"[[{x},{b}],[0,{x}]]",
                    f"[[{x},0,{b}],[0,{c},1],[0,0,{x}]]",
                ]
            )
        yield Case(op, text, domain)


def stress(seed, size):
    rng = Random(seed)
    for i in range(size):
        op = OPS[i % len(OPS)]
        domain = rng.choice(["positive", "real", ""])
        if op == "QRdecomposition" and i % 3 == 0:
            k = rng.randint(2, 9)
            yield Case(
                op, f"[[x,1,x+{k}],[1,x,1+{k}*x],[0,0,0]]", domain, "dependent-third"
            )
            continue
        if op == "singular_values" and i % 3 == 0:
            yield Case(op, "[[I*x,x],[1,I],[0,0]]", domain)
            continue
        d = rng.choice((2, 3))
        m = d + 1 if op == "solve_linear_system" else d
        if op in (
            "LUdecomposition",
            "QRdecomposition",
            "rank",
            "columnspace",
            "nullspace",
            "rref",
        ):
            m = rng.choice((2, 3, 4))
        vals = [[rng.randint(-4, 4) for _ in range(m)] for _ in range(d)]
        if op == "cholesky":
            a = S.Matrix(vals)
            vals = (a * a.T + S.eye(d)).tolist()
        else:
            t = (i // len(OPS)) % 4
            pos = (rng.randrange(d), rng.randrange(m))
            if t == 1:
                vals[pos[0]][pos[1]] = "x"
            if t == 2:
                vals[pos[0]][pos[1]] = f"Float({rng.randint(-7, 7)})/8"
            if t == 3:
                vals[pos[0]][pos[1]] = "I"
        yield Case(op, str(vals).replace("'", ""), domain)


def backend(name):
    if name == "sympy":
        return S
    if path := os.getenv("BELA_HUNT_EXTENSION"):
        key = "sympy_bela._sympy_bela"
        spec = importlib.util.spec_from_file_location(key, path)
        module = importlib.util.module_from_spec(spec)
        sys.modules[key] = module
        spec.loader.exec_module(module)
    import sympy_bela.sympy as sympy_bela

    return sympy_bela


def transport(m, z):
    if isinstance(z, m.MatrixBase):
        return S.Matrix(z.rows, z.cols, [transport(m, e) for e in z])
    if isinstance(z, dict):
        return {transport(m, k): transport(m, v) for k, v in z.items()}
    if isinstance(z, (list, tuple)):
        return type(z)(transport(m, v) for v in z)
    if z is None or type(z) is int:
        return z
    return z if m is S else S.sympify(m.srepr(z))


def replay(c, m):
    a = c.matrix(S)
    approx = bool(a.atoms(S.Float))
    try:
        z = transport(m, c.produce(m, c.matrix(m)))
    except Exception as e:  # noqa: BLE001
        if (
            c.op == "inv"
            and type(e).__name__ == "NonInvertibleMatrixError"
            and det(a) == 0
        ):
            return {"status": "exact", "detail": "determinant expansion is zero"}
        return {"status": "exception", "detail": f"{type(e).__name__}: {e}"}
    try:
        status, detail = check(c.op, a, z, approx)
    except AssertionError as e:
        status, detail = "wrong", str(e)
    except (
        Unknown,
        ValueError,
        TypeError,
        AttributeError,
        NotImplementedError,
        ZeroDivisionError,
    ) as e:
        status, detail = "unresolved", f"{type(e).__name__}: {e}"
    return {"status": status, "detail": detail, "value": S.srepr(z)}


class Worker:
    def __init__(self, name):
        self.q = queue.Queue()
        self.p = subprocess.Popen(
            [sys.executable, str(Path(__file__).resolve()), "--worker", name],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
        )
        threading.Thread(target=self.read, daemon=True).start()
        if self.q.get(timeout=30) != "ready":
            self.close()
            raise RuntimeError("worker startup failed")

    def read(self):
        for line in self.p.stdout:
            self.q.put(line.strip())
        self.q.put(None)

    def close(self):
        if self.p.poll() is None:
            self.p.kill()
        self.p.wait()
        self.p.stdin.close()
        self.p.stdout.close()

    def run(self, c, deadline):
        self.p.stdin.write(json.dumps(asdict(c)) + "\n")
        self.p.stdin.flush()
        answer = self.q.get(timeout=deadline)
        if answer is None:
            raise EOFError("worker exited")
        return json.loads(answer)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--worker", choices=("sympy_bela", "sympy"))
    p.add_argument(
        "--engines", nargs="+", choices=("sympy_bela", "sympy"), default=["sympy_bela", "sympy"]
    )
    p.add_argument("--controls", action="store_true")
    p.add_argument("--hard", action="store_true")
    p.add_argument("--stress", action="store_true")
    p.add_argument("--replay", type=Path, help="JSONL case or observed rows")
    p.add_argument("--size", type=int, default=1200)
    p.add_argument("--seed", type=int, default=5341)
    p.add_argument("--budget", type=float, default=2400)
    p.add_argument("--deadline", type=float, default=2)
    a = p.parse_args()
    if S.__version__ != "1.14.0":
        raise RuntimeError("wrong pinned reference")
    if a.worker:
        m = backend(a.worker)
        print("ready", flush=True)
        for line in sys.stdin:
            print(json.dumps(replay(Case(**json.loads(line)), m)), flush=True)
        return
    start = monotonic()
    workers = {}
    try:
        for c in (
            (
                Case(**r.get("case", r))
                for r in map(json.loads, a.replay.read_text().splitlines())
            )
            if a.replay
            else controls()
            if a.controls
            else stress(a.seed, a.size)
            if a.stress
            else generate(a.seed, a.size, a.hard)
        ):
            if monotonic() - start > a.budget:
                raise TimeoutError("campaign budget")
            row = {"case": asdict(c)}
            for name in a.engines:
                if name not in workers:
                    workers[name] = Worker(name)
                try:
                    row[name] = workers[name].run(c, a.deadline)
                except (EOFError, queue.Empty, BrokenPipeError) as e:
                    workers.pop(name).close()
                    row[name] = {
                        "status": "deadline" if isinstance(e, queue.Empty) else "crash",
                        "detail": type(e).__name__,
                    }
            print(json.dumps(row), flush=True)
    finally:
        for w in workers.values():
            w.close()
    print(json.dumps({"wall_s": monotonic() - start}), file=sys.stderr)


if __name__ == "__main__":
    main()
