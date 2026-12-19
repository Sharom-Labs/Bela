"""Complete owned StateSpace models, including model-returning methods."""

from _native_cases_data.physics.control_queries.control_queries import ss

CASES = [
    (
        "StateSpace.append",
        [
            ss("[[1]]", "[[2]]", "[[-1]]", "[[-2]]"),
            ss("[[-1]]", "[[-2]]", "[[1]]", "[[2]]"),
        ],
        {},
    ),
    (
        "StateSpace.append",
        [
            ss("[[0,1],[-2,-3]]", "[[0],[1]]", "[[1,0]]", "[[0]]"),
            ss("[[-1]]", "[[1]]", "[[2]]", "[[1]]"),
        ],
        {},
    ),
]
