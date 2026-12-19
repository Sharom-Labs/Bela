//! The type tables of the C, C++ and Fortran printers (`type_aliases`,
//! `type_mappings`, `type_headers`, ...), and what they decide for the
//! type `real` (the suffixes of the math functions, literals and macros,
//! and the digits Floats print with).
#[allow(unused_imports)]
use bela_codegen::prelude::*;

use super::super::settings::{CodeSettings, TypeMap, TypeTables, lookup};
use super::super::{Class, classes::Family};
use crate::expr::{Context, Expr};
use bela_codegen::CodegenClass;
use bela_codegen::types as cgt;

fn t(name: &str) -> Expr {
    Context::global()
        .codegen_predefined_type(name)
        .expect("a predefined type")
}

/// `Type(name)`, a plain type.
fn plain(name: &str) -> Expr {
    Context::global().codegen_type(CodegenClass::Type, name)
}

fn strs(pairs: &[(&str, &str)]) -> TypeMap<String> {
    pairs.iter().map(|(k, v)| (t(k), v.to_string())).collect()
}

fn sets(pairs: &[(&str, &[&str])]) -> TypeMap<Vec<String>> {
    pairs
        .iter()
        .map(|(k, v)| (t(k), v.iter().map(|s| s.to_string()).collect()))
        .collect()
}

/// The class attributes of a C or C++ printer class.
pub fn c_tables(class: Class) -> TypeTables {
    // CXX11's `type_mappings` extend CXX98's (C89's); its `type_headers`
    // and CXX17's tables are C99's.
    let cxx11 = class == Class::Cxx11;
    let c99 = matches!(class, Class::C99 | Class::C11 | Class::Cxx11 | Class::Cxx17);
    let mut mappings = strs(&[
        ("real", "double"),
        ("intc", "int"),
        ("float32", "float"),
        ("float64", "double"),
        ("integer", "int"),
        ("bool", "bool"),
        ("int8", "int8_t"),
        ("int16", "int16_t"),
        ("int32", "int32_t"),
        ("int64", "int64_t"),
        ("uint8", "int8_t"),
        ("uint16", "int16_t"),
        ("uint32", "int32_t"),
        ("uint64", "int64_t"),
    ]);
    let mut headers = sets(&[
        ("bool", &["stdbool.h"]),
        ("int8", &["stdint.h"]),
        ("int16", &["stdint.h"]),
        ("int32", &["stdint.h"]),
        ("int64", &["stdint.h"]),
        ("uint8", &["stdint.h"]),
        ("uint16", &["stdint.h"]),
        ("uint32", &["stdint.h"]),
        ("uint64", &["stdint.h"]),
    ]);
    if c99 && !cxx11 {
        mappings.extend(strs(&[
            ("complex64", "float complex"),
            ("complex128", "double complex"),
        ]));
    }
    if c99 {
        headers.extend(sets(&[
            ("complex64", &["complex.h"]),
            ("complex128", &["complex.h"]),
        ]));
    }
    if cxx11 {
        // `CXX11CodePrinter.type_mappings`: plain `Type`s mapped to
        // `(name, headers)` tuples.
        for (k, v) in [
            ("int8", "('int8_t', {'cstdint'})"),
            ("int16", "('int16_t', {'cstdint'})"),
            ("int32", "('int32_t', {'cstdint'})"),
            ("int64", "('int64_t', {'cstdint'})"),
            ("uint8", "('uint8_t', {'cstdint'})"),
            ("uint16", "('uint16_t', {'cstdint'})"),
            ("uint32", "('uint32_t', {'cstdint'})"),
            ("uint64", "('uint64_t', {'cstdint'})"),
            ("complex64", "('std::complex<float>', {'complex'})"),
            ("complex128", "('std::complex<double>', {'complex'})"),
            ("bool", "('bool', None)"),
        ] {
            mappings.push((plain(k), v.to_string()));
        }
    }
    TypeTables {
        aliases: vec![
            (t("real"), t("float64")),
            (t("complex"), t("complex128")),
            (t("integer"), t("intc")),
        ],
        mappings,
        headers,
        macros: Vec::new(),
        func_suffixes: strs(&[("float32", "f"), ("float64", ""), ("float80", "l")]),
        literal_suffixes: strs(&[("float32", "F"), ("float64", ""), ("float80", "L")]),
        math_macro_suffixes: strs(&[("float80", "l")]),
        modules: Vec::new(),
    }
}

/// The class attributes of `FCodePrinter`.
pub fn fortran_tables() -> TypeTables {
    TypeTables {
        aliases: vec![
            (t("integer"), t("int32")),
            (t("real"), t("float64")),
            (t("complex"), t("complex128")),
        ],
        mappings: strs(&[
            ("intc", "integer(c_int)"),
            ("float32", "real*4"),
            ("float64", "real*8"),
            ("float80", "real*10"),
            ("complex64", "complex*8"),
            ("complex128", "complex*16"),
            ("int8", "integer*1"),
            ("int16", "integer*2"),
            ("int32", "integer*4"),
            ("int64", "integer*8"),
            ("bool", "logical"),
        ]),
        modules: vec![(t("intc"), vec![("iso_c_binding".into(), "c_int".into())])],
        ..TypeTables::default()
    }
}

/// The class attributes of a printer class with type tables.
pub fn tables(class: Class) -> Option<TypeTables> {
    match class.family() {
        Family::C => Some(c_tables(class)),
        Family::Fortran => Some(fortran_tables()),
        _ => None,
    }
}

/// `alias.decimal_dig` as an integer, remembered per type: it is
/// evaluated numerically (`ceiling((nmant + 1)*log(2)/log(10) + 1)`), and
/// every code printer call reading a C printer's settings needs it.
fn decimal_dig_of(alias: &Expr) -> Option<i64> {
    thread_local! {
        static DIGITS: std::cell::RefCell<std::collections::HashMap<Expr, Option<i64>>> =
            std::cell::RefCell::default();
    }
    if let Some(d) = DIGITS.with(|m| m.borrow().get(alias).copied()) {
        return d;
    }
    let d = cgt::decimal_dig(Context::global(), alias)
        .ok()
        .and_then(|d| {
            d.as_number()
                .and_then(|n| n.as_integer())
                .and_then(|i| i.to_i64())
        });
    DIGITS.with(|m| m.borrow_mut().insert(alias.clone(), d));
    d
}

/// What the tables decide for the type `real`: the suffixes of the math
/// functions (`_get_func_suffix(real)`), the literals and the macros
/// (`_get_math_macro_suffix(real)`), and the `decimal_dig` and
/// `type_macros` of the type `real` is an alias of.
pub fn apply_real(s: &mut CodeSettings) {
    let real = t("real");
    let alias = s.types.alias(&real);
    s.func_suffix = lookup(&s.types.func_suffixes, &alias)
        .cloned()
        .unwrap_or_default();
    s.literal_suffix = lookup(&s.types.literal_suffixes, &alias)
        .cloned()
        .unwrap_or_default();
    let dflt = lookup(&s.types.math_macro_suffixes, &alias)
        .cloned()
        .unwrap_or_default();
    s.macro_suffix = lookup(&s.types.math_macro_suffixes, &real)
        .cloned()
        .unwrap_or(dflt);
    if let Some(d) = decimal_dig_of(&alias) {
        s.decimal_dig = d;
    }
    s.float_macros = lookup(&s.types.macros, &alias).cloned().unwrap_or_default();
}
