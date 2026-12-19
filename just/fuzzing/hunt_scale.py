# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0", "sympy_bela"]
# ///
"""Run audited replays in a disposable serial subprocess with hard deadlines."""

import argparse
import importlib.util
import json
import os
import queue
import random
import subprocess
import sys
import threading
from dataclasses import asdict
from pathlib import Path
from time import monotonic


def load(family):
    extension = os.environ.get("BELA_HUNT_EXTENSION")
    if extension:
        # Override only the native module. Python wrappers and checkers are
        # identical in the fixed and rollback experiments.
        name = "sympy_bela._sympy_bela"
        if name in sys.modules:
            if Path(sys.modules[name].__file__).resolve() != Path(extension).resolve():
                raise RuntimeError("a different native artifact is already loaded")
        else:
            spec = importlib.util.spec_from_file_location(name, extension)
            if spec is None or spec.loader is None:
                raise RuntimeError(f"cannot load native artifact {extension}")
            module = importlib.util.module_from_spec(spec)
            sys.modules[name] = module
            spec.loader.exec_module(module)
    sys.path.insert(0, str(Path(__file__).with_name(f"{family}_hunt")))
    import replay

    return replay


def cases(m, family, seed, size):
    rng = random.Random(seed)
    for i in range(size):
        a, b, c = rng.sample(range(-31, 32), 3)
        d = rng.randint(1, 19)
        k = i % 10
        key = f"{family}-{seed}-{i:04}"
        if family == "solve":
            x, y, z = (f"(x-({j}))" for j in (a, b, c))
            eq, op, real = {
                0: (f"{x}**2*{y}*{z}", "roots", False),
                1: (f"{x}*({y}**2+{d})", "roots", False),
                2: (f"{x}*({y}**2+{d})", "solveset", True),
                3: (f"{x}*({y}**2+{d})", "solveset", False),
                4: (f"{x}**2*{y}*{z}", "solve", False),
                5: (
                    f"Mul({x}*{y},Pow({x},-1,evaluate=False),evaluate=False)",
                    "solve",
                    False,
                ),
                6: ((f"x+{d}*y-({a})", f"{d}*x-y-({b})"), "linsolve", False),
                7: ((f"(y-({a}))**2-{d * d}", f"x-({b})*y-y**2"), "nonlinsolve", False),
                8: ((f"(y-({a}))**2+{d}", f"x-({b})*y"), "solve", False),
                9: ((f"x*x+y*y-{d * d}", f"(x-({a}))*(y-({b}))"), "nonlinsolve", False),
            }[k]
            kw = {"dict": True} if k == 8 else {}
            yield m.Case(
                key, op, eq, "x" if isinstance(eq, str) else "x y", real=real, kwargs=kw
            )
        else:
            side = rng.choice(("+", "-"))
            inf = rng.choice(("oo", "-oo"))
            n = rng.randint(2, 6)
            if k == 0:
                yield m.Case(key, f"{a}+{d}*sin(x-({c}))", point=str(c), side=side)
            elif k == 1:
                yield m.Case(
                    key, f"{d}/(x-({c}))**{1 + i % 3}", point=str(c), side=side
                )
            elif k == 2:
                yield m.Case(key, f"(({a})*x+({b}))/(x+({c}))", point=inf)
            elif k == 3:
                yield m.Case(key, f"(exp({d}*x)-1)/x", side=side)
            elif k == 4:
                yield m.Case(
                    key, f"(exp({d}*x)-1)/(1+({b})*x)", "series", side=side, n=n
                )
            elif k == 5:
                yield m.Case(
                    key, f"log(1+({a})*x)*cos({d}*x)", "nseries", side=side, n=n
                )
            elif k == 6:
                yield m.Case(
                    key, f"sqrt(1+({a})*x)/(1+({b})*x)", "series", side=side, n=n
                )
            elif k == 7:
                yield m.Case(key, f"exp({d}/x)/(1+({b})/x)", "aseries", "oo", n=n)
            elif k == 8:
                yield m.Case(
                    key,
                    f"exp(-{d}/(x-({a}))**2)",
                    "nseries",
                    point=str(a),
                    side=side,
                    n=n,
                    proof="flat-series",
                )
            else:
                yield m.Case(
                    key,
                    f"({a})+exp({d}*a*x)/(1+{d}*a*x)",
                    "nseries",
                    side=side,
                    n=n,
                    positive_a=True,
                )


class Worker:
    def __init__(self, family):
        self.responses = queue.Queue()
        self.proc = subprocess.Popen(
            [sys.executable, __file__, family, "--worker"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            env={k: v for k, v in os.environ.items() if k != "BELA_BUILD_PRIORITY"},
        )
        threading.Thread(target=self.read, daemon=True).start()
        try:
            if self.responses.get(timeout=30) != "ready":
                raise RuntimeError("worker startup failed")
        except BaseException:
            self.close()
            raise

    def read(self):
        for line in self.proc.stdout:
            self.responses.put(line.strip())
        self.responses.put(None)

    def close(self):
        if self.proc.poll() is None:
            self.proc.kill()
        self.proc.wait()
        self.proc.stdin.close()
        self.proc.stdout.close()

    def run(self, case, deadline):
        self.proc.stdin.write(json.dumps(asdict(case)) + "\n")
        self.proc.stdin.flush()
        line = self.responses.get(timeout=deadline)
        if line is None:
            raise EOFError("worker exited")
        return json.loads(line)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("family", choices=("solve", "limit"))
    p.add_argument("--seed", type=int, default=1843)
    p.add_argument("--size", type=int, default=5000)
    p.add_argument("--deadline", type=float, default=2)
    p.add_argument("--budget", type=float, default=5100)
    p.add_argument("--hard", action="store_true")
    p.add_argument("--worker", action="store_true", help=argparse.SUPPRESS)
    a = p.parse_args()
    start = monotonic()
    m = load(a.family)
    if m.S.__version__ != "1.14.0":
        raise RuntimeError("pinned SymPy 1.14.0 required")
    if a.worker:
        print("ready", flush=True)
        for line in sys.stdin:
            print(json.dumps(m.replay(m.Case(**json.loads(line)))), flush=True)
        return
    audit = m.audit()
    total = sum(v[0] if isinstance(v, tuple) else v for v in audit.values())
    if total < 1000:
        raise RuntimeError(f"only {total} audited mutants")
    print(
        json.dumps(
            {
                "audit": audit,
                "rejected": total,
                "seed": a.seed,
                "deadline_s": a.deadline,
            }
        ),
        file=sys.stderr,
        flush=True,
    )
    worker = None
    try:
        inputs = cases(m, a.family, a.seed, a.size)
        if a.hard:
            from hunt_hard_cases import cases as hard_cases

            inputs = hard_cases(m, a.family, a.seed, a.size, cases)
        for i, c in enumerate(inputs):
            remaining = a.budget - (monotonic() - start)
            if remaining <= 30:
                raise TimeoutError(f"campaign budget exhausted after {i} cases")
            if worker is None:
                worker = Worker(a.family)
            try:
                row = worker.run(c, min(a.deadline, remaining - 30))
            except (queue.Empty, EOFError, BrokenPipeError) as exc:
                worker.close()
                worker = None
                row = {
                    "id": c.id,
                    "case": c.id,
                    "timeout": type(exc).__name__,
                    "descriptor": asdict(c),
                }
            if a.hard:
                row["descriptor"] = asdict(c)
            print(json.dumps(row), flush=True)
    finally:
        if worker is not None:
            worker.close()
    print(json.dumps({"wall_s": monotonic() - start, "cases": a.size}), file=sys.stderr)


if __name__ == "__main__":
    main()
