# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0", "sympy_bela"]
# ///
"""Replay isolated, deadline-bounded producers and independent checkers."""

import argparse
import importlib.util
import json
import os
import queue
import subprocess
import sys
import threading
from dataclasses import asdict
from time import monotonic

import sympy as S
from cases import Case, controls, generate
from facts import fact_check, refine_check
from region import Unsupported, check
from wire import region, scalar, source


def installed():
    if path := os.getenv("BELA_HUNT_EXTENSION"):
        name = "sympy_bela._sympy_bela"
        spec = importlib.util.spec_from_file_location(name, path)
        mod = importlib.util.module_from_spec(spec)
        sys.modules[name] = mod
        spec.loader.exec_module(mod)
    import sympy_bela.sympy as sympy_bela

    return sympy_bela


def replay(c, m, swap=None):
    if swap:
        swap(False)
    try:
        m.core.cache.clear_cache()
        if c.tag == "coth-cut":
            # The historical short numeric probe is cache/query-order sensitive.
            _, e = c.inputs(m)
            for target in (e.args[0], e):
                for f in (
                    "algebraic",
                    "antihermitian",
                    "complex",
                    "composite",
                    "even",
                    "extended_negative",
                    "extended_nonnegative",
                    "extended_nonpositive",
                    "extended_nonzero",
                    "extended_positive",
                    "extended_real",
                    "finite",
                    "hermitian",
                    "imaginary",
                    "infinite",
                    "integer",
                    "irrational",
                    "negative",
                    "noninteger",
                    "nonnegative",
                    "nonpositive",
                    "nonzero",
                    "odd",
                    "polar",
                    "positive",
                    "prime",
                    "rational",
                    "real",
                    "zero",
                ):
                    getattr(target, "is_" + f)
        got = c.produce(m)
        value = repr(got)
        # Capture structural output too, not just the rendered string.
        if hasattr(got, "args"):
            value = m.srepr(got)
    except Exception as e:  # noqa: BLE001 - producer exceptions are observations
        return {"status": "exception", "detail": f"{type(e).__name__}: {e}"}
    finally:
        if swap:
            swap(True)
    x, _ = c.inputs(m)
    _, e = c.inputs(S, oracle=True)
    try:
        if c.op in ("is", "ask"):
            status, detail = fact_check(e, c.fact, c.domain, got)
        elif c.op == "refine":
            status, detail = refine_check(e, scalar(m, got, x), c.domain)
        else:
            status, detail = check(source(c), region(m, got, x))
    except (
        Unsupported,
        ValueError,
        AttributeError,
        TypeError,
        S.PolynomialError,
        NotImplementedError,
    ) as exc:
        status, detail = "unresolved", f"{type(exc).__name__}: {exc}"
    return {"status": status, "detail": detail, "value": value}


class Worker:
    def __init__(self, engine):
        self.out = queue.Queue()
        env = os.environ.copy()
        env.pop("BELA_BUILD_PRIORITY", None)
        self.p = subprocess.Popen(
            [sys.executable, __file__, "--worker", engine],
            env=env,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
        )
        threading.Thread(target=self.read, daemon=True).start()
        if self.out.get(timeout=30) != "ready":
            self.close()
            raise RuntimeError("worker startup failed")

    def read(self):
        for line in self.p.stdout:
            self.out.put(line.strip())
        self.out.put(None)

    def close(self):
        if self.p.poll() is None:
            self.p.kill()
        self.p.wait()
        self.p.stdin.close()
        self.p.stdout.close()

    def run(self, c, deadline):
        self.p.stdin.write(json.dumps(asdict(c)) + "\n")
        self.p.stdin.flush()
        answer = self.out.get(timeout=deadline)
        if answer is None:
            raise EOFError("worker exited")
        return json.loads(answer)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--worker", choices=("sympy_bela", "sympy", "dialect"))
    p.add_argument(
        "--engines",
        nargs="+",
        choices=("sympy_bela", "sympy", "dialect"),
        default=["sympy_bela", "sympy", "dialect"],
    )
    p.add_argument("--controls", action="store_true")
    p.add_argument("--hard", action="store_true")
    p.add_argument("--size", type=int, default=1200)
    p.add_argument("--seed", type=int, default=8431)
    p.add_argument("--budget", type=float, default=2400)
    p.add_argument("--deadline", type=float, default=2)
    args = p.parse_args()
    if S.__version__ != "1.14.0":
        raise RuntimeError("wrong pinned SymPy")
    if args.worker:
        m = S if args.worker == "sympy" else installed()
        swap = None
        if args.worker == "dialect":
            upstream, alias = {}, {}

            def switch(reference):
                save, load = (alias, upstream) if reference else (upstream, alias)
                save.clear()
                for name in tuple(sys.modules):
                    if name == "sympy" or name.startswith("sympy."):
                        save[name] = sys.modules.pop(name)
                sys.modules.update(load)

            switch(False)
            from sympy_bela import install_as_sympy

            install_as_sympy()
            import sympy as m

            switch(True)
            swap = switch
        print("ready", flush=True)
        for line in sys.stdin:
            print(json.dumps(replay(Case(**json.loads(line)), m, swap)), flush=True)
        return
    workers = {}
    start = monotonic()
    try:
        for c in (
            controls() if args.controls else generate(args.seed, args.size, args.hard)
        ):
            if monotonic() - start >= args.budget:
                raise TimeoutError("campaign budget")
            row = {"case": asdict(c)}
            for name in args.engines:
                if name not in workers:
                    workers[name] = Worker(name)
                try:
                    row[name] = workers[name].run(c, args.deadline)
                except (EOFError, queue.Empty, BrokenPipeError) as exc:
                    workers.pop(name).close()
                    row[name] = {
                        "status": "deadline"
                        if isinstance(exc, queue.Empty)
                        else "crash",
                        "detail": type(exc).__name__,
                    }
            print(json.dumps(row), flush=True)
    finally:
        for w in workers.values():
            w.close()
    print(json.dumps({"wall_s": monotonic() - start}), file=sys.stderr)


if __name__ == "__main__":
    main()
