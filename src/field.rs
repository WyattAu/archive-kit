//! Field codecs: how individual fields map onto payload bytes.
//!
//! Every scalar is little-endian on the wire; `String` is a length-prefixed
//! byte string validated as UTF-8 on read.

use crate::reader::{ArchiveError, ArchiveReader};
use crate::writer::{ArchiveWriter, WriteError};

/// A type that can be a field of an archived struct.
pub trait Field: Sized {
    /// Writes the field.
    ///
    /// # Errors
    /// [`WriteError::Full`].
    fn write_field(&self, w: &mut ArchiveWriter<'_>) -> Result<(), WriteError>;

    /// Reads the field.
    ///
    /// # Errors
    /// [`ArchiveError::Truncated`] (or invalid UTF-8 for strings).
    fn read_field(r: &mut ArchiveReader<'_>) -> Result<Self, ArchiveError>;
}

impl Field for u8 {
    fn write_field(&self, w: &mut ArchiveWriter<'_>) -> Result<(), WriteError> {
        w.write_u8(*self)
    }
    fn read_field(r: &mut ArchiveReader<'_>) -> Result<Self, ArchiveError> {
        r.get_u8()
    }
}

impl Field for u16 {
    fn write_field(&self, w: &mut ArchiveWriter<'_>) -> Result<(), WriteError> {
        w.write_u16_le(*self)
    }
    fn read_field(r: &mut ArchiveReader<'_>) -> Result<Self, ArchiveError> {
        r.get_u16_le()
    }
}

impl Field for u32 {
    fn write_field(&self, w: &mut ArchiveWriter<'_>) -> Result<(), WriteError> {
        w.write_u32_le(*self)
    }
    fn read_field(r: &mut ArchiveReader<'_>) -> Result<Self, ArchiveError> {
        r.get_u32_le()
    }
}

impl Field for u64 {
    fn write_field(&self, w: &mut ArchiveWriter<'_>) -> Result<(), WriteError> {
        w.write_u64_le(*self)
    }
    fn read_field(r: &mut ArchiveReader<'_>) -> Result<Self, ArchiveError> {
        r.get_u64_le()
    }
}

impl Field for i64 {
    fn write_field(&self, w: &mut ArchiveWriter<'_>) -> Result<(), WriteError> {
        w.write_i64_le(*self)
    }
    fn read_field(r: &mut ArchiveReader<'_>) -> Result<Self, ArchiveError> {
        r.get_i64_le()
    }
}

impl Field for bool {
    fn write_field(&self, w: &mut ArchiveWriter<'_>) -> Result<(), WriteError> {
        w.write_u8(u8::from(*self))
    }
    fn read_field(r: &mut ArchiveReader<'_>) -> Result<Self, ArchiveError> {
        match r.get_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(ArchiveError::InvalidBool(other)),
        }
    }
}

impl Field for String {
    fn write_field(&self, w: &mut ArchiveWriter<'_>) -> Result<(), WriteError> {
        w.write_bytes(self.as_bytes())
    }
    fn read_field(r: &mut ArchiveReader<'_>) -> Result<Self, ArchiveError> {
        let bytes = r.get_bytes()?;
        String::from_utf8(bytes.to_vec()).map_err(|_| ArchiveError::InvalidUtf8)
    }
}

impl Field for Vec<u8> {
    fn write_field(&self, w: &mut ArchiveWriter<'_>) -> Result<(), WriteError> {
        w.write_bytes(self)
    }
    fn read_field(r: &mut ArchiveReader<'_>) -> Result<Self, ArchiveError> {
        Ok(r.get_bytes()?.to_vec())
    }
}

impl<T: Field> Field for Option<T> {
    fn write_field(&self, w: &mut ArchiveWriter<'_>) -> Result<(), WriteError> {
        // Absence is zero bytes, so an old reader sees exactly the old
        // payload (evolution rule: optional fields are trailing only).
        match self {
            None => Ok(()),
            Some(value) => {
                w.write_u8(1)?;
                value.write_field(w)
            }
        }
    }

    fn read_field(r: &mut ArchiveReader<'_>) -> Result<Self, ArchiveError> {
        if r.at_end() {
            return Ok(None); // absent trailing optional
        }
        match r.get_u8()? {
            1 => Ok(Some(T::read_field(r)?)),
            other => Err(ArchiveError::InvalidTag(other)),
        }
    }
}
