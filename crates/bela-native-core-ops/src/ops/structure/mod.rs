//! The native expression structure API: heads and arguments, walks,
//! queries (`find`, `find_positions`, `count`, `has`), positions (`at`,
//! `replace_at`), `replace_matching` and the named accessors of
//! positional heads. Design: docs/design/native-api-and-dialects.md,
//! "Expression structure".

pub mod accessors;
pub mod bound_variable;
pub mod edit;
pub mod head;
pub mod nodes;
pub mod query;
pub mod search;
pub mod traversal;
