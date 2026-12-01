//! Galloping search: probes 1, 2, 4, ... then bisects. Each probe costs about as much as
//! the prefix it builds, so the work grows with what is kept, not with the input.

/// Largest `i < len` for which `probe(i)` is `Some`, assuming `probe` is monotone
/// (true up to some index, false after). Returns that index and its value.
pub(crate) fn gallop<T>(len: usize, mut probe: impl FnMut(usize) -> Option<T>) -> Option<(usize, T)> {
    if len == 0 {
        return None;
    }
    let mut best = (0, probe(0)?);
    let mut next = 1;
    while next < len {
        match probe(next) {
            Some(found) => {
                best = (next, found);
                next *= 2;
            }
            None => break,
        }
    }
    let (mut lo, mut hi) = (best.0 + 1, next.min(len));
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        match probe(mid) {
            Some(found) => {
                best = (mid, found);
                lo = mid + 1;
            }
            None => hi = mid,
        }
    }
    Some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_last_true_index() {
        for len in 1..70 {
            for limit in 0..len {
                let mut calls = 0;
                let found = gallop(len, |i| {
                    calls += 1;
                    (i <= limit).then_some(i * 10)
                });
                assert_eq!(found, Some((limit, limit * 10)), "len {len} limit {limit}");
                assert!(calls <= 2 * (usize::BITS - len.leading_zeros()) as usize + 2);
            }
        }
    }

    #[test]
    fn none_when_nothing_fits() {
        assert_eq!(gallop(5, |_| None::<()>), None);
        assert_eq!(gallop(0, |_| Some(())), None);
    }
}
