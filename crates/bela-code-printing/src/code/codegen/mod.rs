//! The code printers' methods for the classes of `sympy.codegen`
//! (`_print_Assignment`, `_print_Declaration`, `_print_While`, ...), and
//! the type tables of the C and Fortran printers (see [`types`]).
//!
//! Each method is the one of the printer class that defines it (the class
//! [`super::resolve`] finds): `CodePrinter`'s in [`base`], the C and C++
//! printers' in [`c`], `FCodePrinter`'s in [`fortran`] and the Python
//! printers' in [`python`].
//!
//! The output follows SymPy 1.14's printers character for character.
//! Copyright (c) SymPy Development Team, BSD-3-Clause (the printing
//! rules).

mod base;
mod c;
mod fortran;
mod python;
pub mod types;

use super::{Class, CodePrinter, Item, R};
use crate::expr::{Expr, Node};
use bela_codegen::CodegenClass;
use bela_codegen::codegen_class;
use bela_codegen::field;
use bela_codegen::text;

pub(crate) use c::declare_number_const as c_declare_number_const;
pub(crate) use fortran::ffunction as fortran_printmethod;

/// The code node an `Assignment` or `CodeBlock` prints as.
fn as_item(e: &Expr) -> Option<Item> {
    match codegen_class(e)? {
        CodegenClass::Assignment => Some(Item::Assign(
            Box::new(Item::Expr(e.args()[0].clone())),
            Box::new(Item::Expr(e.args()[1].clone())),
        )),
        CodegenClass::CodeBlock => Some(Item::Block(
            e.args().iter().cloned().map(Item::Expr).collect(),
        )),
        _ => None,
    }
}

/// Whether `e` is a node of `sympy.codegen` (a class, or one of its
/// functions).
fn is_codegen(e: &Expr) -> bool {
    codegen_class(e).is_some() || matches!(e.node(), Node::Func(f, _) if f.is_codegen_fn())
}

/// `self._print_<name>(e)` of `class` when it is one of the methods of
/// the codegen classes; None for the other methods.
pub(super) fn call(p: &mut CodePrinter, class: Class, name: &str, e: &Expr) -> Option<R<String>> {
    if !is_codegen(e) {
        return None;
    }
    if matches!(name, "Assignment" | "CodeBlock")
        && let Some(item) = as_item(e)
    {
        return Some(p.call_item(class, name, &item));
    }
    match class {
        Class::Code => base::call(p, name, e),
        Class::C89 | Class::C99 | Class::C11 | Class::CxxBase | Class::Cxx11 => {
            c::call(p, class, name, e)
        }
        Class::Fortran => fortran::call(p, name, e),
        Class::AbstractPython
        | Class::Python
        | Class::NumPy
        | Class::NumExpr
        | Class::Octave
        | Class::R => python::call(p, class, name, e),
        _ => None,
    }
}

/// The field `name` of a codegen node.
fn f<'a>(e: &'a Expr, name: &str) -> &'a Expr {
    field(e, name).unwrap_or_else(|| panic!("a codegen node with the field {name}"))
}

/// `str(s)` of a `String` (or another node).
fn str_of(e: &Expr) -> String {
    match text(e) {
        Some(t) => t.to_string(),
        None => crate::display::to_str(e),
    }
}

/// Whether `e` is `none`.
fn is_none(e: &Expr) -> bool {
    bela_codegen::token::is_none_token(e)
}

/// Whether the node's `attrs` contain an attribute named `name`.
fn has_attr(e: &Expr, name: &str) -> bool {
    field(e, "attrs").is_some_and(|attrs| {
        attrs.args().iter().any(|a| {
            codegen_class(a) == Some(CodegenClass::Attribute)
                && field(a, "name").and_then(text) == Some(name)
                && field(a, "parameters").is_some_and(|p| p.args().is_empty())
        })
    })
}
