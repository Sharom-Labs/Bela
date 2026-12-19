# /// script
# requires-python = ">=3.12"
# ///
"""N19 ratchet: kernel-only native runtime, both lexical and resolved structure.

Run via `just native-base-check`; --cargo checks the actual all-feature graph.
This is deliberately not a LOC budget or a frozen list of forbidden old files.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
NUMERIC = {"num-bigint", "num-integer", "num-rational", "num-traits"}
KINDS = {"dependencies", "dev-dependencies", "build-dependencies"}
REGISTRY_API = {"find", "methods_of", "TABLE", "TableView"}
# Audited kernel vocabulary, not permission to access a core re-export of an
# engine. Core's independent dependency guard enforces its own neutral graph.
KERNEL_MODULES = {
    "assume",
    "cpython",
    "defer_error",
    "display",
    "ext",
    "foreign",
    "hash",
    "indexed",
    "lambda",
    "matrix_data",
    "number",
    "numeric",
    "opaque",
    "order",
    "par",
    "parameters",
    "predicate",
    "python_hash",
    "raw",
    "recursion",
    "traverse",
}
KERNEL_TYPES = {
    "ARGUMENT_INDEX_ERROR",
    "AssocSignature",
    "Compound",
    "Context",
    "Error",
    "EvalfError",
    "Expr",
    "Func",
    "Hints",  # data-only expansion options in the installed service ABI
    "Integer",
    "Node",
    "Number",
    "Options",
    "Result",
    "Special",
    "WeakExpr",
    "take_pending_error",
}
# These are neutral leaf APIs in core, not permission to import their modules.
# The memo profile is scoped evaluation context, not an expression algorithm.
# Function heads and names are metadata; raw replacement and unwind are DAG
# rewriting and scope cleanup, respectively.
KERNEL_LEAVES = {
    "build": r"::memo::profile::(?:sympy|native|current|Profile)",
    "function": r"::FunctionHead",
    "native_names": r"::function",
    "subs": r"::xreplace_raw",
    "unwind": r"::OnDrop",
}


TYPED_AREA = {"GArg", "QArg", "Pict", "PySet", "RandomSource", "physics_data"}


def dependency_tables(value, location=""):
    for key, item in value.items():
        here = f"{location}.{key}" if location else key
        if isinstance(item, dict):
            if key in KINDS:
                yield here, item
            else:
                yield from dependency_tables(item, here)


def audit_manifest(base, workspace):
    errors = []
    declared_core = False
    workspace_deps = workspace.get("workspace", {}).get("dependencies", {})
    for location, dependencies in dependency_tables(base):
        for alias, spec in dependencies.items():
            spec = spec if isinstance(spec, dict) else {"version": spec}
            inherited = workspace_deps.get(alias, {}) if spec.get("workspace") else {}
            inherited = inherited if isinstance(inherited, dict) else {}
            package = spec.get("package", inherited.get("package", alias))
            if package == "bela-core":
                declared_core = declared_core or location == "dependencies"
                if alias != "bela-core":
                    errors.append(
                        f"{location}.{alias}: core must retain its audited canonical crate name"
                    )
            elif (
                package == alias == "bela-native-build"
                and location == "build-dependencies"
                and spec.get("workspace")
            ):
                # Host-only generator; never an engine/runtime dependency.
                continue
            elif package not in NUMERIC:
                errors.append(f"{location}.{alias}: forbidden dependency {package!r}")
            if package in NUMERIC and any(
                key in spec or key in inherited for key in ("path", "git")
            ):
                errors.append(
                    f"{location}.{alias}: numeric dependency must remain a registry crate"
                )
    if not declared_core:
        errors.append("normal dependencies must explicitly retain bela-core")
    return errors


def rust_code(source):
    """Erase comments/string/char literals without erasing lifetimes or tokens.

    Handles nested block comments and Rust raw strings; preserves newlines so
    reports remain useful. Not a regex that mistakes a comment for an import.
    """
    out = []
    i = 0
    while i < len(source):
        start = i
        if source.startswith("//", i):
            end = source.find("\n", i)
            i = len(source) if end < 0 else end
        elif source.startswith("/*", i):
            i += 2
            depth = 1
            while i < len(source) and depth:
                if source.startswith("/*", i):
                    depth += 1
                    i += 2
                elif source.startswith("*/", i):
                    depth -= 1
                    i += 2
                else:
                    i += 1
        elif match := re.match(r'(?:br|r)(#*)"', source[i:]):
            ender = '"' + match[1]
            end = source.find(ender, i + len(match[0]))
            i = len(source) if end < 0 else end + len(ender)
        elif source[i] == '"' or re.match(r"'(?:\\.|[^'\\\n])'", source[i:]):
            quote = source[i]
            i += 1
            while i < len(source):
                if source[i] == "\\":
                    i += 2
                elif source[i] == quote:
                    i += 1
                    break
                else:
                    i += 1
        else:
            out.append(source[i])
            i += 1
            continue
        out.append("".join("\n" if ch == "\n" else " " for ch in source[start:i]))
    return "".join(out)


def audit_source(name, source):
    code = rust_code(source)
    errors = []
    for match in re.finditer(r"\b(bela_[A-Za-z0-9_]+)\b", code):
        if match[1] == "bela_core" or (
            name == "build.rs" and match[1] == "bela_native_build"
        ):
            continue
        errors.append(f"{name}: concrete workspace crate/alias {match[1]}")
    for match in re.finditer(r"\bbela_core\s*::\s*([A-Za-z_][A-Za-z0-9_]*)", code):
        item = match[1]
        if item in KERNEL_MODULES | KERNEL_TYPES:
            continue
        leaf = KERNEL_LEAVES.get(item)
        # Stop at the first non-path separator; a module glob, another
        # associated item, or a merely similar identifier is not a leaf.
        if leaf is not None:
            path = leaf.replace("::", r"\s*::\s*")
            suffix = code[match.end() : match.end() + 256]
            if re.match(path + r"(?![A-Za-z0-9_]|\s*::)", suffix):
                continue
        errors.append(f"{name}: unaudited core module/re-export {item}")
    if (
        re.search(r"\bbela_core\s+as\b", code)
        or re.search(r"\b(?:use|extern\s+crate)\s+(?:::)?\s*bela_core\s*;", code)
        or re.search(r"\bbela_core\s*::\s*\*", code)
    ):
        errors.append(f"{name}: root core alias/glob can hide unaudited re-exports")
    for match in re.finditer(r"\bbela_core\s*::\s*\{", code):
        depth = 1
        cursor = match.end()
        expect_name = True
        while cursor < len(code) and depth:
            ch = code[cursor]
            if ch == "{":
                depth += 1
            elif ch == "}":
                depth -= 1
            elif ch == "," and depth == 1:
                expect_name = True
            elif depth == 1 and expect_name and (ch.isalpha() or ch == "_"):
                token = re.match(r"[A-Za-z_][A-Za-z0-9_]*", code[cursor:])[0]
                if token not in KERNEL_MODULES | KERNEL_TYPES:
                    errors.append(f"{name}: unaudited core import/re-export {token}")
                cursor += len(token)
                expect_name = False
                continue
            elif depth == 1 and ch == "*":
                errors.append(f"{name}: unaudited core glob import")
            cursor += 1
    for match in re.finditer(r"\bops\s*::\s*([A-Za-z_][A-Za-z0-9_]*)", code):
        prefix = code[max(0, match.start() - 12) : match.start()]
        if re.search(r"(?:std|core)\s*::\s*$", prefix):
            continue
        if match[1] not in REGISTRY_API:
            errors.append(f"{name}: concrete operation namespace ops::{match[1]}")
    for match in re.finditer(r"\bops\s*::\s*\{([^}]*)\}", code):
        imported = re.sub(r"\bas\s+[A-Za-z_][A-Za-z0-9_]*", "", match[1])
        names = re.findall(r"\b[A-Za-z_][A-Za-z0-9_]*\b", imported)
        if any(n not in REGISTRY_API for n in names):
            errors.append(f"{name}: concrete operation import {match[0]}")
    for token in TYPED_AREA:
        if re.search(r"\b" + token + r"\b", code):
            errors.append(f"{name}: concrete typed area signature {token}")
    if re.search(r"\bregister_(?:ops|classes|shapes|runtime_extensions)\s*!", code):
        errors.append(
            f"{name}: runtime cannot register mathematical operation/area groups"
        )
    for match in re.finditer(r"\binclude\s*!\s*\(", code):
        depth = 1
        end = match.end()
        while end < len(code) and depth:
            if code[end] == "(":
                depth += 1
            elif code[end] == ")":
                depth -= 1
            end += 1
        body = source[match.start() : end]
        allowed = r'include\s*!\s*\(\s*concat\s*!\s*\(\s*env\s*!\s*\(\s*"OUT_DIR"\s*\)\s*,\s*"/(?:registered_classes|registered_ops_for_tests|registered_runtime_extensions_for_tests)\.rs"\s*,?\s*\)\s*\)'
        if not re.fullmatch(allowed, body, re.DOTALL):
            errors.append(f"{name}: external or unaudited include source")
    for match in re.finditer(r'#\s*\[\s*path\s*=\s*"([^"]+)"\s*\]', source):
        if code[match.start()] != "#":
            continue
        if ".." in Path(match[1]).parts and not (
            name == "src/ops/mod.rs" and match[1] == "../ops_tests.rs"
        ):
            errors.append(f"{name}: external source path {match[1]}")
    return errors


def resolved_graph(root):
    command = [
        "cargo",
        "metadata",
        "--locked",
        "--offline",
        "--all-features",
        "--format-version",
        "1",
    ]
    data = json.loads(
        subprocess.check_output(command, cwd=root, text=True, encoding="utf-8")
    )
    packages = {p["id"]: p for p in data["packages"]}
    base = next(p for p in data["packages"] if p["name"] == "bela-native-base")
    workspace = set(data["workspace_members"])
    node = next(n for n in data["resolve"]["nodes"] if n["id"] == base["id"])
    allowed = {("bela-core", None), ("bela-native-build", "build")}
    edges = {
        (packages[dep["pkg"]]["name"], kind["kind"])
        for dep in node["deps"]
        if dep["pkg"] in workspace
        for kind in dep["dep_kinds"]
    }
    errors = [] if edges == allowed else [f"resolved workspace edges: {edges}"]
    for dep in base["dependencies"]:
        if dep["name"] not in NUMERIC and (dep["name"], dep["kind"]) not in allowed:
            errors.append(f"Cargo resolved a forbidden declared dependency: {dep}")
    generator = next(p for p in packages.values() if p["name"] == "bela-native-build")
    if generator["dependencies"]:
        errors.append("native build helper must remain std-only")
    edges = sorted(edges, key=lambda edge: (edge[0], edge[1] or ""))
    return errors, {
        "command": command,
        "workspace_edges": edges,
        "declared_dependencies": base["dependencies"],
    }


def audit_tree(root, cargo=False):
    base = root / "crates/bela-native-base"
    manifest = tomllib.loads((base / "Cargo.toml").read_text(encoding="utf-8"))
    workspace = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    errors = audit_manifest(manifest, workspace)
    for path in sorted(base.rglob("*.rs")):
        errors.extend(
            audit_source(str(path.relative_to(base)), path.read_text(encoding="utf-8"))
        )
    sources = sorted(
        str(p.relative_to(base / "src/ops")) for p in (base / "src/ops").rglob("*.rs")
    )
    if sources != ["mod.rs"]:
        errors.append(f"base operation sources are not empty: {sources}")
    table = rust_code((base / "src/ops_tests.rs").read_text(encoding="utf-8"))
    if not re.search(
        r"static\s+ARRAY\s*:\s*\[\s*&\s*Op\s*;\s*0\s*\]\s*=\s*\[\s*\]", table
    ):
        errors.append("isolated runtime registry must explicitly be [&Op; 0] = []")
    report = {
        "workspace_allowlist": ["bela-core"],
        "host_build_allowlist": ["bela-native-build"],
        "operation_sources": sources,
    }
    if cargo:
        graph_errors, graph = resolved_graph(root)
        errors.extend(graph_errors)
        report["resolved"] = graph
    return errors, report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cargo", action="store_true")
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    errors, report = audit_tree(ROOT, args.cargo)
    report["errors"] = errors
    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(
            json.dumps(report, indent=2) + "\n", encoding="utf-8", newline="\n"
        )
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(
        "native-base: core-only manifest/source/typed signatures; zero operations"
        + ("; all-feature Cargo graph verified" if args.cargo else "")
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
