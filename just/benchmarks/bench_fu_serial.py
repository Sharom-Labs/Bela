# /// script
# requires-python = ">=3.12"
# ///
"""Serial Fu whole-call checks. Run through `just slots -n 1`.

Inputs and full outputs, not just hashes, are retained. Generation, cache
clearing, parsing and serialization are outside the timed simplify call.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DEFAULT = ROOT / "target" / "fu-serial"


def mechanics(s, n):
    """The same planar-chain generalized momentum as simplify-subexpr."""
    q = s.symbols(f"q0:{n}", real=True)
    u = s.symbols(f"u0:{n}", real=True)
    lengths = s.symbols(f"l0:{n}", positive=True)
    masses = s.symbols(f"m0:{n}", positive=True)
    energy = s.S.Zero
    for k in range(n):
        px = sum(lengths[j] * s.cos(sum(q[: j + 1])) for j in range(k + 1))
        py = sum(lengths[j] * s.sin(sum(q[: j + 1])) for j in range(k + 1))
        vx = sum(px.diff(q[j]) * u[j] for j in range(k + 1))
        vy = sum(py.diff(q[j]) * u[j] for j in range(k + 1))
        energy += masses[k] * (vx**2 + vy**2) / 2
    return energy.diff(u[0])


def generate(path):
    import sympy_bela.sympy as s
    from sympy_bela._engine import set_num_threads, stats

    set_num_threads(1)
    cases = [
        {
            "name": f"mechanics-{n}",
            "srepr": s.srepr(e),
            "nodes": stats(e)["tree_nodes"],
            "ops": int(s.count_ops(e)),
        }
        for n in (3, 6)
        for e in [mechanics(s, n)]
    ]
    sys.path.insert(0, str(ROOT / "bench"))
    from kerr_parallel import components

    raw = components(s)
    assert len(raw) == 96
    cases.append(
        {"name": "kerr-96", "srepr": s.srepr(s.Matrix(raw)), "components": len(raw)}
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(cases, indent=2), encoding="utf-8", newline="\n")


def child(a):
    if a.package:
        sys.path.insert(0, str(Path(a.package).resolve()))
    if a.engine == "sympy":
        import sympy as s
        from sympy.core.cache import clear_cache

        assert s.__version__ == "1.14.0", s.__version__
    else:
        import sympy_bela as _native_root
        import sympy_bela.sympy as s
        from sympy_bela._engine import get_num_threads, set_num_threads
        from sympy_bela.sympy.core.cache import clear_cache

        set_num_threads(1)
        assert get_num_threads() == 1
    c = next(
        c
        for c in json.loads(Path(a.cases).read_text(encoding="utf-8"))
        if c["name"] == a.child
    )
    e = eval(c["srepr"], vars(s))
    clear_cache()
    wall, cpu = time.perf_counter(), time.process_time()
    result = s.simplify(e)
    wall, cpu = time.perf_counter() - wall, time.process_time() - cpu
    text = s.srepr(result)
    native = sys.modules.get("sympy_bela._sympy_bela")
    print(
        json.dumps(
            {
                "case": a.child,
                "engine": a.engine,
                "version": _native_root.__version__,
                "wall": wall,
                "cpu": cpu,
                "result": text,
                "type": type(result).__name__,
                "digest": hashlib.sha256(text.encode()).hexdigest(),
                "package": _native_root.__file__,
                "native": native.__file__ if native else None,
                "slots": os.environ.get("BELA_SLOTS"),
                "nice": os.getpriority(os.PRIO_PROCESS, 0)
                if hasattr(os, "getpriority")
                else None,
            }
        )
    )


def run(a):
    assert int(os.environ.get("BELA_SLOTS", "0")) >= 1, "Use just slots"
    versions = [("after", a.package)]
    if a.baseline:
        versions.insert(0, ("before", a.baseline))
    selected = a.select.split(",")
    rows = []
    a.output.mkdir(parents=True, exist_ok=True)
    for rep in range(a.runs):
        for name in selected:
            for version, package in versions[:: 1 if rep % 2 == 0 else -1]:
                cmd = [
                    sys.executable,
                    __file__,
                    "--child",
                    name,
                    "--engine",
                    a.engine,
                    "--cases",
                    str(Path(a.cases).resolve()),
                ]
                if package:
                    cmd += ["--package", str(Path(package).resolve())]
                env = dict(os.environ, BELA_THREADS="1", PYTHONHASHSEED="0")
                p = subprocess.run(
                    cmd,
                    env=env,
                    text=True,
                    capture_output=True,
                    check=False,
                    encoding="utf-8",
                )
                (a.output / f"{name}-{version}-{rep}.stderr").write_text(
                    p.stderr, encoding="utf-8", newline="\n"
                )
                assert p.returncode == 0, (cmd, p.stderr)
                assert not any(
                    marker in p.stderr for marker in ("FU_PROFILE", "SIMPLIFY_STAGE")
                ), "Do not time instrumented builds"
                row = json.loads(p.stdout)
                row.update(run=rep, build=version)
                rows.append(row)
                (a.output / "measurements.json").write_text(
                    json.dumps(rows, indent=2), encoding="utf-8", newline="\n"
                )
                print(name, version, rep, row["wall"], flush=True)
    for name in selected:
        rr = [r for r in rows if r["case"] == name]
        assert len({(r["result"], r["type"]) for r in rr}) == 1, name
        print(
            name,
            {
                v: statistics.median(r["wall"] for r in rr if r["build"] == v)
                for v, _ in versions
            },
        )
    print("PASS: full before/after srepr strings and classes identical")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cases", type=Path, default=DEFAULT / "cases.json")
    p.add_argument("--generate", action="store_true")
    p.add_argument("--snapshot", type=Path)
    p.add_argument("--child")
    p.add_argument("--engine", choices=["sympy_bela", "sympy"], default="sympy_bela")
    p.add_argument("--package")
    p.add_argument("--baseline")
    p.add_argument("--runs", type=int, default=3)
    p.add_argument("--select", default="mechanics-3,mechanics-6")
    p.add_argument("--output", type=Path, default=DEFAULT / "final")
    a = p.parse_args()
    if a.generate:
        generate(a.cases)
    elif a.snapshot:
        import sympy_bela

        a.snapshot.mkdir(parents=True, exist_ok=True)
        shutil.copytree(
            Path(sympy_bela.__file__).parent,
            a.snapshot / "sympy_bela",
            ignore=shutil.ignore_patterns("__pycache__", "*.pyc"),
        )
        (a.snapshot / "source.txt").write_text(
            subprocess.check_output(
                ["git", "rev-parse", "HEAD"], text=True, encoding="utf-8"
            ),
            encoding="utf-8",
            newline="\n",
        )
    elif a.child:
        child(a)
    else:
        run(a)


if __name__ == "__main__":
    main()
