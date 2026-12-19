//! bela-api integration tests, one module per former test file, linked
//! as one binary (a link per file dominated test build time and disk).
//! Files that need a fresh process (absent providers, process-wide
//! hooks, panic hooks, `process::exit`, tooling-named harnesses) stay
//! separate binaries in `tests/`.
//! `piecewise_partial_integrals` owns process-wide fixture state and
//! stays separate.
mod layout;
mod native_int_limit_host;
mod parse_set_constructors;
