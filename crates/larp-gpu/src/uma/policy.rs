//! Pure policies shared with standalone Linux regression tests.
pub const TRACE: u32 = 1;
pub const REUSE: u32 = 32;
pub const FENCE: u32 = 16;
pub const PREP: u32 = 8;
pub const SCHEDULE: u32 = 4;
pub const WORKERS: u32 = 2;

pub fn parse(text: &str) -> Result<u32, String> {
    let mut bits = 0;
    if text.is_empty() {
        return Ok(0);
    }
    for flag in text.split(',') {
        bits |= match flag {
            "trace" => TRACE,
            "reuse" => REUSE,
            "fence" => FENCE,
            "prep" => PREP,
            "schedule" => SCHEDULE,
            "workers" => WORKERS,
            _ => return Err(format!("unknown --uma option {flag:?}")),
        };
    }
    Ok(bits)
}

#[test]
fn explicit_only() {
    assert_eq!(parse(""), Ok(0));
    assert_eq!(parse("trace,trace"), Ok(TRACE));
    assert!(parse("trace,typo").is_err());
}

// Reserve two of the automatic translator slots on 16-way hosts.
// Explicit LARP_THIN_THREADS is handled first by the caller.
pub fn translators(logical: usize, limit: bool) -> usize {
    let stock = (logical / 2).clamp(2, 8);
    if limit {
        stock.min((logical * 3 / 8).max(2))
    } else {
        stock
    }
}
#[test]
fn translator_bounds() {
    assert_eq!(parse("workers"), Ok(WORKERS));
    assert_eq!(translators(16, true), 6);
    assert_eq!(translators(16, false), 8);
    for n in 1..=128 {
        assert!((2..=translators(n, false)).contains(&translators(n, true)));
    }
}

// Prefer the greatest remaining work for the inline translator only
// when batch pressure exceeds the pool. Stable ties preserve FIFO.
pub fn steal_index(weights: impl Iterator<Item = u64>) -> usize {
    weights
        .enumerate()
        .fold(
            (0, 0),
            |best, (i, n)| if n > best.1 { (i, n) } else { best },
        )
        .0
}
#[test]
fn longest_stable() {
    assert_eq!(parse("trace,schedule"), Ok(TRACE | SCHEDULE));
    assert_eq!(steal_index([2, 6, 6, 1].into_iter()), 1);
    assert_eq!(steal_index([0, 0].into_iter()), 0);
}

// Exact pairwise identity check for short batches avoids building a hash table.
pub fn repeated<T: Copy + Eq>(values: &[T], null: T) -> bool {
    values
        .iter()
        .enumerate()
        .any(|(i, &value)| value != null && values[..i].contains(&value))
}
#[test]
fn same_duplicate_semantics() {
    assert_eq!(parse("prep"), Ok(PREP));
    for mut bits in 0..4096 {
        let v: [u8; 6] = std::array::from_fn(|_| {
            let n = bits % 4;
            bits /= 4;
            n as u8
        });
        let mut seen = std::collections::HashSet::new();
        assert_eq!(
            repeated(&v, 0),
            v.iter().any(|&x| x != 0 && !seen.insert(x))
        );
    }
}

// Never treat the D3D12 device-removal sentinel as a completed submission.
pub fn completed(done: u64, value: u64) -> bool {
    done != u64::MAX && done >= value
}
#[test]
fn fence_boundaries() {
    assert_eq!(parse("fence"), Ok(FENCE));
    assert!(!completed(6, 7));
    assert!(completed(7, 7));
    assert!(completed(8, 7));
    assert!(!completed(u64::MAX, 7));
}

// First fit, then inspect at most four additional ranges. Exact fits
// preserve larger holes for subsequent uploads. No lifetime or size change.
pub fn upload_fit(free: &std::collections::BTreeMap<u64, u64>, len: u64) -> Option<(u64, u64)> {
    let mut ranges = free.iter();
    let (&at, &size) = ranges.find(|&(_, &n)| n >= len)?;
    let mut best = (at, size);
    if size != len {
        for (&offset, &n) in ranges.take(4) {
            if n >= len && n < best.1 {
                best = (offset, n);
            }
            if n == len {
                break;
            }
        }
    }
    Some(best)
}
#[test]
fn fit_only_free_ranges() {
    assert_eq!(parse("reuse"), Ok(REUSE));
    let free = [(0, 16), (32, 2), (64, 8), (80, 4)].into_iter().collect();
    assert_eq!(upload_fit(&free, 4), Some((80, 4)));
    assert_eq!(upload_fit(&free, 5), Some((64, 8)));
    assert_eq!(upload_fit(&free, 17), None);
    for len in 1..=16 {
        let (at, n) = upload_fit(&free, len).unwrap();
        assert_eq!(free.get(&at), Some(&n));
        assert!(n >= len);
    }
}
#[test]
fn switches_are_independent() {
    let bits = parse("workers,schedule,prep,fence,reuse").unwrap();
    assert_eq!(bits, 62);
    assert_eq!(bits & TRACE, 0);
}
