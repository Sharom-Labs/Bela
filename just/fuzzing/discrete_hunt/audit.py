"""Inject output defects into certified records, keeping inputs unchanged."""

import argparse
import json
from collections import Counter
from pathlib import Path

from cases import Case
from cert import Wrong, check


def mutants(op, value):
    if type(value) is bool:
        yield "flipped verdict", not value
    elif type(value) is int:
        for delta in (-2, -1, 1, 2):
            yield "integer drift", value + delta
        yield "string instead of integer", str(value)
    elif isinstance(value, dict):
        p, q = value["q"]
        yield "numerator drift", {"q": [p + 1, q]}
        yield "denominator drift", {"q": [p, q + 1]}
        yield "truncation", p // q
    elif isinstance(value, list):
        if value:
            yield "dropped component", value[:-1]
            yield "duplicated component", [*value, value[-1]]
        if op in ("crt", "solve_congruence") and value:
            yield "valid witness, incomplete class", [value[0], value[1] * 2]
        if op == "linear" and value:
            b, d = value[0]
            yield "valid solutions, incomplete lattice", [[b, [2 * x for x in d]]]
        if op == "factorint" and value:
            p, e = value[-1]
            yield "changed prime exponent", [*value[:-1], [p, e + 1]]
    yield "non-answer", "invalid"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("records", nargs="+", type=Path)
    args = parser.parse_args()
    counts = Counter()
    witnessed = set()
    for path in args.records:
        for line in path.read_text().splitlines():
            row = json.loads(line)
            c = Case(**row["case"])
            obs = row["sympy_bela"]
            if obs["status"] != "pass" or c.op in witnessed:
                continue
            value = obs["value"]
            if value is None or value == []:
                continue
            check(c, value)
            witnessed.add(c.op)
            bad = list(mutants(c.op, value))
            if c.op == "pell":
                ((x, y),) = value
                bad.append(
                    (
                        "valid but not fundamental",
                        [[x * x + c.args[0] * y * y, 2 * x * y]],
                    )
                )
            for label, mutated in bad:
                try:
                    check(c, mutated)
                except Wrong:
                    counts[c.op] += 1
                else:
                    raise AssertionError((c, label, mutated))
    ops = {
        json.loads(line)["case"]["op"]
        for path in args.records
        for line in path.read_text().splitlines()
    }
    assert witnessed == ops, ops - witnessed
    print(json.dumps(dict(counts), sort_keys=True))


if __name__ == "__main__":
    main()
