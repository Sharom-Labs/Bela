//! A file as values.
//!
//! One loop over the nodes: children come before parents, so that nothing
//! here is recursive but the coefficients of nested polynomial rings.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use bela_core::function::FunctionHead;
use bela_core::matrix_data::Matrix as Dense;
use bela_core::order::NodeCounts;
use bela_core::{Compound, Context, Expr, Float, Integer, Node, Number, matrix_node};
use bela_polys::densebasic::dmp_from_dict;
use bela_polys::domain::Dom;
use bela_polytools::poly::Poly;
use bela_polytools::poly::basic::PolyBasicContext as _;

use crate::catalogue::{CLASSES, Head};
use crate::encode::{CLASS, is_integer_zero, too_many_generators};
use crate::error::{Error, Result};
use crate::facts::{read_facts, read_nargs};
use crate::header::{self, Row};
use crate::keys::check_different;
use crate::limits::{
    Budget, GENERATORS, Hashes, Nesting, charge_interning, check_containers, check_side,
    dense_length,
};
use crate::numbers::{read_binary, read_fraction, read_precision};
use crate::polynomials::{
    Defined, Generators, machine_exponents, read_domain, read_generators, read_terms,
    repeated_generator,
};
use crate::primitives::Input;
use crate::renaming::Costs;
use crate::shapes::{self, Known};
use crate::standard_order::sorted;
use crate::value::{Entries, Matrix, Value, Values};

/// The values that a file holds, as expressions of `context`.
pub fn read(context: &Context, file: &[u8]) -> Result<Values> {
    // What the engine only notes down about a node would come up in some later
    // operation of the program. An error from before is none of this file.
    let earlier = bela_core::take_pending_error();
    let values = read_within(context, file, Budget::new());
    let _ = bela_core::take_pending_error();
    if let Some(earlier) = earlier {
        bela_core::defer_error(earlier);
    }
    values
}

pub(crate) fn read_within(context: &Context, file: &[u8], budget: Budget) -> Result<Values> {
    bela_matrices::install();
    let header = header::read(file)?;
    let mut input = header.rest;
    let count = input.count(1)?;
    if count == 0 {
        return Err(Error::damaged("it has no nodes"));
    }
    let mut reader = Reader {
        context,
        needs: header.needs,
        rows: header.rows.iter().map(|row| (*row, false)).collect(),
        nodes: Nodes {
            entries: Vec::with_capacity(count),
            nesting: Vec::with_capacity(count),
        },
        used: vec![false; count],
        hashes: Hashes::new(count),
        budget,
        renamed: Costs::default(),
        steps: 16 * file.len() as u64 + (1 << 16),
        sorting: SORTED,
        known: Known::default(),
        generators: Generators::default(),
        counts: NodeCounts::default(),
    };
    for _ in 0..count {
        let (entry, nesting) = reader.node(&mut input)?;
        if let Some(error) = bela_core::take_pending_error() {
            return Err(refused(error));
        }
        if let Entry::Value(Value::Expr(e), _) = &entry {
            reader.hashes.add(e)?;
        }
        reader.nodes.entries.push(entry);
        reader.nodes.nesting.push(nesting);
    }
    let values = reader.values(&mut input)?;
    if !reader.used.iter().all(|used| *used) || !reader.rows.iter().all(|(_, used)| *used) {
        return Err(Error::damaged("a node or class is not used"));
    }
    header::skip_extras(&mut input, header.needs)?;
    Ok(values)
}

/// The nodes that are sorted for one file, written out. Files of this release
/// are in this order already.
const SORTED: u64 = 1 << 17;

/// What a node gives, and whether Python can hash it.
enum Entry {
    Value(Value, bool),
    Domain(Dom),
}

struct Nodes {
    entries: Vec<Entry>,
    nesting: Vec<Nesting>,
}

impl Nodes {
    fn get(&self, number: u64) -> Result<&Entry> {
        usize::try_from(number)
            .ok()
            .and_then(|i| self.entries.get(i))
            .ok_or_else(|| Error::damaged("a node refers to one that is not before it"))
    }

    fn value(&self, number: u64) -> Result<(&Value, bool)> {
        match self.get(number)? {
            Entry::Value(value, hashable) => Ok((value, *hashable)),
            Entry::Domain(_) => Err(Error::damaged("a domain is used as a value")),
        }
    }
}

impl Nodes {
    fn argument(&self, number: u64) -> Result<Expr> {
        match self.get(number)? {
            Entry::Value(Value::Expr(e), _) => Ok(e.clone()),
            _ => Err(Error::damaged("an argument is not an expression")),
        }
    }

    fn domain(&self, number: u64) -> Result<Dom> {
        match self.get(number)? {
            Entry::Domain(dom) => Ok(dom.clone()),
            Entry::Value(..) => Err(Error::damaged("a value is used as a domain")),
        }
    }
}

/// [`Nodes`], noting which ones are used.
struct Using<'a> {
    nodes: &'a Nodes,
    used: RefCell<&'a mut Vec<bool>>,
    budget: RefCell<&'a mut Budget>,
    generators: RefCell<&'a mut Generators>,
    counts: RefCell<&'a mut NodeCounts>,
    /// That of a container of what was referred to.
    nesting: Cell<Nesting>,
}

impl Using<'_> {
    fn mark(&self, number: u64) {
        let i = usize::try_from(number).unwrap_or(usize::MAX);
        if let Some(used) = self.used.borrow_mut().get_mut(i) {
            *used = true;
        }
    }

    fn value(&self, number: u64) -> Result<(&Value, bool)> {
        self.mark(number);
        let value = self.nodes.value(number)?;
        let inside = self.nodes.nesting[number as usize];
        self.nesting.set(self.nesting.get().with(inside));
        Ok(value)
    }

    /// A key of a dict or an element of a set, which Python hashes.
    fn key(&self, number: u64) -> Result<&Value> {
        let (value, hashable) = self.value(number)?;
        if !hashable {
            return Err(Error::damaged("an element or key cannot be hashed"));
        }
        let size = self.nodes.nesting[number as usize].size;
        self.budget.borrow_mut().key(size)?;
        Ok(value)
    }

    fn arguments(&self, input: &mut Input) -> Result<Vec<Expr>> {
        (0..input.count(1)?)
            .map(|_| self.argument(input.uint()?))
            .collect()
    }
}

impl Defined for Using<'_> {
    fn argument(&self, number: u64) -> Result<Expr> {
        self.mark(number);
        self.nodes.argument(number)
    }

    fn domain(&self, number: u64) -> Result<Dom> {
        self.mark(number);
        self.nodes.domain(number)
    }

    fn shares(&self, dom: &Dom, generators: &[Expr]) -> bool {
        self.generators.borrow_mut().shared(dom, generators)
    }

    fn walk(&self, nodes: u64) -> Result<()> {
        self.budget.borrow_mut().walk(nodes)
    }
}

struct Reader<'a> {
    context: &'a Context,
    needs: [u64; 3],
    rows: Vec<(Row, bool)>,
    nodes: Nodes,
    used: Vec<bool>,
    hashes: Hashes,
    budget: Budget,
    renamed: Costs,
    /// What finding out about the order of held sums may still cost.
    steps: u64,
    /// How many nodes may still be sorted.
    sorting: u64,
    known: Known,
    generators: Generators,
    counts: NodeCounts,
}

/// What the engine refuses about a node.
fn refused(error: bela_core::Error) -> Error {
    Error::damaged(error.to_string())
}

impl Reader<'_> {
    fn too_new(&self, what: impl Into<String>) -> Error {
        Error::TooNew {
            needs: self.needs,
            what: what.into(),
        }
    }

    fn node(&mut self, input: &mut Input) -> Result<(Entry, Nesting)> {
        let kind = input.uint()?;
        let using = Using {
            nodes: &self.nodes,
            used: RefCell::new(&mut self.used),
            budget: RefCell::new(&mut self.budget),
            generators: RefCell::new(&mut self.generators),
            counts: RefCell::new(&mut self.counts),
            nesting: Cell::new(Nesting::CONTAINER),
        };
        let c = self.context;
        let e = match kind {
            1 => c.integer(Integer::from_big(input.integer()?)),
            2 => c.number(Number::from_big_rational(read_fraction(input, 2)?)),
            3 => {
                let precision = read_precision(input)?;
                let x = Float::from_mpf(read_binary(input, precision)?, precision);
                c.number(Number::Float(x.expect("a finite number")))
            }
            4 => c.symbol(input.string()?),
            5 | 6 => {
                let name = input.string()?;
                let index = match kind {
                    6 => Some(Some(Integer::from_big(input.integer()?))),
                    _ => None,
                };
                let given = read_facts(input, true, self.needs)?;
                if kind == 5 && given.facts.is_empty() && given.own.is_empty() {
                    return Err(Error::damaged("a symbol has an empty list of assumptions"));
                }
                c.symbol_custom(Some(name), &given.facts, &given.own, index)
                    .map_err(refused)?
            }
            7 => {
                let name = input.string()?;
                let given = read_facts(input, false, self.needs)?;
                let exclude = using.arguments(input)?;
                c.wild(name, &given.facts, exclude, Vec::new())
                    .map_err(refused)?
            }
            8 => {
                let name = input.string()?;
                let given = read_facts(input, false, self.needs)?;
                let nargs = read_nargs(input)?;
                let head = FunctionHead::undefined_with_nargs(name, &given.facts, nargs.as_deref())
                    .map_err(refused)?;
                return Ok((Entry::Value(Value::Function(head), true), Nesting::NONE));
            }
            9 => {
                let count = input.count(1)?;
                if count == 0 {
                    return Err(Error::damaged("an application has no function"));
                }
                let (Value::Function(head), _) = using.value(input.uint()?)? else {
                    return Err(Error::damaged("an application has no function"));
                };
                let args = (1..count)
                    .map(|_| using.argument(input.uint()?))
                    .collect::<Result<Vec<_>>>()?;
                c.apply_unevaluated(head, &args).map_err(refused)?
            }
            10 => c.str_atom(input.string()?),
            11 => {
                let name = input.string()?;
                c.wild_function(name, read_nargs(input)?)
            }
            12 => return Ok((matrix(c, input, &using)?, Nesting::NONE)),
            13 => match polynomial(c, input, &using)? {
                Some(e) => e,
                None => return Err(self.too_new("a Poly that this release lacks")),
            },
            14 => {
                return match read_domain(input, &using)? {
                    Some(dom) => Ok((Entry::Domain(dom), Nesting::NONE)),
                    None => Err(self.too_new("a polynomial domain that this release lacks")),
                };
            }
            16..=27 => {
                let (value, hashable) = python(kind, input, &using)?;
                let nesting = match kind {
                    23..=27 => using.nesting.get(),
                    _ => Nesting::NONE,
                };
                check_containers(nesting.depth)?;
                return Ok((Entry::Value(value, hashable), nesting));
            }
            CLASS.. => {
                let row = usize::try_from(kind - CLASS)
                    .ok()
                    .and_then(|i| self.rows.get_mut(i))
                    .ok_or_else(|| Error::damaged("a class is not listed"))?;
                row.1 = true;
                let (class, order) = row.0;
                let args = using.arguments(input)?;
                check_shape(class, &args, &mut self.known)?;
                if CLASSES[class].head == Head::Compound(Compound::Subs) {
                    let e = self.renaming(args)?;
                    return Ok((Entry::Value(Value::Expr(e), true), Nesting::NONE));
                }
                let args = match order {
                    true => sorted(&CLASSES[class], &args, &mut self.sorting).unwrap_or(args),
                    false => args,
                };
                application(c, class, order, args, &mut self.budget, &mut self.steps)?
            }
            _ => return Err(self.too_new(format!("objects of kind {kind}"))),
        };
        Ok((Entry::Value(Value::Expr(e), true), Nesting::NONE))
    }

    /// A `Subs`, whose variables the engine renames.
    fn renaming(&mut self, args: Vec<Expr>) -> Result<Expr> {
        let cost = self.renamed.of(&args).map_err(|what| self.too_new(what))?;
        self.budget.walk(cost.nodes)?;
        let e = (self.context).intern(Node::Compound(Compound::Subs, args.into()));
        self.renamed.insert(e.clone(), cost);
        Ok(e)
    }

    fn values(&mut self, input: &mut Input) -> Result<Values> {
        let using = Using {
            nodes: &self.nodes,
            used: RefCell::new(&mut self.used),
            budget: RefCell::new(&mut self.budget),
            generators: RefCell::new(&mut self.generators),
            counts: RefCell::new(&mut self.counts),
            nesting: Cell::new(Nesting::CONTAINER),
        };
        let value = |input: &mut Input| Ok(using.value(input.uint()?)?.0.clone());
        if !input.flag()? {
            return Ok(Values::Single(value(input)?));
        }
        let mut named = Vec::new();
        for _ in 0..input.count(2)? {
            named.push((input.string()?.to_string(), value(input)?));
        }
        header::check_names(named.iter().map(|(name, _)| name.as_str()))?;
        Ok(Values::Named(named))
    }
}

fn check_shape(class: usize, args: &[Expr], known: &mut Known) -> Result<()> {
    if shapes::fits(&CLASSES[class], args, known) {
        return Ok(());
    }
    Err(Error::damaged(format!(
        "{} has arguments that it cannot have",
        CLASSES[class].name
    )))
}

/// The node of a class with these arguments, as they are: nothing here
/// evaluates.
fn application(
    c: &Context,
    class: usize,
    order: bool,
    args: Vec<Expr>,
    budget: &mut Budget,
    steps: &mut u64,
) -> Result<Expr> {
    let class = &CLASSES[class];
    Ok(match class.head {
        Head::Add | Head::Mul => c
            .stored_assoc(class.head == Head::Mul, args, order, steps)
            .map_err(refused)?,
        Head::Pow => {
            let [base, exponent] = <[Expr; 2]>::try_from(args).expect("of this shape");
            c.intern(Node::Pow([base, exponent]))
        }
        Head::Special(s) => c.special(s),
        Head::Func(f) => c.intern(Node::Func(f, args.into())),
        Head::Compound(k) => {
            charge_interning(budget, k, &args)?;
            c.intern(Node::Compound(k, args.into()))
        }
    })
}

fn matrix(c: &Context, input: &mut Input, using: &Using) -> Result<Entry> {
    let (flavor, rows, columns) = (input.uint()?, input.uint()?, input.uint()?);
    if flavor > 3 {
        return Err(Error::damaged("a matrix is of an unknown kind"));
    }
    let too_large = || Error::Limit("a matrix is too large".into());
    let cells = rows.checked_mul(columns).ok_or_else(too_large)?;
    check_side(rows)?;
    check_side(columns)?;
    let (m, n) = (rows as usize, columns as usize);
    let (mutable, sparse) = (flavor % 2 == 1, flavor >= 2);
    if !sparse {
        if cells > input.left() as u64 {
            return Err(Error::EndsEarly);
        }
        let data = (0..cells)
            .map(|_| using.argument(input.uint()?))
            .collect::<Result<Vec<_>>>()?;
        return Ok(if mutable {
            mutable_matrix(m, n, Entries::Dense(data))
        } else {
            let matrix = Dense {
                rows: m,
                cols: n,
                data,
            };
            Entry::Value(Value::Expr(matrix_node::from_matrix(c, &matrix)), true)
        });
    }
    using.budget.borrow_mut().cells(cells)?;
    let mut stored = Vec::new();
    let mut next = 0u64;
    for _ in 0..input.count(2)? {
        let cell = next
            .checked_add(input.uint()?)
            .filter(|cell| *cell < cells)
            .ok_or_else(|| Error::damaged("an entry is outside of its matrix"))?;
        let entry = using.argument(input.uint()?)?;
        if entry.as_number().is_some_and(is_integer_zero) {
            return Err(Error::damaged("a sparse matrix stores a zero"));
        }
        stored.push((cell, entry));
        next = cell + 1;
    }
    Ok(if mutable {
        mutable_matrix(m, n, Entries::Sparse(stored))
    } else {
        let mut data = vec![c.zero(); m * n];
        for (cell, entry) in stored {
            data[cell as usize] = entry;
        }
        let matrix = Dense {
            rows: m,
            cols: n,
            data,
        };
        Entry::Value(
            Value::Expr(matrix_node::from_matrix_sparse_counted(
                c,
                &matrix,
                &mut using.counts.borrow_mut(),
            )),
            true,
        )
    })
}

fn mutable_matrix(rows: usize, columns: usize, entries: Entries) -> Entry {
    let matrix = Matrix {
        rows,
        columns,
        entries,
    };
    Entry::Value(Value::Matrix(Arc::new(matrix)), false)
}

fn polynomial(c: &Context, input: &mut Input, using: &Using) -> Result<Option<Expr>> {
    let pure = input.flag()?;
    let Some(gens) = read_generators(input, using)? else {
        return Ok(None);
    };
    if gens.len() > GENERATORS {
        return Err(too_many_generators());
    }
    let dom = using.domain(input.uint()?)?;
    if using.shares(&dom, &gens) {
        return Err(repeated_generator());
    }
    let terms = read_terms(input, &dom, gens.len(), using)?;
    let exponents: Vec<&[u64]> = terms.iter().map(|(m, _)| m.as_slice()).collect();
    using.budget.borrow_mut().cells(dense_length(&exponents))?;
    let terms = terms
        .iter()
        .map(|(m, k)| Ok((machine_exponents(m)?, k.clone())))
        .collect::<Result<Vec<_>>>()?;
    let poly = Poly {
        rep: dmp_from_dict(&terms, gens.len() - 1, &dom),
        gens,
        dom,
    };
    Ok(Some(c.poly_node(&poly, pure)))
}

/// Python's own objects, kinds 16 to 27.
fn python(kind: u64, input: &mut Input, using: &Using) -> Result<(Value, bool)> {
    let double = |input: &mut Input| {
        let bytes = input.take(8)?;
        Ok(u64::from_le_bytes(std::array::from_fn(|i| bytes[i])))
    };
    let value = match kind {
        16 => Value::None,
        17 | 18 => Value::Bool(kind == 18),
        19 => Value::Int(input.integer()?),
        20 => Value::Float(double(input)?),
        21 => Value::Complex(double(input)?, double(input)?),
        22 => Value::Str(input.string()?.into()),
        25 => {
            let mut keys = Vec::new();
            let mut items = Vec::new();
            for _ in 0..input.count(2)? {
                let number = input.uint()?;
                let key = using.key(number)?;
                keys.push((key, number));
                items.push((key.clone(), using.value(input.uint()?)?.0.clone()));
            }
            check_keys(keys)?;
            return Ok((Value::Dict(items.into()), false));
        }
        _ => {
            let mut all_hashable = true;
            let mut numbered = Vec::new();
            for _ in 0..input.count(1)? {
                let number = input.uint()?;
                let value = match kind {
                    26 | 27 => using.key(number)?,
                    _ => {
                        let (value, is_hashable) = using.value(number)?;
                        all_hashable &= is_hashable;
                        value
                    }
                };
                numbered.push((value, number));
            }
            let items = numbered.iter().map(|(v, _)| (*v).clone()).collect();
            return Ok(match kind {
                23 => (Value::Tuple(items), all_hashable),
                24 => (Value::List(items), false),
                _ => {
                    check_keys(numbered)?;
                    match kind {
                        26 => (Value::Set(items), false),
                        _ => (Value::FrozenSet(items), true),
                    }
                }
            });
        }
    };
    Ok((value, true))
}

fn check_keys(keys: Vec<(&Value, u64)>) -> Result<()> {
    check_different(keys).map_err(|_| Error::damaged("a set or dict has an element or key twice"))
}
