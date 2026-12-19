//! The dense polynomial modules of SymPy (`densearith`, `densetools`,
//! `euclidtools`, `sqfreetools`, `factortools`, `rootisolation`): their
//! functions are the shared table's (`bela_native::ops::polys::dense`);
//! each module here registers them.

pub mod arith;
pub mod euclid;
pub mod factor;
pub mod roots;
pub mod sqf;
pub mod tools;
