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

#[test]
fn derived_view_borrows_strings_zero_copy() {
    use archive_kit::{read_view, ArchiveView};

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
    let archive = buf.get(..len).expect("len");

    let view = read_view::<Trade>(archive).expect("view");
    assert_eq!(view.seq(), 1);
    assert_eq!(view.price(), -5);
    assert_eq!(view.qty(), 2);
    assert!(view.active());
    assert_eq!(view.symbol(), "BTC/USD");

    // Borrowed, not copied: the str points inside the archive buffer.
    let base = archive.as_ptr() as usize;
    let end = base + archive.len();
    let ptr = view.symbol().as_ptr() as usize;
    assert!(
        (base..end).contains(&ptr),
        "symbol must borrow from the archive buffer"
    );
    let _ = Trade::view(archive.get(archive_kit::Header::LEN..).expect("payload"))
        .expect("same payload");
}

#[test]
fn derived_view_validates_opaque_fields() {
    use archive_kit::read_view;

    let value = V2ForView {
        a: 1,
        extra: Some("x".into()),
    };
    let mut buf = [0u8; 64];
    let mut w = ArchiveWriter::new(&mut buf);
    write_archive(&mut w, &value).expect("write");
    let len = w.len();
    let payload_len = len - archive_kit::Header::LEN;
    let view = read_view::<V2ForView>(buf.get(..len).expect("len")).expect("view");
    assert_eq!(view.a(), 1);
    assert_eq!(view.payload().len(), payload_len);
}

#[derive(Debug, archive_kit::Archive)]
#[archive(schema = "estate.test.view.option.v1", kind = "view-option")]
struct V2ForView {
    a: u32,
    extra: Option<String>,
}

#[derive(Debug, PartialEq, archive_kit::Archive)]
struct Inner {
    values: Vec<u8>,
    name: String,
}

#[derive(Debug, PartialEq, archive_kit::Archive)]
struct Nested {
    id: u64,
    inner: Inner,
    extra: Option<String>,
}

#[test]
fn nested_derived_types_are_fields() {
    let value = Nested {
        id: 3,
        inner: Inner {
            values: vec![1, 2, 3],
            name: "in".into(),
        },
        extra: Some("out".into()),
    };
    let bytes = archive_kit::write_archive_owned(&value);
    let back: Nested = read_archive(&bytes).expect("nested roundtrip");
    assert_eq!(back, value);
}
