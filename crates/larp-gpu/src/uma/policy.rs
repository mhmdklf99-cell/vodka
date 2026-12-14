//! Pure policies shared with standalone Linux regression tests.
pub const TRACE: u32 = 1;

pub fn parse(text: &str) -> Result<u32, String> {
    let mut bits = 0;
    if text.is_empty() {
        return Ok(0);
    }
    for flag in text.split(',') {
        bits |= match flag {
            "trace" => TRACE,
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
