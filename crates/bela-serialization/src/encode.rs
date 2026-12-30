//! The bytes of one node.

use bela_core::{Compound, Expr, Node, Number, Symbol, matrix_node};
use bela_polys::densebasic::dmp_to_dict;
use bela_polys::domain::Dom;
use bela_polytools::poly::basic::PolyBasicContext as _;
use num_rational::BigRational;

use crate::catalogue::{self, CLASSES, Head};
use crate::error::{Error, Result};
use crate::facts::{write_facts, write_nargs};
use crate::limits::{Budget, GENERATORS, REDUCED_BITS, check_side, dense_length};
use crate::numbers::{is_reduced, write_binary, write_fraction, write_precision};
use crate::polynomials::{Generators, Part, Term, generator_cost, write_domain, write_terms};
use crate::primitives::Output;
use crate::standard_order::has_standard_order;
use crate::value::{Entries, Matrix, Value};

/// The first kind that stands for a class.
pub(crate) const CLASS: u64 = 64;

/// What a node of a file is made from.
#[derive(Clone)]
pub(crate) enum Item {
    Value(Value),
    Domain(Dom),
}

impl From<&Expr> for Item {
    fn from(e: &Expr) -> Self {
        Item::Value(Value::Expr(e.clone()))
    }
}

/// Where the parts of a node go that depend on the rest of the file.
pub(crate) trait Sink {
    /// The kind of an application of a class, with its order mark.
    fn class(&mut self, out: &mut Output, class: usize, order: bool);
    /// Whether a class can have these arguments. Asked once is enough.
    fn fits(&mut self, _class: usize, _args: &[Expr]) -> bool {
        true
    }
    /// The reference to a child. Children come in the order of the layout.
    fn child(&mut self, out: &mut Output, item: Item) -> Result<()>;
}

fn unsupported<T>(what: impl std::fmt::Display) -> Result<T> {
    Err(Error::Unsupported(format!("cannot store {what}")))
}

pub(crate) fn encode(item: &Item, out: &mut Output, sink: &mut dyn Sink) -> Result<()> {
    let value = match item {
        Item::Domain(dom) => {
            out.uint(14);
            return write_domain(out, dom, &mut |out, part| refer(out, sink, part));
        }
        Item::Value(value) => value,
    };
    let list = |kind, items: &[Value], out: &mut Output, sink: &mut dyn Sink| {
        out.uint(kind);
        out.count(items.len());
        items
            .iter()
            .try_for_each(|v| sink.child(out, Item::Value(v.clone())))
    };
    match value {
        Value::Expr(e) => expression(e, out, sink)?,
        Value::Function(head) => {
            if !head.is_undefined() || head.def().is_some() {
                return unsupported(format_args!(
                    "the function {}: it is defined by your program",
                    head.name()
                ));
            }
            out.uint(8);
            out.string(head.name());
            write_facts(out, head.given(), &[]);
            write_nargs(out, head.nargs());
        }
        Value::Matrix(m) => matrix(m, out, sink)?,
        Value::None => out.uint(16),
        Value::Bool(b) => out.uint(17 + u64::from(*b)),
        Value::Int(n) => {
            out.uint(19);
            out.integer(n);
        }
        Value::Float(bits) => {
            out.uint(20);
            out.0.extend_from_slice(&bits.to_le_bytes());
        }
        Value::Complex(re, im) => {
            out.uint(21);
            out.0.extend_from_slice(&re.to_le_bytes());
            out.0.extend_from_slice(&im.to_le_bytes());
        }
        Value::Str(s) => {
            out.uint(22);
            out.string(s);
        }
        Value::Tuple(items) => list(23, items, out, sink)?,
        Value::List(items) => list(24, items, out, sink)?,
        Value::Dict(items) => {
            out.uint(25);
            out.count(items.len());
            for (key, value) in items.iter() {
                sink.child(out, Item::Value(key.clone()))?;
                sink.child(out, Item::Value(value.clone()))?;
            }
        }
        Value::Set(items) => list(26, items, out, sink)?,
        Value::FrozenSet(items) => list(27, items, out, sink)?,
    }
    Ok(())
}

fn refer(out: &mut Output, sink: &mut dyn Sink, part: Part) -> Result<()> {
    sink.child(
        out,
        match part {
            Part::Expr(e) => Item::Value(Value::Expr(e)),
            Part::Domain(dom) => Item::Domain(dom.clone()),
        },
    )
}

fn children<'a>(
    out: &mut Output,
    sink: &mut dyn Sink,
    args: impl ExactSizeIterator<Item = &'a Expr>,
) -> Result<()> {
    out.count(args.len());
    args.into_iter().try_for_each(|a| sink.child(out, a.into()))
}

fn expression(e: &Expr, out: &mut Output, sink: &mut dyn Sink) -> Result<()> {
    let head = match e.node() {
        Node::Number(n) => return number(n, out),
        Node::Symbol(s) => return symbol(s, out, sink),
        Node::Str(s) => {
            out.uint(10);
            out.string(s);
            return Ok(());
        }
        Node::Apply(function, args) => {
            out.uint(9);
            out.count(args.len() + 1);
            sink.child(out, Item::Value(Value::Function(function.clone())))?;
            return args.iter().try_for_each(|a| sink.child(out, a.into()));
        }
        Node::Compound(Compound::Poly | Compound::PurePoly, _) => return polynomial(e, out, sink),
        Node::Compound(..) if matrix_node::is_explicit(e) => return explicit(e, out, sink),
        Node::Opaque(class, _) => {
            return unsupported(format_args!(
                "{}: it is a class that files cannot hold",
                class.name()
            ));
        }
        Node::Add(_) => Head::Add,
        Node::Mul(_) => Head::Mul,
        Node::Pow(_) => Head::Pow,
        Node::Special(s) => Head::Special(*s),
        Node::Func(f, _) => Head::Func(*f),
        Node::Compound(k, _) => Head::Compound(*k),
        _ => return unsupported("this kind of expression yet"),
    };
    let args = bela_core::order::sympy_args(e);
    let private = matches!(e.node(), Node::Compound(_, stored) if stored.len() != args.len());
    let Some(class) = catalogue::of_head(head).filter(|_| !private) else {
        return unsupported(format_args!("a {} yet", bela_core::order::class_name(e)));
    };
    if !sink.fits(class, &args) {
        return unsupported(format_args!(
            "a {} with these arguments",
            CLASSES[class].name
        ));
    }
    let order = has_standard_order(&CLASSES[class], e, &args);
    sink.class(out, class, order);
    children(out, sink, args.iter())
}

fn number(n: &Number, out: &mut Output) -> Result<()> {
    match n {
        Number::Integer(i) => {
            out.uint(1);
            out.integer(&i.to_big());
        }
        Number::Rational(q) => {
            let (p, q) = (q.numer().to_big(), q.denom().to_big());
            if !is_reduced(&p, &q, REDUCED_BITS * REDUCED_BITS) {
                return unsupported("a Rational that is not reduced");
            }
            out.uint(2);
            write_fraction(out, &BigRational::new_raw(p, q));
        }
        Number::Float(x) => {
            out.uint(3);
            write_precision(out, x.prec())?;
            write_binary(out, x.mpf(), x.prec())?;
        }
    }
    Ok(())
}

fn symbol(s: &Symbol, out: &mut Output, sink: &mut dyn Sink) -> Result<()> {
    let name = s.name();
    if let Some(class) = s.subclass() {
        return unsupported(format_args!(
            "the symbol {name:?}: its class {} is not Symbol",
            class.name()
        ));
    }
    if s.declared_domain().is_some() {
        return unsupported(format_args!("the symbol {name:?} yet: it has a domain"));
    }
    if let Some(wild) = s.wild() {
        if !wild.properties.is_empty() {
            return unsupported(format_args!(
                "Wild {name:?}: its properties are Python functions"
            ));
        }
        out.uint(7);
        out.string(name);
        write_facts(out, s.given(), &[]);
        return children(out, sink, wild.exclude.iter());
    }
    if s.is_wild_function() {
        out.uint(11);
        out.string(name);
        write_nargs(out, s.wild_function_nargs());
        return Ok(());
    }
    let (given, own) = (s.given(), s.custom_assumptions());
    if let Some(index) = s.dummy_index() {
        out.uint(6);
        out.string(name);
        out.integer(&index.to_big());
    } else if given.is_empty() && own.is_empty() {
        out.uint(4);
        out.string(name);
        return Ok(());
    } else {
        out.uint(5);
        out.string(name);
    }
    write_facts(out, given, own);
    Ok(())
}

fn polynomial(e: &Expr, out: &mut Output, sink: &mut dyn Sink) -> Result<()> {
    let poly = e
        .context()
        .poly_of_node(e)
        .map_err(|error| Error::Unsupported(format!("cannot store a Poly: {error}")))?;
    if poly.gens.len() > GENERATORS {
        return Err(too_many_generators());
    }
    if poly.gens.iter().any(|g| generator_cost(g).is_none()) {
        return unsupported("a Poly in anything but symbols and simple functions yet");
    }
    if Generators::default().shared(&poly.dom, &poly.gens) {
        return unsupported("a Poly with a generator that its coefficients have too");
    }
    out.uint(13);
    out.flag(matches!(e.node(), Node::Compound(Compound::PurePoly, _)));
    children(out, sink, poly.gens.iter())?;
    sink.child(out, Item::Domain(poly.dom.clone()))?;
    let terms = terms(&poly);
    write_terms(out, &terms, &poly.dom, &mut |out, part| {
        refer(out, sink, part)
    })
}

pub(crate) fn too_many_generators() -> Error {
    Error::Limit(format!(
        "a file cannot hold a Poly with more than {GENERATORS} generators"
    ))
}

fn terms(poly: &bela_polytools::poly::Poly) -> Vec<Term> {
    let mut terms: Vec<Term> = dmp_to_dict(&poly.rep, poly.gens.len() - 1)
        .into_iter()
        .map(|(m, c)| (m.into_iter().map(|e| e as u64).collect(), c))
        .collect();
    terms.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    terms
}

/// An immutable matrix.
fn explicit(e: &Expr, out: &mut Output, sink: &mut dyn Sink) -> Result<()> {
    let args = e.args();
    let size = |e: &Expr| {
        matrix_node::as_int(e)
            .and_then(|n| u64::try_from(n).ok())
            .ok_or_else(|| Error::Unsupported("cannot store a matrix of symbolic size".into()))
    };
    let (rows, columns) = (size(&args[0])?, size(&args[1])?);
    if matrix_node::explicit_kind(e) == Some(false) {
        return dense(0, rows, columns, args[2].args(), out, sink);
    }
    let mut cells = Vec::new();
    for item in args[2].args() {
        let (key, value) = (&item.args()[0], &item.args()[1]);
        cells.push((
            size(&key.args()[0])? * columns + size(&key.args()[1])?,
            value.clone(),
        ));
    }
    cells.sort_unstable_by_key(|(cell, _)| *cell);
    sparse(2, rows, columns, &cells, out, sink)
}

/// A mutable matrix.
fn matrix(m: &Matrix, out: &mut Output, sink: &mut dyn Sink) -> Result<()> {
    let (rows, columns) = (m.rows as u64, m.columns as u64);
    match &m.entries {
        Entries::Dense(entries) => dense(1, rows, columns, entries, out, sink),
        Entries::Sparse(cells) => sparse(3, rows, columns, cells, out, sink),
    }
}

fn dense(
    flavor: u64,
    rows: u64,
    columns: u64,
    entries: &[Expr],
    out: &mut Output,
    sink: &mut dyn Sink,
) -> Result<()> {
    check_side(rows)?;
    check_side(columns)?;
    if rows.checked_mul(columns) != Some(entries.len() as u64) {
        return unsupported("a matrix whose entries don't fill it");
    }
    out.uint(12);
    out.uint(flavor);
    out.uint(rows);
    out.uint(columns);
    entries.iter().try_for_each(|a| sink.child(out, a.into()))
}

fn sparse(
    flavor: u64,
    rows: u64,
    columns: u64,
    cells: &[(u64, Expr)],
    out: &mut Output,
    sink: &mut dyn Sink,
) -> Result<()> {
    out.uint(12);
    out.uint(flavor);
    out.uint(rows);
    out.uint(columns);
    check_side(rows)?;
    check_side(columns)?;
    let stored = |(_, e): &&(u64, Expr)| !e.as_number().is_some_and(is_integer_zero);
    out.count(cells.iter().filter(stored).count());
    let mut next = 0;
    for (cell, entry) in cells.iter().filter(stored) {
        let gap = cell
            .checked_sub(next)
            .ok_or_else(|| Error::Unsupported("cannot store a matrix with a cell twice".into()))?;
        out.uint(gap);
        sink.child(out, entry.into())?;
        next = cell + 1;
    }
    Ok(())
}

pub(crate) fn is_integer_zero(n: &Number) -> bool {
    matches!(n, Number::Integer(i) if i.is_zero())
}

/// Pay for the cells of a matrix or polynomial.
pub(crate) fn charge_cells(budget: &mut Budget, value: &Value) -> Result<()> {
    match value {
        Value::Matrix(m) if matches!(m.entries, Entries::Sparse(_)) => {
            budget.cells((m.rows as u64).saturating_mul(m.columns as u64))
        }
        Value::Expr(e) if matrix_node::explicit_kind(e) == Some(true) => {
            let size = |e: &Expr| matrix_node::as_int(e).map_or(u64::MAX, i64::unsigned_abs);
            budget.cells(size(&e.args()[0]).saturating_mul(size(&e.args()[1])))
        }
        Value::Expr(e)
            if matches!(
                e.node(),
                Node::Compound(Compound::Poly | Compound::PurePoly, _)
            ) =>
        {
            let poly = e
                .context()
                .poly_of_node(e)
                .map_err(|error| Error::Unsupported(error.to_string()))?;
            let terms = terms(&poly);
            let exponents: Vec<&[u64]> = terms.iter().map(|(m, _)| m.as_slice()).collect();
            budget.cells(dense_length(&exponents))
        }
        _ => Ok(()),
    }
}
