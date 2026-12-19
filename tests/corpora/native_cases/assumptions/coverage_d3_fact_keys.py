"""Complete ordered fact-key list and exact binder errors."""

CASES = [
    ("get_known_facts_keys", [], {}),
    ("get_known_facts_keys", [None], {}),
    ("get_known_facts_keys", [1], {}),
    ("get_known_facts_keys", [[]], {}),
    ("get_known_facts_keys", [{}, 1], {}),
    ("get_known_facts_keys", [], {"x": 1}),
    ("get_known_facts_keys", [], {"x": []}),
]
