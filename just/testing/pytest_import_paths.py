"""Keep repeated repo bootstraps from multiplying import-path searches."""


def compact_checkout_paths(paths, checkout_paths):
    """Keep the first occurrence of each known checkout path, in place.

    Collection imports many helpers that prepend the same directories when
    run as scripts. Keep their latest import precedence without repeatedly
    scanning those directories. Leave all other path entries alone.
    """
    kept = []
    seen = set()
    for entry in paths:
        if isinstance(entry, str) and entry in checkout_paths:
            if entry in seen:
                continue
            seen.add(entry)
        kept.append(entry)
    if len(kept) != len(paths):
        paths[:] = kept
