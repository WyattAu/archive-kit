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
    fn write(&self, w: &mut dyn crate::writer::ArchiveWrite) -> Result<(), WriteError>;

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

    fn write(&self, w: &mut dyn crate::writer::ArchiveWrite) -> Result<(), WriteError> {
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

/// Writes `value` into a growable owned buffer (the `encode` path).
///
/// # Panics
/// Never: owned writes cannot fail.
#[must_use]
pub fn write_archive_owned<L: Layout>(value: &L) -> Vec<u8> {
    let mut w = crate::writer::OwnedArchiveWriter::new();
    w.reserve(Header::LEN);
    let start = w.len();
    value
        .write(&mut w)
        .expect("owned archive writes cannot fail");
    let payload_len = w.len() - start;
    let header = Header {
        format_version: FORMAT_VERSION,
        schema: SchemaHash::of(L::SCHEMA),
        kind: SchemaHash::of(L::KIND),
        endianness: Endianness::Little,
        payload_len: u32::try_from(payload_len).expect("payload fits u32"),
    };
    w.patch_header(&header);
    w.into_bytes()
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

/// Zero-copy view of a [`Message`] payload: only valid for 8-aligned
/// buffers (the header is 32 bytes, so payload alignment equals buffer
/// alignment). Scalar reads go through `zerocopy`, never a copy.
#[derive(Debug, Clone, Copy)]
pub struct MessageView<'a> {
    payload: &'a [u8],
}

impl<'a> MessageView<'a> {
    /// Validates the envelope and alignment for zero-copy access.
    ///
    /// # Errors
    /// [`ArchiveError`] for a header/schema problem, truncation, or
    /// [`ArchiveError::Unaligned`] (callers use [`access_message`] for the
    /// automatic owned fallback).
    pub fn new(bytes: &'a [u8]) -> Result<Self, ArchiveError> {
        let r = ArchiveReader::new(bytes, SchemaHash::of(Message::SCHEMA))?;
        let payload = bytes
            .get(crate::envelope::Header::LEN..)
            .ok_or(ArchiveError::Truncated)?;
        if payload.as_ptr() as usize % core::mem::align_of::<u64>() != 0 {
            return Err(ArchiveError::Unaligned);
        }
        if payload.len() < 20 {
            return Err(ArchiveError::Truncated);
        }
        // The reader already bounded the payload; accessors validate the
        // field ranges themselves, so no finish() here (nothing consumed).
        let _ = r;
        Ok(Self { payload })
    }

    /// Sequence number (zero-copy).
    #[must_use]
    pub fn seq(&self) -> u64 {
        self.u64_at(0)
    }

    /// Fixed-point price (zero-copy).
    #[must_use]
    pub fn price(&self) -> i64 {
        self.u64_at(8) as i64
    }

    /// Quantity (zero-copy).
    #[must_use]
    pub fn qty(&self) -> u32 {
        let bytes = self.payload.get(16..20).expect("validated length");
        let r = zerocopy::Ref::<&[u8], zerocopy::byteorder::little_endian::U32>::from_bytes(bytes)
            .expect("aligned and length-checked");
        r.get()
    }

    fn u64_at(&self, at: usize) -> u64 {
        let bytes = self.payload.get(at..at + 8).expect("validated length");
        let r = zerocopy::Ref::<&[u8], zerocopy::byteorder::little_endian::U64>::from_bytes(bytes)
            .expect("aligned and length-checked");
        r.get()
    }
}

/// A message either viewed in place (aligned buffer) or decoded by copy.
#[derive(Debug)]
pub enum MessageAccess<'a> {
    /// Zero-copy view.
    View(MessageView<'a>),
    /// Owned copy (unaligned buffer).
    Owned(Message),
}

/// Best-effort zero-copy access: a view for aligned buffers, an owned
/// message otherwise.
///
/// # Errors
/// [`ArchiveError`] for header/schema/truncation problems (alignment is
/// not an error here).
pub fn access_message(bytes: &[u8]) -> Result<MessageAccess<'_>, ArchiveError> {
    match MessageView::new(bytes) {
        Ok(view) => Ok(MessageAccess::View(view)),
        Err(ArchiveError::Unaligned) => Ok(MessageAccess::Owned(read_message(bytes)?)),
        Err(e) => Err(e),
    }
}

/// A layout with a borrowed zero-copy view.
///
/// Implementations are generated by the `Archive` derive; hand-written
/// ones (like [`MessageView`]) can implement it too.
pub trait ArchiveView: Layout {
    /// Borrowed view over the payload.
    type View<'a>: std::fmt::Debug
    where
        Self: 'a;

    /// Validates the payload once and returns the view.
    ///
    /// # Errors
    /// [`ArchiveError::Truncated`] or [`ArchiveError::InvalidUtf8`].
    fn view(payload: &[u8]) -> Result<Self::View<'_>, ArchiveError>;
}

/// Reads an aligned or copied view of type `V` from a complete archive
/// (envelope checked, schema checked).
///
/// # Errors
/// [`ArchiveError`] for header/schema/truncation problems.
pub fn read_view<V: ArchiveView>(bytes: &[u8]) -> Result<V::View<'_>, ArchiveError> {
    let r = ArchiveReader::new(bytes, SchemaHash::of(V::SCHEMA))?;
    let payload = bytes
        .get(crate::envelope::Header::LEN..)
        .ok_or(ArchiveError::Truncated)?;
    let _ = r;
    V::view(payload)
}
