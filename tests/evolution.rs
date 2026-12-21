//! Schema evolution: trailing `Option` fields are additive (old readers
//! see the old bytes when the new field is absent).

use archive_kit::{read_archive, write_archive, ArchiveWriter};

#[derive(Debug, PartialEq, archive_kit::Archive)]
#[archive(schema = "estate.test.evolving.v1", kind = "evolving")]
struct V1 {
    a: u32,
    b: u32,
}

#[derive(Debug, PartialEq, archive_kit::Archive)]
#[archive(schema = "estate.test.evolving.v1", kind = "evolving")]
struct V2 {
    a: u32,
    b: u32,
    c: Option<u32>,
}

fn encode<L: archive_kit::Layout>(value: &L) -> ([u8; 64], usize) {
    let mut buf = [0u8; 64];
    let mut w = ArchiveWriter::new(&mut buf);
    write_archive(&mut w, value).expect("write");
    let len = w.len();
    (buf, len)
}

#[test]
fn old_archive_reads_with_new_type() {
    let (buf, len) = encode(&V1 { a: 1, b: 2 });
    let new: V2 = read_archive(buf.get(..len).expect("len")).expect("new reader accepts old");
    assert_eq!(
        new,
        V2 {
            a: 1,
            b: 2,
            c: None
        }
    );
}

#[test]
fn absent_optional_is_byte_identical_to_the_old_payload() {
    let (old, old_len) = encode(&V1 { a: 1, b: 2 });
    let (new, new_len) = encode(&V2 {
        a: 1,
        b: 2,
        c: None,
    });
    assert_eq!(old_len, new_len);
    assert_eq!(old.get(..old_len), new.get(..new_len));
    // And the old reader still accepts it.
    let back: V1 = read_archive(new.get(..new_len).expect("len")).expect("old reader");
    assert_eq!(back, V1 { a: 1, b: 2 });
}

#[test]
fn present_optional_roundtrips_and_old_reader_rejects() {
    let (buf, len) = encode(&V2 {
        a: 1,
        b: 2,
        c: Some(9),
    });
    let back: V2 = read_archive(buf.get(..len).expect("len")).expect("new reader");
    assert_eq!(back.c, Some(9));
    // Forward compatibility is not promised: the old reader sees extra bytes.
    assert!(read_archive::<V1>(buf.get(..len).expect("len")).is_err());
}

#[test]
fn invalid_optional_tag_is_rejected() {
    // c = Some(9) is tag(1) + u32; flip the tag to 7.
    let (mut buf, len) = encode(&V2 {
        a: 1,
        b: 2,
        c: Some(9),
    });
    *buf.get_mut(archive_kit::Header::LEN + 8)
        .expect("tag offset") = 7;
    let err = read_archive::<V2>(buf.get(..len).expect("len")).expect_err("bad tag");
    assert!(format!("{err}").contains("tag"), "{err}");
}
