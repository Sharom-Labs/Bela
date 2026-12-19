# Committed SymPy reference answers

Use `stored_sympy_reference` for new differential fixtures. Give it the actual
SymPy expression and all the named JSON inputs that affect the calculation. The
canonical call hashes to `<first two hex digits>/<full hash>.json`; no test path,
file hash, Python version or platform contributes to the key. Entries larger
than 256 KiB are stored as `.json.gz` with a fixed gzip header; use
`gzip -dc <entry>.json.gz` to inspect the same JSON and provenance. Test code
must calculate its bela result independently on every run.

```python
def test_integer_gcd(stored_sympy_reference):
    import sympy_bela

    a, b = 12, 18

    def refresh():
        import sympy

        return int(sympy.igcd(a, b))

    expected = stored_sympy_reference("sympy.igcd(a, b)", {"a": a, "b": b}, refresh)
    assert sympy_bela.igcd(a, b) == expected
```

The fixture does not call `refresh` in ordinary runs, even in legacy `live`
mode. Missing, malformed and differently versioned entries fail with the exact
refresh command. Use `--reference-mode=refresh` on the selected test only;
review and commit the resulting JSON. Refresh computes each distinct call once
per test run and records SymPy, mpmath, Python, platform and the startup hash
seed. The regular lookup checks the oracle package versions, not the builder's
Python, platform or hash seed.

Choose JSON outputs that preserve everything the test checks (including exact
printed forms or exception types where relevant). If the semantics of the
oracle change, update the expression or its inputs, not just the callback.

`just stored-reference-audit` reports candidates for migrating legacy live
comparisons and the size of the committed store. It is a conservative source
scan, not a ban on testing SymPy's API surface. Legacy comparison helpers still
behave as documented until each caller is migrated.
