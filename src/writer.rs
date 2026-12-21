//! Deterministic writer over a caller-provided buffer.
//!
//! Scaling values are normalized to little-endian on write, so archives
//! are portable across host endianness.

use crate::envelope::Header;

/// Why a write failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteError {
    /// The caller's buffer is too small.
    Full,
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("archive buffer full")
    }
}

impl std::error::Error for WriteError {}

/// Append-only writer into `&mut [u8]`.
pub struct ArchiveWriter<'a> {
    out: &'a mut [u8],
    pos: usize,
}

impl<'a> ArchiveWriter<'a> {
    /// Wraps the output buffer.
    pub fn new(out: &'a mut [u8]) -> Self {
        Self { out, pos: 0 }
    }

    /// Bytes written so far.
    #[must_use]
    pub fn len(&self) -> usize {
        self.pos
    }

    /// True when nothing was written.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pos == 0
    }

    /// Bytes still available.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.out.len().saturating_sub(self.pos)
    }

    /// Reserves `n` zeroed bytes (for a header to be patched later).
    ///
    /// # Errors
    /// [`WriteError::Full`] when the buffer cannot hold `n` more bytes.
    pub fn reserve(&mut self, n: usize) -> Result<(), WriteError> {
        let chunk = self.chunk(n)?;
        chunk.fill(0);
        Ok(())
    }

    /// Overwrites the first [`Header::LEN`] bytes with `header`.
    ///
    /// # Errors
    /// [`WriteError::Full`] when the header was not reserved.
    pub fn patch_header(&mut self, header: &Header) -> Result<(), WriteError> {
        let start = self.out.get_mut(..Header::LEN).ok_or(WriteError::Full)?;
        header.encode(start).ok_or(WriteError::Full)
    }

    /// Writes one byte.
    ///
    /// # Errors
    /// [`WriteError::Full`].
    pub fn write_u8(&mut self, v: u8) -> Result<(), WriteError> {
        let chunk = self.chunk(1)?;
        chunk.copy_from_slice(&[v]);
        Ok(())
    }

    /// Writes a little-endian `u16`.
    ///
    /// # Errors
    /// [`WriteError::Full`].
    pub fn write_u16_le(&mut self, v: u16) -> Result<(), WriteError> {
        self.write_fixed(&v.to_le_bytes())
    }

    /// Writes a little-endian `u32`.
    ///
    /// # Errors
    /// [`WriteError::Full`].
    pub fn write_u32_le(&mut self, v: u32) -> Result<(), WriteError> {
        self.write_fixed(&v.to_le_bytes())
    }

    /// Writes a little-endian `u64`.
    ///
    /// # Errors
    /// [`WriteError::Full`].
    pub fn write_u64_le(&mut self, v: u64) -> Result<(), WriteError> {
        self.write_fixed(&v.to_le_bytes())
    }

    /// Writes a little-endian `i64`.
    ///
    /// # Errors
    /// [`WriteError::Full`].
    pub fn write_i64_le(&mut self, v: i64) -> Result<(), WriteError> {
        self.write_fixed(&v.to_le_bytes())
    }

    /// Writes a length-prefixed byte string (`u32` length, then bytes).
    ///
    /// # Errors
    /// [`WriteError::Full`], or a length that does not fit `u32`.
    pub fn write_bytes(&mut self, data: &[u8]) -> Result<(), WriteError> {
        let len = u32::try_from(data.len()).expect("byte string fits u32");
        self.write_u32_le(len)?;
        self.write_fixed(data)
    }

    fn write_fixed(&mut self, data: &[u8]) -> Result<(), WriteError> {
        let chunk = self.chunk(data.len())?;
        chunk.copy_from_slice(data);
        Ok(())
    }

    fn chunk(&mut self, n: usize) -> Result<&mut [u8], WriteError> {
        let end = self.pos.checked_add(n).ok_or(WriteError::Full)?;
        let chunk = self.out.get_mut(self.pos..end).ok_or(WriteError::Full)?;
        self.pos = end;
        Ok(chunk)
    }
}

/// The write primitives a layout needs, independent of the backing
/// storage (fixed slice or growable owned buffer).
pub trait ArchiveWrite {
    /// Appends one byte.
    ///
    /// # Errors
    /// [`WriteError::Full`] for fixed buffers.
    fn write_u8(&mut self, v: u8) -> Result<(), WriteError>;
    /// Appends a little-endian `u16`.
    ///
    /// # Errors
    /// [`WriteError::Full`] for fixed buffers.
    fn write_u16_le(&mut self, v: u16) -> Result<(), WriteError>;
    /// Appends a little-endian `u32`.
    ///
    /// # Errors
    /// [`WriteError::Full`] for fixed buffers.
    fn write_u32_le(&mut self, v: u32) -> Result<(), WriteError>;
    /// Appends a little-endian `u64`.
    ///
    /// # Errors
    /// [`WriteError::Full`] for fixed buffers.
    fn write_u64_le(&mut self, v: u64) -> Result<(), WriteError>;
    /// Appends a little-endian `i64`.
    ///
    /// # Errors
    /// [`WriteError::Full`] for fixed buffers.
    fn write_i64_le(&mut self, v: i64) -> Result<(), WriteError>;
    /// Appends a length-prefixed byte string.
    ///
    /// # Errors
    /// [`WriteError::Full`] for fixed buffers.
    fn write_bytes(&mut self, data: &[u8]) -> Result<(), WriteError>;
}

impl ArchiveWrite for ArchiveWriter<'_> {
    fn write_u8(&mut self, v: u8) -> Result<(), WriteError> {
        ArchiveWriter::write_u8(self, v)
    }
    fn write_u16_le(&mut self, v: u16) -> Result<(), WriteError> {
        ArchiveWriter::write_u16_le(self, v)
    }
    fn write_u32_le(&mut self, v: u32) -> Result<(), WriteError> {
        ArchiveWriter::write_u32_le(self, v)
    }
    fn write_u64_le(&mut self, v: u64) -> Result<(), WriteError> {
        ArchiveWriter::write_u64_le(self, v)
    }
    fn write_i64_le(&mut self, v: i64) -> Result<(), WriteError> {
        ArchiveWriter::write_i64_le(self, v)
    }
    fn write_bytes(&mut self, data: &[u8]) -> Result<(), WriteError> {
        ArchiveWriter::write_bytes(self, data)
    }
}

/// Growable writer for owned archives (the `encode` path).
#[derive(Debug, Default)]
pub struct OwnedArchiveWriter {
    buf: Vec<u8>,
}

impl OwnedArchiveWriter {
    /// Empty writer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Bytes written so far.
    #[must_use]
    pub fn len(&self) -> usize {
        self.buf.len()
    }

    /// True when nothing was written.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    /// Reserves `n` zeroed bytes (for the header).
    pub fn reserve(&mut self, n: usize) {
        self.buf.resize(self.buf.len() + n, 0);
    }

    /// Overwrites the reserved header.
    pub fn patch_header(&mut self, header: &Header) {
        if let Some(slot) = self.buf.get_mut(..Header::LEN) {
            let _ = header.encode(slot);
        }
    }

    /// The finished archive bytes.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

impl ArchiveWrite for OwnedArchiveWriter {
    fn write_u8(&mut self, v: u8) -> Result<(), WriteError> {
        self.buf.push(v);
        Ok(())
    }
    fn write_u16_le(&mut self, v: u16) -> Result<(), WriteError> {
        self.buf.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }
    fn write_u32_le(&mut self, v: u32) -> Result<(), WriteError> {
        self.buf.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }
    fn write_u64_le(&mut self, v: u64) -> Result<(), WriteError> {
        self.buf.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }
    fn write_i64_le(&mut self, v: i64) -> Result<(), WriteError> {
        self.buf.extend_from_slice(&v.to_le_bytes());
        Ok(())
    }
    fn write_bytes(&mut self, data: &[u8]) -> Result<(), WriteError> {
        let len = u32::try_from(data.len()).expect("byte string fits u32");
        self.buf.extend_from_slice(&len.to_le_bytes());
        self.buf.extend_from_slice(data);
        Ok(())
    }
}
