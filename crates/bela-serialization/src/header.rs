//! What surrounds the nodes of a file.

use std::collections::HashSet;

use crate::catalogue::{self, CLASSES, Class, Order};
use crate::checksum::crc32;
use crate::error::{Error, Result};
use crate::primitives::{Input, Output};

/// Damaged by a transfer as text, as that of PNG.
const MAGIC: &[u8; 8] = b"\x89BELA\r\n\x1a";
const TAG: &[u8; 4] = b"EXPR";
const VERSION: u32 = 1;
const CHECKSUM: usize = 4;

/// The first release that reads files at all.
const FIRST: [u64; 3] = [0, 1, 4];

/// A whole file: `end` is the values.
pub(crate) fn assemble<'a>(
    rows: impl ExactSizeIterator<Item = (&'a Class, bool)> + Clone,
    count: usize,
    nodes: &[u8],
    end: &[u8],
) -> Vec<u8> {
    let mut out = Output::default();
    out.0.extend_from_slice(MAGIC);
    out.0.extend_from_slice(TAG);
    out.0.extend_from_slice(&VERSION.to_le_bytes());
    let needs = rows.clone().map(|(class, _)| class.since).max();
    for number in needs.unwrap_or(FIRST).max(FIRST) {
        out.uint(number);
    }
    out.count(rows.len());
    for (class, order) in rows {
        out.string(class.name);
        out.uint(class.revision);
        out.flag(order);
    }
    out.count(count);
    out.0.extend_from_slice(nodes);
    out.0.extend_from_slice(end);
    // No extras.
    out.uint(0);
    let checksum = crc32(&out.0);
    out.0.extend_from_slice(&checksum.to_le_bytes());
    out.0
}

/// A row of the class table: the class, and whether its arguments are in the
/// standard order.
pub(crate) type Row = (usize, bool);

pub(crate) struct Header<'a> {
    pub needs: [u64; 3],
    pub rows: Vec<Row>,
    /// The nodes, values, and extras.
    pub rest: Input<'a>,
}

pub(crate) fn read(file: &[u8]) -> Result<Header<'_>> {
    if !file.starts_with(MAGIC) {
        return Err(Error::NotAFile);
    }
    let end = file.len().checked_sub(CHECKSUM).ok_or(Error::EndsEarly)?;
    let (before, checksum) = file.split_at(end);
    // First, so that damage never looks like a later version. Every version
    // has this checksum, and everything up to `needs`, at the same place.
    if checksum != crc32(before).to_le_bytes() {
        return Err(Error::damaged("checksum mismatch"));
    }
    let mut input = Input::new(before);
    input.take(MAGIC.len())?;
    if input.take(TAG.len())? != TAG {
        return Err(Error::Content);
    }
    let version = input.take(4)?;
    let version = u32::from_le_bytes([version[0], version[1], version[2], version[3]]);
    let needs = [input.uint()?, input.uint()?, input.uint()?];
    if version == 0 {
        return Err(Error::damaged("it has version 0"));
    }
    if version != VERSION {
        return Err(Error::TooNew {
            needs,
            what: format!("version {version} of the format"),
        });
    }
    let mut rows = Vec::new();
    for _ in 0..input.count(3)? {
        rows.push(row(&mut input, needs)?);
    }
    if rows.iter().collect::<HashSet<_>>().len() != rows.len() {
        return Err(Error::damaged("a class is listed twice"));
    }
    Ok(Header {
        needs,
        rows,
        rest: input,
    })
}

/// A name of the file, safe to show.
fn short(name: &str) -> String {
    name.escape_debug().take(100).collect()
}

fn row(input: &mut Input, needs: [u64; 3]) -> Result<Row> {
    let (name, revision, order) = (input.string()?, input.uint()?, input.flag()?);
    if revision == 0 {
        return Err(Error::damaged("a class has revision 0"));
    }
    let class = catalogue::of_name(name, revision).ok_or_else(|| Error::TooNew {
        needs,
        what: format!("the class {} with revision {revision}", short(name)),
    })?;
    let wrong = match CLASSES[class].order {
        Order::Given => order,
        Order::Either => false,
        Order::Standard => !order,
    };
    if wrong {
        return Err(Error::damaged("a class has an order that it cannot have"));
    }
    Ok((class, order))
}

/// Names of values or extras: not empty, all different.
pub(crate) fn check_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Result<()> {
    let mut seen = HashSet::new();
    let mut names = names.into_iter().peekable();
    if names.peek().is_none() || !names.all(|name| !name.is_empty() && seen.insert(name)) {
        return Err(Error::damaged("a name is missing, empty, or repeated"));
    }
    Ok(())
}

/// The extras, up to the end of the file.
pub(crate) fn skip_extras(input: &mut Input, needs: [u64; 3]) -> Result<()> {
    let mut names = Vec::new();
    for _ in 0..input.count(3)? {
        let (name, must_understand) = (input.string()?, input.flag()?);
        let length = input.count(1)?;
        input.take(length)?;
        if must_understand {
            return Err(Error::TooNew {
                needs,
                what: format!("a part named {}", short(name)),
            });
        }
        names.push(name);
    }
    if !names.is_empty() {
        check_names(names)?;
    }
    if input.left() > 0 {
        return Err(Error::damaged("something follows its content"));
    }
    Ok(())
}
