//! The archive envelope: a fixed 32-byte header in front of every
//! payload, little-endian on the wire regardless of host.
//!
//! Layout (byte offsets):
//!
//! ```text
//! 0  ..  4   magic  "EARC"
//! 4  ..  6   format version (u16 LE)
//! 6  ..  8   flags (u16 LE; bit 0 = payload is little-endian)
//! 8  .. 16   schema hash (u64 LE)
//! 16 .. 24   kind hash (u64 LE)
//! 24 .. 25   endianness tag (0 = LE)
//! 25 .. 28   reserved (zero)
//! 28 .. 32   payload length (u32 LE)
//! ```

/// Magic bytes of an estate archive.
pub const MAGIC: [u8; 4] = *b"EARC";

/// Current format version.
pub const FORMAT_VERSION: u16 = 1;

/// Endianness of the payload scalars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endianness {
    /// Little-endian payload.
    Little,
}

impl Endianness {
    fn tag(self) -> u8 {
        match self {
            Self::Little => 0,
        }
    }

    fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            0 => Some(Self::Little),
            _ => None,
        }
    }
}

/// A stable schema hash: FNV-1a over the schema string, computed at
/// compile time from a `const` schema name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemaHash(pub u64);

impl SchemaHash {
    /// Hashes `schema` (e.g. `"estate.wire.message.v1"`).
    #[must_use]
    pub const fn of(schema: &str) -> Self {
        Self(fnv1a(schema.as_bytes()))
    }
}

// Indexing is provably in bounds (`i < bytes.len()`), and `slice::get` is
// not const-stable on this toolchain.
#[allow(clippy::indexing_slicing)]
const fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    hash
}

/// The archive header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// Format version (must equal [`FORMAT_VERSION`] to decode).
    pub format_version: u16,
    /// Schema of the payload.
    pub schema: SchemaHash,
    /// Kind of the payload (a stable name hash).
    pub kind: SchemaHash,
    /// Payload scalar endianness.
    pub endianness: Endianness,
    /// Payload byte length.
    pub payload_len: u32,
}

impl Header {
    /// Encoded size in bytes.
    pub const LEN: usize = 32;

    /// Writes the header into `out` (exactly [`Header::LEN`] bytes).
    ///
    /// # Panics
    /// Never: `out` shorter than [`Header::LEN`] is rejected by the
    /// `get_mut` bounds check, leaving `out` untouched.
    pub fn encode(&self, out: &mut [u8]) -> Option<()> {
        let dst = out.get_mut(..Self::LEN)?;
        dst.get_mut(..4)?.copy_from_slice(&MAGIC);
        dst.get_mut(4..6)?
            .copy_from_slice(&self.format_version.to_le_bytes());
        let flags: u16 = 1; // bit 0: payload is little-endian
        dst.get_mut(6..8)?.copy_from_slice(&flags.to_le_bytes());
        dst.get_mut(8..16)?
            .copy_from_slice(&self.schema.0.to_le_bytes());
        dst.get_mut(16..24)?
            .copy_from_slice(&self.kind.0.to_le_bytes());
        *dst.get_mut(24)? = self.endianness.tag();
        dst.get_mut(25..28)?.fill(0);
        dst.get_mut(28..32)?
            .copy_from_slice(&self.payload_len.to_le_bytes());
        Some(())
    }

    /// Parses a header, checking magic, version and endianness tag.
    ///
    /// # Errors
    /// Shorter than [`Header::LEN`], wrong magic, unknown version, or
    /// unknown endianness.
    pub fn parse(bytes: &[u8]) -> Result<Self, HeaderError> {
        let src = bytes.get(..Self::LEN).ok_or(HeaderError::Truncated)?;
        if src.get(..4) != Some(MAGIC.as_slice()) {
            return Err(HeaderError::BadMagic);
        }
        let format_version = u16::from_le_bytes([
            *src.get(4).ok_or(HeaderError::Truncated)?,
            *src.get(5).ok_or(HeaderError::Truncated)?,
        ]);
        if format_version != FORMAT_VERSION {
            return Err(HeaderError::UnsupportedVersion(format_version));
        }
        let schema = u64::from_le_bytes(read8(src, 8)?);
        let kind = u64::from_le_bytes(read8(src, 16)?);
        let tag = *src.get(24).ok_or(HeaderError::Truncated)?;
        let endianness = Endianness::from_tag(tag).ok_or(HeaderError::BadEndianness(tag))?;
        let payload_len = u32::from_le_bytes([
            *src.get(28).ok_or(HeaderError::Truncated)?,
            *src.get(29).ok_or(HeaderError::Truncated)?,
            *src.get(30).ok_or(HeaderError::Truncated)?,
            *src.get(31).ok_or(HeaderError::Truncated)?,
        ]);
        Ok(Self {
            format_version,
            schema: SchemaHash(schema),
            kind: SchemaHash(kind),
            endianness,
            payload_len,
        })
    }
}

fn read8(src: &[u8], at: usize) -> Result<[u8; 8], HeaderError> {
    let s = src.get(at..at + 8).ok_or(HeaderError::Truncated)?;
    s.try_into().map_err(|_| HeaderError::Truncated)
}

/// Why a header could not be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderError {
    /// Fewer bytes than a header.
    Truncated,
    /// Not an estate archive.
    BadMagic,
    /// Format version this reader does not know.
    UnsupportedVersion(u16),
    /// Unknown endianness tag.
    BadEndianness(u8),
}

impl std::fmt::Display for HeaderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Truncated => f.write_str("archive header truncated"),
            Self::BadMagic => f.write_str("not an estate archive (magic mismatch)"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported archive version {v}"),
            Self::BadEndianness(t) => write!(f, "unknown endianness tag {t}"),
        }
    }
}

impl std::error::Error for HeaderError {}
