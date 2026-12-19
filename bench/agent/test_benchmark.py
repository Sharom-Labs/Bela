"""Offline functional tests of the benchmark and its Python adapters."""

import json
import shutil
import time
from collections import Counter

import pytest
from jsonschema import Draft202012Validator

from .adapters import SymPy, bela, WolframStub
from .corpus import HERE, encoded
from .judge import score
from .runner import Budget, BudgetExceeded, load_split, oracle, run


@pytest.fixture(scope="module")
def validator():
    schema = json.loads((HERE / "results.schema.json").read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(schema)
    return Draft202012Validator(schema)


def test_corpus(tmp_path):
    splits = []
    for split, count in [("public", 3), ("held-out", 18)]:
        assert encoded(split) == (HERE / f"{split}.jsonl").read_bytes()
        tasks, digest = load_split(split)
        assert len(digest) == 64 and len(tasks) == 8 * count
        assert list(Counter(t["area"] for t in tasks).values()) == [count] * 8
        assert all(
            t["id"].startswith(split + "/")
            and t["provenance"]["license"] == "MIT"
            and t["prompt"]
            and t["acceptance"]["check"]
            for t in tasks
        )
        splits.append({t["prompt"] for t in tasks})
        assert len(splits[-1]) == 8 * count
    assert splits[0].isdisjoint(splits[1])
    shutil.copy(HERE / "splits.json", tmp_path)
    (tmp_path / "held-out.jsonl").write_bytes(encoded("held-out") + b"\n")
    with pytest.raises(ValueError, match="SHA-256"):
        load_split("held-out", tmp_path)


@pytest.mark.parametrize("split", ["public", "held-out"])
@pytest.mark.parametrize(
    "baseline, expected", [("oracle", 1), ("wrong", 0), ("direct", 1)]
)
def test_local_baselines(validator, split, baseline, expected):
    result = run(SymPy(), split=split, baseline=baseline)
    validator.validate(result)
    assert all(
        t["score"] == expected
        and t["status"] == "answered"
        and t["tokens_in"] is None
        and t["calls"] == (baseline == "direct")
        for t in result["tasks"]
    )


def test_scoring():
    rows, _ = load_split("held-out")
    tasks = {row["id"].split("/", 1)[1]: row for row in rows}
    roots = tasks["conditional-solving/excluded-pole/3"]
    assert score(roots, ["2+2", "-6/2"]) == 1
    assert score(roots, ["-3"]) == 0.5
    assert score(roots, ["-3", "3"]) == score(roots, ["-3", "-3"]) == 0
    spectrum = tasks["linear-algebra/spectrum/3"]
    assert score(spectrum, ["3", "4"]) == 2 / 3
    assert score(spectrum, ["4", "4"]) == 0
    poly = tasks["simplification/cancel/3"]
    assert score(poly, "(2*x+6)/2") == 1
    assert score(poly, "(x**2-9)/(x-3)") == 0
    assert score(tasks["limits-series/left-pole/3"], "oo") == 0
    assert score(tasks["limits-series/left-pole/3"], "(-oo)**3") == 0
    jet = tasks["limits-series/shifted-jet/3"]
    assert score(jet, ["1", "-3", "9", "0"]) == 0.75
    ode = tasks["odes/growth/3"]
    assert score(ode, "(2+2)*exp(3*x)") == 1
    assert score(ode, "exp(3*x)") == 0.5
    assert score(ode, "4") == score(ode, "4*exp(3*x)*(x/x)") == 0
    code_task = tasks["jacobian-codegen/coupled/3"]
    assert (
        score(
            code_task,
            "def jacobian(x, y):\n u = y+y\n return ((y*3, u+x*3), (x*x*3, -4))",
        )
        == 1
    )
    assert score(code_task, oracle(code_task).replace("-4", "4")) == 0.75
    assert score(code_task, "import os\n" + oracle(code_task)) == 0
    assert score(code_task, oracle(code_task).replace("x**2", "x**-2")) == 0
    assert score(tasks["units/area/3"], {"unit": "cm**2", "value": "12/10000"}) == 0
    assert (
        score(tasks["integration/polynomial/3"], "__import__('os').system('exit 1')")
        == 0
    )


def test_external_budget_and_stub(validator):
    def client(prompt, session):
        assert isinstance(prompt, str) and "det" in session.operations
        session.charge_tokens(2, 3)
        session.call("det", {"matrix": [[1]]})
        session.charge_tokens(5, 7)
        return "0"

    r = run(
        SymPy(),
        client,
        model="fake",
        budget=Budget(calls=1, tokens_in=7, tokens_out=10),
    )
    validator.validate(r)
    assert {
        tuple(row[k] for k in ("status", "calls", "tokens_in", "tokens_out"))
        for row in r["tasks"]
    } == {("answered", 1, 7, 10)}
    for budget, field in [
        (Budget(calls=0), "calls"),
        (Budget(tokens_in=6), "tokens_in"),
        (Budget(tokens_out=9), "tokens_out"),
    ]:

        def swallows(prompt, session):
            try:
                return client(prompt, session)
            except BudgetExceeded:
                return "1"

        r = run(SymPy(), swallows, model="fake", budget=budget)
        validator.validate(r)
        assert {
            (t["status"], t["budget_violation"], t["score"]) for t in r["tasks"]
        } == {("budget_exceeded", field, 0)}
    assert {
        t["status"] for t in run(SymPy(), lambda *_: "1", model="fake")["tasks"]
    } == {"unmetered"}
    r = run(SymPy(), lambda *_: time.sleep(0.002), budget=Budget(wall_seconds=0.001))
    assert {t["budget_violation"] for t in r["tasks"]} == {"wall_seconds"}
    r = run(WolframStub(), baseline="direct")
    validator.validate(r)
    assert all(t["status"] == "unsupported" and t["calls"] == 1 for t in r["tasks"])


def test_bela_python_backend(validator):
    backend = bela()
    record = run(backend, baseline="direct")
    assert backend.call("series", {"expr": "exp(x)", "point": 0, "order": 4}) == [
        "1",
        "1",
        "1/2",
        "1/6",
    ]
    assert backend.call("jacobian", {"exprs": ["x**2"], "variables": ["x"]}).endswith(
        "[[2*x]]\n"
    )
    validator.validate(record)
    results = {r["task_id"]: r for r in record["tasks"]}
    for name in (
        "integration/reversed",
        "conditional-solving/interval",
        "limits-series/left-pole",
        "linear-algebra/inverse",
        "odes/relaxation",
    ):
        r = results[f"public/{name}/2"]
        assert (
            r["status"] == "answered"
            and r["score"] == r["calls"] == r["backend_requests"] == 1
        )
    r = results["public/units/area/2"]
    assert (
        r["status"] == "answered"
        and r["score"] == r["backend_requests"] == r["calls"] == 1
    )
