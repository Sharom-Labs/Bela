//! Exact affine-span keys, over formal terms of total-real expressions.
use std::collections::{BTreeMap, BTreeSet, HashMap};

use num_rational::BigRational;
use bela_core::{Context, Error, Expr, Func, Node, Number, Result};
use bela_core::{build::expand::Hints, order::sort_key, traverse::post_order};

pub type Row = BTreeMap<Expr, BigRational>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Family {
    pub basis: BTreeSet<Row>,
    pub remainder: Row,
}

fn normal_form(c: &Context, e: &Expr) -> Result<Expr> {
    c.expand_hints(
        e,
        &Hints {
            log: false,
            power_base: false,
            power_exp: false,
            ..Hints::default()
        },
    )
}

fn accumulate(row: &mut Row, atom: Expr, value: BigRational) {
    let entry = row.entry(atom);
    let entry = match entry {
        std::collections::btree_map::Entry::Vacant(e) => {
            if value != BigRational::default() {
                e.insert(value);
            }
            return;
        }
        std::collections::btree_map::Entry::Occupied(e) => e,
    };
    let mut entry = entry;
    *entry.get_mut() += value;
    if *entry.get() == BigRational::default() {
        entry.remove();
    }
}

fn row(c: &Context, e: &Expr) -> Result<Row> {
    let e = normal_form(c, e)?;
    let terms = match e.node() {
        Node::Add(terms) => terms,
        _ => std::slice::from_ref(&e),
    };
    let mut result = Row::new();
    for term in terms {
        let (q, atom) = if let Some(q) = term.as_number().and_then(Number::to_big_rational) {
            (q, c.one())
        } else {
            let (q, atom) = c.as_coeff_mul_rational(term);
            (
                q.expr(c)
                    .as_number()
                    .and_then(Number::to_big_rational)
                    .ok_or_else(|| {
                        Error::InvalidArgument("non-rational coefficient in affine span".into())
                    })?,
                atom,
            )
        };
        accumulate(&mut result, atom, q);
    }
    Ok(result)
}

fn subtract(row: &mut Row, basis: &Row, pivot: &Expr) {
    if let Some(factor) = row.get(pivot).cloned() {
        for (atom, coeff) in basis {
            accumulate(row, atom.clone(), -(&factor * coeff));
        }
    }
}

#[derive(Default)]
pub(super) struct Rows(HashMap<Expr, Row>);

impl Rows {
    fn get(&mut self, c: &Context, e: &Expr) -> Result<Row> {
        if let Some(row) = self.0.get(e) {
            return Ok(row.clone());
        }
        let row = row(c, e)?;
        self.0.insert(e.clone(), row.clone());
        Ok(row)
    }

    pub(super) fn affine(
        &mut self,
        c: &Context,
        bases: impl IntoIterator<Item = Expr>,
        offset: &Expr,
    ) -> Result<Family> {
        let mut pivots = Vec::<(Expr, Row)>::new();
        for expr in bases {
            let mut row = self.get(c, &expr)?;
            for (pivot, basis) in &pivots {
                subtract(&mut row, basis, pivot);
            }
            if let Some(pivot) = row.keys().min_by_key(|atom| sort_key(atom)).cloned() {
                let scale = row[&pivot].clone();
                for coeff in row.values_mut() {
                    *coeff /= &scale;
                }
                for (_, basis) in &mut pivots {
                    subtract(basis, &row, &pivot);
                }
                pivots.push((pivot, row));
            }
        }
        let mut remainder = self.get(c, offset)?;
        for (pivot, basis) in &pivots {
            subtract(&mut remainder, basis, pivot);
        }
        Ok(Family {
            basis: pivots.into_iter().map(|(_, row)| row).collect(),
            remainder,
        })
    }
}

pub fn family(
    c: &Context,
    expr: &Expr,
    variables: &[Expr],
    linear: &[Expr],
    nonlinear: &[Expr],
    canonical: &[Expr],
) -> Result<Family> {
    let declared: BTreeSet<_> = variables.iter().chain(linear).chain(nonlinear).collect();
    for e in post_order(std::slice::from_ref(expr)) {
        let allowed = match e.node() {
            Node::Symbol(_) => declared.contains(&e),
            Node::Number(Number::Integer(_) | Number::Rational(_))
            | Node::Add(_)
            | Node::Mul(_)
            | Node::Func(Func::Sin | Func::Cos | Func::Exp, _) => true,
            Node::Pow([_, exp]) => {
                matches!(exp.as_number(), Some(Number::Integer(n)) if !n.is_negative())
            }
            _ => false,
        };
        if !allowed {
            return Err(Error::InvalidArgument(
                "expression is outside the total-real grammar".into(),
            ));
        }
    }
    if canonical.len() != variables.len() + nonlinear.len() {
        return Err(Error::InvalidArgument(
            "incorrect number of canonical symbols".into(),
        ));
    }
    let rename = variables
        .iter()
        .chain(nonlinear)
        .cloned()
        .zip(canonical.iter().cloned())
        .collect::<Vec<_>>();
    let expression = normal_form(c, &c.xreplace_pairs_pub(expr, &rename))?;
    let mut zero = linear
        .iter()
        .map(|p| (p.clone(), c.zero()))
        .collect::<Vec<_>>();
    let offset = c.xreplace_pairs_pub(&expression, &zero);
    let mut bases = Vec::with_capacity(linear.len());
    let mut reconstruction = vec![offset.clone()];
    for (i, p) in linear.iter().enumerate() {
        zero[i].1 = c.one();
        let basis = c.sub(&c.xreplace_pairs_pub(&expression, &zero), &offset)?;
        zero[i].1 = c.zero();
        reconstruction.push(c.mul(vec![p.clone(), basis.clone()])?);
        bases.push(basis);
    }
    if !normal_form(c, &c.sub(&expression, &c.add(reconstruction)?)?)?.is_zero() {
        return Err(Error::InvalidArgument(
            "expression must be jointly affine in the linear parameters".into(),
        ));
    }
    Rows::default().affine(c, bases, &offset)
}
