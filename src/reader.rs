//! Validated reader: every access is bounds-checked against the declared
//! payload length, and the schema hash is checked before any payload byte
//! is interpreted.

use crate::envelope::{Header, HeaderError, SchemaHash};

/// Why an archive could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveError {
    /// Envelope problem (magic, version, endianness).
    Header(HeaderError),
    /// Payload shorter than declared, or truncated field.
    Truncated,
    /// The archive's schema is not the one the reader expects.
    BadSchema {
        /// Schema the archive declares.
        found: SchemaHash,
        /// Schema the reader requires.
        expected: SchemaHash,
    },
    /// Bytes left after the payload: the archive is not what it claims.
    TrailingBytes,
    /// A boolean field was not 0 or 1.
    InvalidBool(u8),
    /// A string field was not valid UTF-8.
    InvalidUtf8,
    /// An optional field tag was neither 1 (present) nor absent.
    InvalidTag(u8),
    /// The payload is not aligned for zero-copy access (use the owned path).
    Unaligned,
}

impl From<HeaderError> for ArchiveError {
    fn from(e: HeaderError) -> Self {
        Self::Header(e)
    }
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Header(e) => write!(f, "archive header: {e}"),
            Self::Truncated => f.write_str("archive payload truncated"),
            Self::BadSchema { found, expected } => write!(
                f,
                "archive schema mismatch: found 0x{:016x}, expected 0x{:016x}",
                found.0, expected.0
            ),
            Self::TrailingBytes => f.write_str("trailing bytes after archive payload"),
            Self::InvalidBool(b) => write!(f, "invalid boolean byte {b}"),
            Self::InvalidUtf8 => f.write_str("string field is not valid UTF-8"),
            Self::InvalidTag(t) => write!(f, "invalid optional-field tag {t}"),
            Self::Unaligned => f.write_str("payload not aligned for zero-copy access"),
        }
    }
}

impl std::error::Error for ArchiveError {}

/// Bounds-checked view over one archive.
pub struct ArchiveReader<'a> {
    bytes: &'a [u8],
    pos: usize,
    header: Header,
}

impl std::fmt::Debug for ArchiveReader<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArchiveReader")
            .field("header", &self.header)
            .field("pos", &self.pos)
            .field("total", &self.bytes.len())
            .finish()
    }
}

impl<'a> ArchiveReader<'a> {
    /// A reader over a bare payload (no envelope), for generated zero-copy
    /// views that already validated the header.
    #[must_use]
    pub fn payload_only(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            pos: 0,
            header: Header {
                format_version: crate::envelope::FORMAT_VERSION,
                schema: SchemaHash(0),
                kind: SchemaHash(0),
                endianness: crate::envelope::Endianness::Little,
                payload_len: bytes.len() as u32,
            },
        }
    }

    /// Parses the header, checks the schema and bounds the view to the
    /// declared payload.
    ///
    /// # Errors
    /// [`ArchiveError::Header`], [`ArchiveError::BadSchema`] or
    /// [`ArchiveError::Truncated`] when the payload is shorter than
    /// declared.
    pub fn new(bytes: &'a [u8], expected_schema: SchemaHash) -> Result<Self, ArchiveError> {
        let header = Header::parse(bytes)?;
        if header.schema != expected_schema {
            return Err(ArchiveError::BadSchema {
                found: header.schema,
                expected: expected_schema,
            });
        }
        let end = Header::LEN
            .checked_add(header.payload_len as usize)
            .ok_or(ArchiveError::Truncated)?;
        let full_len = bytes.len();
        let view = bytes.get(..end).ok_or(ArchiveError::Truncated)?;
        if end != full_len {
            // Strictness is the point: an archive is exactly envelope +
            // declared payload. Concatenated streams get an explicit
            // prefix API instead.
            return Err(ArchiveError::TrailingBytes);
        }
        let bytes = view;
        Ok(Self {
            bytes,
            pos: Header::LEN,
            header,
        })
    }

    /// The parsed header.
    #[must_use]
    pub fn header(&self) -> Header {
        self.header
    }

    /// True when the payload has been consumed exactly (used by
    /// trailing-optional-field decoding).
    #[must_use]
    pub fn at_end(&self) -> bool {
        self.pos == self.bytes.len()
    }

    /// Bytes consumed so far (including the header).
    #[must_use]
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// Rejects leftover bytes: the archive must be consumed exactly.
    ///
    /// # Errors
    /// [`ArchiveError::TrailingBytes`].
    pub fn finish(self) -> Result<(), ArchiveError> {
        if self.pos == self.bytes.len() {
            Ok(())
        } else {
            Err(ArchiveError::TrailingBytes)
        }
    }

    /// Reads one byte.
    ///
    /// # Errors
    /// [`ArchiveError::Truncated`].
    pub fn get_u8(&mut self) -> Result<u8, ArchiveError> {
        let b = *self.bytes.get(self.pos).ok_or(ArchiveError::Truncated)?;
        self.pos += 1;
        Ok(b)
    }

    /// Reads a little-endian `u16`.
    ///
    /// # Errors
    /// [`ArchiveError::Truncated`].
    pub fn get_u16_le(&mut self) -> Result<u16, ArchiveError> {
        Ok(u16::from_le_bytes(self.take::<2>()?))
    }

    /// Reads a little-endian `u32`.
    ///
    /// # Errors
    /// [`ArchiveError::Truncated`].
    pub fn get_u32_le(&mut self) -> Result<u32, ArchiveError> {
        Ok(u32::from_le_bytes(self.take::<4>()?))
    }

    /// Reads a little-endian `u64`.
    ///
    /// # Errors
    /// [`ArchiveError::Truncated`].
    pub fn get_u64_le(&mut self) -> Result<u64, ArchiveError> {
        Ok(u64::from_le_bytes(self.take::<8>()?))
    }

    /// Reads a little-endian `i64`.
    ///
    /// # Errors
    /// [`ArchiveError::Truncated`].
    pub fn get_i64_le(&mut self) -> Result<i64, ArchiveError> {
        Ok(i64::from_le_bytes(self.take::<8>()?))
    }

    /// Reads a length-prefixed byte string, bounded by the payload.
    ///
    /// # Errors
    /// [`ArchiveError::Truncated`] when the length or the bytes exceed
    /// the payload.
    pub fn get_bytes(&mut self) -> Result<&'a [u8], ArchiveError> {
        let len = self.get_u32_le()? as usize;
        let end = self.pos.checked_add(len).ok_or(ArchiveError::Truncated)?;
        let data = self
            .bytes
            .get(self.pos..end)
            .ok_or(ArchiveError::Truncated)?;
        self.pos = end;
        Ok(data)
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N], ArchiveError> {
        let end = self.pos.checked_add(N).ok_or(ArchiveError::Truncated)?;
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or(ArchiveError::Truncated)?;
        let array = slice.try_into().map_err(|_| ArchiveError::Truncated)?;
        self.pos = end;
        Ok(array)
    }
}
