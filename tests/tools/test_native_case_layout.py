"""Logical shared-API case layout, generated outputs and migration appends."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import re
import runpy
import tempfile
import unittest
from collections import Counter
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))
from _capi_native_tests import output as generated_output

import just.capi.gen_capi_native_tests as gen
from just.native import _native_cases, native_migrate
from just.native._native_case_layout import group_for_module


class NativeCaseLayoutTests(unittest.TestCase):
    def test_reviewed_corrections_import_promoted_diffgeom_catalogs(self):
        from importlib import import_module

        corrections = import_module("_native_reference_corrections.diffgeom")
        for name, attribute in (
            ("diffgeom21_base_covar", "_BASE_COVAR_CASES"),
            ("diffgeom21_covar", "_COVAR_CASES"),
        ):
            catalog = import_module(f"_native_cases_data.diffgeom.{name}.cases")
            self.assertIs(getattr(corrections, attribute), catalog.CASES)
        self.assertTrue(corrections.CORRECTIONS)

    def test_python_catalog_imports_resolve_after_relocation(self):
        import ast
        from importlib import import_module

        root = Path(__file__).resolve().parents[2]
        for directory in (
            root / "tests/py",
            root / "just/_native_reference_corrections",
        ):
            for path in sorted(directory.rglob("*.py")):
                for node in ast.walk(ast.parse(path.read_text(encoding="utf-8"))):
                    if not isinstance(node, ast.ImportFrom) or not (
                        node.module or ""
                    ).startswith("_native_cases_data."):
                        continue
                    with self.subTest(
                        path=str(path.relative_to(root)), module=node.module
                    ):
                        module = import_module(node.module)
                        for alias in node.names:
                            if alias.name != "*":
                                self.assertTrue(hasattr(module, alias.name), alias.name)

    def test_catalog_keeps_every_case_and_its_owner(self):
        self.assertEqual(
            len(_native_cases.CASES),
            sum(map(len, _native_cases.GROUPS.values())),
        )
        for group, entries in _native_cases.GROUPS.items():
            self.assertEqual(
                [
                    case
                    for case in _native_cases.CASES
                    if _native_cases.group_for(case[0]) == group
                ],
                entries,
            )
        for group, cases in _native_cases.GROUPS.items():
            self.assertTrue(cases, group)
            for op, _, _ in cases:
                self.assertEqual(_native_cases.group_for(op), group)
        for op, _, _ in gen.CASES:
            self.assertIn(_native_cases.group_for(op), _native_cases.GROUPS)

    def test_appended_cases_do_not_reorder_the_historical_prefix(self):
        groups = {group: list(cases) for group, cases in _native_cases.GROUPS.items()}
        extra = ("new_case", [], {})
        groups["core/kernel/cases"].append(extra)
        groups["new_subsystem"] = [extra]
        ordered = _native_cases.ordered_cases(groups)
        # New tails in several groups may interleave; the frozen historical
        # prefix and the relative order of all existing cases must not move.
        from just.native._native_case_order import PREFIX_ORDER

        size = sum(count for _, count in PREFIX_ORDER)
        self.assertEqual(ordered[:size], _native_cases.CASES[:size])
        self.assertEqual(
            [case for case in ordered if case != extra], _native_cases.CASES
        )
        self.assertEqual(ordered.count(extra), 2)

    def test_explicit_symbolic_numeric_fixtures_use_supported_c_constructors(self):
        self.assertEqual(gen.c_value(gen.E("Rational(1,2)")), 'E("(1)/(2)")')
        self.assertEqual(gen.c_value(gen.E("Rational(-5,3)")), 'E("(-5)/(3)")')
        self.assertEqual(gen.c_value(gen.E("Float(0)")), "EF_(0.0)")
        self.assertEqual(gen.c_value(gen.E("Float(4)")), "EF_(4.0)")
        self.assertEqual(gen.c_value(4.0), "F(4.0)")

    def test_singleton_method_migration_uses_the_actual_class(self):
        for name in (
            "EmptySet.as_relational",
            "UniversalSet.as_relational",
            "Integers.as_relational",
        ):
            method, home, owner = native_migrate.resolve(name)
            self.assertIsInstance(owner, type)
            text, _, _ = native_migrate.descriptor(method, home, owner)
            self.assertIn('pos("self",', text)
            self.assertIn(name, text)

    def test_locations_follow_module_hierarchy(self):
        examples = {
            "sympy.core.sympify.sympify": "core/kernel/cases",
            "sympy.polys.densebasic.dup_strip": "polys/dense/basic",
            "sympy.polys.densearith.dup_add": "polys/dense/arithmetic",
            "sympy.polys.domains.domain.Domain.add": "polys/domains",
            "sympy.polys.domains.ring.Ring.ideal": "polys/agca",
            "sympy.polys.agca.ideals.ModuleImplementedIdeal.is_zero": "polys/agca",
            "sympy.polys.numberfields.utilities.extract_fundamental_discriminant": "polys/numberfields",
            "sympy.matrices.expressions.matmul.MatMul.doit": "matrices/expressions",
            "sympy.matrices.matrixbase.MatrixBase.det": "matrices/explicit",
            "sympy.ntheory.generate.primerange": "ntheory/primes",
            "sympy.ntheory.factor_.factorint": "ntheory/factorization",
            "sympy.assumptions.ask.ask": "assumptions/ask",
            "sympy.logic.boolalg.to_cnf": "logic/boolalg",
            "sympy.calculus.util.continuous_domain": "calculus/util",
            "sympy.series.fourier.fourier_series": "series/fourier",
            "sympy.solvers.solveset.linsolve": "solvers/solveset",
            "sympy.stats.rv.pspace": "stats/rv",
        }
        for home, group in examples.items():
            self.assertEqual(group_for_module(home), group)

    def test_relocated_catalogs_keep_existing_and_seed_ownership(self):
        from just.native._native_case_order import RELOCATED_GROUPS

        for physical, historical in RELOCATED_GROUPS.items():
            self.assertIn(physical, _native_cases.GROUPS)
            self.assertNotIn(historical, _native_cases.GROUPS)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            case = ("ask", [True], {})
            native_migrate.append_cases(
                [case], {"ask": "sympy.assumptions.ask.ask"}, root
            )
            target = root / "assumptions/assumptions.py"
            self.assertEqual(runpy.run_path(str(target))["CASES"], [case])
            self.assertFalse((root / "assumptions/ask.py").exists())
        self.assertEqual(_native_cases.group_for("limit"), "series/series")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            case = ("limit", [1], {})
            native_migrate.append_cases(
                [case], {"limit": "sympy.series.limits.limit"}, root
            )
            target = root / "series/series.py"
            self.assertEqual(runpy.run_path(str(target))["CASES"], [case])
            self.assertFalse((root / "series/limits.py").exists())

    def test_generated_headers_preserve_duplicates_and_group_order(self):
        cases = [
            ("Domain.add", "    /* domain first */"),
            ("sympify", "    /* core */"),
            ("Domain.add", "    /* domain second */"),
            ("Domain.add", "    /* domain second */"),
        ]
        outputs = gen.generated_outputs(cases)
        header = outputs[gen.OUT.parent / "native_ops/polys/domains.h"]
        self.assertTrue(header.startswith("/* Generated"))
        self.assertIn("do not edit", header.splitlines()[0])
        self.assertLess(header.index("domain first"), header.index("domain second"))
        self.assertEqual(header.count("domain second"), 2)
        main = outputs[gen.OUT]
        self.assertIn('#include "native_ops/polys/domains.h"', main)
        self.assertLess(
            main.index("test_native_polys_domains_0,"),
            main.index("test_native_core_kernel_cases_0,"),
        )
        self.assertLess(
            main.index("test_native_core_kernel_cases_0,"),
            main.index("test_native_polys_domains_1,"),
        )
        self.assertIn("callbacks_and_iterators();", main)

    def test_generated_master_invokes_each_function_once(self):
        main = gen.OUT.read_text()
        definitions = []
        for relative in re.findall(r'^#include "(native_ops/[^\"]+)"', main, re.M):
            header = gen.OUT.parent / relative
            self.assertTrue(header.is_file(), relative)
            local = re.findall(
                r"^static void (test_\w+)\(void\)", header.read_text(), re.M
            )
            if relative.endswith(".inc") and not local:
                self.assertFalse(definitions, "harness support must precede cases")
            definitions.extend(local)
        self.assertTrue(definitions)
        self.assertEqual(len(definitions), len(set(definitions)))
        calls = re.findall(r"^\s+(test_\w+),", main, re.M)
        self.assertEqual(Counter(calls), Counter(definitions))

    def test_generated_output_checks_missing_modified_and_stale_headers(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            out = root / "native_ops.c"
            with (
                patch.object(generated_output, "OUT", out),
                patch.object(generated_output, "ROOT", root),
            ):
                outputs = gen.generated_outputs([("sympify", "    /* case */")])
                with self.assertRaises(SystemExit):
                    gen.write_outputs(outputs, check=True)
                gen.write_outputs(outputs, check=False)
                gen.write_outputs(outputs, check=True)
                header = root / "native_ops/core/kernel/cases.h"
                header.write_text("changed")
                with self.assertRaises(SystemExit):
                    gen.write_outputs(outputs, check=True)
                gen.write_outputs(outputs, check=False)
                stale = root / "native_ops/obsolete.h"
                stale.write_text("old generated group")
                with self.assertRaises(SystemExit):
                    gen.write_outputs(outputs, check=True)
                self.assertTrue(stale.exists())
                gen.write_outputs(outputs, check=False)
                self.assertFalse(stale.exists())
                gen.write_outputs(outputs, check=True)

    def test_append_routes_cases_and_supports_existing_loop_based_catalogs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            core = root / "core/kernel/cases.py"
            core.parent.mkdir(parents=True)
            core.write_text(
                "CASES = []\nfor n in (1, 2):\n    CASES.append(('old', [n], {}))\n"
            )
            cases = [("sympify", [3], {}), ("dup_add", [1, 2], {})]
            homes = {
                "sympify": "sympy.core.sympify.sympify",
                "dup_add": "sympy.polys.densearith.dup_add",
            }
            native_migrate.append_cases(cases, homes, root)
            first = core.read_text()
            namespace = runpy.run_path(str(core))
            self.assertEqual(
                namespace["CASES"], [("old", [1], {}), ("old", [2], {}), cases[0]]
            )
            target = root / "polys/dense/arithmetic.py"
            namespace = runpy.run_path(str(target))
            self.assertEqual(namespace["CASES"], [cases[1]])
            native_migrate.append_cases(cases, homes, root)
            self.assertEqual(core.read_text(), first)


if __name__ == "__main__":
    unittest.main()
