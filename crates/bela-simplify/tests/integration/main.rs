//! bela-simplify integration tests, one module per former test file, linked
//! as one binary (a link per file dominated test build time and disk).
//! Files that need a fresh process (absent providers, process-wide
//! hooks, panic hooks, `process::exit`, tooling-named harnesses) stay
//! separate binaries in `tests/`.
//! No module here installs subsystems; `hyperexpand_peel` (installs),
//! `s1_uninstalled` and `settings_standalone` (fresh process) stay separate.
mod trace_generator;
