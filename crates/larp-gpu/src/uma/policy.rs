//! Pure policies shared with standalone Linux regression tests.
pub const TRACE: u32 = 1;
pub const WORKERS: u32 = 2;

pub fn parse(text: &str) -> Result<u32, String> {
    let mut bits = 0;
    if text.is_empty() {
        return Ok(0);
    }
    for flag in text.split(',') {
        bits |= match flag {
            "trace" => TRACE,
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
