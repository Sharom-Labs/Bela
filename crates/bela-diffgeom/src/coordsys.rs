//! Manifolds, patches, coordinate systems and points, and the
//! transformations between coordinate systems: a relation given in either
//! direction (the other solved for, see [`super::inverse`]), or composed
//! along a shortest path of relations.
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;
#[allow(unused_imports)]
use bela_vector::prelude::*;

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;

use super::util::{as_index, tuple_items};
use super::{Dg, Role, Rows, value_error};
use crate::assume::Fact;
use crate::error::{Error, Result};
use crate::expr::{Expr, Node};
use crate::hash::ExprMap;
use crate::matrix_data::DetMethod;
use crate::matrix_data::Matrix;

/// A coordinate symbol as given to `CoordSystem`: a symbol, or (as
/// deprecated) its name.
pub enum SymbolArg {
    Symbol(Expr),
    Name(String),
    /// An ordinary symbol already prepared by the constructor or generated as a default.
    Canonical(Expr),
}

/// A relation as given to `CoordSystem`: the names of the two systems,
/// the coordinate symbols of the first and their images in the second.
pub type Relation = ((Expr, Expr), (Vec<Expr>, Vec<Expr>));

/// `CoordSystem._indirect_transformation`'s results, by pair of systems,
/// so that the dummies of a composed path stay the same.
static INDIRECT: Mutex<Option<Indirect>> = Mutex::new(None);

type Indirect = HashMap<(Expr, Expr), Vec<Expr>>;

/// A transformation as `connect_to` stores it: the symbols and their
/// images.
pub type Transform = (Vec<Expr>, Vec<Expr>);

impl Dg<'_> {
    /// `Manifold(name, dim)` (`name` a `Str`).
    pub fn manifold(&self, name: &Expr, dim: &Expr) -> Result<Expr> {
        self.node(Role::Manifold, &[name.clone(), dim.clone()])
    }

    /// `Patch(name, manifold)`.
    pub fn patch(&self, name: &Expr, manifold: &Expr) -> Result<Expr> {
        self.node(Role::Patch, &[name.clone(), manifold.clone()])
    }

    /// The dimension of a patch, a coordinate system or a point (that of
    /// its manifold).
    pub fn dim(&self, e: &Expr) -> Result<usize> {
        match self.role(e) {
            Some(Role::Manifold) => as_index(&e.args()[1]),
            Some(Role::Patch | Role::CoordSystem) => self.dim(&e.args()[1]),
            Some(Role::Point | Role::BaseScalarField | Role::BaseVectorField) => {
                self.dim(&e.args()[0])
            }
            _ => Err(value_error(format!("{e} has no dimension"))),
        }
    }

    /// `CoordSystem(name, patch, symbols, relations, names=names)`: the
    /// system, and the deprecation messages its arguments call for.
    pub fn coord_system(
        &self,
        name: &Expr,
        patch: &Expr,
        symbols: Option<Vec<SymbolArg>>,
        names: Option<Vec<String>>,
        relations: Vec<Relation>,
    ) -> Result<(Expr, Vec<String>)> {
        let c = self.c;
        let real = [(Fact::Real, true)];
        let mut warnings = vec![];
        let name_str = str_name(name)?;
        let syms = match (symbols, names) {
            (None, None) => (0..self.dim(patch)?)
                .map(|i| c.symbol_with(&format!("{name_str}_{i}"), &real))
                .collect::<Result<Vec<_>>>()?,
            (None, Some(names)) => {
                warnings.push(names_warning(&names));
                names
                    .iter()
                    .map(|n| c.symbol_with(n, &real))
                    .collect::<Result<_>>()?
            }
            (Some(symbols), _) => {
                let mut out = vec![];
                for s in symbols {
                    match s {
                        SymbolArg::Symbol(s) => {
                            let Node::Symbol(sym) = s.node() else {
                                continue;
                            };
                            // Coordinate systems rebuild explicit inputs from the
                            // symbol's assumption generator, which includes the
                            // default commutativity even when it was not supplied.
                            let mut given = sym.given().to_vec();
                            if !given.iter().any(|(fact, _)| *fact == Fact::Commutative) {
                                given.push((Fact::Commutative, true));
                            }
                            out.push(if sym.custom_assumptions().is_empty() {
                                c.symbol_with(sym.name(), &given)?
                            } else {
                                let custom = sym
                                    .custom_assumptions()
                                    .iter()
                                    .map(|(key, value)| (key.to_string(), *value))
                                    .collect::<Vec<_>>();
                                c.symbol_custom(Some(sym.name()), &given, &custom, None)?
                            });
                        }
                        SymbolArg::Canonical(s) => out.push(s),
                        SymbolArg::Name(n) => {
                            warnings.push(string_warning(&n));
                            out.push(c.symbol_with(&n, &real)?);
                        }
                    }
                }
                out
            }
        };
        let mut items: Vec<Expr> = vec![];
        for ((a, b), (sig, exprs)) in relations {
            let key = c.tuple(&[a, b])?;
            let value = c.tuple(&[c.tuple(&sig)?, c.tuple(&exprs)?])?;
            items.retain(|i| i.args()[0] != key);
            items.push(c.tuple(&[key, value])?);
        }
        crate::order::ordered(&mut items);
        let rels = self.node(Role::Dict, &items)?;
        let syms = c.tuple(&syms)?;
        let cs = self.node(
            Role::CoordSystem,
            &[name.clone(), patch.clone(), syms, rels],
        )?;
        Ok((cs, warnings))
    }

    /// `CoordSystem.symbols`: a `CoordinateSymbol` for each coordinate.
    pub fn coord_symbols(&self, cs: &Expr) -> Result<Vec<Expr>> {
        let syms = tuple_items(&cs.args()[2])?;
        (0..syms.len())
            .map(|i| {
                let given = match syms[i].node() {
                    Node::Symbol(s) => s.given().to_vec(),
                    _ => vec![],
                };
                self.coordinate_symbol(cs, i, &given)
            })
            .collect()
    }

    /// `CoordinateSymbol(cs, index, **assumptions)`: named as the symbol
    /// of the coordinate, keyed by the system and the index.
    pub fn coordinate_symbol(
        &self,
        cs: &Expr,
        index: usize,
        given: &[(Fact, bool)],
    ) -> Result<Expr> {
        let syms = tuple_items(&cs.args()[2])?;
        let sym = syms
            .get(index)
            .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
        let Node::Symbol(s) = sym.node() else {
            return Err(value_error(format!("{sym} is not a symbol")));
        };
        let key = self.c.tuple(&[cs.clone(), self.c.integer(index as i64)])?;
        self.c.symbol_subclass_keyed(
            s.name(),
            given,
            self.k.class(Role::CoordinateSymbol)?,
            Some(key),
        )
    }

    /// The relation from the system named `a` to the one named `b`.
    fn relation(&self, cs: &Expr, a: &Expr, b: &Expr) -> Result<Option<(Vec<Expr>, Vec<Expr>)>> {
        for item in cs.args()[3].args() {
            let (k, v) = (&item.args()[0], &item.args()[1]);
            if k.args()[0] == *a && k.args()[1] == *b {
                let (sig, exprs) = (&v.args()[0], &v.args()[1]);
                return Ok(Some((
                    tuple_items(sig)?.to_vec(),
                    tuple_items(exprs)?.to_vec(),
                )));
            }
        }
        Ok(None)
    }

    /// `cs.transformation(sys)`: the signature (the coordinate symbols
    /// `cs` was defined with) and the images of the coordinates in `sys`.
    pub fn transformation(&self, cs: &Expr, sys: &Expr) -> Result<(Vec<Expr>, Vec<Expr>)> {
        let signature = tuple_items(&cs.args()[2])?.to_vec();
        let (a, b) = (&cs.args()[0], &sys.args()[0]);
        let exprs = if cs == sys {
            self.coord_symbols(cs)?
        } else if let Some((_, exprs)) = self.relation(cs, a, b)? {
            exprs
        } else if self.relation(cs, b, a)?.is_some() {
            self.inverse_transformation(sys, cs)?
        } else {
            self.indirect_transformation(cs, sys)?
        };
        Ok((signature, exprs))
    }

    /// The transformation from `sys2` to `sys1`, solved from the one from
    /// `sys1` to `sys2`, in the coordinate symbols of `sys2`.
    fn inverse_transformation(&self, sys1: &Expr, sys2: &Expr) -> Result<Vec<Expr>> {
        let forward = self.transform(sys1, sys2, None)?;
        let (s1, s2) = (self.coord_symbols(sys1)?, self.coord_symbols(sys2)?);
        let inverse = self.solve_inverse(&s1, &s2, &forward, &sys1.args()[0], &sys2.args()[0])?;
        Ok(s1.iter().map(|s| inverse[s].clone()).collect())
    }

    fn indirect_transformation(&self, sys1: &Expr, sys2: &Expr) -> Result<Vec<Expr>> {
        let key = (sys1.clone(), sys2.clone());
        if let Some(v) = INDIRECT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .and_then(|m| m.get(&key))
        {
            return Ok(v.clone());
        }
        let v = self.compose_path(sys1, sys2)?;
        INDIRECT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_with(HashMap::new)
            .insert(key, v.clone());
        Ok(v)
    }

    /// The relations composed along a shortest path from `sys1` to `sys2`,
    /// in the coordinate symbols `sys1` was defined with.
    fn compose_path(&self, sys1: &Expr, sys2: &Expr) -> Result<Vec<Expr>> {
        let path = self.shortest_path(sys1, sys2)?;
        let mut steps = vec![];
        for w in path.windows(2) {
            let (s1, s2) = (&w[0], &w[1]);
            if let Some(step) = self.relation(sys1, s1, s2)? {
                steps.push(step);
            } else {
                let (sym2, inv_exprs) = self
                    .relation(sys1, s2, s1)?
                    .ok_or_else(|| value_error("Two coordinate systems are not connected."))?;
                let sym1 = sym2
                    .iter()
                    .map(|_| self.c.dummy(None, &[], None))
                    .collect::<Result<Vec<_>>>()?;
                let ret = self.solve_inverse(&sym2, &sym1, &inv_exprs, s2, s1)?;
                steps.push((sym1, sym2.iter().map(|s| ret[s].clone()).collect()));
            }
        }
        let mut exprs = tuple_items(&sys1.args()[2])?.to_vec();
        for (newsyms, newexprs) in steps {
            exprs = newexprs
                .iter()
                .map(|e| self.subs_zip(e, &newsyms, &exprs))
                .collect::<Result<_>>()?;
        }
        Ok(exprs)
    }

    /// The names of the systems on a shortest path from `sys1` to `sys2`
    /// in the graph of the relations of `sys1` (breadth first, neighbours
    /// by name).
    fn shortest_path(&self, sys1: &Expr, sys2: &Expr) -> Result<Vec<Expr>> {
        let mut graph: HashMap<Expr, BTreeSet<(String, Expr)>> = HashMap::new();
        for item in sys1.args()[3].args() {
            let k = &item.args()[0];
            let (a, b) = (&k.args()[0], &k.args()[1]);
            graph
                .entry(a.clone())
                .or_default()
                .insert((str_name(b)?, b.clone()));
            graph
                .entry(b.clone())
                .or_default()
                .insert((str_name(a)?, a.clone()));
        }
        let (start, goal) = (sys1.args()[0].clone(), sys2.args()[0].clone());
        let mut previous: HashMap<Expr, Option<Expr>> = HashMap::from([(start.clone(), None)]);
        let mut frontier = vec![start.clone()];
        while !frontier.is_empty() && !previous.contains_key(&goal) {
            let mut next = vec![];
            for node in &frontier {
                for (_, n) in graph.get(node).into_iter().flatten() {
                    if !previous.contains_key(n) {
                        previous.insert(n.clone(), Some(node.clone()));
                        next.push(n.clone());
                    }
                }
            }
            frontier = next;
        }
        if !previous.contains_key(&goal) || goal == start {
            return Err(value_error("Two coordinate systems are not connected."));
        }
        let mut path = vec![goal];
        while let Some(Some(p)) = previous.get(path.last().expect("nonempty")) {
            path.push(p.clone());
        }
        path.reverse();
        Ok(path)
    }

    /// `cs.transform(sys, coordinates)`: the coordinates (by default the
    /// coordinate symbols of `cs`) in `sys`.
    pub fn transform(&self, cs: &Expr, sys: &Expr, coords: Option<Vec<Expr>>) -> Result<Vec<Expr>> {
        let coords = match coords {
            Some(c) => c,
            None => self.coord_symbols(cs)?,
        };
        if cs == sys {
            return Ok(coords);
        }
        let (sig, exprs) = self.transformation(cs, sys)?;
        if sig.len() != coords.len() {
            return Err(Error::Type(format!(
                "the transformation takes exactly {} arguments ({} given)",
                sig.len(),
                coords.len()
            )));
        }
        let map: ExprMap<Expr> = sig.into_iter().zip(coords).collect();
        crate::subs::xreplace(&exprs, &map)
    }

    /// `cs.jacobian(sys, coordinates)`: the Jacobian matrix of the
    /// transformation to `sys`, at `coordinates` if given.
    pub fn jacobian(&self, cs: &Expr, sys: &Expr, coords: Option<&[Expr]>) -> Result<Rows> {
        let m = self.transform(cs, sys, None)?;
        let syms = self.coord_symbols(cs)?;
        m.iter()
            .map(|e| {
                syms.iter()
                    .map(|s| {
                        let d = self.diff(e, s)?;
                        match coords {
                            Some(cs) => self.subs_zip(&d, &syms, cs),
                            None => Ok(d),
                        }
                    })
                    .collect()
            })
            .collect()
    }

    /// `cs.jacobian_determinant(sys, coordinates)`.
    pub fn jacobian_determinant(
        &self,
        cs: &Expr,
        sys: &Expr,
        coords: Option<&[Expr]>,
    ) -> Result<Expr> {
        let rows = self.jacobian(cs, sys, coords)?;
        let n = rows.len();
        let m = Matrix::new(n, rows.first().map_or(0, Vec::len), rows.concat());
        self.c
            .matrix_det(&m, DetMethod::Bareiss)
            .map_err(|e| value_error(e.to_string()))
    }

    /// `Point(cs, coords)`.
    pub fn point(&self, cs: &Expr, coords: &[Expr]) -> Result<Expr> {
        let cols = usize::from(!coords.is_empty());
        let matrix = crate::matrix_data::Matrix::new(coords.len(), cols, coords.to_vec());
        self.node(Role::Point, &[cs.clone(), self.c.matrix_arg(&matrix)])
    }

    /// `point.coords(sys)`: the coordinates in `sys`, by default in the
    /// system the point was defined in.
    pub fn point_coords(&self, point: &Expr, sys: Option<&Expr>) -> Result<Vec<Expr>> {
        let argument = &point.args()[1];
        let coords = if bela_matrices::expressions::is_explicit(argument) {
            crate::matrix_node::to_matrix(argument)?.data
        } else {
            // Older serialized nodes stored the coordinates as a Tuple.
            tuple_items(argument)?.to_vec()
        };
        match sys {
            None => Ok(coords),
            Some(sys) => self.transform(&point.args()[0], sys, Some(coords)),
        }
    }

    /// `cs.base_scalar(i)`, `cs.base_vector(i)` and `cs.base_oneform(i)`.
    pub fn base_field(&self, cs: &Expr, role: Role, index: usize) -> Result<Expr> {
        let i = self.c.integer(index as i64);
        if role == Role::Differential {
            let f = self.node(Role::BaseScalarField, &[cs.clone(), i])?;
            return self.differential(&f);
        }
        self.node(role, &[cs.clone(), i])
    }

    /// All the base fields of `role` of `cs`.
    pub fn base_fields(&self, cs: &Expr, role: Role) -> Result<Vec<Expr>> {
        (0..self.dim(cs)?)
            .map(|i| self.base_field(cs, role, i))
            .collect()
    }

    /// `CoordinateSymbol.rewrite(cs)`: the coordinate in terms of those of
    /// `cs`; `None` if `sym` isn't a coordinate symbol.
    pub fn rewrite_coordinate(&self, sym: &Expr, cs: &Expr) -> Result<Option<Expr>> {
        let Node::Symbol(s) = sym.node() else {
            return Ok(None);
        };
        let Some(key) = s.subclass_key() else {
            return Ok(None);
        };
        let (own, i) = (&key.args()[0], as_index(&key.args()[1])?);
        Ok(self.transform(cs, own, None)?.get(i).cloned())
    }

    /// The deprecated `connect_to`'s transformations: the relation with its
    /// symbols made dummies, and with `inverse` the inverse one.
    pub fn connect(
        &self,
        from: &[Expr],
        to: &[Expr],
        inverse: bool,
    ) -> Result<(Vec<Expr>, Vec<Expr>, Option<Transform>)> {
        let (d_from, d_to) = self.dummyfy(from, to)?;
        let inv = if inverse {
            let inv_from = d_from
                .iter()
                .map(|s| self.as_dummy(s))
                .collect::<Result<Vec<_>>>()?;
            let empty = self.c.str_atom("");
            let sol = self.solve_inverse(&d_from, &inv_from, &d_to, &empty, &empty)?;
            Some((inv_from, d_from.iter().map(|s| sol[s].clone()).collect()))
        } else {
            None
        };
        Ok((d_from, d_to, inv))
    }

    /// The deprecated `_inv_transf` selects the first solution, unlike the
    /// immutable relation API, which rejects ambiguous inverses.
    pub fn legacy_inverse(&self, from: &[Expr], to: &[Expr]) -> Result<Transform> {
        let inv_from = from
            .iter()
            .map(|s| self.as_dummy(s))
            .collect::<Result<Vec<_>>>()?;
        let solutions = match self.c.solve_dicts(from, &inv_from, to) {
            Err(Error::NotImplemented(_)) => Err(Error::NotImplemented(
                "Cannot solve inverse relation.".into(),
            )),
            solved => solved,
        }?;
        let first = solutions
            .first()
            .ok_or_else(|| Error::Index("list index out of range".into()))?;
        let values = from
            .iter()
            .map(|symbol| {
                first
                    .iter()
                    .find(|(key, _)| key == symbol)
                    .map(|(_, value)| value.clone())
                    .ok_or_else(|| Error::KeyExpr(symbol.clone()))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok((inv_from, values))
    }

    /// `dummyfy(args, exprs)`: the `args` as dummies, and `exprs` in terms
    /// of them.
    pub fn dummyfy(&self, args: &[Expr], exprs: &[Expr]) -> Result<(Vec<Expr>, Vec<Expr>)> {
        let d_args = args
            .iter()
            .map(|s| self.as_dummy(s))
            .collect::<Result<Vec<_>>>()?;
        let d_exprs = exprs
            .iter()
            .map(|e| self.subs_zip(e, args, &d_args))
            .collect::<Result<_>>()?;
        Ok((d_args, d_exprs))
    }

    /// `s.as_dummy()` for a symbol.
    fn as_dummy(&self, s: &Expr) -> Result<Expr> {
        let Node::Symbol(sym) = s.node() else {
            return Err(Error::Attribute(format!("{s} has no attribute 'as_dummy'")));
        };
        let nc = crate::assume::ask(s, Fact::Commutative) == Some(false);
        let given: &[(Fact, bool)] = if nc {
            &[(Fact::Commutative, false)]
        } else {
            &[]
        };
        self.c.dummy(Some(sym.name()), given, None)
    }

    /// `coord_sys._dummy`: the `Dummy()` a coordinate system differentiates
    /// its fields with. SymPy makes one per CoordSystem; here it is
    /// determined by the coordinate system, so every use agrees.
    pub(crate) fn coord_sys_dummy(&self, cs: &Expr) -> Result<Expr> {
        let index = cs.structural_hash() ^ 0x5f64_756d_6d79_0000;
        self.c.dummy(Some("Dummy"), &[], Some(index))
    }
}

/// The name of a `Str`.
pub(crate) fn str_name(e: &Expr) -> Result<String> {
    match e.node() {
        Node::Str(s) => Ok(s.to_string()),
        _ => Ok(e.to_string()),
    }
}

fn names_warning(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|n| format!("'{n}'")).collect();
    let syms: Vec<String> = names
        .iter()
        .map(|n| format!("Symbol('{n}', real=True)"))
        .collect();
    format!(
        "\nThe 'names' argument to CoordSystem is deprecated. Use 'symbols' instead. That\n\
         is, replace\n\n    CoordSystem(..., names=[{}])\n\nwith\n\n    \
         CoordSystem(..., symbols=[{}])\n",
        quoted.join(", "),
        syms.join(", ")
    )
}

fn string_warning(name: &str) -> String {
    format!(
        "\n\nPassing a string as the coordinate symbol name to CoordSystem is deprecated.\n\
         Pass a Symbol with the appropriate name and assumptions instead.\n\n\
         That is, replace {name} with Symbol('{name}', real=True).\n"
    )
}
