//! Sharing one cut across several pieces of content in proportion to their size.

/// Token targets that remove `excess` tokens from `sizes`, each piece keeping the same
/// fraction of itself. A piece is never cut below `floor`; one already at or under the floor
/// keeps its size. Rounding is down, so without the floor the targets free at least `excess`.
pub fn even_targets(sizes: &[usize], excess: usize, floor: usize) -> Vec<usize> {
    let shrinkable: u128 = sizes.iter().filter(|&&s| s > floor).map(|&s| s as u128).sum();
    if shrinkable == 0 {
        return sizes.to_vec();
    }
    let keep = shrinkable.saturating_sub(excess as u128);
    sizes
        .iter()
        .map(|&size| {
            if size <= floor {
                return size;
            }
            let share = (size as u128 * keep / shrinkable) as usize;
            share.max(floor)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_piece_keeps_the_same_fraction() {
        assert_eq!(even_targets(&[100, 200, 400], 350, 0), vec![50, 100, 200]);
    }

    #[test]
    fn frees_at_least_the_excess_when_the_floor_does_not_bind() {
        for excess in 0..=287 {
            let sizes = [97, 131, 59]; // 287 in all
            let targets = even_targets(&sizes, excess, 0);
            let freed: usize = sizes.iter().zip(&targets).map(|(s, t)| s - t).sum();
            assert!(freed >= excess, "excess {excess} freed {freed}");
        }
    }

    #[test]
    fn floor_is_respected_and_small_pieces_are_left_alone() {
        assert_eq!(even_targets(&[10, 500, 500], 990, 32), vec![10, 32, 32]);
    }

    #[test]
    fn nothing_to_cut_keeps_sizes() {
        assert_eq!(even_targets(&[5, 6], 100, 32), vec![5, 6]);
        assert_eq!(even_targets(&[], 100, 0), Vec::<usize>::new());
    }
}
