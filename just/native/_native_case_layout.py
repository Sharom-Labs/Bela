"""Logical locations for shared Python/C API test cases.

Use API ownership, not file size or migration round, to choose a location.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


# prep-n3: logical path moves do not change the frozen execution schedule.
GROUP_RELOCATIONS = {
    "core": "core/kernel/cases",
    "core_round4": "core/round/cases",
    "expr_builder9": "core/expr_builder/cases",
    "factors5": "core/factors/cases",
    "recursive_call": "core/recursive_call/cases",
    "number_symbol_contract10": "core/number_symbol/cases",
}


def group_for_module(qualified_name: str) -> str:
    """Case group for a canonical SymPy module or operation name."""
    parts = qualified_name.removeprefix("sympy.").split(".")
    area = parts[0]
    module = parts[1] if len(parts) > 1 else ""
    # prep-N5/N13: new cases use the same owner/concept mirrors as moved cases.
    if area in {"physics", "integrals"}:
        concept = module or area
        return f"{area}/{concept}/{concept}"
    if area == "core":
        return "core/kernel/cases"
    if area == "polys":
        if qualified_name.endswith(
            (
                ".Ring.ideal",
                ".Ring.quotient_ring",
                ".PolynomialRingBase.free_module",
                ".QuotientRing.free_module",
            )
        ):
            return "polys/agca"
        dense = {
            "densebasic": "basic",
            "densearith": "arithmetic",
            "densetools": "tools",
            "euclidtools": "euclidean",
            "factortools": "factorization",
            "sqfreetools": "squarefree",
            "rootisolation": "roots",
            "compatibility": "ring_methods",
        }
        if module in dense:
            return f"polys/dense/{dense[module]}"
        if module in {"domains", "agca", "numberfields", "matrices", "polyclasses"}:
            return f"polys/{module}"
        if module in {"rings", "fields"}:
            return "polys/rings"
        if module == "galoistools":
            return "polys/galois"
        if module in {"heuristicgcd", "modulargcd"}:
            return "polys/gcd"
        if module == "subresultants_qq_zz":
            return "polys/subresultants"
        return "polys/polynomials"
    if area == "matrices":
        return (
            "matrices/expressions" if module == "expressions" else "matrices/explicit"
        )
    # Combined owner/module destinations.
    if area in {"assumptions", "logic", "calculus", "series", "solvers", "stats"}:
        return f"{area}/{module or area}"
    if area == "ntheory":
        if module in {"primetest", "generate"}:
            return "ntheory/primes"
        if module in {"factor_", "ecm", "qs"}:
            return "ntheory/factorization"
        if module in {"residue_ntheory", "modular"}:
            return "ntheory/residues"
        return "ntheory/arithmetic"
    return area


# N17a: stable logical case IDs, physically mirrored with their owner.
# Keep case/function/evaluation order independent of physical source moves.
CASE_PATHS = {
    "assoc_doit": "core/operations/assoc_doit",
    "basic_doit": "core/basic/basic_doit",
    "core_class_more4": "core/function/core_class_more4",
    "function_key32": "core/function/function_key32",
    "core_disambiguate4": "core/symbol/core_disambiguate4",
    "core_compositions19": "core/expr/core_compositions19",
    "core_finish4": "core/expr/core_finish4",
    "core_more4": "core/expr/core_more4",
    "core_poly4": "core/expr/core_poly4",
    "core_rel_equals4": "core/expr/core_rel_equals4",
    "core_tail4": "core/expr/core_tail4",
    "core_eval_more4": "core/evalf/core_eval_more4",
    "core_helpers4": "core/evalf/core_helpers4",
    "evalf_mixin10": "core/evalf/evalf_mixin10",
    "derivative_numerical": "core/evalf/derivative_numerical",
    "raw_complex4": "core/evalf/raw_complex4",
    "scaled_zero8": "core/evalf/scaled_zero8",
    "speed_more7": "core/evalf/speed_more7",
    "tier1_evalf": "core/evalf/tier1_evalf",
    "tier1_float_finish": "core/evalf/tier1_float_finish",
    "core_random4": "core/random/core_random4",
    "numeric_verification": "core/random/numeric_verification",
    "core_slim_co2": "core/facts/core_slim_co2",
    "fact_error9": "core/facts/fact_error9",
    "fact_kb9": "core/facts/fact_kb9",
    "cache_object9": "core/cache/cache_object9",
    "default_sort_key": "core/sorting/default_sort_key",
    "ordered": "core/sorting/ordered",
    "dict_accessors": "core/containers/dict_accessors",
    "number_contract10": "core/numbers/number_contract10",
    "numeric_construct34": "core/numbers/numeric_construct34",
    "numeric_identity10": "core/numbers/numeric_identity10",
    "speed_deferred4": "core/numbers/speed_deferred4",
    "tier1_numbers": "core/numbers/tier1_numbers",
    "object_calls": "core/protocols/object_calls",
    "speed7": "core/protocols/speed7",
    "registry9": "core/core/registry9",
    "raw_sum8": "core/add/raw_sum8",
    "unevaluated9": "core/evaluate/unevaluated9",
    "beam_solves7": "physics/continuum_mechanics/beam_solves7",
    "biomechanics_inverse7": "physics/biomechanics/biomechanics_inverse7",
    "optics_deferred": "physics/optics/optics_deferred",
    "boundary9": "logic/lra/boundary9",
    "lra_more4": "logic/lra/lra_more4",
    "bivariate_type": "solvers/bivariate/bivariate_type",
    "linear_programs": "solvers/simplex/linear_programs",
    "medium_classify_sysode": "solvers/ode/medium_classify_sysode",
    "riccati_extra": "solvers/ode/riccati_extra",
    "riccati_head_helpers": "solvers/ode/riccati_head_helpers",
    "crypto": "discrete/crypto/crypto",
    "discrete": "discrete/transforms/discrete",
    "fsm9": "discrete/combinatorics/fsm/fsm9",
    "polycyclic29": "discrete/combinatorics/polycyclic/polycyclic29",
    "subsets19": "discrete/combinatorics/subsets/subsets19",
    "sets": "discrete/sets/sets",
    "sets_more4": "discrete/sets/sets_more4",
    "ddm_lattice": "polys/domainmatrix/ddm_lattice",
    "domain_scalar": "polys/domainmatrix/domain_scalar",
    "eigen_fglm": "polys/domainmatrix/eigen_fglm",
    "poly_fraction_methods7": "polys/fields/poly_fraction_methods7",
    "poly_linear_systems": "polys/solvers/poly_linear_systems",
    "poly_monomial_state7": "polys/monomials/poly_monomial_state7",
    "poly_parent_methods7": "polys/parents/poly_parent_methods7",
    "poly_views": "polys/polytools/poly_views",
    "tier1_poly_finish": "polys/polytools/tier1_poly_finish",
    "external": "ntheory/external/external",
    "function_singular33": "function_classes/singularities/function_singular33",
    "index_structure9": "tensor/structure/index_structure9",
    "integrals_polytopes": "integrals/intpoly/integrals_polytopes",
    "lambda26": "printing/lambdarepr/lambda26",
    "lambdastr30": "printing/lambdarepr/lambdastr30",
    "latex_calculus": "printing/latex/latex_calculus",
    "latex_matrix_rules": "printing/latex/latex_matrix_rules",
    "latex_quantum": "printing/latex/latex_quantum",
    "latex_transformer": "printing/latex/latex_transformer",
    "lie5": "liealgebras/root_system/lie5",
    "lie7": "liealgebras/root_system/lie7",
    "lie8": "liealgebras/root_system/lie8",
    "lie9": "liealgebras/root_system/lie9",
    "lie10": "liealgebras/root_system/lie10",
    "lie11": "liealgebras/root_system/lie11",
    "lie12": "liealgebras/root_system/lie12",
    "lie13": "liealgebras/root_system/lie13",
    "limit_power_helpers": "series/limit_helpers/limit_power_helpers",
    "scalar_analysis_helpers": "series/analysis/scalar_analysis_helpers",
    "ordered_set20": "utilities/iterables/ordered_set20",
    "ordered_set25": "utilities/iterables/ordered_set25",
    "multipledispatch": "codegen/multipledispatch/multipledispatch",
    "strategies": "codegen/strategies/strategies",
    "unify": "codegen/unify/unify",
    "tier1_intervals": "plotting/intervalmath/tier1_intervals",
    "tier1_kerns": "core/sympify/tier1_kerns",
    "matrix_cache9": "matrices/matrix_cache9",
    "matrices_convenience5": "matrices/construction/matrices_convenience5",
    "matrices_mutable": "matrices/construction/matrices_mutable",
    "matrix_entries5": "matrices/construction/matrix_entries5",
    "matrix_select5": "matrices/construction/matrix_select5",
    "matrix_views_more5": "matrices/construction/matrix_views_more5",
    "matrix_graph5": "matrices/algorithms/matrix_graph5",
    "matrix_slice7": "matrices/protocols/matrix_slice7",
    "matrix_function_codec": "matrices/expressions/matrix_function_codec",
    "matrix_refine5": "matrices/expressions/matrix_refine5",
    "matrix_rules5": "matrices/expressions/matrix_rules5",
    "matrix_rules_more5": "matrices/expressions/matrix_rules_more5",
    "matrices/expressions": "matrices/expressions/cases",
    "matrices/more_expr": "matrices/expressions/more_expr",
}


def case_path(group: str) -> str:
    return CASE_PATHS.get(group, group)


def case_group(path: str) -> str:
    return next(
        (group for group, physical in CASE_PATHS.items() if physical == path), path
    )
