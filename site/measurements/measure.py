"""Time ordinary SymPy calls in SymPy and in Bela.

    python measure.py > results.json

Needs an environment with both SymPy 1.14.0 and sympy-bela. Every sample is a
new process. Only the call is timed, not the import or the making of its
arguments, in processor time (time.process_time, which counts all threads). The
best of five samples counts. One process runs at a time, and the two libraries
take turns. A sample may use five seconds of processor time and is stopped after
that; time in which the computer pauses the process doesn't count. The time until
the result is printed is kept too, and so is the reason of every sample that failed.

The list was fixed before the first measurement, and every call in it is
reported.
"""

import json
import subprocess
import sys

SAMPLES = 5
LIMIT = 5

# (name, preparation, call)
CALLS = [
    ("Antiderivative", "", "integrate(x**2*exp(-x)*sin(x), x)"),
    ("Definite integral", "", "integrate(x**2*exp(-x**2), (x, 0, oo))"),
    ("Polynomial system", "", "solve([x**2 + y**2 - 5, x*y - 2], [x, y])"),
    ("Differential equation", "f = Function('f')",
     "dsolve(f(x).diff(x, 2) + 2*f(x).diff(x) + 5*f(x) - sin(x), f(x))"),
    ("Simplification", "", "simplify(sin(x)**4 - cos(x)**4 + cos(2*x))"),
    ("Expansion", "", "expand((x + y + z + 1)**10)"),
    ("Factorization", "", "factor(x**6*y - x**2*y**5 + x**4 - y**4)"),
    ("Power series", "", "series(exp(sin(x)), x, 0, 10)"),
    ("Limit", "", "limit((tan(x) - sin(x))/x**3, x, 0)"),
    ("Sum", "", "summation(1/(k*(k + 2)), (k, 1, n))"),
    ("Matrix inverse", "A = Matrix([[a, b, 1], [b, c, a], [1, a, c]])", "A.inv()"),
    ("Laplace transform", "", "laplace_transform(t*exp(-a*t)*sin(b*t), t, s)"),
]

CHILD = """
import json, resource, sys, time
{load}
x, y, z = symbols('x y z')
k, n = symbols('k n', integer=True, positive=True)
a, b, c, t = symbols('a b c t', positive=True)
s = symbols('s')
{prepare}
spent = int(time.process_time())
resource.setrlimit(resource.RLIMIT_CPU, (spent + {limit} + 1, spent + {limit} + 2))
start = time.process_time()
result = {call}
used = time.process_time() - start
text = str(result)
printed = time.process_time() - start
print(json.dumps([used, printed, text]))
"""

LOAD = {
    "sympy": "from sympy import *\nimport sympy\nassert sympy.__version__ == '1.14.0'",
    "bela": "from sympy_bela.sympy import *",
}


def sample(library, prepare, call):
    code = CHILD.format(load=LOAD[library], prepare=prepare, call=call,
                        limit=LIMIT)
    run = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True)
    if run.returncode < 0:
        return None, None, f"stopped after {LIMIT} s of processor time"
    if run.returncode:
        return None, None, run.stderr.strip().splitlines()[-1]
    return json.loads(run.stdout)


def main():
    rows = []
    for name, prepare, call in CALLS:
        row = {"name": name, "prepare": prepare, "call": call}
        times = {"sympy": [], "bela": []}
        for _ in range(SAMPLES):
            for library in times:
                used, printed, result = sample(library, prepare, call)
                times[library].append(used)
                row.setdefault(library + "_seconds_with_printing", []).append(printed)
                if used is None:
                    row.setdefault(library + "_failures", []).append(result)
                else:
                    row[library + "_result"] = result
        for library, used in times.items():
            good = [u for u in used if u is not None]
            row[library + "_seconds"] = used
            row[library + "_best"] = min(good) if good else None
        if row["sympy_best"] and row["bela_best"]:
            row["times_faster"] = row["sympy_best"] / row["bela_best"]
        rows.append(row)
        print(name, row["sympy_best"], row["bela_best"], row.get("times_faster"),
              file=sys.stderr)
    json.dump(rows, sys.stdout, indent=1)


if __name__ == "__main__":
    main()
