"""Docstring generation rules, without importing SymPy or regenerating tables."""

# Repository paths for directly executed tooling scripts.
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


from just.docs import gen_docstrings as gen


def test_rust_literal_preserves_rst_without_git_whitespace_errors():
    text = gen.literal('Title\n=======\ntrailing  \n"quoted"\\path\n')
    assert "\n\\u{3d}======" in text
    assert "trailing\\u{20}\\u{20}\n" in text
    assert '\\"quoted\\"\\\\path' in text


def test_docstring_byte_ranges_preserve_text_and_none():
    data = gen.payload({"d": "é\n ", "c": None, "b": "", "a": "é\n "})
    assert data[0] == 0
    assert struct.unpack_from("<I", data, 1) == (4,)
    rows = list(struct.iter_unpack("<IIII", data[5:69]))
    assert rows == [(0, 1, 1, 4), (5, 1, 6, 0), (6, 1, 0, 2**32 - 1), (7, 1, 1, 4)]
    assert data[69:] == "aé\n bcd".encode()


def test_generated_package_paths_keep_metadata_at_root(monkeypatch):
    monkeypatch.setattr(
        gen, "collect", lambda: ({"sympy.core.example": "example"}, {}, {}, set())
    )
    monkeypatch.setattr(gen, "rustfmt", lambda text: text)
    monkeypatch.setattr(gen, "native_references", lambda: set())
    files, _ = gen.generate()
    assert set(files) == {"core/mod.rs", "core/text.bin", "mod.rs", "aliases.rs", "modules.rs", "modules.bin"}
    assert b"mod core;" in files["mod.rs"]
    assert files["core/text.bin"].endswith(b"sympy.core.exampleexample")


def test_recursive_output_write_cleanup_and_freshness(tmp_path, monkeypatch):
    import pytest

    out = tmp_path / "table"
    (out / "stale" / "nested").mkdir(parents=True)
    (out / "core.rs").write_text("old flat table")
    (out / "stale" / "nested" / "mod.rs").write_text("stale table")
    files = {"mod.rs": b"index", "core/mod.rs": b"core", "polys/mod.rs": b"polys", "core/text.bin": b"\0data"}
    monkeypatch.setattr(gen, "ROOT", tmp_path)
    monkeypatch.setattr(gen, "OUT", out)
    monkeypatch.setattr(gen, "generate", lambda: (files, (2, 0, 0, 9)))
    monkeypatch.setattr(gen.sys, "argv", ["gen_docstrings.py"])
    gen.main()
    assert not (out / "core.rs").exists()
    assert not (out / "stale").exists()
    assert {p.relative_to(out).as_posix(): p.read_bytes() for p in out.rglob("*") if p.is_file()} == files
    monkeypatch.setattr(gen.sys, "argv", ["gen_docstrings.py", "--check"])
    gen.main()
    (out / "core" / "text.bin").write_bytes(b"\0changed")
    with pytest.raises(SystemExit, match="is stale"):
        gen.main()
