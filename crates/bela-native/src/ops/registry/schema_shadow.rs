//! Offline comparison only. Neither adapter installs any row in this module.
use super::{
    TABLE,
    schema_table::{Source, classify, sources as groups},
};
use crate::Op;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Display, Write};
pub use bela_operation_schema::Shard;

fn identity(op: &Op) -> (*const Op, &'static str, &'static str, Option<&'static str>) {
    (op, op.name, op.sympy, op.receiver)
}

fn aliases(table: &[&'static Op]) -> BTreeMap<&'static str, *const Op> {
    let mut first = BTreeMap::new();
    for &op in table {
        for key in [op.name, op.sympy] {
            first.entry(key).or_insert(op as *const Op);
        }
    }
    first
}

fn sources() -> impl Iterator<Item = (&'static Source, usize, &'static Op)> {
    groups().iter().flat_map(|source| {
        source
            .ops
            .iter()
            .copied()
            .enumerate()
            .map(move |(slot, op)| (source, slot, op))
    })
}

/// Emit reviewable initial/update input, not a registration source at runtime.
pub fn inventory(shard: Shard) -> String {
    let mut output = String::from(
        "// Shadow rows in installation order. See docs/design/operation-schema.md.\ncollect! {\n",
    );
    for (source, slot, op) in
        sources().filter(|(source, _, op)| classify(source, op) == Some(shard))
    {
        write!(
            output,
            "    ({:?}, {slot}, {:?}, {:?}",
            source.key, op.name, op.sympy
        )
        .unwrap();
        if let Some(receiver) = op.receiver {
            write!(output, ", {receiver:?}").unwrap();
        }
        output.push_str("),\n");
    }
    output.push_str("}\n");
    output
}

#[derive(Default)]
pub struct Report {
    shard: &'static str,
    expected: usize,
    declared: usize,
    matched: usize,
    aliases: usize,
    identities: usize,
    order: usize,
    alias_mismatches: usize,
    details: Vec<String>,
}

impl Report {
    pub fn mismatches(&self) -> usize {
        self.identities + self.order + self.alias_mismatches
    }
}

impl Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "{} shard: {}/{} matched ({} declarations), {} lookup keys; mismatches: {} identity, {} install order, {} alias",
            self.shard,
            self.matched,
            self.expected,
            self.declared,
            self.aliases,
            self.identities,
            self.order,
            self.alias_mismatches
        )?;
        for detail in self.details.iter().take(20) {
            writeln!(f, "  {detail}")?;
        }
        Ok(())
    }
}

/// Hydrate candidate registrations through typed Rust op references, then
/// compare with the actual installed table (including aliases outside the
/// shard that can win first-match lookup). Never use the candidate to dispatch.
pub fn compare(shard: Shard) -> Report {
    let catalog: Vec<_> = sources().collect();
    let installed: Vec<_> = catalog
        .iter()
        .filter(|(s, _, op)| classify(s, op) == Some(shard))
        .map(|(_, _, op)| *op)
        .collect();
    let mut report = Report {
        expected: installed.len(),
        declared: shard.rows().len(),
        shard: shard.name(),
        ..Report::default()
    };
    if !catalog
        .iter()
        .map(|(_, _, op)| identity(op))
        .eq(TABLE.iter().map(|op| identity(op)))
    {
        report.identities += 1;
        report
            .details
            .push("named source inventory does not reproduce the production table".into());
    }
    let mut candidates = Vec::new();
    let mut covered = BTreeSet::new();
    let by_group: BTreeMap<_, _> = groups().iter().map(|s| (s.key, s)).collect();
    for row in shard.installed() {
        let bound = by_group
            .get(row.group)
            .and_then(|s| s.ops.get(row.slot))
            .copied();
        match bound {
            Some(op)
                if (row.name, row.qualified, row.receiver) == (op.name, op.sympy, op.receiver)
                    && covered.insert((row.group, row.slot)) =>
            {
                candidates.push(op)
            }
            _ => {
                report.identities += 1;
                report
                    .details
                    .push(format!("stale or duplicate binding: {row:?}"));
            }
        }
    }
    let counts = |ops: &[&Op]| {
        let mut counts = BTreeMap::new();
        for op in ops {
            *counts.entry(identity(op)).or_insert(0usize) += 1;
        }
        counts
    };
    let actual_counts = counts(&installed);
    let candidate_counts = counts(&candidates);
    for (op, n) in &actual_counts {
        let matched = (*n).min(*candidate_counts.get(op).unwrap_or(&0));
        report.matched += matched;
        if matched != *n {
            report.identities += n - matched;
            report
                .details
                .push(format!("missing: {} ({}) x{}", op.1, op.2, n - matched));
        }
    }
    for (op, n) in &candidate_counts {
        let extra = n.saturating_sub(*actual_counts.get(op).unwrap_or(&0));
        if extra > 0 {
            report.identities += extra;
            report
                .details
                .push(format!("extra: {} ({}) x{extra}", op.1, op.2));
        }
    }
    // Only call observed positional drift an order mismatch when membership agrees.
    if actual_counts == candidate_counts {
        for (pos, (old, new)) in installed.iter().zip(&candidates).enumerate() {
            if !std::ptr::eq(*old, *new) {
                report.order += 1;
                report
                    .details
                    .push(format!("position {pos}: {} != {}", old.sympy, new.sympy));
            }
        }
    }
    let keys: BTreeSet<_> = installed
        .iter()
        .chain(&candidates)
        .flat_map(|op| [op.name, op.sympy])
        .collect();
    // Compare the actual alias lookup with an offline splice. External rows stay
    // where the legacy installer puts them. All same-key collisions retain order.
    let mut substitution = candidates.iter().copied();
    let mut shadow_table: Vec<_> = catalog
        .iter()
        .filter_map(|(source, _, op)| {
            if classify(source, op) == Some(shard) {
                substitution.next()
            } else {
                Some(*op)
            }
        })
        .collect();
    shadow_table.extend(substitution);
    report.aliases = keys.len();
    let shadow_aliases = aliases(&shadow_table);
    let legacy_aliases = aliases(TABLE);
    for key in keys {
        if legacy_aliases.get(key) != shadow_aliases.get(key) {
            report.alias_mismatches += 1;
            report
                .details
                .push(format!("first-match lookup differs: {key}"));
        }
    }
    report
}

pub fn coverage() -> (usize, usize) {
    let declared: BTreeSet<_> = Shard::ALL
        .iter()
        .flat_map(|s| s.rows())
        .map(|r| (r.group, r.slot, r.name, r.qualified, r.receiver))
        .collect();
    let covered = sources()
        .filter(|(source, slot, op)| {
            declared.contains(&(source.key, *slot, op.name, op.sympy, op.receiver))
        })
        .count();
    (covered, TABLE.len())
}
