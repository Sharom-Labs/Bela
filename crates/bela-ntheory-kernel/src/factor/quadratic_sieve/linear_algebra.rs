//! Dependencies among the relations' exponent vectors modulo 2: rows that
//! hold a column no other row holds are removed first, then a bit-packed
//! Gaussian elimination by column operations (Koc and Arachchige, "A fast
//! algorithm for Gaussian elimination over GF(2)", 1991) leaves every
//! unmarked row the sum of the marked rows of its remaining columns.

/// Subsets of the rows (each given by its odd columns, below `columns`)
/// whose columns cancel; at most `wanted` of them, with the number of
/// further relations that would make a dependency certain (zero when some
/// were found). Most columns hold a single row, which no dependency can
/// use, so those rows go first: without that the matrix would be far too
/// large at the upper sizes.
pub(super) fn dependencies(
    rows: &[Vec<u32>],
    columns: usize,
    wanted: usize,
) -> (Vec<Vec<usize>>, usize) {
    let mut alive = vec![true; rows.len()];
    let mut weights = vec![0u32; columns];
    loop {
        weights.fill(0);
        for (row, _) in rows.iter().zip(&alive).filter(|(_, alive)| **alive) {
            for &column in row {
                weights[column as usize] += 1;
            }
        }
        let mut removed = false;
        for (row, alive) in rows.iter().zip(alive.iter_mut()) {
            if *alive && row.iter().any(|&column| weights[column as usize] == 1) {
                *alive = false;
                removed = true;
            }
        }
        if !removed {
            break;
        }
    }
    // The remaining columns, renumbered.
    let mut renumbered = vec![u32::MAX; columns];
    let mut used_columns = 0usize;
    for (column, &weight) in weights.iter().enumerate() {
        if weight > 0 {
            renumbered[column] = used_columns as u32;
            used_columns += 1;
        }
    }
    // More rows than columns plus a margin only cost time.
    let kept: Vec<usize> = (0..rows.len())
        .filter(|&i| alive[i])
        .take(used_columns + 64)
        .collect();
    let words = used_columns.div_ceil(64).max(1);
    let mut matrix = vec![0u64; kept.len() * words];
    for (r, &i) in kept.iter().enumerate() {
        for &column in &rows[i] {
            let c = renumbered[column as usize] as usize;
            matrix[r * words + c / 64] ^= 1u64 << (c % 64);
        }
    }
    let count = kept.len();
    let mut pivot_of: Vec<Option<usize>> = vec![None; count];
    let mut pivot_row = vec![0u64; words];
    for column in 0..used_columns {
        let (word, bit) = (column / 64, 1u64 << (column % 64));
        let Some(i) =
            (0..count).find(|&i| pivot_of[i].is_none() && matrix[i * words + word] & bit != 0)
        else {
            continue;
        };
        // Add the column to every other column of the pivot row, so the
        // pivot row keeps this column alone.
        let row = &mut matrix[i * words..(i + 1) * words];
        pivot_row.copy_from_slice(row);
        pivot_row[word] ^= bit;
        row.fill(0);
        row[word] = bit;
        pivot_of[i] = Some(column);
        for (j, other) in matrix.chunks_exact_mut(words).enumerate() {
            if j != i && other[word] & bit != 0 {
                for (a, b) in other.iter_mut().zip(&pivot_row) {
                    *a ^= b;
                }
            }
        }
    }
    // A row with no pivot is the sum of the pivot rows of its columns.
    let mut row_of_pivot = vec![usize::MAX; used_columns];
    for (i, pivot) in pivot_of.iter().enumerate() {
        if let Some(column) = pivot {
            row_of_pivot[*column] = i;
        }
    }
    let mut out: Vec<Vec<usize>> = vec![];
    for i in 0..count {
        if pivot_of[i].is_some() {
            continue;
        }
        let mut dependency = vec![kept[i]];
        let row = &matrix[i * words..(i + 1) * words];
        let mut complete = true;
        for (w, &bits) in row.iter().enumerate() {
            let mut bits = bits;
            while bits != 0 {
                let column = w * 64 + bits.trailing_zeros() as usize;
                bits &= bits - 1;
                // Every column left in an unmarked row has a pivot.
                match row_of_pivot.get(column) {
                    Some(&r) if r != usize::MAX => dependency.push(kept[r]),
                    _ => complete = false,
                }
            }
        }
        if complete {
            out.push(dependency);
        }
        if out.len() == wanted {
            break;
        }
    }
    let deficit = if out.is_empty() {
        used_columns.saturating_sub(kept.len()) + 16
    } else {
        0
    };
    (out, deficit)
}
