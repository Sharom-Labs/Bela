"""Two fail-closed 1.14 expectations for the adopted Boolean opt-out policy."""

import json
from pathlib import Path

DATA = json.loads(
    (
        Path(__file__).parents[1] / "parsing/data/boolean_parser_expectations.json"
    ).read_text()
)


def boolean_parser_expected(text, options, reference):
    for case in DATA["cases"]:
        if text == case["input"] and options == case["options"]:
            assert reference == case["reference"], (text, options, reference)
            return case["master"]
    return reference
