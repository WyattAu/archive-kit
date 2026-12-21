//! # archive-kit
//!
//! The estate's zero-copy archive format, built where `rkyv` is weakest:
//! **format stability and safety by construction**.
//!
//! Design commitments (each is a departure from rkyv's defaults):
//!
//! 1. **Versioned envelope, always.** Every archive starts with a fixed
//!    32-byte header carrying a magic, the format version, the schema
//!    hash and the payload kind. A decoder rejects anything it does not
//!    understand before touching the payload (the estate.data
//!    discipline applied to archives).
//! 2. **Validation is mandatory.** Reading a payload goes through a
//!    bounds-checked view; there is no implicit unchecked access. An
//!    explicit `unchecked` escape hatch exists for benchmarks, and is
//!    named as such.
//! 3. **Portable endianness.** The header is always little-endian;
//!    payload scalars are normalized to little-endian on write, so an
//!    archive read on a big-endian host is still correct (the zero-copy
//!    fast path only applies on LE hosts).
//! 4. **Alignment-tolerant.** Zero-copy views require an aligned buffer;
//!    an unaligned buffer decodes through a bounded copy instead of
//!    failing or being unsound.
//!
//! v0.1 scope: the envelope, a deterministic writer, a validated reader
//! and hand-written layouts. The derive macro is the next milestone.
//!
//! ```
//! use archive_kit::{ArchiveWriter, Message, read_message, write_message};
//!
//! let mut buf = [0u8; 64];
//! let mut w = ArchiveWriter::new(&mut buf);
//! write_message(&mut w, &Message { seq: 7, price: -1_250_000, qty: 3 }).expect("write");
//! let len = w.len();
//! let msg = read_message(&buf[..len]).expect("read");
//! assert_eq!(msg.seq, 7);
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod envelope;
pub mod field;
pub mod layout;
pub mod reader;
pub mod view_support;
pub mod writer;

pub use archive_macros::Archive;
pub use envelope::{Endianness, Header, SchemaHash, MAGIC};
pub use field::Field;
pub use layout::{
    access_message, read_archive, read_message, read_view, write_archive, write_archive_owned,
    write_message, ArchiveView, Layout, Message, MessageAccess, MessageView,
};
pub use reader::{ArchiveError, ArchiveReader};
pub use writer::{ArchiveWrite, ArchiveWriter, OwnedArchiveWriter};
