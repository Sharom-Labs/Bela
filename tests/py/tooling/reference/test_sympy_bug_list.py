"""docs/sympy-bugs.md and its counts agree with docs/sympy-bugs.json."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib
import json

import pytest

ROOT = Path(__file__).resolve().parents[4]


@pytest.fixture
def bug_list(monkeypatch):
    monkeypatch.syspath_prepend(str(ROOT / "just"))
    return importlib.import_module("just.reference.sympy_bug_list")


def row(**changes):
    values = {
        "id": "one",
        "area": "Sets",
        "kind": "wrong answer",
        "input": "a | b",
        "sympy": "1",
        "right": "2",
        "bela": "2",
        "status": "corrected",
        "page": None,
    }
    return values | changes


def write(root, rows):
    (root / "docs").mkdir(exist_ok=True)
    data = {"introduction": ["Text."], "conventions": ["Text."], "rows": rows}
    (root / "docs/sympy-bugs.json").write_text(json.dumps(data))


def test_page_and_counts_agree_with_the_data(bug_list):
    bug_list.generate(check=True)


def test_counts_leave_out_conventions(tmp_path, bug_list):
    rows = [
        row(),
        row(id="two", kind="crash or hang", status="same fault"),
        row(id="three", kind="convention", status="same"),
    ]
    write(tmp_path, rows)
    bug_list.generate(tmp_path)
    bug_list.generate(tmp_path, check=True)
    total = json.loads((tmp_path / "docs/sympy-bugs.json").read_text())["counts"]
    assert (total["bugs"], total["conventions"]) == (2, 1)
    assert total["status"] == {"corrected": 1, "partly": 0, "same fault": 1}
    page = (tmp_path / "docs/sympy-bugs.md").read_text()
    assert "`a \\| b`" in page
    (tmp_path / "docs/sympy-bugs.md").write_text("stale")
    with pytest.raises(ValueError, match="stale"):
        bug_list.generate(tmp_path, check=True)


@pytest.mark.parametrize(
    ("rows", "message"),
    [
        ([row(), row()], "two rows"),
        ([row(kind="other")], "unknown kind"),
        ([row(status="other")], "unknown status"),
        ([row(page="known-differences/none.md")], "missing page"),
    ],
)
def test_bad_rows_are_refused(tmp_path, bug_list, rows, message):
    write(tmp_path, rows)
    with pytest.raises(ValueError, match=message):
        bug_list.generate(tmp_path)


def test_development_version_is_counted_and_checked(tmp_path, bug_list):
    write(tmp_path, [row(development="fails"), row(id="two")])
    bug_list.generate(tmp_path)
    total = json.loads((tmp_path / "docs/sympy-bugs.json").read_text())["counts"]
    assert total["development"] == {"fails": 1, "corrected": 0, "not run": 1}
    write(tmp_path, [row(development="maybe")])
    with pytest.raises(ValueError, match="development"):
        bug_list.generate(tmp_path)
