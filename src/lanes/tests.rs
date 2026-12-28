use std::vec::Vec;

use crate::lanes::{Lanes, WIDTH};

/// Every byte at every place, between bytes that the tests of a lane could mistake for it.
fn chunks() -> Vec<[u8; WIDTH]> {
    let mut chunks = Vec::new();
    for byte in (0..=u8::MAX).step_by(if cfg!(miri) { 15 } else { 1 }) {
        for place in 0..WIDTH {
            let mut chunk = [b'a'; WIDTH];
            chunk[place] = byte;
            chunk[(place + 1) % WIDTH] = b'.';
            chunk[(place + 5) % WIDTH] = byte ^ 0x20;
            chunks.push(chunk);
        }
    }
    chunks
}

/// The places of the lanes that `test` holds for.
fn places(chunk: [u8; WIDTH], test: impl Fn(usize, u8) -> bool) -> Vec<usize> {
    chunk
        .iter()
        .enumerate()
        .filter(|&(place, &byte)| test(place, byte))
        .map(|(place, _)| place)
        .collect()
}

#[test]
fn tests_agree_with_bytes() {
    for chunk in chunks() {
        let lanes = Lanes::new(&chunk);
        for byte in [b'/', b'.', b'%', 0, 0x80, 0xFF] {
            let expected = places(chunk, |_, lane| lane == byte);
            let equal = lanes.equal(byte);
            assert_eq!(equal.places().collect::<Vec<_>>(), expected, "{chunk:?} {byte}");
            assert_eq!(equal.any(), !expected.is_empty(), "{chunk:?} {byte}");
            assert_eq!(equal.last(), expected.last().copied(), "{chunk:?} {byte}");
        }
        assert_eq!(
            lanes.uppercase().places().collect::<Vec<_>>(),
            places(chunk, |_, lane| lane.is_ascii_uppercase()),
            "{chunk:?}"
        );
        assert_eq!(
            lanes.slash_dot().places().collect::<Vec<_>>(),
            places(chunk, |place, lane| lane == b'/' && chunk.get(place + 1) == Some(&b'.')),
            "{chunk:?}"
        );
        let lowercase = Lanes::new(&chunk.map(|lane| lane.to_ascii_lowercase()));
        assert_eq!(lanes.lowercase().differing(lowercase).next(), None, "{chunk:?}");
        let other = [b'a'; WIDTH];
        assert_eq!(
            lanes.differing(Lanes::new(&other)).collect::<Vec<_>>(),
            places(chunk, |_, lane| lane != b'a'),
            "{chunk:?}"
        );
        let same = lanes.same(Lanes::new(&other));
        assert_eq!(same.places().collect::<Vec<_>>(), places(chunk, |_, lane| lane == b'a'), "{chunk:?}");
        assert_eq!((same.all(), lanes.same(lanes).all()), (false, true), "{chunk:?}");
        assert_eq!(lanes.any_beyond_ascii(), !chunk.is_ascii(), "{chunk:?}");
    }
}

#[test]
fn answers_combine() {
    let chunk = *b"/.a/./..AB%/./.z";
    let lanes = Lanes::new(&chunk);
    let (slashes, dots) = (lanes.equal(b'/'), lanes.equal(b'.'));
    assert!(!slashes.and(dots).any());
    assert_eq!(
        slashes.or(dots).places().collect::<Vec<_>>(),
        places(chunk, |_, lane| matches!(lane, b'/' | b'.'))
    );
    assert!(!Lanes::none().any());
    for count in 0..=16 {
        assert_eq!(Lanes::leading(count).places().collect::<Vec<_>>(), (0..usize::from(count)).collect::<Vec<_>>());
    }
}

#[test]
fn short_texts_end_in_zeros() {
    for len in 0..WIDTH {
        let bytes: Vec<u8> = (1..=16).take(len).collect();
        let mut padded = [0; WIDTH];
        padded[..len].copy_from_slice(&bytes);
        assert_eq!(Lanes::short(&bytes).differing(Lanes::new(&padded)).next(), None, "{len}");
    }
}

#[test]
fn a_chunk_is_read_at_its_offset() {
    let bytes: Vec<u8> = (0..40).collect();
    for at in 0..=24 {
        let expected: [u8; WIDTH] = bytes[at..at + WIDTH].try_into().unwrap();
        assert_eq!(Lanes::at(&bytes, at).differing(Lanes::new(&expected)).next(), None, "{at}");
    }
}
