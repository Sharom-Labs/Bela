HOMES = {}
MODULE_OPS = {}

MODULE_OPS.update(
    {
        "rationalize": "concrete.guess",
        "find_simple_recurrence_vector": "concrete.guess",
        "find_simple_recurrence": "concrete.guess",
        "guess_generating_function_rational": "concrete.guess",
    }
)

MODULE_OPS.update(
    {
        "deltaproduct": "concrete.delta",
        "deltasummation": "concrete.delta",
        "gosper_sum": "concrete.gosper",
        "gosper_term": "concrete.gosper",
        "gosper_normal": "concrete.gosper",
        "eval_sum": "concrete.summations",
        "eval_sum_direct": "concrete.summations",
        "eval_sum_hyper": "concrete.summations",
        "eval_sum_residue": "concrete.summations",
        "eval_sum_symbolic": "concrete.summations",
        "telescopic": "concrete.summations",
        "telescopic_direct": "concrete.summations",
    }
)
