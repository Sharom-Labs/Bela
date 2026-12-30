//! Values as a file.
//!
//! The nodes of a value are walked depth first with a stack of our own, in
//! the order of their layout, and numbered when they are finished.

use std::collections::HashMap;
use std::sync::Arc;

use bela_core::{Compound, Node};
use sha2::{Digest as _, Sha256};

use crate::catalogue::CLASSES;
use crate::encode::{CLASS, Item, Sink, charge_cells, encode};
use crate::error::{Error, Result};
use crate::header;
use crate::keys::check_different;
use crate::limits::{Budget, Hashes, Nesting, charge_interning, check_containers};
use crate::polynomials::generator_cost;
use crate::primitives::Output;
use crate::renaming::Costs;
use crate::shapes::{self, Known};
use crate::value::{Value, Values};

/// The file that holds `values`.
pub fn write(values: &Values) -> Result<Vec<u8>> {
    write_within(values, Budget::new())
}

pub(crate) fn write_within(values: &Values, budget: Budget) -> Result<Vec<u8>> {
    bela_matrices::install();
    let mut writer = Writer::new(budget);
    let mut end = Output::default();
    match values {
        Values::Single(value) => {
            let number = writer.add(value, "")?;
            end.uint(0);
            end.uint(number);
        }
        Values::Named(named) => {
            header::check_names(named.iter().map(|(name, _)| name.as_str()))
                .map_err(|_| Error::Limit("names must be different and not empty".into()))?;
            end.uint(1);
            end.count(named.len());
            for (name, value) in named {
                let number = writer.add(value, name)?;
                end.string(name);
                end.uint(number);
            }
        }
    }
    writer.check_expressions()?;
    let rows = writer
        .rows
        .iter()
        .map(|&(class, order)| (&CLASSES[class], order));
    Ok(header::assemble(
        rows,
        writer.nesting.len(),
        &writer.nodes.0,
        &end.0,
    ))
}

/// What makes two occurrences one object, as far as an address tells.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Identity {
    Expr(usize),
    Function(u64),
    Object(usize),
}

fn identity(item: &Item) -> Option<Identity> {
    let Item::Value(value) = item else {
        return None;
    };
    match value {
        Value::Expr(e) => Some(Identity::Expr(e.id())),
        Value::Function(head) => Some(Identity::Function(head.id())),
        Value::Matrix(m) => Some(Identity::Object(Arc::as_ptr(m) as usize)),
        Value::Tuple(items) | Value::List(items) | Value::Set(items) | Value::FrozenSet(items) => {
            Some(Identity::Object(items.address()))
        }
        Value::Dict(items) => Some(Identity::Object(items.address())),
        _ => None,
    }
}

fn is_mutable(item: &Item) -> bool {
    matches!(
        item,
        Item::Value(Value::Matrix(_) | Value::List(_) | Value::Dict(_) | Value::Set(_))
    )
}

/// Results by identity. The items are kept, so that no address is used again.
struct Memo<R> {
    results: HashMap<Identity, (R, Item)>,
    known: Known,
}

impl<R> Default for Memo<R> {
    fn default() -> Self {
        Memo {
            results: HashMap::new(),
            known: Known::default(),
        }
    }
}

impl<R: Copy> Memo<R> {
    fn get(&self, item: &Item) -> Option<R> {
        self.results.get(&identity(item)?).map(|(r, _)| *r)
    }

    fn insert(&mut self, item: &Item, r: R) {
        if let Some(id) = identity(item) {
            self.results.insert(id, (r, item.clone()));
        }
    }
}

struct Frame<R> {
    item: Item,
    children: Vec<Item>,
    done: Vec<R>,
}

/// Finds the children of a node, and whether it can have them.
struct Children<'a> {
    items: Vec<Item>,
    known: &'a mut Known,
}

impl Sink for Children<'_> {
    fn class(&mut self, _: &mut Output, _: usize, _: bool) {}

    fn fits(&mut self, class: usize, args: &[bela_core::Expr]) -> bool {
        shapes::fits(&CLASSES[class], args, self.known)
    }

    fn child(&mut self, _: &mut Output, item: Item) -> Result<()> {
        self.items.push(item);
        Ok(())
    }
}

/// Call `finish` for `root` and everything below it, children first.
fn walk<R: Copy>(
    root: Item,
    name: &str,
    memo: &mut Memo<R>,
    mut sort: impl FnMut(&Item, &mut Vec<Item>) -> Result<()>,
    mut finish: impl FnMut(&Item, &[Item], &[R]) -> Result<R>,
) -> Result<R> {
    let mut frame = |item: Item, known: &mut Known| {
        let mut children = Children {
            items: Vec::new(),
            known,
        };
        encode(&item, &mut Output::default(), &mut children)?;
        sort(&item, &mut children.items)?;
        Ok(Frame {
            item,
            children: children.items,
            done: Vec::new(),
        })
    };
    if let Some(r) = memo.get(&root) {
        return Ok(r);
    }
    let mut stack =
        vec![frame(root, &mut memo.known).map_err(|e| at(e, name, &[] as &[Frame<R>]))?];
    loop {
        let top = stack.last_mut().expect("not empty");
        if let Some(child) = top.children.get(top.done.len()) {
            if let Some(r) = memo.get(child) {
                top.done.push(r);
            } else {
                let next =
                    frame(child.clone(), &mut memo.known).map_err(|e| at(e, name, &stack))?;
                stack.push(next);
            }
            continue;
        }
        let r = match finish(&top.item, &top.children, &top.done) {
            Ok(r) => r,
            Err(error) => return Err(at(error, name, &stack[..stack.len() - 1])),
        };
        memo.insert(&top.item, r);
        stack.pop();
        match stack.last_mut() {
            Some(parent) => parent.done.push(r),
            None => return Ok(r),
        }
    }
}

/// Say where in the value the object is that can't be stored.
fn at<R>(error: Error, name: &str, stack: &[Frame<R>]) -> Error {
    /// More steps than this don't help anybody.
    const STEPS: usize = 12;
    let Error::Unsupported(what) = error else {
        return error;
    };
    let mut path = name.to_string();
    for frame in stack.iter().take(STEPS) {
        let i = frame.done.len();
        path += &match &frame.item {
            Item::Value(Value::Expr(e)) => match e.node() {
                // The function comes first.
                Node::Apply(..) if i > 0 => format!(".args[{}]", i - 1),
                _ => format!(".args[{i}]"),
            },
            Item::Value(Value::Dict(items)) if i % 2 == 1 => match &items[i / 2].0 {
                Value::Str(key) => format!("[{key:?}]"),
                _ => format!(".values()[{}]", i / 2),
            },
            Item::Value(Value::Dict(_)) => format!(".keys()[{}]", i / 2),
            _ => format!("[{i}]"),
        };
    }
    if stack.len() > STEPS {
        path += "...";
    }
    if path.is_empty() {
        return Error::Unsupported(what);
    }
    Error::Unsupported(format!("{what} (at {})", path.trim_start_matches('.')))
}

type Fingerprint = [u8; 16];

/// Writes what the children gave in place of their references.
struct Finished<'a, R> {
    done: std::slice::Iter<'a, R>,
    child: fn(&mut Output, &R),
    class: &'a mut dyn FnMut(&mut Output, usize, bool),
}

impl<R> Sink for Finished<'_, R> {
    fn class(&mut self, out: &mut Output, class: usize, order: bool) {
        (self.class)(out, class, order);
    }

    fn child(&mut self, out: &mut Output, _: Item) -> Result<()> {
        (self.child)(out, self.done.next().expect("one for each child"));
        Ok(())
    }
}

struct Writer {
    nodes: Output,
    /// For each node.
    nesting: Vec<Nesting>,
    numbers: Memo<u64>,
    /// Nodes that may stand for every object with the same content.
    contents: HashMap<Vec<u8>, u64>,
    fingerprints: Memo<Fingerprint>,
    rows: Vec<(usize, bool)>,
    row_numbers: HashMap<(usize, bool), u64>,
    expressions: Vec<bela_core::Expr>,
    budget: Budget,
    renamed: Costs,
}

impl Writer {
    fn new(budget: Budget) -> Self {
        Writer {
            nodes: Output::default(),
            nesting: Vec::new(),
            numbers: Memo::default(),
            contents: HashMap::new(),
            fingerprints: Memo::default(),
            rows: Vec::new(),
            row_numbers: HashMap::new(),
            expressions: Vec::new(),
            budget,
            renamed: Costs::default(),
        }
    }

    /// The number of the node of `value`.
    fn add(&mut self, value: &Value, name: &str) -> Result<u64> {
        let Writer {
            nodes,
            nesting,
            numbers,
            contents,
            fingerprints,
            rows,
            row_numbers,
            expressions,
            budget,
            renamed,
        } = self;
        let mut class = |out: &mut Output, class: usize, order: bool| {
            let number = *row_numbers.entry((class, order)).or_insert_with(|| {
                rows.push((class, order));
                rows.len() as u64 - 1
            });
            out.uint(CLASS + number);
        };
        walk(
            Item::Value(value.clone()),
            name,
            numbers,
            |item, children| sort_elements(item, children, name, fingerprints),
            |item, children, done| {
                let mut out = Output::default();
                // The elements of a set come in the order of `children`.
                encode(
                    item,
                    &mut out,
                    &mut Finished {
                        done: done.iter(),
                        child: |out, number| out.uint(*number),
                        class: &mut class,
                    },
                )?;
                let mutable = is_mutable(item);
                if !mutable && let Some(number) = contents.get(&out.0) {
                    return Ok(*number);
                }
                let inside = nesting_of(item, done, nesting);
                check_containers(inside.depth)?;
                check_keys(item, done, nesting, budget)?;
                check_node(item, children, done, budget, renamed)?;
                if let Item::Value(Value::Expr(e)) = item {
                    expressions.push(e.clone());
                }
                nodes.0.extend_from_slice(&out.0);
                let number = nesting.len() as u64;
                nesting.push(inside);
                if !mutable {
                    contents.insert(out.0, number);
                }
                Ok(number)
            },
        )
    }

    /// The reader's check of the hashes, which needs the number of nodes.
    fn check_expressions(&self) -> Result<()> {
        let mut hashes = Hashes::new(self.nesting.len());
        self.expressions.iter().try_for_each(|e| hashes.add(e))
    }
}

fn nesting_of(item: &Item, done: &[u64], nesting: &[Nesting]) -> Nesting {
    match item {
        Item::Value(
            Value::Tuple(_) | Value::List(_) | Value::Dict(_) | Value::Set(_) | Value::FrozenSet(_),
        ) => done
            .iter()
            .fold(Nesting::CONTAINER, |all, n| all.with(nesting[*n as usize])),
        _ => Nesting::NONE,
    }
}

/// What the keys of a dict and the elements of a set cost to hash.
fn check_keys(item: &Item, done: &[u64], nesting: &[Nesting], budget: &mut Budget) -> Result<()> {
    let step = match item {
        // Keys and values take turns.
        Item::Value(Value::Dict(_)) => 2,
        Item::Value(Value::Set(_) | Value::FrozenSet(_)) => 1,
        _ => return Ok(()),
    };
    (done.iter().step_by(step)).try_for_each(|n| budget.key(nesting[*n as usize].size))
}

/// What the reader checks about a node besides its layout.
fn check_node(
    item: &Item,
    children: &[Item],
    done: &[u64],
    budget: &mut Budget,
    renamed: &mut Costs,
) -> Result<()> {
    let generators = |budget: &mut Budget| {
        // All expressions that polynomials and domains refer to.
        children.iter().try_for_each(|child| match child {
            Item::Value(Value::Expr(e)) => budget.walk(generator_cost(e).unwrap_or(0)),
            _ => Ok(()),
        })
    };
    let Item::Value(value) = item else {
        return generators(budget);
    };
    charge_cells(budget, value)?;
    let step = match value {
        Value::Expr(e) => {
            if let Node::Compound(Compound::Subs, args) = e.node() {
                let cost = renamed
                    .of(args)
                    .map_err(|what| Error::Unsupported(format!("cannot store {what} yet")))?;
                budget.walk(cost.nodes)?;
                renamed.insert(e.clone(), cost);
            } else if let Node::Compound(Compound::Poly | Compound::PurePoly, _) = e.node() {
                generators(budget)?;
            } else if let Node::Compound(class, args) = e.node() {
                charge_interning(budget, *class, args)?;
            }
            return Ok(());
        }
        Value::Set(_) | Value::FrozenSet(_) => 1,
        Value::Dict(_) => 2,
        _ => return Ok(()),
    };
    let keys = children.iter().zip(done).step_by(step);
    check_different(keys.filter_map(|(child, number)| match child {
        Item::Value(value) => Some((value, *number)),
        Item::Domain(_) => None,
    }))
}

/// Sets have no order: their elements are written in that of a fingerprint
/// of their content, so that equal sets give the same bytes.
fn sort_elements(
    item: &Item,
    children: &mut Vec<Item>,
    name: &str,
    fingerprints: &mut Memo<Fingerprint>,
) -> Result<()> {
    if !matches!(item, Item::Value(Value::Set(_) | Value::FrozenSet(_))) {
        return Ok(());
    }
    let mut keyed = Vec::with_capacity(children.len());
    for child in children.drain(..) {
        let print = walk(
            child.clone(),
            name,
            fingerprints,
            |_, _| Ok(()),
            |item, _, done| fingerprint(item, done),
        )?;
        keyed.push((print, child));
    }
    keyed.sort_by_key(|(print, _)| *print);
    children.extend(keyed.into_iter().map(|(_, child)| child));
    Ok(())
}

fn fingerprint(item: &Item, done: &[Fingerprint]) -> Result<Fingerprint> {
    let mut done = done.to_vec();
    if matches!(item, Item::Value(Value::Set(_) | Value::FrozenSet(_))) {
        done.sort_unstable();
    }
    let mut out = Output::default();
    encode(
        item,
        &mut out,
        &mut Finished {
            done: done.iter(),
            child: |out, print: &Fingerprint| out.0.extend_from_slice(print),
            class: &mut |out, class, order| {
                out.string(CLASSES[class].name);
                out.uint(CLASSES[class].revision);
                out.flag(order);
            },
        },
    )?;
    let hash = Sha256::digest(&out.0);
    Ok(std::array::from_fn(|i| hash[i]))
}
