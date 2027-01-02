# Set up and test

## Set up a checkout

Install Git, stable Rust, `uv`, `just`, and Python 3.12 or newer for development. Install Xcode Command Line Tools on macOS, your distribution’s C/C++ development tools on Linux, or Visual Studio Build Tools with the Windows SDK on Windows. On Windows, use the Rust MSVC toolchain in Developer PowerShell.

Clone this repository, then run from its root:

```sh
just setup
```

`just setup` builds the editable Python extension and installs development dependencies into `.venv`. Initial setup may need to fetch dependencies; the dialect works offline. To use only already cached dependencies, set `UV_OFFLINE=1` and `CARGO_NET_OFFLINE=true` before running the recipes. Keep build outputs separate for different source trees.

## Choose the smallest useful test run

Run the focused suites affected by a change, for example:

```sh
just test-rust-target -p bela-polys --lib
just test-py-target tests/py/package -n 0
```

A full run, as before a release, is `just test-py-target tests/py --slow`: only `--slow` includes the tests of SymPy itself that sympy-Bela must pass.

See [CONTRIBUTING.md](../../CONTRIBUTING.md) for how to submit the change.
