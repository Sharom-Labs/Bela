"""Fast checks of the multi-system benchmark: conversions, grading, reporting.

No download, no FriCAS and no bela build needed; SymPy grades synthetic rows.
"""

# Repository paths for directly executed tooling tests.
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[5]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "just"))

import unittest

from just.benchmarks.cas_suite import grade_worker as gw
from just.benchmarks.cas_suite.convert import first_of_list, from_fricas, to_fricas
from just.benchmarks.cas_suite.report import letter, outcome


def graded(integrand, result, optimal=None):
    request = {
        "id": 1,
        "integrand": integrand,
        "variable": "x",
        "result": result,
        "seed": "t",
        "optimal": optimal,
    }
    gw.emit = lambda **_: None  # silence the partial event
    return gw.grade(request)


class Conversions(unittest.TestCase):
    def test_to_fricas(self):
        self.assertEqual(to_fricas("x**(1/2)"), "(x)^((1)/(2))")
        self.assertEqual(to_fricas("exp(E*x)+pi*I"), "(exp((%e)*(x)))+((%pi)*(%i))")
        with self.assertRaises(ValueError):
            to_fricas("hyper((1,),(2,),x)")
        with self.assertRaises(ValueError):
            to_fricas("__import__('os')")

    def test_from_fricas(self):
        self.assertEqual(from_fricas("x^2*pi()"), "x**2*pi")
        self.assertEqual(from_fricas("integral(f(x),x::Symbol)"), "Integral(f(x),x)")
        self.assertEqual(from_fricas("dilog(x)"), "_dilog(x)")
        self.assertEqual(first_of_list("[log(x,y),atan(x)]"), "log(x,y)")
        # FriCAS's incomplete elliptic integrals take sin(phi).
        F = gw.parse_result(from_fricas("ellipticF(1/2,3/10)"), {"x"})
        self.assertLess(abs(F.evalf() - 0.5306368995398674), 1e-12)
        self.assertEqual(to_fricas("elliptic_f(x,m)"), "ellipticF(sin(x),m)")
        self.assertEqual(first_of_list("log(x)"), "log(x)")


class Grading(unittest.TestCase):
    def test_verdicts(self):
        self.assertEqual(graded("x", "x**2/2")["verdict"], "verified")
        self.assertEqual(graded("x", "x**2")["verdict"], "wrong")
        self.assertEqual(graded("x", "Integral(x, x)")["verdict"], "unevaluated")
        self.assertEqual(graded("1/x", "log(Abs(x))")["verdict"], "verified")
        self.assertEqual(graded("Abs(x)", "x**2/2")["verdict"], "realline")
        self.assertEqual(graded("x", "foo(x)")["verdict"], "unverifiable")
        # Correct for |x| < 2/3, wrong in the asserted branch x < -2/3.
        piecewise = (
            "Piecewise((-2*I*x*sqrt(3*x - 2)/9 - 8*I*sqrt(3*x - 2)/27, Abs(x) > 2/3),"
            " (-2*x*sqrt(2 - 3*x)/9 - 8*sqrt(2 - 3*x)/27, True))"
        )
        g = graded("x/(2-3*x)**(1/2)", piecewise)
        self.assertEqual(
            (g["verdict"], g["wrong_reason"]),
            ("wrong", "a Piecewise branch mismatches"),
        )

    def test_numeric_verdict_branch(self):
        ok = {"verdict": "pass"}
        bad = {"verdict": "fail", "real_line": False}
        report = [
            {"region": "x>0", "points": [ok, bad, ok]},
            {"region": "Im x>0", "points": [bad, bad]},
        ]
        self.assertEqual(gw.numeric_verdict(report, False)[0], "branch")
        self.assertEqual(gw.numeric_verdict(report, True)[0], "wrong")
        report[0]["points"] = [bad, bad, bad]
        self.assertEqual(gw.numeric_verdict(report, False)[0], "wrong")


class Reporting(unittest.TestCase):
    def test_grades(self):
        problem = {"integrand": "exp(x**2)"}
        row = {
            "outcome": "verified",
            "graded": graded(
                "exp(x**2)", "sqrt(pi)*erfi(x)/2", "1/2*erfi(x)*pi**(1/2)"
            ),
        }
        self.assertEqual(letter(row, problem), "A")
        row["graded"] = {**row["graded"], "optimal_function_class": 1}
        self.assertEqual(letter(row, problem), "C")
        row["graded"] = {
            **row["graded"],
            "optimal_function_class": 2,
            "optimal_leaf_count": 2,
        }
        self.assertEqual(letter(row, problem), "B")
        self.assertEqual(letter({"outcome": "wrong", "graded": {}}, problem), "F")
        self.assertEqual(outcome({"status": "timeout"}, None), "timeout")
        self.assertEqual(
            outcome({"status": "returned", "unevaluated": True}, None), "unevaluated"
        )


if __name__ == "__main__":
    unittest.main()
