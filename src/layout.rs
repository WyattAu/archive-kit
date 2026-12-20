//! Layouts: how a type maps onto payload bytes.
//!
//! v0.1 ships hand-written layouts (the derive macro is the next
//! milestone). Every layout declares its schema and kind, which the
//! envelope records and the reader checks.

use crate::envelope::{Endianness, Header, SchemaHash, FORMAT_VERSION};
use crate::reader::{ArchiveError, ArchiveReader};
use crate::writer::{ArchiveWriter, WriteError};

/// A type with a stable archive representation.
pub trait Layout: Sized {
    /// Stable schema name; changing the field order or meaning requires
    /// a new schema (a new version string).
    const SCHEMA: &'static str;
    /// Stable kind name (what the payload is, independent of its schema
    /// version).
    const KIND: &'static str;

    /// Writes the payload fields (the header is written by
    /// [`write_archive`]).
    ///
    /// # Errors
    /// [`WriteError::Full`].
    fn write(&self, w: &mut ArchiveWriter<'_>) -> Result<(), WriteError>;

    /// Reads the payload fields back.
    ///
    /// # Errors
    /// [`ArchiveError::Truncated`] or a schema mismatch.
    fn read(r: &mut ArchiveReader<'_>) -> Result<Self, ArchiveError>;
}

/// An example message layout: sequence, fixed-point price, quantity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Message {
    /// Monotonic sequence number.
    pub seq: u64,
    /// Price at 1e8 fixed point (no floats on the money path).
    pub price: i64,
    /// Quantity.
    pub qty: u32,
}

impl Layout for Message {
    const SCHEMA: &'static str = "estate.archive.message.v1";
    const KIND: &'static str = "message";

    fn write(&self, w: &mut ArchiveWriter<'_>) -> Result<(), WriteError> {
        w.write_u64_le(self.seq)?;
        w.write_i64_le(self.price)?;
        w.write_u32_le(self.qty)
    }

    fn read(r: &mut ArchiveReader<'_>) -> Result<Self, ArchiveError> {
        Ok(Self {
            seq: r.get_u64_le()?,
            price: r.get_i64_le()?,
            qty: r.get_u32_le()?,
        })
    }
}

/// Writes `value` as a complete archive (envelope + payload).
///
/// # Errors
/// [`WriteError::Full`] when the buffer is too small.
pub fn write_archive<L: Layout>(w: &mut ArchiveWriter<'_>, value: &L) -> Result<(), WriteError> {
    w.reserve(Header::LEN)?;
    let start = w.len();
    value.write(w)?;
    let payload_len = w.len() - start;
    let header = Header {
        format_version: FORMAT_VERSION,
        schema: SchemaHash::of(L::SCHEMA),
        kind: SchemaHash::of(L::KIND),
        endianness: Endianness::Little,
        payload_len: u32::try_from(payload_len).expect("payload fits u32"),
    };
    w.patch_header(&header)
}

/// Reads a complete archive of type `L` (schema checked, no trailing
/// bytes).
///
/// # Errors
/// [`ArchiveError`] for header, schema, truncation or trailing bytes.
pub fn read_archive<L: Layout>(bytes: &[u8]) -> Result<L, ArchiveError> {
    let mut r = ArchiveReader::new(bytes, SchemaHash::of(L::SCHEMA))?;
    let value = L::read(&mut r)?;
    r.finish()?;
    Ok(value)
}

/// Convenience: writes a [`Message`].
///
/// # Errors
/// [`WriteError::Full`].
pub fn write_message(w: &mut ArchiveWriter<'_>, msg: &Message) -> Result<(), WriteError> {
    write_archive(w, msg)
}

/// Convenience: reads a [`Message`].
///
/// # Errors
/// [`ArchiveError`].
pub fn read_message(bytes: &[u8]) -> Result<Message, ArchiveError> {
    read_archive(bytes)
}
