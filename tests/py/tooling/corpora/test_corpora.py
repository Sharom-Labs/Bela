"""Converters and runner for the permissive CAS corpora (just/corpora/corpora.py)."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import ast

import pytest

JUST = Path(__file__).resolve().parents[4] / "just"
sys.path.insert(0, str(JUST))

from just.corpora import _corpora_expr as E
from just.corpora import _corpora_fricas as F
from just.corpora import _corpora_fungrim as G
from just.corpora import _corpora_reduce as R
from just.corpora._corpora_problem import dedupe


def code(text, dialect=E.FRICAS, **kw):
    return E.emit(E.parse(text, **kw), dialect)


def sym_eval(c, **symbols):
    import sympy

    ns = {k: getattr(sympy, k) for k in dir(sympy) if not k.startswith("_")}
    for name in symbols or "xyzabcnk":
        ns[f"s_{name}"] = sympy.Symbol(name)
    return eval(c, {"__builtins__": {}}, ns)


def test_expression_precedence_and_constants():
    import sympy

    x = sympy.Symbol("x")
    assert sym_eval(code("-x^2")) == -(x**2)
    assert sym_eval(code("2^3^2")) == 512
    assert sym_eval(code("a/b*c")) == sympy.Symbol("a") / sympy.Symbol(
        "b"
    ) * sympy.Symbol("c")
    assert sym_eval(code("%e^(%i*%pi)")) == -1
    assert sym_eval(code("1/2")) == sympy.Rational(1, 2)
    assert sym_eval(code("x**2")) == x**2


def test_fricas_conventions():
    import sympy

    x = sympy.Symbol("x")
    # FriCAS dilog(x) = Li2(1 - x)
    assert sym_eval(code("dilog(x)")) == sympy.polylog(2, 1 - x)
    assert sym_eval(code("D(sin(x), x)")) == sympy.cos(x)
    with pytest.raises(E.Unconvertible):
        code("fresnelS(x)")  # convention not mapped on purpose
    with pytest.raises(E.Unconvertible):
        code("foo + x")  # unknown multi-letter name


def test_reduce_syntax():
    import sympy

    x = sympy.Symbol("x")
    kw = {"prefix_functions": set(E.REDUCE_FUNCS), "implicit_mul": True}
    assert sym_eval(code("2x+1", E.REDUCE, **kw)) == 2 * x + 1
    assert sym_eval(code("-1/2x", E.REDUCE, **kw)) == -x / 2
    assert sym_eval(code("log x**2", E.REDUCE, **kw)) == sympy.log(x) ** 2
    assert sym_eval(code("e^x", E.REDUCE, **kw)) == sympy.exp(x)
    assert sym_eval(code("infinity", E.REDUCE, **kw)) == sympy.oo


def test_fricas_file(tmp_path):
    src = tmp_path / "t.input"
    src.write_text(
        '\n'.join([  # noqa: FLY002
            ')set break resume',
            'testIntegrate("sqrt(1+tan(x)^2)", "x", "#436")',
            'xf1testIntegrate("1/(x^3-3)", "x",',
            '    "#360")',
            'lg0 := (x - 1/2)*log(x) - x',
            'test_limit("x/lg0", "0")',
            'testEquals("limit(sin(a*x)/tan(b*x), x=0)", "a/b")',
            'testEquals("integrate(sin(x)^2, x=0..1)", "(1 - cos(1)*sin(1))/2")',
            'testEquals("normalize(log(4)^2-4*log(2)^2)", "0")',
            'testEquals("ncols(m)", "3")',
            'testEquals("integrate(" "x^2" ", x)", "x^3/3")',
        ])
    )  # fmt: skip
    fc = F.convert_file(src)
    kinds = [p["kind"] for p in fc.problems]
    assert kinds == [
        "integrate",
        "integrate",
        "limit",
        "limit",
        "definite",
        "value",
        "integrate",
    ]
    assert fc.problems[1]["note"] == "xfail in FriCAS"
    lim = fc.problems[2]
    assert lim["point"] == "oo" and "log" in lim["expr"]  # lg0 substituted
    assert fc.problems[3]["dir"] == "+-"
    assert fc.seen == 8 and len(fc.skipped) == 1


def test_reduce_file(tmp_path):
    src = tmp_path / "limits.tst"
    src.write_text(
        "\n".join([  # noqa: FLY002
            "comment a block",
            "  over lines;",
            "limit(sin(x)/x,x,0); % 1",
            "limit(1/x,x,0); % infinity",
            "limit!+(sqrt x/sin x,x,0); % infinity",
            "limit(x^alpha,x,infinity);",
            "testint(x*sin x,x);",
            "int(exp(-x^2),x,0,infinity);",
        ])
    )  # fmt: skip
    fc = R.convert_file(src)
    ps = fc.problems
    assert [p["kind"] for p in ps] == [
        "limit",
        "limit",
        "limit",
        "integrate",
        "definite",
    ]
    assert ps[0]["expected"] == "Integer(1)"
    assert ps[1]["expected_any_infinity"] and not ps[2]["expected_any_infinity"]
    assert ps[2]["dir"] == "+"
    assert ps[4]["expected"] is None
    assert len(fc.skipped) == 1  # no expected value


def test_fungrim_entry(tmp_path):
    d = tmp_path / "pygrim" / "formulas"
    d.mkdir(parents=True)
    (d / "t.py").write_text(
        "\n".join([  # noqa: FLY002
            "from ..expr import *",
            'make_entry(ID("aaaaaa"), Formula(Equal(Sqrt(z)**2, z)), Variables(z),',
            "    Assumptions(Element(z, CC)))",
            'make_entry(ID("bbbbbb"), Formula(Equal(Gamma(n+1), Factorial(n))), Variables(n),',
            "    Assumptions(Element(n, ZZGreaterEqual(0))))",
            'make_entry(ID("cccccc"), Formula(Equal(Atan(x), Pi/2)), Variables(x),',
            "    Assumptions(And(Element(x, RR), Greater(x, 1))))",
            'make_entry(ID("dddddd"), Formula(Equal(JacobiTheta(1, 0, z), 0)), Variables(z),',
            "    Assumptions(Element(z, CC)))",
        ])
    )  # fmt: skip
    ps, st = G.convert(tmp_path)
    assert [p["fungrim_id"] for p in ps] == ["aaaaaa", "bbbbbb", "cccccc"]
    assert st["tests_seen"] == 4 and len(st["skipped"]) == 1
    n_pts = ps[1]["points"]
    assert all(int(sym_eval(pt["n"])) >= 0 for pt in n_pts)
    assert ps[1]["symbols"] == {"n": {"integer": True, "nonnegative": True}}
    assert all(sym_eval(pt["x"]) > 1 for pt in ps[2]["points"])


def test_condition_evaluator():
    cond = ast.parse(
        "And(Element(z, CC), NotElement(z, ZZLessEqual(0)))", mode="eval"
    ).body
    from fractions import Fraction as Q

    assert G.CondEval({"z": (Q(-2), Q(0))}).truth(cond) is False
    assert G.CondEval({"z": (Q(1, 3), Q(1))}).truth(cond) is True


def test_dedupe_makes_unique_ids():
    p = {"id": "c/f:1", "kind": "integrate", "expr": "x", "raw": "a"}
    q = {"id": "c/f:1", "kind": "integrate", "expr": "y", "raw": "b"}
    out = dedupe([p, dict(p), q])
    assert [o["id"] for o in out] == ["c/f:1", "c/f:1#1"]


# ------------------------------------------------------------------ runner


def _problems():
    return [
        {"id": "t/a:1", "corpus": "t", "kind": "integrate", "symbols": {"x": {}},
         "expr": "s_x*cos(s_x)", "var": "x", "expected": None, "raw": ""},
        {"id": "t/a:2", "corpus": "t", "kind": "limit", "symbols": {"x": {}},
         "expr": "sin(s_x)/s_x", "var": "x", "point": "Integer(0)", "dir": "+-",
         "expected": "Integer(2)", "raw": ""},
        {"id": "t/a:3", "corpus": "t", "kind": "identity", "symbols": {"z": {}},
         "lhs": "sin(s_z)**2 + cos(s_z)**2", "rhs": "Integer(1)",
         "points": [{"z": "Rational(1, 3)"}, {"z": "(Rational(1, 5) + I)"}], "raw": ""},
    ]  # fmt: skip


def test_worker_judges_sympy_answers():
    from just.corpora import _corpora_worker as W

    ps = _problems()
    verdicts = []
    for p in ps:
        res = W.run("sympy", p)
        verdicts.append(W.judge(p, res)["verdict"])
    # the limit's "expected" value is deliberately wrong: SymPy's 1 is judged wrong
    assert verdicts == ["correct", "wrong", "correct"]


def test_worker_flags_a_wrong_antiderivative():
    from just.corpora import _corpora_worker as W

    p = _problems()[0]
    res = {"status": "answer", "answer": "Mul(Symbol('x'), sin(Symbol('x')))"}
    assert W.judge(p, res)["verdict"] == "wrong"


def test_runner_end_to_end_with_timeout(tmp_path):
    from just.corpora import corpora as C

    ps = _problems()[:1] + [
        {"id": "t/a:9", "corpus": "t", "kind": "integrate", "symbols": {"x": {}},
         "expr": "exp(s_x)", "var": "x", "expected": None, "raw": ""},
    ]  # fmt: skip
    out = tmp_path / "r.jsonl"
    C.run(ps, out, timeout=120, judge_timeout=120, engines=["sympy"], log=False)
    from just.corpora._corpora_problem import read_jsonl

    recs = read_jsonl(out)
    assert [r["sympy"]["verdict"] for r in recs] == ["correct", "correct"]
    # rerun skips finished problems
    C.run(ps, out, timeout=120, judge_timeout=120, engines=["sympy"], log=False)
    assert len(read_jsonl(out)) == 2
    text = C.report(recs, {p["id"]: p for p in ps}, engines=["sympy"])
    assert "| t | sympy | 2 |" in text


def test_worker_timeout_kills_and_restarts(tmp_path, monkeypatch):
    from just.corpora import corpora as C

    # A huge exact integer may return an error before the deadline (or take
    # arbitrarily long on another machine). Use a worker that never replies.
    script = tmp_path / "corpora" / "_corpora_worker.py"
    script.parent.mkdir()
    script.write_text(
        'import sys\nfrom threading import Event\n'
        "print('{\"ready\": true}', flush=True)\n"
        'sys.stdin.readline()\nEvent().wait()\n',
        encoding="utf-8",
    )
    w = C.Worker(dict(__import__("os").environ))
    request = {"op": "run", "engine": "sympy", "problem": _problems()[0]}
    try:
        with monkeypatch.context() as patch:
            patch.setattr(C, "HERE", tmp_path)
            w.start()
            stalled = w.proc
            reply = w.request(request, 0.05)
        assert reply["status"] == "timeout" and w.proc is None, reply
        assert stalled.poll() is not None
        assert w.request(request, 120)["status"] == "answer"
    finally:
        w.kill()
