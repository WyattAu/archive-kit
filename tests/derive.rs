//! The `Archive` derive: roundtrip, default schema naming, wire commitments.

use archive_kit::{read_archive, write_archive, ArchiveWriter, Layout};

#[derive(Debug, PartialEq, archive_kit::Archive)]
#[archive(schema = "estate.test.trade.v1", kind = "trade")]
struct Trade {
    seq: u64,
    price: i64,
    qty: u32,
    symbol: String,
    active: bool,
}

#[derive(Debug, PartialEq, archive_kit::Archive)]
struct Plain {
    x: u32,
}

#[test]
fn derived_roundtrip() {
    let trade = Trade {
        seq: 1,
        price: -5,
        qty: 2,
        symbol: "BTC/USD".into(),
        active: true,
    };
    let mut buf = [0u8; 128];
    let mut w = ArchiveWriter::new(&mut buf);
    write_archive(&mut w, &trade).expect("write");
    let len = w.len();
    let back: Trade = read_archive(buf.get(..len).expect("len")).expect("read");
    assert_eq!(back, trade);
}

#[test]
fn explicit_schema_and_kind() {
    assert_eq!(Trade::SCHEMA, "estate.test.trade.v1");
    assert_eq!(Trade::KIND, "trade");
}

#[test]
fn default_schema_is_module_path_based() {
    assert!(Plain::SCHEMA.ends_with("Plain.v1"), "{}", Plain::SCHEMA);
    assert!(Plain::SCHEMA.contains("derive"), "{}", Plain::SCHEMA);
    assert_eq!(Plain::KIND, "Plain");
}

#[test]
fn schema_mismatch_is_rejected() {
    let mut buf = [0u8; 64];
    let mut w = ArchiveWriter::new(&mut buf);
    write_archive(&mut w, &Plain { x: 7 }).expect("write");
    let len = w.len();
    let err = read_archive::<Trade>(buf.get(..len).expect("len")).expect_err("must mismatch");
    assert!(
        matches!(err, archive_kit::ArchiveError::BadSchema { .. }),
        "{err:?}"
    );
}

#[test]
fn invalid_utf8_string_field_is_rejected() {
    // Hand-build a Plain-like payload whose string field is not UTF-8:
    // reuse the envelope with a raw layout.
    use archive_kit::envelope::{Endianness, FORMAT_VERSION};
    use archive_kit::{ArchiveReader, Header, SchemaHash};

    let mut framed = [0u8; 64];
    let mut fw = ArchiveWriter::new(&mut framed);
    fw.reserve(Header::LEN).expect("reserve");
    fw.write_bytes(&[0xff, 0xfe]).expect("write");
    let header = Header {
        format_version: FORMAT_VERSION,
        schema: SchemaHash::of(Plain::SCHEMA),
        kind: SchemaHash::of(Plain::KIND),
        endianness: Endianness::Little,
        payload_len: (fw.len() - Header::LEN) as u32,
    };
    fw.patch_header(&header).expect("patch");
    let total = fw.len();
    let mut r = ArchiveReader::new(
        framed.get(..total).expect("total in framed"),
        SchemaHash::of(Plain::SCHEMA),
    )
    .expect("reader");
    let err = <String as archive_kit::Field>::read_field(&mut r).expect_err("invalid utf8");
    assert_eq!(err, archive_kit::ArchiveError::InvalidUtf8);
}
