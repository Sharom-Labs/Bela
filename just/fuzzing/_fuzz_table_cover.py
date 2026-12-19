"""Differential fuzzer, part 10: which shared-table operations it exercises.

``just fuzz --coverage`` lists, per owning module, how many operations of
the shared table (``sympy_bela._sympy_bela._native_ops()``, the operations guarded in
``tests/native_coverage.txt``) each case source reaches:

- *hand-written*: operations the expression/set/matrix/... generators call
  (``HAND_WRITTEN``, kept by hand next to ``_fuzz_gen.OPS``);
- *table*: operations the table source mutates catalog cases of
  (``_fuzz_table``), i.e. every operation with a reviewed case that is not
  excluded;

and why each remaining operation is not fuzzed: no reviewed input case yet,
or an exclusion (plotting, IO, global state, unseeded randomness, ...).
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


from collections import Counter, defaultdict

# Table operations the hand-written generators call (directly or as the
# public function a hand-written operation is). Approximate by design: it
# is the "before" column of the report.
HAND_WRITTEN = """
srepr sstr latex pretty expand simplify factor cancel together apart collect
trigsimp powsimp radsimp simplify_logic to_cnf Basic.subs Basic.xreplace diff
integrate series Expr.series Expr.nseries limit solve solveset N EvalfMixin.evalf
Expr.as_real_imag Basic.free_symbols MatrixBase.det MatrixBase.inv MatrixBase.rref
MatrixBase.eigenvals MatrixBase.charpoly MatrixBase.rank roots gcd div
Poly.factor_list Poly.all_coeffs Poly.coeffs Poly.degree Poly.diff Poly.sqf_list
MatrixBase.adjugate MatrixBase.nullspace MatrixBase.columnspace
MatrixBase.eigenvects MatrixBase.LUdecomposition MatrixBase.echelon_form
MatrixBase.trace MatrixBase.cofactor_matrix MatrixBase.jordan_form
MatrixBase.QRdecomposition MatrixBase.is_diagonalizable MatrixBase.diagonalize
MatrixBase.cholesky MatrixBase.exp MatrixBase.singular_values MatrixBase.rowspace
Poly.as_expr Poly.eval Poly.compose Poly.integrate Union Intersection Complement
Set.contains Set.union Set.intersect Set.measure Set.inf Set.sup Set.boundary
qapply Dagger represent measure_all expand_holonomic expr_to_holonomic
HolonomicFunction.to_expr HolonomicFunction.series laplace_transform
inverse_laplace_transform mellin_transform fourier_transform
inverse_fourier_transform sine_transform cosine_transform polytope_integrate
density cdf E variance P moment sample wicks evaluate_deltas parse_expr
parse_latex parse_mathematica Beam.solve_for_reaction_loads Beam.shear_force
Beam.bending_moment Beam.slope Beam.deflection
""".split()  # noqa: SIM905


def report(verbose: bool = False) -> int:
    from just.fuzzing import _fuzz_table as t
    from just.fuzzing._fuzz_table_run import homes

    table = homes()
    cat = t.catalog()
    rows: dict[str, Counter] = defaultdict(Counter)
    gaps: dict[str, list] = defaultdict(list)
    reasons = Counter()
    for op in sorted(table):
        mod = t.module_of(op, table)
        r = rows[mod]
        r["table ops"] += 1
        if op in HAND_WRITTEN:
            r["before"] += 1
        why = t.excluded(op) or (None if op in cat else "no reviewed input case")
        if why is None:
            r["now"] += 1
            if op in t.borrowed():
                r["borrowed"] += 1
        else:
            reasons[why] += 1
            gaps[mod].append((op, why))
            if op in HAND_WRITTEN:
                r["now"] += 1  # still reached by the hand-written generator
    total = Counter()
    print(
        "before: operations the hand-written generators call; now: also those "
        "the table source mutates cases of\n(borrowed: cases taken from a "
        "function with the same signature)\n"
    )
    print(
        f"{'module':28} {'table ops':>9} {'before':>7} {'now':>6} {'borrowed':>8}  coverage"
    )
    for mod in sorted(rows, key=lambda m: -rows[m]["table ops"]):
        r = rows[mod]
        total.update(r)
        pct = 100 * r["now"] / r["table ops"]
        print(
            f"{mod:28} {r['table ops']:9} {r['before']:7} {r['now']:6} "
            f"{r['borrowed']:8}  {pct:5.1f}%"
        )
    pct = 100 * total["now"] / max(total["table ops"], 1)
    print(
        f"{'total':28} {total['table ops']:9} {total['before']:7} {total['now']:6} "
        f"{total['borrowed']:8}  {pct:5.1f}%"
    )
    print("\nnot fuzzed, by reason:")
    for why, n in reasons.most_common():
        print(f"  {n:5}  {why}")
    print("\nnot fuzzed, by module" + ("" if verbose else " (--verbose lists all)"))
    for mod in sorted(gaps):
        ops = gaps[mod]
        shown = ops if verbose else ops[:6]
        names = ", ".join(f"{op} ({why})" for op, why in shown)
        more = f", ... {len(ops) - len(shown)} more" if len(ops) > len(shown) else ""
        print(f"  {mod}: {names}{more}")
    extra = sorted(set(cat) - set(table))
    if extra:
        print(f"\ncatalog operations not in the table (stale cases?): {len(extra)}")
    return 0
