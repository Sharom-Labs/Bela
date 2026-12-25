"""Known difference #514: normalize only reference-side relational display.

Operate on syntax, not evaluation: no algebraic simplification, assumed
facts, commutative sorting, or normalization of actual output. References
and structural forms (`srepr`) stay as recorded. We only mirror the two
intended display changes: reverse a descending comparison, and print a
pure conjunction of ordering links as a chain if every link is on one path.
"""

import ast
import re

_DESCENDING = {ast.Gt: "<", ast.GtE: "<="}
_ASCENDING = {ast.Lt: "<", ast.LtE: "<="}
_ORDER = _DESCENDING | _ASCENDING

# Named diagnostics whose expression occupies the rest of the line.
_SUFFIXES = (
    "cannot determine truth value of Relational: ",
    "did not evaluate to a bool: ",
    "Expression containing Random Variable expected, not ",
    "relationship did not evaluate: ",
)
_HEADER = re.compile(
    r"^(?:Domain|StrictGreaterThan|GreaterThan|StrictLessThan|LessThan): "
)
_LAMBDA_ERROR = re.compile(
    r"^(?P<header>.*(?:Error: )?)(?P<math>Lambda\(.*\))(?P<trailer> takes exactly .+| argument after .+)$"
)
_PLOT_LINE = re.compile(
    r"^(?P<header>\[\d+\]: cartesian line: )(?P<math>.+)(?P<trailer> for \w+ over \(.+\))$"
)
# An unquoted Print format in a CodeBlock is not Python syntax; the
# While guard still has a well-defined expression span on its opening line.
_WHILE_LINE = re.compile(
    r"^(?P<header> *While\()(?P<math>.+)(?P<trailer>, body=CodeBlock\()$"
)


def _math(text):
    try:
        root = ast.parse(text, mode="eval").body
    except (SyntaxError, ValueError, RecursionError):
        return None

    # AST columns are byte offsets. This also handles names such as Greek
    # letters without shifting adjacent, unrelated portions of the message.
    source = text.encode()
    line_offsets = [0]
    for line in source.split(b"\n"):
        line_offsets.append(line_offsets[-1] + len(line) + 1)

    def span(node):
        return (
            line_offsets[node.lineno - 1] + node.col_offset,
            line_offsets[node.end_lineno - 1] + node.end_col_offset,
        )

    def render(node, *, allow_chain=True):
        lo, hi = span(node)
        if (
            isinstance(node, ast.Compare)
            and len(node.ops) == 1
            and type(node.ops[0]) in _DESCENDING
        ):
            edge = order_edge(node)
            return f"{edge[0]} {edge[1]} {edge[2]}"
        conjunction = isinstance(node, ast.BinOp) and isinstance(node.op, ast.BitAnd)
        if conjunction and allow_chain:
            path = chain(node)
            if path is not None:
                return path

        # Reconstruct only spans actually rewritten. Recurse through syntax
        # containers even when the latter have no source span (e.g. keywords).
        edits = []
        pending = list(ast.iter_child_nodes(node))
        while pending:
            child = pending.pop()
            if not hasattr(child, "col_offset"):
                pending.extend(ast.iter_child_nodes(child))
            elif not isinstance(child, ast.Constant):
                a, b = span(child)
                edits.append(
                    (a, b, render(child, allow_chain=not conjunction).encode())
                )
        data = source[lo:hi]
        for a, b, replacement in sorted(edits, reverse=True):
            data = data[: a - lo] + replacement + data[b - lo :]
        return data.decode()

    def operand(node):
        value = render(node)
        if isinstance(node, (ast.Compare, ast.BoolOp, ast.Lambda, ast.IfExp)) or (
            isinstance(node, ast.BinOp)
            and isinstance(node.op, (ast.BitAnd, ast.BitOr, ast.BitXor))
        ):
            return f"({value})"
        return value

    def order_edge(node):
        if not isinstance(node, ast.Compare) or len(node.ops) != 1:
            return None
        op = type(node.ops[0])
        if op not in _ORDER:
            return None
        left, right = operand(node.left), operand(node.comparators[0])
        if op in _DESCENDING:
            left, right = right, left
        return left, _ORDER[op], right

    def chain(node):
        todo = [node]
        outgoing, incoming = {}, set()
        while todo:
            term = todo.pop()
            if isinstance(term, ast.BinOp) and isinstance(term.op, ast.BitAnd):
                todo += [term.left, term.right]
                continue
            edge = order_edge(term)
            if edge is None:
                return None
            left, op, right = edge
            if left in outgoing or right in incoming:
                return None
            outgoing[left] = op, right
            incoming.add(right)
        starts = outgoing.keys() - incoming
        if len(starts) != 1:
            return None
        start = starts.pop()
        parts = [start]
        while start in outgoing:
            op, start = outgoing.pop(start)
            parts += [op, start]
        return " ".join(parts) if not outgoing else None

    if not any(isinstance(n, ast.Compare) for n in ast.walk(root)):
        return text
    lo, hi = span(root)
    return (source[:lo] + render(root).encode() + source[hi:]).decode()


def _line(text):
    if (
        " < " not in text
        and " > " not in text
        and " <= " not in text
        and " >= " not in text
    ):
        return text
    for marker in _SUFFIXES:
        before, separator, expression = text.partition(marker)
        if separator:
            return before + separator + (_math(expression) or expression)
    if match := _HEADER.match(text):
        expression = text[match.end() :]
        return match.group() + (_math(expression) or expression)
    for pattern in (_LAMBDA_ERROR, _PLOT_LINE, _WHILE_LINE):
        if match := pattern.fullmatch(text):
            return (
                match["header"]
                + (_math(match["math"]) or match["math"])
                + match["trailer"]
            )
    return _math(text) or text


def normalize_relational_display(reference):
    """Normalize parsed math fragments in an expected value, keeping leaf types."""
    if isinstance(reference, str):
        if not any(op in reference for op in (" < ", " > ", " <= ", " >= ")):
            return reference
        # Parse a whole multiline constructor first. Only known display or
        # diagnostic fragments are handled when the whole text is not math.
        if "\n" in reference and (block := _math(reference)) is not None:
            return block
        return "\n".join(map(_line, reference.split("\n")))
    if isinstance(reference, tuple):
        return tuple(map(normalize_relational_display, reference))
    if isinstance(reference, list):
        return list(map(normalize_relational_display, reference))
    if isinstance(reference, dict):
        return {k: normalize_relational_display(v) for k, v in reference.items()}
    return reference


def without_real_bounds(reference):
    """Without the bounds that take `n` for a real number in SymPy's text
    (definite-integrals-fail-at-complex-parameters.md)."""
    return re.sub(r"\((\w+) > -oo\) & \(\1 < oo\) & Ne\(\1, 0\)", r"Ne(\1, 0)", reference)


def assert_relational_display(actual, reference, context=None):
    """An exact match wins; on mismatch allow only the reviewed text rewrite."""
    if actual == reference:
        return
    assert actual == normalize_relational_display(reference), context


def assert_structural_and_relational_display(actual, reference):
    """A parity result deliberately carries ``srepr | str``."""
    structure, divider, expected_text = reference.partition(" | ")
    observed_structure, observed_divider, actual_text = actual.partition(" | ")
    assert (observed_structure, observed_divider) == (structure, divider)
    assert_relational_display(actual_text, expected_text)
