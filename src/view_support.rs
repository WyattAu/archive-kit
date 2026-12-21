//! Helpers for generated views: infallible accessors over a payload that
//! was validated once at construction.
//!
//! Every function `expect`s: the generated `view()` walked the payload
//! with the same bounds rules before storing the offsets.

fn slice_at(payload: &[u8], at: usize, n: usize) -> &[u8] {
    payload
        .get(at..at + n)
        .expect("view offsets are validated at construction")
}

/// `u8` at `at`.
#[must_use]
pub fn u8_at(payload: &[u8], at: usize) -> u8 {
    *slice_at(payload, at, 1).first().expect("one byte")
}

/// Little-endian `u16` at `at`.
#[must_use]
pub fn u16_at(payload: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(slice_at(payload, at, 2).try_into().expect("two bytes"))
}

/// Little-endian `u32` at `at`.
#[must_use]
pub fn u32_at(payload: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(slice_at(payload, at, 4).try_into().expect("four bytes"))
}

/// Little-endian `u64` at `at`.
#[must_use]
pub fn u64_at(payload: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(slice_at(payload, at, 8).try_into().expect("eight bytes"))
}

/// Little-endian `i64` at `at`.
#[must_use]
pub fn i64_at(payload: &[u8], at: usize) -> i64 {
    i64::from_le_bytes(slice_at(payload, at, 8).try_into().expect("eight bytes"))
}

/// `bool` at `at`.
#[must_use]
pub fn bool_at(payload: &[u8], at: usize) -> bool {
    u8_at(payload, at) == 1
}

/// Length-prefixed byte string at `at`, borrowed from the payload.
#[must_use]
pub fn bytes_at(payload: &[u8], at: usize) -> &[u8] {
    let len = u32_at(payload, at) as usize;
    payload
        .get(at + 4..at + 4 + len)
        .expect("view offsets are validated at construction")
}

/// Length-prefixed UTF-8 string at `at`, borrowed from the payload.
#[must_use]
pub fn str_at(payload: &[u8], at: usize) -> &str {
    core::str::from_utf8(bytes_at(payload, at)).expect("UTF-8 validated at construction")
}
