use super::*;

#[test]
fn sparse_matches_dense_on_rectangular_rank_deficient_and_fill_in_systems() {
    let dom = Dom::QQ;
    let mut state = 1051_u64;
    for nrows in 0..9 {
        for ncols in 1..12 {
            for density in [1, 3, 7] {
                let mut dense = vec![vec![dom.zero(); ncols]; nrows];
                for row in &mut dense {
                    for value in row {
                        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                        if (state >> 32) % 8 < density {
                            *value = dom.from_int(((state >> 16) % 9) as i64 - 4);
                        }
                    }
                }
                let mut sparse: Vec<BTreeMap<usize, Coef>> = dense
                    .iter()
                    .map(|row| {
                        row.iter()
                            .cloned()
                            .enumerate()
                            .filter(|(_, v)| !v.is_zero())
                            .collect()
                    })
                    .collect();
                let expected = super::super::rref(&mut dense, &dom, false).unwrap();
                let actual = rref_sparse(&mut sparse, ncols, &dom).unwrap();
                assert_eq!(actual, expected);
                for (row, reference) in sparse.iter().zip(&dense) {
                    for (j, value) in reference.iter().enumerate() {
                        assert_eq!(row.get(&j).unwrap_or(&dom.zero()), value);
                    }
                    assert!(row.values().all(|v| !v.is_zero()));
                }
            }
        }
    }
}
