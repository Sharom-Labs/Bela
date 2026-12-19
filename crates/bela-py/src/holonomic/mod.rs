//! `sympy.holonomic`: holonomic functions, differential and recurrence
//! operators, and holonomic sequences (`sympy_bela._sympy_bela.holonomic`). The
//! operator algebras and the arithmetic of holonomic functions live in
//! `bela_holonomic`; this module binds them, and keeps the conversions
//! and series steps that still call SymPy functions written in Python.
#![allow(non_snake_case)]

mod convert;
mod errors;
mod py;
mod sequence;
mod util;

pub(crate) use py::register;
