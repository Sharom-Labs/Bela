//! DimensionSystem algorithms from SymPy 1.14 dimensions.py (BSD-3-Clause).
#[allow(unused_imports)]
use crate::prelude::*;
pub mod legacy;
use super::is_dimension;
use crate::build::dict_support::build_dict;
use crate::build::dict_support::dict_items;
use crate::{Error, Expr, Func, Node, Result};

use std::sync::{
    OnceLock,
    atomic::{AtomicI64, Ordering},
};
static NEXT_SYSTEM_ID: AtomicI64 = AtomicI64::new(0);
static TYPE_REPR: OnceLock<fn(&Expr) -> String> = OnceLock::new();
/// Bindings supply Python class identity for diagnostics, not computation.
pub fn set_type_repr(f: fn(&Expr) -> String) {
    let _ = TYPE_REPR.set(f);
}
fn type_repr(e: &Expr) -> String {
    TYPE_REPR
        .get()
        .map(|f| f(e))
        .unwrap_or_else(|| crate::order::class_name(e).to_owned())
}

pub type Dependencies = Vec<(Expr, Expr)>;
pub type DimensionRules = Vec<(Expr, Dependencies)>;
/// Unknown names introduce Python int exponents; stored Dict values and
/// powers use symbolic numbers. This distinction is observable in the API.
pub struct DimensionalPower {
    pub value: Expr,
    pub python_int: bool,
}
pub type TypedDependencies = Vec<(Expr, DimensionalPower)>;
fn plain(d: &TypedDependencies) -> Dependencies {
    d.iter()
        .map(|(k, v)| (k.clone(), v.value.clone()))
        .collect()
}
fn same_typed(a: &TypedDependencies, b: &TypedDependencies) -> bool {
    same(&plain(a), &plain(b))
}

fn put<V>(pairs: &mut Vec<(Expr, V)>, key: Expr, value: V) {
    if let Some((_, v)) = pairs.iter_mut().find(|(k, _)| *k == key) {
        *v = value;
    } else {
        pairs.push((key, value));
    }
}
fn same(a: &Dependencies, b: &Dependencies) -> bool {
    a.len() == b.len()
        && a.iter()
            .all(|(k, v)| b.iter().any(|(s, t)| s == k && t == v))
}
fn stored(system: &Expr) -> DimensionRules {
    dict_items(&system.args()[2])
        .unwrap()
        .into_iter()
        .map(|(k, v)| (k, dict_items(&v).unwrap()))
        .collect()
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait UnitsDimensionSystemContext {
    /// Import a retained dimension system's storage, including private Dict
    /// insertion metadata and Dimension display symbols. Public Basic.args
    /// alone cannot reconstruct these storage slots across contexts.
    fn unit_import_dimension_system(&self, system: &Expr) -> Result<Expr>;
    fn unit_dimension_system_rebuild(&self, args: &[Expr]) -> Result<Expr>;
    fn unit_dimension_system(
        &self,
        base: Vec<Expr>,
        derived: Vec<Expr>,
        rules: DimensionRules,
    ) -> Result<Expr>;
    fn unit_dimension_from_dependencies(&self, deps: &Dependencies) -> Result<Expr>;
    /// Compare dimensions in THIS system, including derived dependencies.
    fn unit_dimensions_equivalent(
        &self,
        system: &Expr,
        first: &Expr,
        second: &Expr,
    ) -> Result<bool>;
    fn unit_dimensional_dependencies(
        &self,
        system: &Expr,
        dimension: &Expr,
        mark: bool,
    ) -> Result<Dependencies>;
    fn unit_typed_dimensional_dependencies(
        &self,
        system: &Expr,
        dimension: &Expr,
        mark: bool,
    ) -> Result<TypedDependencies>;
    fn unit_system_extend(
        &self,
        system: &Expr,
        base: Vec<Expr>,
        derived: Vec<Expr>,
        rules: DimensionRules,
    ) -> Result<Expr>;
}

impl UnitsDimensionSystemContext for crate::Context {
    fn unit_import_dimension_system(&self, system: &Expr) -> Result<Expr> {
        if self.owns(system) {
            return Ok(system.clone());
        }
        let import_dim = |dimension: &Expr| -> Result<Expr> {
            if let Node::Compound(crate::units::head::DIMENSION, fields) = dimension.node() {
                let fields = fields
                    .iter()
                    .map(|value| self.import(value))
                    .collect::<Result<Vec<_>>>()?;
                Ok(self
                    .intern_physics(Node::Compound(crate::units::head::DIMENSION, fields.into())))
            } else {
                self.import(dimension)
            }
        };
        let args = system.args();
        let base = args[0]
            .args()
            .iter()
            .map(import_dim)
            .collect::<Result<Vec<_>>>()?;
        let derived = args[1]
            .args()
            .iter()
            .map(import_dim)
            .collect::<Result<Vec<_>>>()?;
        let rules = dict_items(&args[2])
            .ok_or_else(|| Error::Type("expected dimension dependency mapping".into()))?
            .into_iter()
            .map(|(dimension, dependencies)| {
                let dependencies = dict_items(&dependencies)
                    .ok_or_else(|| Error::Type("expected dimension dependency mapping".into()))?
                    .into_iter()
                    .map(|(dimension, power)| Ok((import_dim(&dimension)?, self.import(&power)?)))
                    .collect::<Result<Vec<_>>>()?;
                Ok((import_dim(&dimension)?, dependencies))
            })
            .collect::<Result<Vec<_>>>()?;
        self.unit_dimension_system(base, derived, rules)
    }
    fn unit_dimension_system_rebuild(&self, args: &[Expr]) -> Result<Expr> {
        let rules = dict_items(&args[2])
            .unwrap()
            .into_iter()
            .map(|(k, v)| (k, dict_items(&v).unwrap()))
            .collect();
        self.unit_dimension_system(args[0].args().to_vec(), args[1].args().to_vec(), rules)
    }
    fn unit_dimension_system(
        &self,
        base: Vec<Expr>,
        derived: Vec<Expr>,
        mut rules: DimensionRules,
    ) -> Result<Expr> {
        let mut base = base
            .iter()
            .map(|e| self.parse_dimension(e))
            .collect::<Result<Vec<_>>>()?;
        let mut derived = derived
            .iter()
            .map(|e| self.parse_dimension(e))
            .collect::<Result<Vec<_>>>()?;
        for dim in &base {
            if let Some((_, values)) = rules.iter().find(|(d, _)| d == dim) {
                if values.len() != 1 || !values.iter().any(|(d, e)| d == dim && *e == self.one()) {
                    return Err(Error::Index("Repeated value in base dimensions".into()));
                }
            }
            put(&mut rules, dim.clone(), vec![(dim.clone(), self.one())]);
        }
        for (d, _) in &rules {
            let d = self.parse_dimension(d)?;
            if !base.contains(&d) && !derived.contains(&d) {
                derived.push(d);
            }
        }
        let mut parsed: DimensionRules = vec![];
        for (d, values) in rules {
            let d = self.parse_dimension(&d)?;
            let mut values_parsed = vec![];
            for (k, v) in values {
                put(&mut values_parsed, self.parse_dimension(&k)?, v);
            }
            put(&mut parsed, d, values_parsed);
        }
        for d in &derived {
            if base.contains(d) {
                return Err(Error::InvalidArgument(format!(
                    "Dimension {d} both in base and derived"
                )));
            }
            if !parsed.iter().any(|(k, _)| k == d) {
                put(&mut parsed, d.clone(), vec![(d.clone(), self.one())]);
            }
        }
        crate::order::ordered(&mut base);
        crate::order::ordered(&mut derived);
        let entries = parsed
            .into_iter()
            .map(|(d, v)| Ok((d, build_dict(self, v)?)))
            .collect::<Result<Vec<_>>>()?;
        let deps = build_dict(self, entries)?;
        Ok(self.intern_physics(Node::Compound(
            crate::units::head::DIMENSION_SYSTEM,
            // Each system has private, mutable mapper dictionaries. Keep
            // instance identity distinct without changing Basic equality.
            vec![
                self.tuple_(base),
                self.tuple_(derived),
                deps,
                self.int(NEXT_SYSTEM_ID.fetch_add(1, Ordering::Relaxed)),
            ]
            .into(),
        )))
    }
    fn unit_dimension_from_dependencies(&self, deps: &Dependencies) -> Result<Expr> {
        let mut result = None;
        for (dimension, exponent) in deps {
            let term = self.pow(dimension, exponent)?;
            result = Some(match result {
                None => term,
                Some(previous) => {
                    if is_dimension(&previous) {
                        self.unit_dimension_binary("mul", &previous, Some(&term))?
                    } else if is_dimension(&term) {
                        self.unit_dimension_binary("mul", &term, Some(&previous))?
                    } else {
                        self.mul([previous, term])?
                    }
                }
            });
        }
        Ok(result.unwrap_or_else(|| self.one()))
    }
    fn unit_dimensions_equivalent(
        &self,
        system: &Expr,
        first: &Expr,
        second: &Expr,
    ) -> Result<bool> {
        Ok(same(
            &self.unit_dimensional_dependencies(system, first, false)?,
            &self.unit_dimensional_dependencies(system, second, false)?,
        ))
    }
    fn unit_dimensional_dependencies(
        &self,
        system: &Expr,
        dimension: &Expr,
        mark: bool,
    ) -> Result<Dependencies> {
        self.unit_typed_dimensional_dependencies(system, dimension, mark)
            .map(|d| plain(&d))
    }
    fn unit_typed_dimensional_dependencies(
        &self,
        system: &Expr,
        dimension: &Expr,
        mark: bool,
    ) -> Result<TypedDependencies> {
        let mut deps = self.unit_typed_dependencies_for_name(system, dimension)?;
        if mark && deps.is_empty() {
            deps.push((
                self.unit_dimension(&self.one(), None)?,
                DimensionalPower {
                    value: self.one(),
                    python_int: true,
                },
            ));
        }
        Ok(deps)
    }
    fn unit_system_extend(
        &self,
        system: &Expr,
        base: Vec<Expr>,
        derived: Vec<Expr>,
        rules: DimensionRules,
    ) -> Result<Expr> {
        let mut all = stored(system);
        for (d, v) in rules {
            put(&mut all, d, v);
        }
        self.unit_dimension_system(
            [system.args()[0].args().to_vec(), base].concat(),
            [system.args()[1].args().to_vec(), derived].concat(),
            all,
        )
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait UnitsDimensionSystemContextInternal {
    fn parse_dimension(&self, e: &Expr) -> Result<Expr>;
    fn unit_dependencies_for_name(&self, system: &Expr, dimension: &Expr) -> Result<Dependencies>;
    fn unit_typed_dependencies_for_name(
        &self,
        system: &Expr,
        dimension: &Expr,
    ) -> Result<TypedDependencies>;
}

impl UnitsDimensionSystemContextInternal for crate::Context {
    fn parse_dimension(&self, e: &Expr) -> Result<Expr> {
        if is_dimension(e) {
            return Ok(e.clone());
        }
        if matches!(e.node(), Node::Symbol(_)) {
            return self.unit_dimension(e, None);
        }
        Err(Error::Type(format!("{e} wrong type")))
    }
    fn unit_dependencies_for_name(&self, system: &Expr, dimension: &Expr) -> Result<Dependencies> {
        self.unit_typed_dependencies_for_name(system, dimension)
            .map(|d| plain(&d))
    }
    fn unit_typed_dependencies_for_name(
        &self,
        system: &Expr,
        dimension: &Expr,
    ) -> Result<TypedDependencies> {
        let name = if is_dimension(dimension) {
            dimension.args()[0].clone()
        } else {
            self.unit_dimension(dimension, None)?.args()[0].clone()
        };
        if matches!(name.node(), Node::Symbol(_)) {
            let dim = self.unit_dimension(&name, None)?;
            return Ok(stored(system)
                .into_iter()
                .find(|(k, _)| *k == dim)
                .map(|(_, v)| {
                    v.into_iter()
                        .map(|(k, value)| {
                            (
                                k,
                                DimensionalPower {
                                    value,
                                    python_int: false,
                                },
                            )
                        })
                        .collect()
                })
                .unwrap_or_else(|| {
                    vec![(
                        dim,
                        DimensionalPower {
                            value: self.one(),
                            python_int: true,
                        },
                    )]
                }));
        }
        if name.is_constant() {
            return Ok(vec![]);
        }
        match name.node() {
            Node::Mul(a) => {
                let mut out: TypedDependencies = vec![];
                for arg in a.iter() {
                    for (key, value) in self.unit_typed_dependencies_for_name(system, arg)? {
                        if let Some((_, old)) = out.iter_mut().find(|(k, _)| *k == key) {
                            old.value = self.add([old.value.clone(), value.value])?;
                            old.python_int = old.python_int && value.python_int;
                        } else {
                            out.push((key, value));
                        }
                    }
                }
                out.retain(|(_, v)| !v.value.is_zero());
                Ok(out)
            }
            Node::Add(a) => {
                let first = self.unit_typed_dependencies_for_name(system, &a[0])?;
                for arg in &a[1..] {
                    if !same_typed(&first, &self.unit_typed_dependencies_for_name(system, arg)?) {
                        return Err(Error::Type(
                            "Only equivalent dimensions can be added or subtracted.".into(),
                        ));
                    }
                }
                Ok(first)
            }
            Node::Pow([base, exponent]) => {
                let deps = self.unit_typed_dependencies_for_name(system, base)?;
                let exp_deps = self.unit_typed_dependencies_for_name(system, exponent)?;
                if !exp_deps.is_empty() && !matches!(exponent.node(), Node::Symbol(_)) {
                    return Err(Error::Type(
                        "The exponent for the power operator must be a Symbol or dimensionless."
                            .into(),
                    ));
                }
                deps.into_iter()
                    .map(|(k, v)| {
                        Ok((
                            k,
                            DimensionalPower {
                                value: self.mul([v.value, exponent.clone()])?,
                                python_int: false,
                            },
                        ))
                    })
                    .collect()
            }
            Node::Func(..) | Node::Apply(..) => {
                let dicts = name
                    .args()
                    .iter()
                    .map(|arg| self.unit_typed_dependencies_for_name(system, arg))
                    .collect::<Result<Vec<_>>>()?;
                let args = dicts
                    .iter()
                    .map(|d| self.unit_dimension_from_dependencies(&plain(d)))
                    .collect::<Result<Vec<_>>>()?;
                let result = self.rebuild(name.node(), args)?;
                if is_dimension(&result) {
                    return self.unit_typed_dependencies_for_name(system, &result);
                }
                let same_func = match (name.node(), result.node()) {
                    (Node::Func(f, _), Node::Func(g, _)) => f == g,
                    (Node::Apply(f, _), Node::Apply(g, _)) => f == g,
                    _ => false,
                };
                if same_func {
                    let trig = matches!(
                        name.node(),
                        Node::Func(
                            Func::Sin | Func::Cos | Func::Tan | Func::Cot | Func::Sec | Func::Csc,
                            _
                        )
                    );
                    if trig {
                        let angle = self.unit_dimension(&self.symbol("angle"), None)?;
                        if dicts[0].is_empty()
                            || same(&plain(&dicts[0]), &vec![(angle, self.one())])
                        {
                            return Ok(vec![]);
                        }
                        return Err(Error::Type("The input argument for the function <class 'sympy.physics.units.dimensions.Dimension'> must be dimensionless or have dimensions of angle.".into()));
                    }
                    if dicts.iter().all(Vec::is_empty) {
                        return Ok(vec![]);
                    }
                    return Err(Error::Type("The input arguments for the function <class 'sympy.physics.units.dimensions.Dimension'> must be dimensionless.".into()));
                }
                self.unit_typed_dependencies_for_name(system, &result)
            }
            _ => Err(Error::Type(format!(
                "Type {} not implemented for get_dimensional_dependencies",
                type_repr(&name)
            ))),
        }
    }
}
