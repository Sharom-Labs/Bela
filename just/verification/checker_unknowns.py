# /// script
# requires-python = ">=3.12"
# ///
"""Summarize the recorded reasons and syntactic input classes of unknown rows."""

import argparse
import json
import re
from collections import Counter
from pathlib import Path

# Names are case-insensitive here only for reporting across the two syntaxes.
CLASSES = {
    "trig/hyperbolic": "sin cos tan sec csc cot sinh cosh tanh sech csch coth sinc",
    "inverse trig/hyperbolic": (
        "asin acos atan acot asec acsc asinh acosh atanh acoth asech acsch atan2 "
        "arcsin arccos arctan arccot arcsec arccsc arcsinh arccosh arctanh arccoth arcsech arccsch"
    ),
    "exp/log": "exp log exp_polar",
    "special": (
        "erf erfc erfi ei si ci li expintegrale expintegralei sinintegral cosintegral "
        "logarithmicintegral fresnels fresnelc airyai airybi elliptic_k elliptick elliptice ellipticf "
        "ellipticpi gamma loggamma digamma polygamma gamma_lower uppergamma factorial beta "
        "zeta lambertw productlog polylog polylog_2 hypergeometric2f1 appellf1 besselj bessely besseli "
        "besselk dirichlet_eta catalan fibonacci harmonic binomial rf ff chebyshevt legendre hermite "
        "laguerre assoc_legendre_1 diracdelta"
    ),
    "piecewise/real utilities": "abs sign re im arg conjugate floor ceiling frac heaviside min max mod",
}
HEAD_CLASS = {head: group for group, names in CLASSES.items() for head in names.split()}
ALGEBRAIC = {
    "add",
    "mul",
    "pow",
    "plus",
    "times",
    "power",
    "rational",
    "sqrt",
    "cbrt",
    "root",
}
TOKEN = re.compile(r"[A-Za-z$][\w$]*\s*[\[(]?")
FULLFORM_CONSTANTS = {
    "Pi",
    "E",
    "I",
    "Infinity",
    "ComplexInfinity",
    "Indeterminate",
    "EulerGamma",
    "GoldenRatio",
}


def syntax(row):
    heads, symbols = set(), set()
    if "desc" in row:
        stack = [row["desc"]]
        while stack:
            tag, *args = stack.pop()
            if tag == "fn":
                heads.add(args[0].lower())
            elif tag == "sym":
                symbols.add(args[0])
            stack.extend(a for a in args if isinstance(a, list))
    else:
        for token in TOKEN.findall(row["source"]):
            tok = token.strip()
            if tok.endswith(("[", "(")):
                heads.add(tok[:-1].strip().lower())
            elif tok not in FULLFORM_CONSTANTS:
                symbols.add(tok)
    groups = {HEAD_CLASS.get(head, "other heads") for head in heads - ALGEBRAIC}
    return groups or {"algebraic/no function heads"}, symbols


def summarize(factor, integrate):
    by_reason = {"factor": Counter(), "integrate": Counter()}
    by_class = {"factor": Counter(), "integrate": Counter()}
    parameters = Counter()
    for operation, path in [("factor", factor), ("integrate", integrate)]:
        for line in path.read_text(encoding="utf-8").splitlines():
            row = json.loads(line)
            if row["kind"] != "unknown":
                continue
            reason = row["reason"]
            by_reason[operation][reason] += 1
            groups, symbols = syntax(row)
            by_class[operation].update((reason, group) for group in groups)
            if operation == "integrate" and symbols - {row["variable"]}:
                parameters[reason] += 1
    return by_reason, by_class, parameters


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("factor", type=Path)
    parser.add_argument("integrate", type=Path)
    args = parser.parse_args()
    reasons, classes, parameters = summarize(args.factor, args.integrate)
    total = reasons["factor"] + reasons["integrate"]
    print(
        "| Recorded reason | Factor | Integrate | Total | Integrate with parameter tokens |"
    )
    print("| --- | ---: | ---: | ---: | ---: |")
    for reason, count in total.most_common():
        print(
            f"| {reason} | {reasons['factor'][reason]} | {reasons['integrate'][reason]} | {count} | {parameters[reason]} |"
        )
    print(
        f"| **Total** | **{reasons['factor'].total()}** | **{reasons['integrate'].total()}** | **{total.total()}** | **{parameters.total()}** |"
    )
    print("\n| Recorded reason | Input class | Factor | Integrate |")
    print("| --- | --- | ---: | ---: |")
    for reason, _ in total.most_common():
        for (r, group), _ in (classes["factor"] + classes["integrate"]).most_common():
            if r == reason:
                print(
                    f"| {reason} | {group} | {classes['factor'][r, group]} | {classes['integrate'][r, group]} |"
                )


if __name__ == "__main__":
    main()
