"""Attribute historical independent ODE evidence to explicitly requested hints."""

import ast
import json
import re
from collections import defaultdict
from pathlib import Path

from .ode_corpus import load
from .ode_replay_matrix import candidate_digest


def requested(source):
    tree = ast.parse(source)
    for node in ast.walk(tree):
        if isinstance(node, ast.Call) and isinstance(node.func, ast.Name):
            if node.func.id == "dsolve":
                options = {item.arg: item.value for item in node.keywords}
                return ast.literal_eval(
                    options.get("hint", ast.Constant("default"))
                ), "ics" in options
    return None, False


def records(path):
    with path.open() as stream:
        yield from map(json.loads, stream)


def main():
    root = Path("target/remote-int-ode")
    hints = re.findall(
        r'"([^"]+)"',
        Path("crates/bela-ode/src/ode/hints.rs")
        .read_text()
        .split("pub const ALLHINTS:")[1]
        .split("];")[0],
    )
    sources = {row["id"]: row for row in load()}
    coverage, residuals, ics = (defaultdict(set) for _ in range(3))
    for solve, check in (
        ("compat-rebuilt-cohort", "compat-rebuilt-cohort-independent-pole-refresh"),
        ("native-rebuilt-cohort", "native-rebuilt-cohort-independent"),
        ("ivp-rebuilt-compat", "ivp-rebuilt-compat-independent"),
        ("ivp-rebuilt-native", "ivp-rebuilt-native-independent"),
        ("compat", "compat-independent-pole-refresh"),
        ("native", "native-independent-pole-refresh"),
    ):
        answers = {(r["engine"], r["id"]): r for r in records(root / f"{solve}.jsonl")}
        for row in records(root / f"{check}.jsonl"):
            i = row["id"]
            answer = answers[row["engine"], i]
            source = sources[i]
            assert (
                row["source_sha256"]
                == answer["source_sha256"]
                == source["source_sha256"]
            )
            assert row["candidate_sha256"] == candidate_digest(answer)
            if row["engine"] != "sympy_bela" or row["verdict"] not in {
                "refuted",
                "residual-zero",
            }:
                continue
            hint, _ = requested(source["source"])
            key = source["source_sha256"]
            coverage[hint].add(i)
            residuals[hint].add(key)
            # Corpus calls frequently specify `ics={}` through a variable.
            data = next(
                (
                    n.value
                    for n in ast.parse(source["source"]).body
                    if isinstance(n, ast.Assign)
                    and any(
                        isinstance(t, ast.Name) and t.id == "ics" for t in n.targets
                    )
                ),
                None,
            )
            if (
                isinstance(data, ast.Dict)
                and data.keys
                and row["verdict"] == "residual-zero"
            ):
                ics[hint].add(key)
    print(
        "| Requested hint | Checked occurrences | Distinct inputs | With verified ICs |"
    )
    print("|---|---:|---:|---:|")
    for h in [*hints, "default", "all", "all_Integral", "best"]:
        print(f"| `{h}` | {len(coverage[h])} | {len(residuals[h])} | {len(ics[h])} |")
    for path in Path("target/hunt").glob("*ode*.jsonl"):
        matched = defaultdict(int)
        for row in records(path):
            case = row.get("case", {})
            desc = case.get("desc") or []
            if case.get("op") != "@dsolve" or len(desc) != 5:
                continue
            hint = (desc[4] or {}).get("hint", "default")
            for mode, res in row.get("backends", {}).items():
                if mode in {"native", "dialect"} and res.get("proof", {}).get(
                    "kind"
                ) in {"proven-by-exact-check", "refuted-by-exact-check"}:
                    matched[str(hint)] += 1
                    break
        if matched:
            print(f"{path.name}: {dict(matched)}")


if __name__ == "__main__":
    main()
