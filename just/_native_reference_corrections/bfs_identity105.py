"""T**8 is exactly I, despite the reference's structural scalar test."""

CORRECTIONS = {
    ("bfs_identity_search", "[[ST('quantum.TGate', 0)], 1, 8]", "{}"): (
        "set()",
        "{GateIdentity(T(0), T(0), T(0), T(0), T(0), T(0), T(0), T(0))}",
        "docs/known-differences/t-eighth-power-identity-search.md",
    ),
}
