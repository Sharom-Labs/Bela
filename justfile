# Local development commands for the public Bela source tree.
set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

export PYTHONUTF8 := "1"
export MPLBACKEND := "Agg"
export SYMPY_GROUND_TYPES := "python"

default:
    @just --list

setup:
    uv run --no-project just/build_tools/setup.py

build-ext:
    uv sync

slots *args:
    uv run --no-project just/slots.py {{args}}

test-rust-target +args:
    uv run --no-project just/slots.py --build -- cargo test {{args}}

test-py-target +args: build-ext
    uv run --no-sync python just/testing/test_python.py {{args}}

# The tests of Bela in SageMath, which has its own Python (see the script).
test-sage *args:
    uv run --no-project just/testing/test_sage.py {{args}}

gen-docstrings *args:
    uv run --no-project just/docs/gen_docstrings.py {{args}}

release-build *args:
    uv run just/release_build.py {{args}}

wasm-wheel:
    uv run just/wasm_wheel.py

wasm-serve *args:
    uv run --no-sync python just/benchmarks/wasm/demo_server.py {{args}}

# Regenerate the local examples; fetching upstream requires --allow-internet.
examples-sync *args:
    uv run --no-sync python just/examples/examples_sync.py {{args}}

# Maintain the evidence index for documented behavioral differences.
gen-known-differences *args:
    uv run --no-sync python just/reference/sympy_bugs.py generate {{args}}

# Make the list of SymPy's bugs, with its counts, from docs/sympy-bugs.json.
gen-sympy-bug-list *args:
    uv run --no-sync python just/reference/sympy_bug_list.py {{args}}

add-known-difference $bug_slug $bug_title="" $bug_evidence="":
    uv run --no-sync python just/reference/sympy_bugs.py add-from-recipe
