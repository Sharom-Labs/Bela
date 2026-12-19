"""Verdict from the grader's numerical points (no SymPy import, so the
report can recompute it from stored points when the rule changes)."""

POINTS = 3
SINGULAR = 1e12


def numeric_verdict(report, piecewise):
    """(verdict, reason) from per-region point records.

    - verified: no failing point and at least POINTS passing ones;
    - wrong: failures and no passing point (it matches nowhere), or any
      failure in a Piecewise answer, which asserts every branch;
    - realline: it matches somewhere (a pass at 30 digits at a random point
      means it is right on an open set) but fails at a real point where x,
      the parameters and the integrand value are all real;
    - branch: it matches somewhere and fails only at complex points or
      where the integrand is complex: a principal-branch choice differs;
    - unverifiable: no failure but too few evaluable points.
    """
    # A scaled error beyond 1e12 means F' blew up: a pole or branch point
    # of the answer was hit, not evidence either way.
    points = [
        p
        for r in report
        for p in r["points"]
        if p["verdict"] != "fail" or float(p.get("error", 0)) <= SINGULAR
    ]
    passes = sum(p["verdict"] == "pass" for p in points)
    fails = [p for p in points if p["verdict"] == "fail"]
    if not fails:
        return ("verified" if passes >= POINTS else "unverifiable"), None
    if not passes:
        return "wrong", "matches at no point"
    if piecewise:
        return "wrong", "a Piecewise branch mismatches"
    if any(p.get("real_line") for p in fails):
        return "realline", "mismatch on the real line where the integrand is real"
    return "branch", "mismatch only off the real line or where the integrand is complex"


def final_verdict(graded, result_text=""):
    """Recompute a stored grade with the current rule."""
    if "numeric" not in graded:
        return graded.get("verdict", "unverifiable")
    piecewise = graded.get("piecewise", "Piecewise(" in (result_text or ""))
    verdict, _ = numeric_verdict(graded["numeric"], piecewise)
    if verdict == "unverifiable" and graded.get("symbolic_zero") is True:
        return "verified"
    return verdict
