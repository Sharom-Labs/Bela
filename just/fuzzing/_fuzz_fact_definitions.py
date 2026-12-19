"""Compare known-fact formulas modulo standard numerical definitions."""

import ast

# See docs/notes/assumptions-27492.md. These are identities of numerical
# predicates, not tautologies over independent propositional atoms.
DEFINITIONS = {
    "complex": {"algebraic", "transcendental"},
    "integer": {"even", "odd"},
    "real": {"negative", "positive", "zero"},
    "nonzero": {"negative", "positive"},
    "nonnegative": {"positive", "zero"},
    "nonpositive": {"negative", "zero"},
    "extended_real": {
        "negative_infinite",
        "negative",
        "positive_infinite",
        "positive",
        "zero",
    },
    "extended_nonzero": {
        "negative_infinite",
        "negative",
        "positive_infinite",
        "positive",
    },
    "extended_positive": {"positive_infinite", "positive"},
    "extended_negative": {"negative_infinite", "negative"},
    "extended_nonnegative": {"positive_infinite", "positive", "zero"},
    "extended_nonpositive": {"negative_infinite", "negative", "zero"},
}


def _call(node, name):
    return (
        isinstance(node, ast.Call)
        and isinstance(node.func, ast.Name)
        and node.func.id == name
        and not node.keywords
    )


def _predicate(node):
    if _call(node, "AppliedPredicate") and len(node.args) == 2:
        pred, arg = node.args
        if (
            isinstance(pred, ast.Attribute)
            and isinstance(pred.value, ast.Name)
            and pred.value.id == "Q"
        ):
            return pred.attr, ast.dump(arg)
    return None


def _is_definition(node):
    if not _call(node, "Equivalent") or len(node.args) != 2:
        return False
    head, body = node.args
    if _call(head, "Or"):
        head, body = body, head
    pred = _predicate(head)
    if pred is None or not _call(body, "Or"):
        return False
    terms = [_predicate(term) for term in body.args]
    name, argument = pred
    members = DEFINITIONS.get(name)
    return members is not None and set(terms) == {(part, argument) for part in members}


def equivalent(results):
    """Compare full conjunctions without executing backend output."""
    forms = set()
    try:
        for status, text in results:
            if status != "ok" or len(text) > 16384:
                return False
            tree = ast.parse(text, mode="eval").body
            if not _call(tree, "And") or not tree.args:
                return False
            forms.add(
                frozenset(
                    ast.dump(clause)
                    for clause in tree.args
                    if not _is_definition(clause)
                )
            )
    except (SyntaxError, ValueError, RecursionError):
        return False
    return len(forms) == 1
