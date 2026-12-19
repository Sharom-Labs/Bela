"""Select Stack Overflow questions whose askers report slow SymPy code.

The posts are CC BY-SA: local only. Anything committed names them by post id.
A question qualifies when its title or body says the code is slow, hangs or
never finishes, or asks how to speed it up; the title match ranks first.
"""

from __future__ import annotations

import html
import json
import re
from pathlib import Path

SLOW = re.compile(
    r"\b(?:too slow|very slow|so slow|extremely slow|slow(?:ly|er|ness)?|"
    r"takes? (?:forever|ages|too long|so long|a long time|very long|hours|minutes)|"
    r"taking (?:forever|ages|too long|so long|a long time|hours|minutes)|"
    r"hangs?|hanging|hung|freez(?:e|es|ing)|stuck|"
    r"never (?:finish(?:es)?|ends?|returns?|completes?|terminates?)|"
    r"(?:doesn't|does not|didn't|did not|won't) (?:finish|terminate|end|return)|"
    r"runs? forever|running forever|infinite loop|time ?out|timed out|"
    r"speed(?:ing)? (?:it )?up|faster|performance|computation(?:al)? time|"
    r"running time|run ?time|efficient(?:ly)?|optimi[sz]e)\b",
    re.IGNORECASE,
)
STRONG = re.compile(
    r"\b(?:slow|forever|hangs?|hanging|never (?:finish|end|return|complete)|"
    r"takes? (?:too long|hours|minutes|ages)|speed(?:ing)? (?:it )?up|freez|stuck)",
    re.IGNORECASE,
)


def text_of(body: str) -> str:
    """Prose only: drop code blocks, then tags."""
    body = re.sub(r"<pre[^>]*>.*?</pre>", " ", body, flags=re.DOTALL)
    body = re.sub(r"<code>.*?</code>", " ", body, flags=re.DOTALL)
    return html.unescape(re.sub(r"<[^>]+>", " ", body))


def select(questions: Path, corpus_ids: set[str]):
    rows = []
    with questions.open(encoding="utf-8") as stream:
        for line in stream:
            q = json.loads(line)
            ident = f"stackoverflow:q{q['question_id']}"
            if ident not in corpus_ids:
                continue
            title = html.unescape(q.get("title", ""))
            prose = text_of(q.get("body", ""))
            title_hit = STRONG.search(title) or SLOW.search(title)
            body_hits = STRONG.findall(prose)
            if not (title_hit or body_hits):
                continue
            rank = 2 if title_hit and STRONG.search(title) else 1 if title_hit else 0
            rows.append(
                {
                    "id": ident,
                    "rank": rank,
                    "phrases": sorted({m.lower() for m in body_hits})[:6]
                    + ([title_hit.group(0).lower()] if title_hit else []),
                    "score": q.get("score"),
                }
            )
    rows.sort(key=lambda r: (-r["rank"], r["id"]))
    return rows
