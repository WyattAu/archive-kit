//! Envelope, writer and reader behavior: golden vectors, roundtrips and a
//! malformed corpus.

use archive_kit::envelope::{Header, SchemaHash, FORMAT_VERSION, MAGIC};
use archive_kit::layout::Layout;
use archive_kit::{
    read_message, write_message, ArchiveError, ArchiveReader, ArchiveWriter, Message,
};

fn encoded_message() -> ([u8; 64], usize) {
    let mut buf = [0u8; 64];
    let mut w = ArchiveWriter::new(&mut buf);
    write_message(
        &mut w,
        &Message {
            seq: 7,
            price: -1_250_000,
            qty: 3,
        },
    )
    .expect("write");
    let len = w.len();
    (buf, len)
}

#[test]
fn roundtrip() {
    let (buf, len) = encoded_message();
    let msg = read_message(buf.get(..len).expect("len in buf")).expect("read");
    assert_eq!(
        msg,
        Message {
            seq: 7,
            price: -1_250_000,
            qty: 3
        }
    );
}

#[test]
fn header_golden_vector() {
    let (buf, len) = encoded_message();
    let header = Header::parse(buf.get(..len).expect("len in buf")).expect("header");
    assert_eq!(header.format_version, FORMAT_VERSION);
    assert_eq!(header.schema, SchemaHash::of(Message::SCHEMA));
    assert_eq!(header.kind, SchemaHash::of(Message::KIND));
    assert_eq!(header.payload_len, 20); // u64 + i64 + u32
                                        // Golden: the stable schema hash (an independent FNV-1a reference).
    assert_eq!(header.schema.0, 0x85f1_5e3c_2526_462b);
    assert_eq!(header.kind.0, 0x5464_01b5_d2a8_d2a4);
    // Magic is on the wire, little-endian version follows.
    assert_eq!(buf.get(..4), Some(MAGIC.as_slice()));
    assert_eq!(buf.get(4..6), Some(1u16.to_le_bytes().as_slice()));
}

#[test]
fn rejects_schema_mismatch() {
    let (buf, len) = encoded_message();
    let other = SchemaHash::of("estate.archive.other.v1");
    let err = ArchiveReader::new(buf.get(..len).expect("len in buf"), other)
        .expect_err("schema must mismatch");
    assert!(matches!(err, ArchiveError::BadSchema { .. }), "{err:?}");
}

#[test]
fn rejects_truncation() {
    let (buf, len) = encoded_message();
    for cut in [0, 4, 16, 31, len - 1] {
        let res = read_message(buf.get(..cut).expect("cut in buf"));
        assert!(res.is_err(), "cut {cut} must fail");
    }
}

#[test]
fn rejects_trailing_bytes() {
    let (mut buf, len) = encoded_message();
    *buf.get_mut(len).expect("len in buf") = 0xAA; // one extra byte after the payload
    let err = read_message(buf.get(..=len).expect("len+1 in buf")).expect_err("trailing bytes");
    assert_eq!(err, ArchiveError::TrailingBytes);
}

#[test]
fn rejects_bad_magic_and_version() {
    let (mut buf, len) = encoded_message();
    buf[0] = b'X';
    assert!(read_message(buf.get(..len).expect("len in buf")).is_err());

    let (mut buf, len) = encoded_message();
    buf[4] = 0xEE;
    buf[5] = 0xEE;
    assert!(read_message(buf.get(..len).expect("len in buf")).is_err());
}

#[test]
fn writer_reports_full_buffer() {
    let mut small = [0u8; 20];
    let mut w = ArchiveWriter::new(&mut small);
    let res = write_message(
        &mut w,
        &Message {
            seq: 1,
            price: 2,
            qty: 3,
        },
    );
    assert!(res.is_err(), "20 bytes cannot hold a 32+20 archive");
}

#[test]
fn byte_strings_are_length_prefixed_and_bounded() {
    let mut framed = [0u8; 64];
    let mut fw = ArchiveWriter::new(&mut framed);
    fw.reserve(Header::LEN).expect("reserve");
    fw.write_bytes(b"hello").expect("write");
    fw.write_u8(9).expect("write");
    let payload_len = fw.len() - Header::LEN;
    let h = Header {
        format_version: FORMAT_VERSION,
        schema: SchemaHash::of("raw"),
        kind: SchemaHash::of("raw"),
        endianness: archive_kit::envelope::Endianness::Little,
        payload_len: payload_len as u32,
    };
    fw.patch_header(&h).expect("patch");
    let total = fw.len();

    let mut r = ArchiveReader::new(
        framed.get(..total).expect("total in framed"),
        SchemaHash::of("raw"),
    )
    .expect("reader");
    assert_eq!(r.get_bytes().expect("bytes"), b"hello");
    assert_eq!(r.get_u8().expect("u8"), 9);
    r.finish().expect("exact");
}

#[test]
fn truncated_length_prefixed_string_fails() {
    let mut framed = [0u8; 40];
    let mut fw = ArchiveWriter::new(&mut framed);
    fw.reserve(Header::LEN).expect("reserve");
    fw.write_u32_le(100).expect("length only");
    let h = Header {
        format_version: FORMAT_VERSION,
        schema: SchemaHash::of("raw"),
        kind: SchemaHash::of("raw"),
        endianness: archive_kit::envelope::Endianness::Little,
        payload_len: 4,
    };
    fw.patch_header(&h).expect("patch");
    let total = fw.len();
    let mut r = ArchiveReader::new(
        framed.get(..total).expect("total in framed"),
        SchemaHash::of("raw"),
    )
    .expect("reader");
    assert!(r.get_bytes().is_err());
}

#[test]
fn owned_encode_matches_slice_encode() {
    let msg = Message {
        seq: 7,
        price: -1_250_000,
        qty: 3,
    };
    let owned = archive_kit::write_archive_owned(&msg);
    let (buf, len) = encoded_message();
    assert_eq!(owned.as_slice(), buf.get(..len).expect("len"));
    assert_eq!(read_message(&owned).expect("read"), msg);
}
