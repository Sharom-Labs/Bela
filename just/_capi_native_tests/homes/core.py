HOMES = {}
MODULE_OPS = {}

HOMES.update(
    {
        "AssocOp": "core.operations",
        "LatticeOp": "core.operations",
        "One": "core.numbers",
        "clear_cache": "core.cache",
    }
)

HOMES["unchanged"] = "core.expr"

MODULE_OPS.update(
    {
        "bitcount": "core.evalf",
        "fastlog": "core.evalf",
        "complex_accuracy": "core.evalf",
        "check_target": "core.evalf",
        "igcd": "core.intfunc",
        "ilcm": "core.intfunc",
        "igcd_lehmer": "core.intfunc",
        "igcdex": "core.intfunc",
        "integer_nthroot": "core.intfunc",
        "integer_log": "core.intfunc",
        "isqrt": "core.intfunc",
        "num_digits": "core.intfunc",
        "trailing": "core.intfunc",
        "mod_inverse": "core.intfunc",
        "int_valued": "core.numbers",
        "random_complex_number": "core.random",
        "verify_numerically": "core.random",
        "equal_valued": "core.numbers",
        "all_close": "core.numbers",
        "comp": "core.numbers",
        "fuzzy_bool": "core.logic",
        "fuzzy_not": "core.logic",
        "fuzzy_and": "core.logic",
        "fuzzy_or": "core.logic",
        "fuzzy_xor": "core.logic",
        "fuzzy_nand": "core.logic",
        "assumptions": "core.assumptions",
        "common_assumptions": "core.assumptions",
        "check_assumptions": "core.assumptions",
        "failing_assumptions": "core.assumptions",
        "as_property": "core.assumptions",
        "disambiguate": "core.symbol",
        "prod": "core.mul",
        "check_convergence": "core.evalf",
        "evalf_integer": "core.evalf",
        "evalf_rational": "core.evalf",
        "evalf_float": "core.evalf",
        "as_Basic": "core.basic",
        "decompose_power": "core.exprtools",
        "decompose_power_rat": "core.exprtools",
        "expand_2arg": "core.mul",
    }
)

MODULE_OPS.update(
    {
        "iszero": "core.evalf",
        "finalize_complex": "core.evalf",
        "chop_parts": "core.evalf",
        "pure_complex": "core.evalf",
        "evalf_subs": "core.evalf",
        "mpf_norm": "core.numbers",
    }
)

# CO2 retains public carriers; private wire homes are not oracle homes.
HOMES.update({
    'assumptions': 'core.assumptions',
    'common_assumptions': 'core.assumptions',
    '_symbol': 'core.symbol',
    'uniquely_named_symbol': 'core.symbol',
    '_mexpand': 'core.function',
    'func_name': 'core.function',
    '_corem': 'core.expr',
    '_mag': 'core.expr',
    'iterargs': 'core.traversal',
    'iterfreeargs': 'core.traversal',
    'postorder_traversal': 'core.traversal',
    'transitive_closure': 'core.facts',
    'deduce_alpha_implications': 'core.facts',
    'apply_beta_to_alpha_route': 'core.facts',
    'rules_2prereq': 'core.facts',
    '_base_fact': 'core.facts',
    '_as_pair': 'core.facts',
    'Relational': 'core.relational',
    'Equality': 'core.relational',
    'Unequality': 'core.relational',
    '_Inequality': 'core.relational',
    'FactRules': 'core.facts',
    'Prover': 'core.facts',
    'preorder_traversal': 'core.traversal',
})
