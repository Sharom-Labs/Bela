//! `ImmutableDenseMatrix` as a node: `ImmutableDenseMatrix(rows, cols,
//! Tuple(*entries))`, with the entries in row-major order (SymPy's
//! `ImmutableDenseMatrix._fromrep`).

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};
use crate::matrix_data::Matrix;

/// The node for the dense matrix `m`.
pub fn from_matrix(ctx: &Context, m: &Matrix) -> Expr {
    let entries = ctx.intern(Node::Compound(Compound::Tuple, m.data.clone().into()));
    raw(
        ctx,
        false,
        vec![ctx.int(m.rows as i64), ctx.int(m.cols as i64), entries],
    )
}

/// The dense matrix of an explicit matrix node.
pub fn to_matrix(e: &Expr) -> Result<Matrix> {
    match explicit_kind(e) {
        Some(false) => {
            let a = e.args();
            let dim = |x: &Expr| {
                as_int(x)
                    .and_then(|v| usize::try_from(v).ok())
                    .ok_or_else(|| Error::InvalidArgument("matrix dimension".into()))
            };
            Ok(Matrix {
                rows: dim(&a[0])?,
                cols: dim(&a[1])?,
                data: a[2].args().to_vec(),
            })
        }
        // `ImmutableSparseMatrix(rows, cols, Dict({(i, j): v}))`: the
        // stored entries; the rest are zeros.
        Some(true) => {
            let a = e.args();
            let dim = |x: &Expr| {
                as_int(x)
                    .and_then(|v| usize::try_from(v).ok())
                    .ok_or_else(|| Error::InvalidArgument("matrix dimension".into()))
            };
            let (rows, cols) = (dim(&a[0])?, dim(&a[1])?);
            let mut data = vec![e.context().zero(); rows * cols];
            for item in a[2].args() {
                let (key, v) = (&item.args()[0], &item.args()[1]);
                let (i, j) = (dim(&key.args()[0])?, dim(&key.args()[1])?);
                if i >= rows || j >= cols {
                    return Err(Error::InvalidArgument("sparse matrix index".into()));
                }
                data[i * cols + j] = v.clone();
            }
            Ok(Matrix { rows, cols, data })
        }
        _ => Err(Error::Type(format!(
            "{} is not an explicit matrix",
            crate::order::class_name(e)
        ))),
    }
}

/// `ImmutableDenseMatrix(rows, cols, entries)`: the entries must number
/// `rows*cols`.
pub fn new(ctx: &Context, rows: usize, cols: usize, data: Vec<Expr>) -> Result<Expr> {
    if data.len() != rows * cols {
        return Err(Error::InvalidArgument(
            "List length should be equal to rows*columns".into(),
        ));
    }
    Ok(from_matrix(ctx, &Matrix { rows, cols, data }))
}

/// The class of `Dict` (a Python class, set when the bindings load it), for
/// the entries of an `ImmutableSparseMatrix`.
static DICT: std::sync::OnceLock<crate::opaque::OpaqueClass> = std::sync::OnceLock::new();

/// Register the `Dict` class.
pub fn set_dict_class(c: crate::opaque::OpaqueClass) {
    let _ = DICT.set(c);
}

/// A number of nodes, as a key to sort by.
struct Nodes(f64);

impl PartialEq for Nodes {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Nodes {}

impl PartialOrd for Nodes {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Nodes {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// The `ImmutableSparseMatrix` node of `m`: `(rows, cols, Dict(...))`
/// with the stored entries in `ordered` order. Native callers use the engine
/// Dict class when no Python Dict class has been registered.
pub fn from_matrix_sparse(ctx: &Context, m: &Matrix) -> Expr {
    from_matrix_sparse_counted(ctx, m, &mut Default::default())
}

/// [`from_matrix_sparse`] for many matrices that can be entries of each
/// other: all entries must live as long as `counts`.
pub fn from_matrix_sparse_counted(
    ctx: &Context,
    m: &Matrix,
    counts: &mut crate::order::NodeCounts,
) -> Expr {
    let mut items = vec![];
    for i in 0..m.rows {
        for j in 0..m.cols {
            let v = m.get(i, j);
            if crate::matrix_data::stored(v) {
                let key = ctx.tuple_(vec![ctx.int(i as i64), ctx.int(j as i64)]);
                items.push((
                    Nodes(1.0 + (3.0 + counts.of(v))),
                    ctx.tuple_(vec![key, v.clone()]),
                ));
            }
        }
    }
    // The order of `ordered`: by the number of nodes, and then by the place,
    // which no two entries share. So no entry's own key is needed, which would
    // be as long as everything in it.
    items.sort_by(|a, b| a.0.cmp(&b.0));
    let items: Vec<Expr> = items.into_iter().map(|(_, item)| item).collect();
    let d = if let Some(dict) = DICT.get() {
        ctx.opaque(dict, &items)
    } else {
        crate::containers::dict_of_ordered(ctx, items)
    };
    let d = match d {
        Ok(d) => d,
        Err(error) => {
            crate::defer_error(error);
            return ctx.nan();
        }
    };
    raw(
        ctx,
        true,
        vec![ctx.int(m.rows as i64), ctx.int(m.cols as i64), d],
    )
}

/// The node of `m` in the class of the explicit matrix `like` (sparse
/// stays sparse).
pub fn from_matrix_like(like: &Expr, m: &Matrix) -> Expr {
    let ctx = like.context();
    if explicit_kind(like) == Some(true) {
        return from_matrix_sparse(&ctx, m);
    }
    from_matrix(&ctx, m)
}

/// The node of `m` in the class `classof(a, b)` gives explicit matrices
/// (sparse, of the higher priority, if either is).
pub fn from_matrix_of(a: &Expr, b: &Expr, m: &Matrix) -> Expr {
    if explicit_kind(b) == Some(true) {
        return from_matrix_like(b, m);
    }
    from_matrix_like(a, m)
}

// The two explicit layouts are kernel data. Their head codes retain the
// legacy Mat payload indices 0 and 1; symbolic matrix classes live above us.
use crate::ext::{ExtFamily, ExtHead, families::MAT, flags::*};

pub const EXPLICIT_FLAGS: u32 = EXPR
    | NOT_A_NUMBER
    | FIXED_COMMUTATIVITY
    | MAYBE_NC
    | POWER
    | ADD_POSTPROCESS
    | MUL_POSTPROCESS
    | DOIT
    | DERIVATIVE;
pub const DENSE: Compound = Compound::Ext(ExtHead::new(MAT, 0, EXPLICIT_FLAGS));
pub const SPARSE: Compound = Compound::Ext(ExtHead::new(MAT, 1, EXPLICIT_FLAGS));

fn raw(ctx: &Context, sparse: bool, args: Vec<Expr>) -> Expr {
    ctx.intern(Node::Compound(
        if sparse { SPARSE } else { DENSE },
        args.into(),
    ))
}

pub fn explicit_kind(e: &Expr) -> Option<bool> {
    match e.node() {
        Node::Compound(Compound::Ext(h), _) if h.family == MAT && h.index < 2 => Some(h.index == 1),
        _ => None,
    }
}

pub fn is_explicit(e: &Expr) -> bool {
    explicit_kind(e).is_some()
}

pub fn as_int(e: &Expr) -> Option<i64> {
    match e.as_number() {
        Some(crate::Number::Integer(i)) => i.to_i64(),
        _ => None,
    }
}

/// The matrix attribute, not a dependency on symbolic matrix algorithms.
pub fn is_matrix(e: &Expr) -> bool {
    crate::ext::head(e).is_some_and(|h| crate::ext::family(h.family).is_matrix(h))
}

pub fn is_symbol_like(e: &Expr) -> bool {
    crate::ext::head(e).is_some_and(|h| crate::ext::family(h.family).is_symbol_like(h))
}

/// Map entries without importing a dense algorithm or symbolic class.
pub fn map(_cx: &Context, e: &Expr, f: &mut dyn FnMut(&Expr) -> Result<Expr>) -> Result<Expr> {
    let mut matrix = to_matrix(e)?;
    for value in &mut matrix.data {
        *value = f(value)?;
    }
    Ok(from_matrix_like(e, &matrix))
}

/// Map an explicit matrix with a function that sends implicit zeros to zero.
/// What a substitution in an explicit matrix visits: its entries, for a sparse
/// one the stored entries and then the zero of all others. The dimensions and
/// the keys are no part of its value.
pub(crate) fn entries(e: &Expr) -> Option<Vec<Expr>> {
    let sparse = explicit_kind(e)?;
    let entries = &e.args()[2];
    Some(match sparse {
        false => entries.args().to_vec(),
        true => entries
            .args()
            .iter()
            .map(|item| item.args()[1].clone())
            .chain([e.context().zero()])
            .collect(),
    })
}

/// The explicit matrix `e` with other [`entries`].
pub(crate) fn with_entries(cx: &Context, e: &Expr, mut new: Vec<Expr>) -> Result<Expr> {
    if explicit_kind(e) == Some(true) {
        let zero = new.pop().unwrap_or_else(|| cx.zero());
        let mut values = new.into_iter();
        if !crate::matrix_data::stored(&zero) {
            return map_zero_preserving(cx, e, &mut |x| Ok(values.next().unwrap_or(x.clone())));
        }
        let mut matrix = to_matrix(e)?;
        matrix.data.fill(zero);
        for (item, value) in e.args()[2].args().iter().zip(values) {
            let at = |k: usize| as_int(&item.args()[0].args()[k]).unwrap_or(0) as usize;
            matrix.data[at(0) * matrix.cols + at(1)] = value;
        }
        return Ok(from_matrix_like(e, &matrix));
    }
    let matrix = to_matrix(e)?;
    self::new(cx, matrix.rows, matrix.cols, new)
}

/// Do not visit or allocate any of the missing entries of a sparse matrix.
pub(crate) fn map_zero_preserving(
    cx: &Context,
    e: &Expr,
    f: &mut dyn FnMut(&Expr) -> Result<Expr>,
) -> Result<Expr> {
    if explicit_kind(e) != Some(true) {
        return map(cx, e, f);
    }
    let args = e.args();
    let entries = &args[2];
    let mut mapped = Vec::with_capacity(entries.args().len());
    for item in entries.args() {
        let value = f(&item.args()[1])?;
        if crate::matrix_data::stored(&value) {
            mapped.push(cx.tuple_(vec![item.args()[0].clone(), value]));
        }
    }
    let entries = cx.rebuild_r(entries, mapped)?;
    Ok(raw(
        cx,
        true,
        vec![args[0].clone(), args[1].clone(), entries],
    ))
}

/// An explicit node can be named, rebuilt and mapped without installing the
/// matrix-expression crate. Symbolic heads still require their own family.
pub(crate) struct ExplicitFamily;
impl ExtFamily for ExplicitFamily {
    fn name(&self, h: ExtHead) -> &'static str {
        match h.index {
            0 => "ImmutableDenseMatrix",
            1 => "ImmutableSparseMatrix",
            _ => {
                let _ = crate::ext::required::missing(
                    "bela-matrices",
                    "symbolic matrix class metadata",
                );
                "UnregisteredExtension"
            }
        }
    }
    fn rebuild(&self, cx: &Context, h: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        if h.index < 2 {
            let built = raw(cx, h.index == 1, args);
            // The entries must fit the dimensions.
            let matrix = to_matrix(&built)?;
            if matrix.data.len() != matrix.rows * matrix.cols {
                return Err(Error::InvalidArgument(
                    "List length should be equal to rows*columns".into(),
                ));
            }
            Ok(built)
        } else {
            Err(crate::ext::required::missing(
                "bela-matrices",
                "symbolic matrix rebuild",
            ))
        }
    }
    fn facts(&self, h: ExtHead) -> Option<&'static [(crate::assume::Fact, bool)]> {
        (h.index < 2).then(|| crate::assume::class_defaults(self.name(h)))
    }
    fn is_matrix(&self, h: ExtHead) -> bool {
        if h.index >= 2 {
            let _ =
                crate::ext::required::missing("bela-matrices", "symbolic matrix classification");
        }
        h.index < 2
    }
    fn shape(&self, e: &Expr) -> Option<Result<crate::ext::ShapeAttr>> {
        is_explicit(e).then(|| Ok(Some(Some(e.args()[..2].to_vec()))))
    }
    fn kind(&self, _e: &Expr) -> Option<crate::kind::Kind> {
        Some(crate::kind::Kind::Matrix)
    }
    fn class_key(&self, _h: ExtHead) -> Option<(i64, i64)> {
        Some((5, 0))
    }
    fn diff_wrt(&self, h: ExtHead) -> Option<bool> {
        (h.index < 2).then_some(true)
    }
    fn doit(&self, cx: &Context, e: &Expr, args: Vec<Expr>) -> Option<Result<Expr>> {
        Some(Ok(cx.rebuild_raw(e.node(), args)))
    }
    fn derivative(&self, cx: &Context, e: &Expr, s: &Expr) -> Option<Result<Expr>> {
        Some(map(cx, e, &mut |value| cx.diff1(value, s)))
    }
    fn zero_like(&self, cx: &Context, e: &Expr) -> Option<Result<Expr>> {
        Some(to_matrix(e).and_then(|m| new(cx, m.rows, m.cols, vec![cx.zero(); m.data.len()])))
    }
    fn getitem_flat(&self, e: &Expr, index: &Expr) -> Option<Result<Expr>> {
        Some(getitem_flat(e, index))
    }
    fn elementwise(
        &self,
        cx: &Context,
        e: &Expr,
        f: &mut dyn FnMut(&Expr) -> Result<Expr>,
    ) -> Option<Result<Expr>> {
        Some(map(cx, e, f))
    }
}

/// Kernel sequence indexing for explicit layouts, also available without the
/// symbolic matrix family installed.
pub fn getitem_flat(e: &Expr, k: &Expr) -> Result<Expr> {
    let Some(index) = as_int(k) else {
        return Err(Error::Index(
            "Only integers may be used when addressing the matrix with a single index.".into(),
        ));
    };
    let m = to_matrix(e)?;
    let count = m.data.len() as i64;
    if index < -count || index >= count {
        return Err(Error::Index("index out of range".into()));
    }
    Ok(m.data[index.rem_euclid(count.max(1)) as usize].clone())
}

/// The layout's own str/repr do not require symbolic matrix algorithms.
pub(crate) struct ExplicitDisplay;
impl crate::display::rules::DisplayRules for ExplicitDisplay {
    fn str(&self, p: &mut crate::display::StrPrinter<'_>, e: &Expr) -> Option<String> {
        is_explicit(e).then(|| p.matrix_table(e))
    }
    fn repr(&self, p: &mut crate::display::ReprPrinter<'_>, e: &Expr) -> Option<String> {
        let m = to_matrix(e).ok()?;
        let name = if explicit_kind(e)? {
            "ImmutableSparseMatrix"
        } else {
            "ImmutableDenseMatrix"
        };
        if (m.rows == 0) != (m.cols == 0) {
            return Some(format!("{name}({}, {}, [])", m.rows, m.cols));
        }
        let rows: Vec<String> = (0..m.rows)
            .map(|i| format!("[{}]", p.reprs(&m.data[i * m.cols..(i + 1) * m.cols])))
            .collect();
        Some(format!("{name}([{}])", rows.join(", ")))
    }
    fn precedence(&self, e: &Expr) -> Option<u32> {
        is_explicit(e).then_some(crate::display::precedence::ATOM)
    }
}
