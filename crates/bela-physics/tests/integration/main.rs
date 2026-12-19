//! bela-physics integration tests, one module per former test file, linked
//! as one binary (a link per file dominated test build time and disk).
//! Files that need a fresh process (absent providers, process-wide
//! hooks, panic hooks, `process::exit`, tooling-named harnesses) stay
//! separate binaries in `tests/`.
//! No module here installs subsystems; `units_dimension_30133`, which does,
//! stays separate.
mod constants;
mod recognition;
mod units_prefixes_30133;
mod wigner_27974;
