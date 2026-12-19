"""Equivalence judge for differing outputs; runs in the sandbox with real SymPy.

    python -B -s -P _equiv.py pairs.json --events-fd N

The texts come from untrusted programs and parsing them evaluates Python, so
this never runs outside the sandbox. Each pair gets one verdict:
  exact     both parse and simplify(a - b) == 0 (or structural equality)
  numeric   no exact proof, but 30-digit values agree at 4 random points
  refuted   values differ at some point (a candidate wrong answer)
  unknown   unparseable, unsupported shape or out of time
"""

import json
import random
import signal
import sys

PER_PAIR = 8  # seconds


class OutOfTime(BaseException):
    pass


def alarm(*_):
    raise OutOfTime


def main():
    argv = sys.argv[1:]
    fd = int(argv[argv.index("--events-fd") + 1])
    pairs = json.load(open(argv[0], encoding="utf-8"))
    import sympy
    from sympy.parsing.sympy_parser import parse_expr

    namespace = {}
    exec("from sympy import *", namespace)  # noqa: S102 - sandboxed

    def parse(text):
        return parse_expr(text, local_dict=dict(namespace), evaluate=True)

    rng = random.Random(0)

    def numeric(a, b):
        symbols = sorted(a.free_symbols | b.free_symbols, key=str)
        agreed = 0
        for _ in range(4):
            point = {s: sympy.Rational(rng.randint(11, 97), rng.randint(7, 31)) for s in symbols}
            va = sympy.N(a.subs(point), 30)
            vb = sympy.N(b.subs(point), 30)
            if not (va.is_number and vb.is_number):
                return "unknown"
            if va.has(sympy.nan, sympy.zoo) or vb.has(sympy.nan, sympy.zoo):
                continue
            scale = max(abs(va), abs(vb), 1)
            if abs(va - vb) > sympy.Float("1e-20") * scale:
                return "refuted"
            agreed += 1
        return "numeric" if agreed else "unknown"

    def same(a, b):
        if isinstance(a, (list, tuple)) and isinstance(b, (list, tuple)):
            if type(a) is not type(b) or len(a) != len(b):
                return "refuted"
            return worst([same(x, y) for x, y in zip(a, b)])
        if isinstance(a, dict) and isinstance(b, dict):
            if len(a) != len(b):
                return "refuted"
            keys = [k for k in a if k in b]
            if len(keys) != len(a):
                return "unknown"
            return worst([same(a[k], b[k]) for k in keys])
        if isinstance(a, (set, frozenset)) and isinstance(b, (set, frozenset)):
            if len(a) != len(b):
                return "refuted"
            rest = list(b)
            verdicts = []
            for x in a:
                match = next((y for y in rest if same(x, y) in ("exact", "numeric")), None)
                if match is None:
                    return "unknown"
                rest.remove(match)
                verdicts.append(same(x, match))
            return worst(verdicts)
        a, b = sympy.sympify(a), sympy.sympify(b)
        if a == b:
            return "exact"
        if isinstance(a, sympy.MatrixBase) or isinstance(b, sympy.MatrixBase):
            if not (isinstance(a, sympy.MatrixBase) and isinstance(b, sympy.MatrixBase)):
                return "refuted"
            if a.shape != b.shape:
                return "refuted"
            return worst([same(x, y) for x, y in zip(a, b)])
        if isinstance(a, sympy.Rel) and isinstance(b, sympy.Rel):
            if type(a) is not type(b):
                return "unknown"
            a, b = a.lhs - a.rhs, b.lhs - b.rhs
        if not (isinstance(a, sympy.Expr) and isinstance(b, sympy.Expr)):
            return "unknown"
        try:
            if sympy.simplify(a - b) == 0:
                return "exact"
        except OutOfTime:
            raise
        except Exception:  # noqa: BLE001 - fall back to numbers
            pass
        return numeric(a, b)

    def worst(verdicts):
        for v in ("refuted", "unknown", "numeric"):
            if v in verdicts:
                return v
        return "exact"

    signal.signal(signal.SIGALRM, alarm)
    sink = open(fd, "w", encoding="utf-8", buffering=1)
    for key, left, right in pairs:
        signal.alarm(PER_PAIR)
        try:
            verdict = same(parse(left), parse(right))
        except OutOfTime:
            verdict = "unknown"
        except BaseException:  # noqa: BLE001 - unparseable or unsupported
            verdict = "unknown"
        finally:
            signal.alarm(0)
        sink.write(json.dumps({"event": "verdict", "key": key, "verdict": verdict}) + "\n")
    sink.close()


if __name__ == "__main__":
    main()
