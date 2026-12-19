"""Keep issue numbers in public text without linking the upstream tracker."""

import re

_TRACKER = rb"(?:https?://)?(?:www\.)?github\.com/sympy/sympy/(?P<kind>issues|pull)"
_TARGET = (
    _TRACKER + rb"(?:/(?P<number>[0-9]+)(?:[/?#][^\s\"'`<>\])}]*)?)?/?"
    rb"(?![\w/-])"
)
MARKDOWN = re.compile(rb"\[[^\]\n]+\]\(" + _TARGET + rb"\)", re.IGNORECASE)
REST = re.compile(rb"`[^`\n]+ <" + _TARGET + rb">`_{1,2}", re.IGNORECASE)
TRACKER = re.compile(_TARGET, re.IGNORECASE)
SHORTHAND = re.compile(rb"(?<![\w/])sympy/sympy#([0-9]+)", re.IGNORECASE)
CONTACT = re.compile(
    rb"(?<![\w.%+-])[\w.%+-]{1,64}@(?!pytest\.)"
    rb"(?:[a-z0-9][a-z0-9-]{0,62}\.)+[a-z]{2,}"
    rb"(?<!\.invalid)(?<!\.example)(?<!\.test)(?![\w-]|\.[a-z0-9])",
    re.IGNORECASE,
)


def _citation(match):
    label = b"SymPy PR" if match["kind"].lower() == b"pull" else b"SymPy issue"
    if number := match["number"]:
        return label + b" " + number
    # Some corpus generators concatenate the issue number onto this prefix.
    return label + b" " if match[0].endswith(b"/") else label + b" tracker"


def plain_citations(data):
    for pattern in (MARKDOWN, REST, TRACKER):
        data = pattern.sub(_citation, data)
    return SHORTHAND.sub(rb"SymPy issue \1", data)


def public_help(text):
    """Apply publication rules before encoding the docstring byte ranges."""
    if text is None:
        return None
    data = plain_citations(text.encode("utf-8"))
    return CONTACT.sub(lambda match: b"[email]".ljust(len(match[0])), data).decode("utf-8")
