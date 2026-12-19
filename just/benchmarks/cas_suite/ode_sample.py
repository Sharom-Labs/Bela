"""Report paired ODE cohorts without extrapolating to the full corpus."""

import hashlib
import json
from collections import defaultdict

from .ode_corpus import REPORT, load
from .ode_report import has_verified_family, verified_wrong


def kamke_ids(corpus):
    groups = defaultdict(list)
    for r in corpus:
        if "Kamke" in r["suite"]:
            groups[r["class"]].append(r["id"])
    classes = sorted(groups, key=lambda k: (-len(groups[k]), k))[:32]
    return sorted(
        i
        for k in classes
        for i in sorted(
            groups[k], key=lambda i: hashlib.sha256(f"kamke-2025:{i}".encode()).digest()
        )[:3]
    )


def kamke_chapter(row):
    if "Kamke" not in row["suite"]:
        return None
    section = row["section"]
    if section.startswith("Chapter "):
        number = int(section.split(",", 1)[0].removeprefix("Chapter "))
        return f"Chapter {number}"
    if section == "Abel ODE with constant invariant":
        return "Abel supplement"
    raise ValueError(f"unrecognized Kamke section: {section}")


def kamke_chapter_sample(corpus):
    """Take up to three occurrences per chapter and published class."""
    groups = defaultdict(list)
    for row in corpus:
        chapter = kamke_chapter(row)
        if chapter is not None:
            groups[chapter, row["class"]].append(row["id"])
    return {
        chapter: {
            name: sorted(
                ids,
                key=lambda i: hashlib.sha256(
                    f"kamke-chapters-v1:{i}".encode()
                ).digest(),
            )[:3]
            for (group, name), ids in sorted(groups.items())
            if group == chapter
        }
        for chapter in sorted({chapter for chapter, _ in groups})
    }


def paired(path, corpus):
    pairs = defaultdict(dict)
    sha = hashlib.sha256()
    with path.open("rb") as stream:
        for line in stream:
            sha.update(line)
            row = json.loads(line)
            src = corpus[row["id"]]
            for key in ("source_sha256", "suite", "class", "published", "internal_id"):
                assert src[key] == row[key], (row["id"], key)
            engine = row["engine"]
            assert engine in ("sympy", "sympy_bela") and engine not in pairs[row["id"]]
            if row["solve"].get("returned"):
                assert "series" in row or ("symbolic" in row and "numeric" in row)
            pairs[row["id"]][engine] = row
    incomplete = sorted(i for i, p in pairs.items() if len(p) != 2)
    return {i: p for i, p in pairs.items() if len(p) == 2}, incomplete, sha.hexdigest()


def counts(pairs):
    n = len(pairs)
    result = {"n": n}
    for e in ("sympy", "sympy_bela"):
        rows = [r[e] for r in pairs]
        result[e] = {
            "returned": sum(bool(r["solve"].get("returned")) for r in rows),
            "verified": sum(has_verified_family(r) for r in rows),
            "wrong": sum(verified_wrong(r) for r in rows),
            "parse_errors": sum(r["solve"].get("error_phase") == "parse" for r in rows),
            "timeouts": sum(r["solve"]["status"] == "timeout" for r in rows),
        }
    for system in ("Maple", "Mathematica"):
        published = [
            r["sympy_bela"] for r in pairs if r["sympy_bela"]["published"][system] == "\x13"
        ]
        result[system] = {
            "returned": len(published),
            "gap": sum(not r["solve"].get("returned") for r in published),
            "verified_gap": sum(not has_verified_family(r) for r in published),
        }
    result["either_gap"] = sum(
        not r["sympy_bela"]["solve"].get("returned")
        and any(r["sympy_bela"]["published"][e] == "\x13" for e in ("Maple", "Mathematica"))
        for r in pairs
    )
    return result


def table(summary, first):
    text = [
        f"| {first} | N | SymPy returned / verified | bela returned / verified | Maple returned | Mathematica returned | Gap M / MMA / either | Wrong Py / Rs |",
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for name, c in summary:
        n = c["n"]

        def rate(k, field="returned", c=c, n=n):
            return f"{100 * c[k][field] / n:.1f}%"

        text.append(
            f"| {name.replace('|', '/')} | {n} | {rate('sympy')} / {rate('sympy', 'verified')} | {rate('sympy_bela')} / {rate('sympy_bela', 'verified')} | {rate('Maple')} | {rate('Mathematica')} | {c['Maple']['gap']} / {c['Mathematica']['gap']} / {c['either_gap']} | {c['sympy']['wrong']} / {c['sympy_bela']['wrong']} |"
        )
    return text


def emit_report(paths, out):
    corpus = {p["id"]: p for p in load()}
    text = [
        "# Abbasi ODE benchmark: measured prefix and Kamke supplement",
        "",
        f"Source: Nasser M. Abbasi’s [October 2025 ODE report]({REPORT}index.htm), [methods]({REPORT}indexchapter1.htm), and [published results, Table 2.1]({REPORT}indexchapter2.htm). Maple 2025.1 returned 24,419/25,416 (96.08%); Mathematica 14.3 returned 24,128/25,416 (94.93%) on the **full** published corpus. The cohort tables instead use those engines’ flags on the exact same rows. Neither commercial engine was rerun. The pinned PDF and extracted commands stay local; no redistribution licence was found.",
        "",
        "A local return is an equality or solution list. Verified means an exact whole-family certificate; point agreement and substitution alone do not count. Wrong denotes an exact counterexample or a same-branch symbolic failure and 80-digit-confirmed numeric mismatch. A good branch and bad sibling can coexist. Formal series may return without being verified. Abbasi does not verify his answers; compare his rates with local returns, not verified rates.",
        "",
        "**Gap** is a count of paired occurrences where Maple (M), Mathematica (MMA), or either returned an answer and bela did not. The either column counts each occurrence once. Construction errors and timeouts count as non-returns, not necessarily solver defects. Classes are exact published CAS classification combinations and are ranked by the either gap. Multiple book occurrences remain distinct. Percentages are descriptive, not estimates for all 25,416 problems.",
        "",
    ]
    for index, path in enumerate(paths):
        pairs, incomplete, digest = paired(path, corpus)
        meta = json.loads(path.with_suffix(".run.json").read_text())
        groups, suites = defaultdict(list), defaultdict(list)
        for i, p in pairs.items():
            groups[corpus[i]["class"]].append(p)
            suites[corpus[i]["suite"]].append(p)
        if index == 0:
            assert set(pairs) == set(range(1, len(pairs) + 1))
            title = "Abbasi report prefix"
            detail = "This non-random prefix overrepresents early books. The maintainer stopped the full run; the rest is deferred to CI."
        else:
            assert (
                sorted(pairs)
                == sorted(meta["selected_ids"])
                == kamke_ids(corpus.values())
            )
            title = "Kamke supplement"
            detail = "Three occurrences per class from the 32 most frequent exact Kamke classification combinations, selected by ascending SHA-256 of `kamke-2025:<row ID>`. Small per-class denominators and shorter caps: do not pool with the prefix."
        overall = counts(list(pairs.values()))
        classes = sorted(
            ((k, counts(v)) for k, v in groups.items()),
            key=lambda x: (-x[1]["either_gap"], -x[1]["n"], x[0]),
        )
        text.extend(
            [
                f"## {title}",
                "",
                detail,
                "",
                f"Solve / each check caps: {meta['timeout']:g}s / {meta['verify_timeout_each']:g}s elapsed. SymPy 1.14.0 with FLINT versus bela from `{meta['git_revision']}`. {len(pairs):,} pairs; excluded unpaired row IDs: {incomplete or 'none'}. Raw SHA-256: `{digest}`.",
                "",
                f"Returned / verified counts: SymPy {overall['sympy']['returned']} / {overall['sympy']['verified']}; bela {overall['sympy_bela']['returned']} / {overall['sympy_bela']['verified']}. Parse errors: {overall['sympy']['parse_errors']} / {overall['sympy_bela']['parse_errors']}; solve timeouts: {overall['sympy']['timeouts']} / {overall['sympy_bela']['timeouts']} (SymPy / bela).",
                "",
            ]
        )
        text.extend(table([("Overall", overall)], "Cohort"))
        text.extend(["", "### Classes, ranked by gap", ""])
        text.extend(table(classes, "Published class"))
        text.extend(["", "### Suites", ""])
        text.extend(table([(k, counts(v)) for k, v in sorted(suites.items())], "Suite"))
        text.append("")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(text), encoding="utf-8")
