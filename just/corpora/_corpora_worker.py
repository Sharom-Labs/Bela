"""Corpus worker: runs problems in one engine and judges answers.

Started by ``just/corpora/corpora.py`` as a single child process; reads JSON
requests on stdin, one per line, and answers each on stdout:

    {"op": "run", "engine": "sympy_bela"|"sympy", "problem": {...}}
        -> {"status": "answer"|"unevaluated"|"error", "answer": srepr, ...}
    {"op": "judge", "problem": {...}, "result": <a run reply>}
        -> {"verdict": "correct"|"wrong"|"unevaluated"|"unknown", ...}

The parent enforces the per-request timeout by killing this process. All
judging is done in SymPy on the answer's ``srepr``, numerically: with the
Arb referee (``_referee_judge``, certified) when python-flint and the
referee are importable, else with mpmath through ``evalf`` (uncertified).
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import json
import os
import time
import traceback

HERE = Path(__file__).resolve().parents[2] / "just"
sys.path.insert(0, str(HERE))
if os.environ.get("BELA_REFEREE_DIR"):
    sys.path.insert(0, os.environ["BELA_REFEREE_DIR"])

try:  # the certified referee (just/_referee*.py, python-flint)
    from just.referee import _referee as REF
    from just.referee import _referee_judge as RJ
except Exception:  # noqa: BLE001
    REF = RJ = None

_NS: dict = {}


def namespace(engine: str, symbols: dict) -> tuple:
    if engine not in _NS:
        from importlib import import_module

        mod = import_module("sympy_bela.sympy" if engine == "sympy_bela" else engine)
        _NS[engine] = (
            mod,
            {k: getattr(mod, k) for k in dir(mod) if not k.startswith("_")},
        )
    mod, base = _NS[engine]
    ns = dict(base)
    for name, assumptions in symbols.items():
        ns[f"s_{name}"] = mod.Symbol(name, **assumptions)
    return mod, ns


def ev(code, ns):
    # Converter output (trusted). Real builtins: an engine may import lazily
    # from frames whose globals are these.
    return eval(code, {"__builtins__": __builtins__}, ns)


def _srepr(mod, e):
    return mod.srepr(e)


def run(engine: str, p: dict) -> dict:
    mod, ns = namespace(engine, p.get("symbols", {}))
    t0 = time.perf_counter()
    kind = p["kind"]
    out: dict = {}
    try:
        if kind == "integrate":
            f, x = ev(p["expr"], ns), ns[f"s_{p['var']}"]
            r = mod.integrate(f, x)
            unevaluated = r.has(mod.Integral)
        elif kind == "definite":
            f, x = ev(p["expr"], ns), ns[f"s_{p['var']}"]
            r = mod.integrate(f, (x, ev(p["a"], ns), ev(p["b"], ns)))
            unevaluated = r.has(mod.Integral)
        elif kind == "limit":
            f, x = ev(p["expr"], ns), ns[f"s_{p['var']}"]
            r = mod.limit(f, x, ev(p["point"], ns), p["dir"])
            unevaluated = r.has(mod.Limit)
        elif kind == "diff":
            r = mod.diff(ev(p["expr"], ns), ns[f"s_{p['var']}"])
            unevaluated = r.has(mod.Derivative)
        elif kind == "value":
            r = mod.simplify(ev(p["expr"], ns) - ev(p["expected"], ns))
            unevaluated = r != 0
        elif kind == "identity":
            lhs, rhs = ev(p["lhs"], ns), ev(p["rhs"], ns)
            vals = []
            for pt in p["points"]:
                sub = {ns[f"s_{k}"]: ev(v, ns) for k, v in pt.items()}
                vals.append([_srepr(mod, mod.N(e.subs(sub), 30)) for e in (lhs, rhs)])
            out["values"] = vals
            out["lhs"], out["rhs"] = _srepr(mod, lhs), _srepr(mod, rhs)
            r = mod.simplify(lhs - rhs)
            unevaluated = r != 0
        else:
            raise ValueError(f"kind {kind}")
        out.update(
            status="unevaluated" if unevaluated else "answer",
            answer=_srepr(mod, r),
            str=str(r)[:400],
        )
    except Exception as exc:  # noqa: BLE001
        out.update(status="error", error=f"{type(exc).__name__}: {str(exc)[:300]}")
    out["time"] = round(time.perf_counter() - t0, 3)
    return out


# ------------------------------------------------------------------ judging


def _sympy():
    import sympy

    return sympy


_SREPR_NS: dict = {}


def parse_srepr(text):
    """A SymPy object from an ``srepr`` (names SymPy doesn't export at top
    level, such as ``TupleArg``, are looked up in its loaded submodules)."""
    S = _sympy()
    ns = _SREPR_NS
    if not ns:
        ns.update({k: getattr(S, k) for k in dir(S) if not k.startswith("_")})
        # bela answers name classes from submodules SymPy loads lazily
        # (`risch_integrate`'s NonElementaryIntegral).
        from sympy.integrals.risch import NonElementaryIntegral

        ns["NonElementaryIntegral"] = NonElementaryIntegral
    for _ in range(20):
        try:
            return eval(text, {"__builtins__": {}}, ns)
        except NameError as exc:
            name = getattr(exc, "name", None)
            found = next(
                (getattr(m, name) for k, m in list(sys.modules.items())
                 if k.partition(".")[0] == "sympy" and m is not None and hasattr(m, name)),
                None,
            )  # fmt: skip
            if name is None or found is None:
                raise
            ns[name] = found
    raise NameError(text[:80])


def _points(syms, n=5):
    """Random points: two real, then complex (the referee's points when it
    is available, else similar small rationals)."""
    S = _sympy()
    if REF is not None:
        pts = REF.points(syms, n)
        return [{s: v.sympy(S) for s, v in pt.items()} for pt in pts], pts
    import random

    rng = random.Random("corpora")
    out = []
    for i in range(n):
        pt = {}
        for s in sorted(syms, key=lambda s: s.name):
            d = rng.choice((3, 5, 7, 11))
            re = S.Rational(rng.randint(-3 * d, 3 * d), d) + S.Rational(1, 97 * d)
            if s.is_integer:
                re = S.Integer(rng.randint(1, 5))
            elif s.is_positive:
                re = abs(re) + S.Rational(1, 7)
            elif s.is_negative:
                re = -abs(re) - S.Rational(1, 7)
            im = 0
            if i >= 2 and not s.is_real and not s.is_integer:
                im = S.Rational(rng.randint(-3 * d, 3 * d), d) + S.Rational(1, 89 * d)
            pt[s] = re + S.I * im
        out.append(pt)
    return out, None


def _num(e, prec=30):
    S = _sympy()
    v = S.N(e, prec)
    if not v.is_number:
        return None
    if v.has(S.nan, S.zoo, S.oo, -S.oo):
        return None
    try:
        return complex(v)
    except (TypeError, ValueError):
        return None


def mp_compare(a, b, syms, rel=1e-12):
    """Uncertified numeric comparison of two SymPy expressions at random
    points: ("right"|"wrong"|"unknown", note, witness)."""
    _sympy()
    equal, notes = 0, []
    pts, _ = _points(syms)
    for pt in pts:
        try:
            va, vb = _num(a.subs(pt)), _num(b.subs(pt))
        except Exception as exc:  # noqa: BLE001
            notes.append(type(exc).__name__)
            continue
        if va is None or vb is None:
            notes.append("non-finite or non-numeric")
            continue
        scale = max(1.0, abs(va), abs(vb))
        if abs(va - vb) <= rel * scale:
            equal += 1
            continue
        # confirm at higher precision
        va2, vb2 = _num(a.subs(pt), 60), _num(b.subs(pt), 60)
        if va2 is not None and vb2 is not None and abs(va2 - vb2) > 1e-8 * scale:
            return (
                "wrong",
                "numeric difference (mpmath, uncertified)",
                {str(k): str(v) for k, v in pt.items()},
            )
        notes.append("unstable difference")
    if equal >= 2 and equal >= len(notes):
        return "right", f"agrees at {equal}/{len(pts)} points (mpmath)", None
    return "unknown", "; ".join(dict.fromkeys(notes)) or "undecided", None


def compare(a, b, syms):
    """(status, note, witness, certified)."""
    if RJ is not None:
        try:
            side = RJ.check_value(a, b)
            if side.status in ("right", "wrong"):
                return side.status, side.note, side.witness, True
        except Exception as exc:  # noqa: BLE001
            note = f"referee: {type(exc).__name__}"
        else:
            note = f"referee: {side.note}"[:200]
        st, n2, w = mp_compare(a, b, syms)
        return st, f"{n2}; {note}", w, False
    st, n2, w = mp_compare(a, b, syms)
    return st, n2, w, False


def _verdict(status, note, witness=None, certified=False):
    v = {"right": "correct", "wrong": "wrong"}.get(status, "unknown")
    out = {"verdict": v, "note": note[:300], "certified": certified and v == "wrong"}
    if witness:
        out["witness"] = witness
    return out


def judge(p: dict, res: dict) -> dict:
    S = _sympy()
    if res["status"] == "error":
        return {"verdict": "error", "note": res.get("error", "")}
    _, ns = namespace("sympy", p.get("symbols", {}))
    kind = p["kind"]
    ans = parse_srepr(res["answer"])
    if kind == "identity":
        return judge_identity(p, res, ns)
    if res["status"] == "unevaluated" and kind != "value":
        return {"verdict": "unevaluated", "note": res.get("str", "")[:200]}
    syms = {v for k, v in ns.items() if k.startswith("s_")}
    if kind == "integrate":
        f, x = ev(p["expr"], ns), ns[f"s_{p['var']}"]
        if ans.has(S.nan, S.zoo, S.oo, -S.oo):
            return {
                "verdict": "wrong",
                "note": "non-finite antiderivative",
                "certified": False,
            }
        if RJ is not None:
            try:
                side = RJ.check_antiderivative(ans, f, x)
                if side.status in ("right", "wrong"):
                    return _verdict(side.status, side.note, side.witness, True)
            except Exception:  # noqa: BLE001, S110
                pass
        return _verdict(*compare(S.diff(ans, x), f, syms))
    if kind == "definite":
        if p.get("expected") is not None:
            return _verdict(*compare(ans, ev(p["expected"], ns), syms))
        f, x = ev(p["expr"], ns), ns[f"s_{p['var']}"]
        if (ans.free_symbols | f.free_symbols) - {x}:
            return {"verdict": "unknown", "note": "no expected value and parameters"}
        truth = S.Integral(f, (x, ev(p["a"], ns), ev(p["b"], ns)))
        if ans.has(S.oo, -S.oo, S.zoo, S.nan):
            return {"verdict": "unknown", "note": f"non-finite value {ans}"}
        if RJ is not None:
            try:
                side = RJ.check_value(ans, truth)
                if side.status in ("right", "wrong"):
                    return _verdict(side.status, side.note, side.witness, True)
            except Exception:  # noqa: BLE001, S110
                pass
        if truth.has(S.oo, -S.oo):
            # mpmath's quadrature returns confident garbage on oscillatory
            # improper integrals (sin(x**2) on [0, oo) gives -2.9e104 at
            # every precision): no uncertified verdict over infinite ranges.
            return {
                "verdict": "unknown",
                "note": "infinite range: no certified quadrature",
            }
        try:
            va = _num(ans, 30)
            vt, vt2 = complex(truth.evalf(15)), complex(truth.evalf(30))
        except Exception as exc:  # noqa: BLE001
            return {
                "verdict": "unknown",
                "note": f"quadrature failed: {type(exc).__name__}",
            }
        if va is None:
            return {"verdict": "unknown", "note": "non-numeric value"}
        if abs(vt - vt2) > 1e-8 * max(1, abs(vt2)):
            # mpmath's quadrature is unreliable on oscillatory improper
            # integrals; two precisions disagreeing means no verdict.
            return {
                "verdict": "unknown",
                "note": f"quadrature unstable ({vt} vs {vt2})",
            }
        if abs(va - vt) <= 1e-10 * max(1, abs(vt)):
            return {"verdict": "correct", "note": "matches quadrature (mpmath)"}
        return {
            "verdict": "wrong",
            "note": f"quadrature gives {vt}",
            "certified": False,
        }
    if kind == "limit":
        exp = ev(p["expected"], ns)
        inf = (S.oo, -S.oo, S.zoo)
        if exp in inf or ans in inf:
            if p.get("expected_any_infinity") and exp in inf:
                ok = ans in inf
            else:
                ok = ans == exp
            if ok:
                return {"verdict": "correct", "note": "infinity"}
            return {
                "verdict": "wrong",
                "note": f"expected {exp}, got {ans}",
                "certified": False,
            }
        if isinstance(ans, S.AccumBounds) or ans.has(S.AccumBounds):
            return {"verdict": "unknown", "note": f"AccumBounds {ans}"}
        return _verdict(*compare(ans, exp, syms))
    if kind == "diff":
        return _verdict(*compare(ans, ev(p["expected"], ns), syms))
    if kind == "value":
        if ans == 0:
            return {"verdict": "correct", "note": "simplified to 0"}
        orig = ev(p["expr"], ns) - ev(p["expected"], ns)
        st, note, w, cert = compare(ans, orig, syms)
        if st == "wrong":
            return _verdict(st, "simplify changed the value: " + note, w, cert)
        st0, note0, _, _ = compare(orig, S.Integer(0), syms)
        if st0 == "right":
            return {"verdict": "unevaluated", "note": "value right, not proved zero"}
        if st0 == "wrong":
            return {
                "verdict": "unknown",
                "note": "the expected identity fails numerically (domain?)",
            }
        return {"verdict": "unknown", "note": note0}
    return {"verdict": "unknown", "note": f"kind {kind}"}


def judge_identity(p, res, ns):
    _sympy()
    bad, ok, notes = [], 0, []
    for pt, (l, r) in zip(p["points"], res["values"]):
        vl, vr = _num(parse_srepr(l)), _num(parse_srepr(r))
        if vl is None or vr is None:
            notes.append("non-finite value")
            continue
        scale = max(1.0, abs(vl), abs(vr))
        if abs(vl - vr) <= 1e-15 * scale:
            ok += 1
        else:
            bad.append({"point": pt, "lhs": str(vl), "rhs": str(vr)})
    simp = parse_srepr(res["answer"])
    if bad:
        # Is the engine's constructed expression different (construction or
        # auto-evaluation changed the value), or only its evalf?
        certified, where = False, "evalf or construction"
        if RJ is not None and REF is not None:
            try:
                lhs, rhs = parse_srepr(res["lhs"]), parse_srepr(res["rhs"])
                pt = {
                    ns[f"s_{k}"]: _ref_value(ev(v, ns))
                    for k, v in bad[0]["point"].items()
                }
                c = REF.compare(lhs, rhs, pt)
                certified = c == "different"
                where = "construction (certified)" if certified else "evalf"
            except Exception as exc:  # noqa: BLE001
                where += f" (referee: {type(exc).__name__})"
        return {"verdict": "wrong", "note": f"identity fails numerically: {where}",
                "witness": bad[0], "certified": certified}  # fmt: skip
    if ok == 0:
        return {"verdict": "unknown", "note": "; ".join(notes) or "no point"}
    if simp == 0:
        return {
            "verdict": "correct",
            "note": f"simplify gives 0; agrees at {ok} points",
        }
    # simplify must keep the value (zero) at the points
    for pt in p["points"]:
        sub = {ns[f"s_{k}"]: ev(v, ns) for k, v in pt.items()}
        try:
            v = _num(simp.subs(sub))
        except Exception:  # noqa: BLE001, S112
            continue
        if v is not None and abs(v) > 1e-10:
            return {"verdict": "wrong", "note": f"simplify(lhs - rhs) = {str(simp)[:120]} is {v} "
                    "at a point", "witness": pt, "certified": False}  # fmt: skip
    return {
        "verdict": "unevaluated",
        "note": f"values agree at {ok} points; simplify not 0",
    }


def _ref_value(v):
    from fractions import Fraction

    S = _sympy()
    re, im = S.re(v), S.im(v)
    return REF.Value(
        Fraction(int(re.p), int(re.q)), Fraction(int(im.p), int(im.q)), real=not im
    )


def main():
    # Import the engines before announcing readiness, so the parent's
    # per-request timeout never counts start-up time.
    for eng in os.environ.get("BELA_CORPORA_ENGINES", "sympy").split(","):
        try:
            namespace(eng, {})
        except Exception:  # noqa: BLE001, S110
            pass
    parse_srepr("Integer(0)")
    sys.stdout.write(json.dumps({"ready": True}) + "\n")
    sys.stdout.flush()
    for line in sys.stdin:
        req = json.loads(line)
        try:
            if req["op"] == "run":
                out = run(req["engine"], req["problem"])
            else:
                out = judge(req["problem"], req["result"])
        except Exception as exc:  # noqa: BLE001
            out = {"status": "error", "verdict": "error",
                   "error": f"{type(exc).__name__}: {exc}"[:300],
                   "trace": traceback.format_exc()[-800:]}  # fmt: skip
        sys.stdout.write(json.dumps(out) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
