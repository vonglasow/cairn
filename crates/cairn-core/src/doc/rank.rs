//! Fractional ranks: a key between two keys, so an order is one field.

const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
const BASE: usize = DIGITS.len();

fn digit(s: &[u8], i: usize) -> usize {
    s.get(i)
        .and_then(|c| DIGITS.iter().position(|d| d == c))
        .unwrap_or(0)
}

fn mid(lo: &[u8], hi: Option<&[u8]>, out: &mut Vec<u8>) {
    if let Some(hi) = hi {
        let n = (0..hi.len())
            .take_while(|&i| digit(lo, i) == digit(hi, i))
            .count();
        if n > 0 {
            out.extend_from_slice(&hi[..n]);
            mid(lo.get(n..).unwrap_or(&[]), Some(&hi[n..]), out);
            return;
        }
    }
    let l = digit(lo, 0);
    let h = hi.map_or(BASE, |h| digit(h, 0));
    if h - l > 1 {
        out.push(DIGITS[(l + h) / 2]);
    } else if let Some(hi) = hi.filter(|h| h.len() > 1) {
        out.push(hi[0]);
    } else {
        out.push(DIGITS[l]);
        mid(lo.get(1..).unwrap_or(&[]), None, out);
    }
}

/// A rank after `lo` and before `hi`; none of them means the end.
pub fn between(lo: Option<&str>, hi: Option<&str>) -> String {
    let mut out = Vec::new();
    mid(lo.unwrap_or("").as_bytes(), hi.map(str::as_bytes), &mut out);
    out.into_iter().map(char::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rank_falls_between_its_neighbours() {
        let cases: [(Option<&str>, Option<&str>); 6] = [
            (None, None),
            (Some("a"), None),
            (None, Some("a")),
            (Some("a"), Some("b")),
            (Some("a"), Some("a1")),
            (Some("az"), Some("b")),
        ];
        for (lo, hi) in cases {
            let r = between(lo, hi);
            if let Some(lo) = lo {
                assert!(lo < r.as_str(), "{lo} < {r}");
            }
            if let Some(hi) = hi {
                assert!(r.as_str() < hi, "{r} < {hi}");
            }
        }
    }

    #[test]
    fn a_thousand_ranks_in_one_place_stay_ordered() {
        let mut lo = between(None, None);
        let hi = between(Some(&lo), None);
        let mut last = hi.clone();
        for _ in 0..1000 {
            let r = between(Some(&lo), Some(&last));
            assert!(lo < r && r < last);
            last = r;
        }
        assert!(last.len() < 250, "{}", last.len());
        lo = between(Some(&last), None);
        assert!(lo > last);
    }
}
