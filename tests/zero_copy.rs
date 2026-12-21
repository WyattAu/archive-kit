//! A2: aligned buffers are viewed in place; unaligned ones decode by copy.

use archive_kit::{
    ArchiveWriter, Header, Message, MessageAccess, access_message, read_message, write_message,
};

#[repr(align(8))]
struct Aligned([u8; 64]);

#[repr(align(8))]
struct Shifted([u8; 65]);

fn msg() -> Message {
    Message {
        seq: 7,
        price: -1_250_000,
        qty: 3,
    }
}

#[test]
fn aligned_buffer_views_in_place() {
    let mut aligned = Aligned([0u8; 64]);
    let mut w = ArchiveWriter::new(&mut aligned.0);
    write_message(&mut w, &msg()).expect("write");
    let len = w.len();

    let access = access_message(aligned.0.get(..len).expect("len")).expect("access");
    assert!(
        matches!(&access, MessageAccess::View(_)),
        "aligned buffer must be viewed: {access:?}"
    );
    if let MessageAccess::View(v) = access {
        assert_eq!(v.seq(), 7);
        assert_eq!(v.price(), -1_250_000);
        assert_eq!(v.qty(), 3);
    }
}

#[test]
fn unaligned_buffer_falls_back_to_owned() {
    // The archive starts at offset 1 of an 8-aligned buffer, so the
    // payload (base + 32) is deliberately unaligned while the header is
    // still valid.
    let mut raw = Shifted([0u8; 65]);
    let mut w = ArchiveWriter::new(raw.0.get_mut(1..).expect("shifted"));
    write_message(&mut w, &msg()).expect("write");
    let len = w.len();
    let archive = raw.0.get(1..1 + len).expect("archive");
    let access = access_message(archive).expect("access");
    assert!(
        matches!(&access, MessageAccess::Owned(_)),
        "unaligned buffer must copy: {access:?}"
    );
    if let MessageAccess::Owned(m) = access {
        assert_eq!(m, msg());
    }
    assert_eq!(read_message(archive).expect("read"), msg());
}

#[test]
fn view_validates_the_envelope() {
    // A truncated buffer never yields a view.
    let mut aligned = Aligned([0u8; 64]);
    let mut w = ArchiveWriter::new(&mut aligned.0);
    write_message(&mut w, &msg()).expect("write");
    let len = w.len();
    for cut in [0, 10, Header::LEN, len - 1] {
        assert!(access_message(aligned.0.get(..cut).expect("cut")).is_err());
    }
}
