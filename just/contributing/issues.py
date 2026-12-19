# /// script
# requires-python = ">=3.12"
# ///
"""Render a bounded, review-only issue batch from local measurements."""

import argparse
import json
import re
from collections import Counter
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MEASUREMENTS = Path(__file__).with_name("issue_measurements.json")


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def entries(path):
    return {
        line.strip()
        for line in path.read_text(encoding="utf-8").splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    }


def slug(text):
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")


@dataclass(frozen=True)
class Draft:
    source: str
    key: str
    title: str
    area: str
    ready: bool
    target: str
    contract: str
    evidence: str

    @property
    def id(self):
        return f"{self.source}-{slug(self.key)}"

    @property
    def label(self):
        return "agent-ready" if self.ready else "needs-design"


def block(text, lang="text"):
    fence = "`" * max(3, 1 + max(map(len, re.findall(r"`+", text)), default=0))
    return f"{fence}{lang}\n{text}\n{fence}"


def rubi_input(case):
    # FullForm: stop after the integration variable (before step count and
    # reference primitive). All selected integrands are bracketed expressions.
    depth = commas = 0
    quoted = escaped = False
    for i, char in enumerate(case):
        if quoted:
            if char == '"' and not escaped:
                quoted = False
            escaped = char == "\\" and not escaped
        elif char == '"':
            quoted = True
        elif char == "[":
            depth += 1
        elif char == "]":
            depth -= 1
        elif char == "," and depth == 1:
            commas += 1
            if commas == 2:
                return "Int[" + case[len("List[") : i] + "]"
    raise ValueError("invalid Rubi FullForm fixture")


def draft(kind, r):
    match kind:
        case "sympy":
            f = r["file"]
            nodes = suite_nodes(r)
            lines = "\n".join(
                f"{node} — {test['failure']}"
                for node, test in zip(nodes, r["tests"], strict=True)
            )
            command = "just sympy-pytest " + " ".join(nodes)
            design = r.get("design")
            return Draft(
                kind,
                f"{f}-{r['tests'][0]['name']}",
                f"Pass {len(nodes)} upstream test(s) in `{f}`",
                "sympy-suite",
                not design,
                block(lines),
                (f"Design question: {design}\n\n" if design else "")
                + "Run the unchanged upstream pytest nodes against bela:\n\n"
                + block(command)
                + "\n\nDone only when all nodes pass and each exact `file::test` entry is appended to `tests/py/sympy_suite_passing.txt`. The acceptance wrapper also checks function-suite guard execution.",
                "Paired SymPy 1.14.0 pytest runs: fast reference pass, redirected failure. Nodes absent from the passing guard when measured.",
            )
        case "native":
            k = r["target"]
            design = r.get("design")
            related = r.get("followup_to")
            body = "\n".join(
                ">>> " + line.replace("\n", "\n... ")
                for line in [*r["setup"], r["call"]]
            )
            return Draft(
                kind,
                k,
                f"Port `{k}` to the shared operation table",
                "native",
                not design,
                block(body + "\n" + r["expected"], "pycon"),
                (f"Design question: {design}\n\n" if design else "")
                + (
                    f"Independent follow-up to `{related}`: this case uses only the existing argument/result shapes and does not depend on that decision.\n\n"
                    if related
                    else ""
                )
                + "The acceptance command replays this unchanged SymPy 1.14.0 transcript and mirrors the imports on bela. Keep the reference output (only layout whitespace is normalized). The refreshed Python/C census must serve this precise key through the shared table, and the key must be added to the append-only guard. Do not expand scope to other overloads or add a Python-only shim.",
                f"Native census: group `{r['group']}`, no shared operation, usage weight {r['weight']}.",
            )
        case "checker":
            op, reason = r["op"], r["reason"]
            return Draft(
                kind,
                f"{op}-{reason}",
                f"Triage `{op}` checker bucket: {reason}",
                "checkers",
                False,
                block(
                    f"{op}\n{reason}\nseed={r['seed']}; checked table mutations={r['cases']}"
                ),
                f"Once campaign tooling is available, replay with `just fuzz --result-check-only --kinds table --ops {op} --c-fraction 0 --jobs 1 --count {r['cases']} --seed {r['seed']} --timeout 1.5 --time-budget 65 --minimize-tries 130`. Choose one representative from the named bucket. Add a named positive test for the supported fragment (or a named test preserving Unknown with a documented reason), plus a refuted negative control. Do not promote an unsupported input to a positive verdict.",
                f"Checkers campaign 2: {r['count']} occurrences in the reported bucket. Unknown is not a wrong answer.",
            )
        case "rubi":
            section, index = r["section"], r["index"]
            return Draft(
                kind,
                f"{section}-{index}",
                f"Cover Rubi {section} case {index}",
                "rubi",
                True,
                block(rubi_input(r["case"]), "mathematica"),
                f"Only implement this integrand shape. Case {index} (zero-based) must verify in the same full section, with zero wrong/unverified/timeouts and every historical positive index retained. An unevaluated integral is not a pass for this target.",
                f"Batch 05 active-verification prior floor: section {section}, {r['verified']}/{r['processed']} verified; this index is outside the bitmap. Fixture digest: `{r['tests_sha256']}`.",
            )
        case "ode":
            key = f"abbasi-{r['id']}"
            src = r["source"].replace(
                "from sympy import *", "from sympy_bela.sympy import *", 1
            )
            return Draft(
                kind,
                key,
                f"Investigate ODE gap {key}: {r['group']}",
                "ode",
                False,
                block(src, "python"),
                "Handle only this equation and its given conditions after agreeing on the solution domain and representation. Add a named regression that checks the original differential residual and each initial condition independently. Do not count a formal jet as an exact solution.",
                f"Lane C Abbasi full replay / `ode-correctness.md`: `{r['group']}`, record {r['id']}, unevaluated.",
            )
        case "parity":
            op = r["op"]
            return Draft(
                kind,
                op,
                f"Fix unseeded adapter parity for `{op}`",
                "parity",
                True,
                block(r["case"]),
                "Both adapters must agree on this verifier case in three fresh, unseeded processes. Do not set a fixed hash seed or add a known-difference entry. Keep the input and check the actual output or error class and message.",
                f"Exact case from `docs/notes/beta-unseeded-adapter-parity.md`. {r.get('observation', 'The unseeded adapter outcomes diverged.')}",
            )
        case "simplify":
            key = r["id"]
            target = f"Case {key} ({r['category']})\nAssumptions: {r['assumptions']}\nInput: {r['expression']}\nTarget: {r['target']}\nRational controls: {r['points']}"
            return Draft(
                kind,
                key,
                f"Improve FullSimplify {r['category']} case {key}",
                "fullsimplify",
                False,
                block(target),
                "Agree on a branch-safe rule for this one pattern. Add a named regression comparing leaf size against the displayed target with the same metric on both, plus equivalence on the listed points and domain/boundary controls. Do not tune on held-out cases.",
                f"FullSimplify development audit: size {r['result_size']} vs target {r['target_size']}; candidate passed sampled equivalence.",
            )
    raise ValueError(f"unknown source: {kind}")


def suite_nodes(row):
    file = row["file"]
    names = [t["name"] for t in row["tests"]]
    if (
        not re.fullmatch(r"[a-zA-Z0-9_/]+/tests/test_\w+\.py", file)
        or not 1 <= len(names) <= 3
        or len(set(names)) != len(names)
        or any(not re.fullmatch(r"test_\w+", n, re.ASCII) for n in names)
    ):
        raise ValueError("expected 1–3 exact function-suite pytest nodes from one file")
    return [f"{file}::{name}" for name in names]


def rows(data):
    for kind in sorted(data):
        for row in data[kind]:
            yield draft(kind, row), row


def regression(d):
    return f"tests/py/contribution_cases/test_{d.id.replace('-', '_')}.py"


def render(d, measurement_path=None):
    args = (
        f' --measurements "{measurement_path.as_posix()}"' if measurement_path else ""
    )
    target_test = (
        f"\nAdd `test_issue_target` in `{regression(d)}`.\n"
        if d.source in {"checker", "ode", "simplify"}
        else ""
    )
    return f"""# {d.title}

Labels: `area:{d.area}` · `size:small` · `{d.label}`

## Statement and scope

{d.evidence} This is one local target; don't broaden it to the entire module, section or category. Reconfirm on the current base before changing code; close as stale if already fixed.

## Reproducer or target

{d.target}

## Acceptance

{d.contract}
{target_test}
Run from the repository root with the local project environment and caches prepared:

```text
just issue-check {d.id}{args}
just issue-checker-gate
just issue-budget-check
```

The target command must pass its named checks. The checker gate must pass with zero wrong; no new or over-budget call labels. Never record a known wrong result as passing. No full suite required.
"""


def generate(data, out, limit, measurement_path=None):
    passing = entries(ROOT / "tests/py/sympy_suite_passing.txt")
    covered = set().union(
        *(entries(p) for p in (ROOT / "tests").glob("native_coverage*.txt")),
        *(entries(p) for p in (ROOT / "tests/native_coverage").glob("*.txt")),
    )
    unique = {}
    for d, r in rows(data):
        if d.source == "sympy" and set(suite_nodes(r)) <= passing:
            continue
        if d.source == "native" and r["target"] in covered:
            continue
        if d.id in unique and unique[d.id] != (d, r):
            raise ValueError(f"conflicting measurements for {d.id}")
        unique[d.id] = (d, r)
    owned_nodes = set()
    for d, r in unique.values():
        if d.source == "sympy":
            overlap = owned_nodes.intersection(suite_nodes(r))
            if overlap:
                raise ValueError(f"overlapping SymPy issue clusters: {sorted(overlap)}")
            owned_nodes.update(suite_nodes(r))
    # Round-robin keeps every source represented with a smaller requested limit.
    buckets = [
        iter(
            sorted(
                (d for d, _ in unique.values() if d.source == kind), key=lambda d: d.id
            )
        )
        for kind in sorted(data)
    ]
    selected = []
    while len(selected) < min(limit, len(unique)):
        selected.extend(d for it in buckets if (d := next(it, None)) is not None)
    selected = sorted(selected[:limit], key=lambda d: (d.area, d.id))
    out.mkdir(parents=True, exist_ok=True)
    index = out / "generated.json"
    if index.exists():
        for name in load(index):
            if re.fullmatch(r"[a-z0-9-]+\.md", name):
                (out / name).unlink(missing_ok=True)
    counts = Counter((d.area, d.label) for d in selected)
    summary = [
        "# Local issue drafts",
        "",
        f"{len(selected)} drafts; nothing published.",
        "",
        "| Area | Size | Agent-ready | Needs design | Total |",
        "|---|---|---:|---:|---:|",
    ]
    for area in sorted({d.area for d in selected}):
        a, n = counts[area, "agent-ready"], counts[area, "needs-design"]
        summary.append(f"| {area} | small | {a} | {n} | {a + n} |")
    summary.extend(["", "| Draft | Readiness |", "|---|---|"])
    filenames = []
    for d in selected:
        name = f"{d.id}.md"
        (out / name).write_text(render(d, measurement_path), encoding="utf-8")
        filenames.append(name)
        summary.append(f"| [{d.id}]({name}) | {d.label} |")
    (out / "README.md").write_text("\n".join(summary) + "\n", encoding="utf-8")
    index.write_text(json.dumps(filenames, indent=2) + "\n", encoding="utf-8")
    return selected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--measurements", type=Path, default=MEASUREMENTS)
    parser.add_argument("--output", type=Path, default=ROOT / "target/issues")
    parser.add_argument(
        "--limit", type=int, choices=range(1, 301), default=225, metavar="1..300"
    )
    args = parser.parse_args()
    selected = generate(
        load(args.measurements),
        args.output,
        args.limit,
        None if args.measurements.resolve() == MEASUREMENTS else args.measurements,
    )
    print(f"{len(selected)} drafts written to {args.output}; nothing published")


if __name__ == "__main__":
    main()
