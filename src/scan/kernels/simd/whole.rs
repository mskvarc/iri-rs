//! The whole-text scan: the components of a text from questions about all of its bytes at once.
//!
//! The grammar takes a text component by component, and where each one ends differs from text to text, so a CPU
//! mispredicts a branch for most of them. This scan asks what a vector can answer in the same few instructions for
//! every text.
//!
//! 1. Is the text *plain*, with nothing but the bytes of a path? Then it has no query, no fragment and no escape. In an
//!    IRI a character beyond ASCII that is surely a `ucschar` may be there too. The lookup that answers this also marks
//!    `/`, `:` and `@` ([`PLAIN`]), and the first `/` ends the authority.
//! 2. Where are the `?`, `#` and `%` of any other text ([`TEXT`])? The first bits of their bitmaps end the path and the
//!    query, and one shift of the bitmap of the hex digits checks every escape.
//!
//! The classes of the components nest, `reg-name` in `userinfo` in the path in the query. So a byte that a query may
//! hold is right wherever the delimiters put it, and only the scheme, the `:` and `@` of the authority, a second `#`
//! and the escapes need a check of their own.
//!
//! The answer is an [`Ends`]. It holds the layout that the grammar finds, or the fault that the grammar reports, or
//! nothing where the grammar has to decide, as for an `IPvFuture` address or for a fault after a `:` or `@` of the
//! authority. The loads take no bounds check, and every one lies inside the text.
//!
//! [`whole_scan`] writes the scan once for each level of the CPU, over the functions that the module of the level
//! defines. A `Half` is 32 bytes of the text or of their classes, and a mask of a `Half` or of 16 bytes holds
//! `1 << SHIFT` or `1 << SHIFT16` equal bits for each byte.
//!
//! | Function | Result |
//! |---|---|
//! | `load`, `load64` | 32 bytes, or 64 as two halves, from an offset |
//! | `partial` | a text of 16 to 31 bytes, filled up with [`FILL`] |
//! | `head` | the first 32 bytes, and how many of them the second 16 repeat in a shorter text |
//! | `tail` | what `head` leaves of a text of up to 64 bytes, which may repeat bytes |
//! | `classify`, `classify16` | the classes of the bytes in [`Nibbles`] |
//! | `least`, `all` | the smaller class of each byte pair, and whether no class is 0 |
//! | `marks`, `zeros` | the masks of the marks of [`PLAIN`], plus one bit where it has room, and of the classes 0 |
//! | `delimiters` | the bitmaps of the marks of [`TEXT`] in two halves, the second at an offset |
//! | `members`, `equal` | the same for the classes that are not 0, and for one byte |
//! | `settled` | the classes with those of the bytes beyond ASCII made not 0 |
//! | `beyond_ascii` | whether a byte of two halves is beyond ASCII |
//! | `marked` | whether two halves of classes hold a mark of [`TEXT`] |
//! | `odd` | not 0 for the classes 0 and those with a mark of [`TEXT`] |
//! | `doubtful` | whether a lead byte alone does not settle its character ([`PAIRS`]) |
//! | `suspect` | whether a pair of [`PAIRS`] stands at the same place of two halves |
//! | `same`, `digits`, `digit_bytes` | the masks of one byte and of the digits in a half, and `0xFF` for each digit |
//! | `single`, `equal16`, `zeros16`, `marks16` | a text of 1 to 16 bytes, filled up, and masks of it |

#[cfg(any(test, iri_rs_fuzzing))]
use crate::{
    charset::Charset,
    form::Reference,
    scan::{Checked, constant},
};
use crate::{
    scan::{
        authority::at_sign_follows,
        class::{CLASS, PATH, QUERY, is_iprivate, is_ucschar},
        ip::ipv4,
        kernels::{Ends, simd::Nibbles},
        utf8::decode,
    },
    word::ONES,
};

/// The nibble tables of the bytes in `set`, with a mark on three of them. `low[b & 15] & high[b >> 4]` is not 0 exactly
/// where `b` is in the set, and it holds the bit of a mark exactly where `b` is the byte of the mark. The other bits
/// each stand for one set of low nibbles, and a high nibble takes the bits of every such set within its own. Their
/// evaluation fails where the set needs more bits than the marks leave, or where the tables differ from the set on any
/// byte.
const fn marked(set: &[bool; 256], marks: [(u8, u8); 3]) -> Nibbles {
    let mut rows = [0_u16; 16];
    let mut byte = 0;
    while byte < 256 {
        if set[byte] {
            rows[byte >> 4] |= 1 << (byte & 15);
        }
        byte += 1;
    }
    let mut taken = marks[0].1 | marks[1].1 | marks[2].1;
    let mut columns = [0_u16; 8];
    let mut tables = Nibbles { low: [0; 16], high: [0; 16] };
    // The small sets come first, so that a larger one can be the union of them.
    let mut size = 1;
    while size <= 16 {
        let mut high = 0;
        while high < 16 {
            let row = rows[high];
            if row.count_ones() == size {
                let mut covered = 0;
                let mut bit = 0;
                while bit < 8 {
                    if columns[bit] != 0 && columns[bit] & !row == 0 {
                        covered |= columns[bit];
                        tables.high[high] |= 1 << bit;
                    }
                    bit += 1;
                }
                if covered != row {
                    assert!(taken != u8::MAX, "the set takes more bits than the marks leave");
                    let bit = taken.trailing_ones() as usize;
                    taken |= 1 << bit;
                    columns[bit] = row;
                    tables.high[high] = 1 << bit;
                }
            }
            high += 1;
        }
        size += 1;
    }
    let mut low = 0;
    while low < 16 {
        let mut bit = 0;
        while bit < 8 {
            tables.low[low] |= ((columns[bit] >> low & 1) as u8) << bit;
            bit += 1;
        }
        low += 1;
    }
    let mut index = 0;
    while index < 3 {
        let (byte, bit) = marks[index];
        tables.low[(byte & 15) as usize] |= bit;
        tables.high[(byte >> 4) as usize] |= bit;
        index += 1;
    }
    let mut byte = 0;
    while byte < 256 {
        let class = tables.low[byte & 15] & tables.high[byte >> 4];
        assert!((class != 0) == set[byte], "the tables follow the set");
        let mut index = 0;
        while index < 3 {
            assert!(
                (class & marks[index].1 != 0) == (byte == marks[index].0 as usize),
                "a mark stands for its byte alone"
            );
            index += 1;
        }
        byte += 1;
    }
    tables
}

/// The bytes of `class`, and `more`.
const fn set(class: u8, more: &[u8]) -> [bool; 256] {
    let mut set = [false; 256];
    let mut byte = 0;
    while byte < 256 {
        set[byte] = CLASS[byte] & class != 0;
        byte += 1;
    }
    let mut index = 0;
    while index < more.len() {
        set[more[index] as usize] = true;
        index += 1;
    }
    set
}

/// The bytes of a path but `%`, with a mark on `/`, `:` and `@` in the bits 5, 6 and 7. Every other class is below
/// `0x20`.
pub(crate) const PLAIN: Nibbles = marked(&set(PATH, b""), [(b'/', 0x20), (b':', 0x40), (b'@', 0x80)]);

/// The bytes of a query and `#` and `%`, with a mark on `?`, `#` and `%` in the bits 7, 5 and 3. Bit 0 marks nothing.
pub(crate) const TEXT: Nibbles = marked(&set(QUERY, b"#%"), [(b'?', 0x80), (b'#', 0x20), (b'%', 0x08)]);

/// The bits of the marks of [`TEXT`].
pub(crate) const MARKS: u8 = 0x80 | 0x20 | 0x08;

/// The mark that `plain_until` sets on the offset of a byte that is not plain where every other byte of its step is.
/// The offset is less than [`Ends::LONGEST`], so its highest bit is free.
pub(crate) const ALONE: usize = 1 << (usize::BITS - 1);

/// The byte that fills a register past the end of a short text: plain, unmarked, a byte of a scheme and no hex digit.
pub(crate) const FILL: u8 = b'z';

/// The nibble tables of pairs of adjacent bytes. A pair is in the set where the four entries of its nibbles share a
/// bit.
pub(crate) struct Pairs {
    /// For the first byte.
    pub(crate) first: Nibbles,
    /// For the second byte.
    pub(crate) second: Nibbles,
}

/// The pairs of bytes in UTF-8 that belong to a character which may be no `ucschar` (RFC 3987 section 2.2). The lead
/// bytes `0xC3` to `0xED` settle their character. For the others these pairs hold the C1 controls, the private use
/// characters, U+FDC0 to U+FDFF, U+FFC0 to U+FFFF and U+E0000 to U+EFFFF. A character that ends in `0xBF` and `0xBE` or
/// `0xBF` may be one of the last two code points of a plane.
pub(crate) const PAIRS: Pairs = {
    /// Every continuation byte, by its high nibble.
    const CONTINUATION: u16 = 0x0F00;
    /// Every low nibble.
    const ANY: u16 = 0xFFFF;
    // The high and the low nibbles of the first byte, then those of the second.
    let rows: [[u16; 4]; 7] = [
        [1 << 0xC, 1 << 0x2, 1 << 0x8 | 1 << 0x9, ANY],
        [1 << 0xE, 1 << 0xE, CONTINUATION, ANY],
        [1 << 0xE, 1 << 0xF, 1 << 0x8 | 1 << 0x9, ANY],
        [1 << 0xE, 1 << 0xF, 1 << 0xA, 0x000F],
        [1 << 0xE, 1 << 0xF, 1 << 0xB, 1 << 0x7 | 1 << 0xF],
        [1 << 0xF, 1 << 0x3 | 1 << 0x4, CONTINUATION, ANY],
        [1 << 0xB, 1 << 0xF, 1 << 0xB, 1 << 0xE | 1 << 0xF],
    ];
    let mut pairs = Pairs {
        first: Nibbles { low: [0; 16], high: [0; 16] },
        second: Nibbles { low: [0; 16], high: [0; 16] },
    };
    let mut row = 0;
    while row < rows.len() {
        let mut nibble = 0;
        while nibble < 16 {
            pairs.first.high[nibble] |= ((rows[row][0] >> nibble & 1) as u8) << row;
            pairs.first.low[nibble] |= ((rows[row][1] >> nibble & 1) as u8) << row;
            pairs.second.high[nibble] |= ((rows[row][2] >> nibble & 1) as u8) << row;
            pairs.second.low[nibble] |= ((rows[row][3] >> nibble & 1) as u8) << row;
            nibble += 1;
        }
        row += 1;
    }
    pairs
};

impl Ends {
    /// The ends of the components of a text.
    #[inline]
    pub(crate) const fn new(scheme: usize, authority: usize, path: usize, query: usize) -> Ends {
        Ends {
            front: scheme as u64 | (authority as u64) << 32,
            back: path as u64 | (query as u64) << 32,
        }
    }

    /// The fault at `at` in the component of the number `component` in [`Ends::fault`].
    #[inline]
    pub(crate) const fn faulty(scheme: usize, at: usize, component: u64) -> Ends {
        Ends {
            front: Ends::OPEN | scheme as u64,
            back: at as u64 | component << 32,
        }
    }

    /// The ends of a text from those of its rest from `authority` on, where the rest settled as a relative reference.
    #[inline]
    pub(crate) const fn after(self, scheme: usize, authority: usize) -> Ends {
        if self.front & Ends::OPEN != 0 {
            return Ends::UNSETTLED;
        }
        Ends {
            front: scheme as u64 | (authority as u64) << 32,
            back: self.back + (authority as u64 | (authority as u64) << 32),
        }
    }
}

/// A text of `N` bytes or more. Only [`new`](AtLeast::new) makes one, so a function that takes it can load from the
/// first and the last `N` bytes without a test of its own.
#[derive(Clone, Copy)]
pub(crate) struct AtLeast<'a, const N: usize>(&'a [u8]);

impl<'a, const N: usize> AtLeast<'a, N> {
    /// `bytes`, where they are `N` or more.
    #[inline]
    pub(crate) const fn new(bytes: &'a [u8]) -> Option<AtLeast<'a, N>> {
        if bytes.len() < N { None } else { Some(AtLeast(bytes)) }
    }

    /// The text.
    #[inline]
    pub(crate) const fn bytes(self) -> &'a [u8] {
        self.0
    }
}

/// The 8 bytes from `at` as a little-endian number.
///
/// # Safety
///
/// `at + 8` is at most the length of `bytes`.
#[inline]
#[expect(unsafe_code, reason = "a load inside the text without a bounds check")]
unsafe fn eight(bytes: &[u8], at: usize) -> u64 {
    debug_assert!(at + 8 <= bytes.len(), "the caller keeps the load inside the text");
    // SAFETY: the caller keeps the offset inside the text.
    let from = unsafe { bytes.as_ptr().add(at) };
    // SAFETY: the caller has 8 bytes from there, and the read needs no alignment.
    u64::from_le(unsafe { from.cast::<u64>().read_unaligned() })
}

/// The first 8 bytes of a text as a little-endian number, or 0 for a shorter one.
#[inline]
#[expect(unsafe_code, reason = "a load after a test of the length")]
pub(crate) fn first_word(bytes: &[u8]) -> u64 {
    if bytes.len() < 8 {
        return 0;
    }
    // SAFETY: the text has 8 bytes.
    unsafe { eight(bytes, 0) }
}

/// A text of 1 to 16 bytes as two little-endian numbers, filled up with [`FILL`].
#[inline]
#[expect(unsafe_code, reason = "loads after a test of the length")]
pub(crate) fn short(bytes: &[u8]) -> (u64, u64) {
    /// [`FILL`] in every byte.
    const FILLING: u64 = FILL as u64 * ONES;
    let len = bytes.len();
    if len >= 8 {
        // SAFETY: the text has 8 bytes.
        let head = unsafe { eight(bytes, 0) };
        // SAFETY: the text has 8 bytes.
        let tail = unsafe { eight(bytes, len - 8) };
        // The bytes of `tail` that `head` lacks. Shifts by 0 to 56 bits keep a text of 8 bytes, which has none, exact.
        let bits = 8 * (len & 7);
        return (head, if len == 16 { tail } else { tail >> 8 >> (56 - bits) | FILLING << bits });
    }
    let word = match (bytes.first_chunk::<4>(), bytes.last_chunk::<4>()) {
        (Some(head), Some(tail)) => u64::from(u32::from_le_bytes(*head)) | u64::from(u32::from_le_bytes(*tail)) << (8 * (len - 4)),
        // The first, the middle and the last of 1 to 3 bytes are all of them.
        _ => u64::from(bytes[0]) | u64::from(bytes[len / 2]) << (8 * (len / 2)) | u64::from(bytes[len - 1]) << (8 * (len - 1)),
    };
    (word | FILLING << (8 * len), FILLING)
}

/// The end of the scheme of a text whose first 8 bytes are `word`, where that is `https`, `http` or `file` with `//`
/// after it, or 0.
#[inline]
pub(crate) const fn hierarchical(word: u64) -> usize {
    let seven = word & 0x00FF_FFFF_FFFF_FFFF;
    if word == u64::from_le_bytes(*b"https://") {
        6
    } else if seven == u64::from_le_bytes(*b"http://\0") || seven == u64::from_le_bytes(*b"file://\0") {
        5
    } else {
        0
    }
}

/// Whether a text whose first 8 bytes are `word` starts with `urn:` and has no authority.
#[inline]
pub(crate) const fn is_urn(word: u64) -> bool {
    word & 0xFFFF_FFFF == u64::from_le_bytes(*b"urn:\0\0\0\0") && word >> 32 & 0xFF != b'/' as u64
}

/// The end of the authority from `start` of a text of up to 16 bytes, all of them allowed, where the path starts by
/// `limit` at the latest, or 0 where the authority breaks its rule. `stops` marks each `/`, `:` and `@` from `start`
/// on, with `1 << SHIFT` bits per byte.
pub(crate) fn authority<const SHIFT: u32>(bytes: &[u8], start: usize, mut stops: u64, limit: usize) -> usize {
    let mut host = start;
    // Whether a `:` with more than a port after it needs an `@` to make it a part of the user info.
    let mut open = false;
    loop {
        let at = (stops.trailing_zeros() >> SHIFT) as usize;
        if at >= limit || bytes[at] == b'/' {
            return if open { 0 } else { at.min(limit) };
        }
        if bytes[at] == b'@' {
            if host != start {
                return 0;
            }
            host = at + 1;
            open = false;
        } else {
            let end = port(bytes, at + 1);
            if end >= limit || bytes[end] == b'/' {
                return if open { 0 } else { end };
            }
            if host != start {
                return 0;
            }
            open = true;
        }
        stops &= u64::MAX << (at << SHIFT) << (1 << SHIFT);
    }
}

/// Whether the bytes `inside` are an authority, where every byte is allowed and none is a `/`: at most one `@`, and
/// after it at most one `:`, with digits alone behind that. Each bitmap has one bit for a byte, at any distance from
/// the next.
#[inline]
pub(crate) const fn is_authority(at_signs: u64, colons: u64, digits: u64, inside: u64) -> bool {
    /// The bits above the lowest one of `bits`, or none where that is 0.
    const fn above(bits: u64) -> u64 {
        !(bits ^ bits.wrapping_sub(1))
    }
    let host_and_port = if at_signs == 0 { inside } else { inside & above(at_signs) };
    // A second `:` is no digit.
    let number = host_and_port & above(colons & host_and_port);
    at_signs & at_signs.wrapping_sub(1) == 0 && number & !digits == 0
}

/// The end of the digits from `start`.
#[inline]
pub(crate) const fn port(bytes: &[u8], start: usize) -> usize {
    let mut end = start;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    end
}

/// The fault at `at`, the first one of a text, as the grammar reports it, or nothing where the authority before it has
/// to be read. `stop` is the first `/`, `:` or `@` from `start`. Where there is none in the bytes that were searched
/// for one, it is the end of the authority, the end of those bytes, which is at least 32, or the length of the text.
#[cold]
#[inline(never)]
pub(crate) fn fault(bytes: &[u8], scheme: usize, start: usize, stop: usize, path_end: usize, query_end: usize, at: usize) -> Ends {
    let end = stop.min(path_end);
    if path_end < start {
        return Ends::UNSETTLED;
    }
    // The numbers of the components in [`Ends::fault`].
    let component: u64 = if start == scheme || end < at && end <= 64 && matches!(bytes[end], b'/' | b'?' | b'#') {
        if at < path_end {
            0
        } else if at < query_end {
            1
        } else {
            2
        }
    } else if start <= at && at < end && bytes[start] != b'[' {
        // No `:` and no `@` comes before the fault, so it lies in the first part of the authority, which an `@` makes
        // the user info.
        let is_host = matches!(bytes.get(end), None | Some(b'/' | b'?' | b'#')) || !at_sign_follows(bytes, at);
        if is_host { 3 } else { 4 }
    } else {
        return Ends::UNSETTLED;
    };
    Ends::faulty(scheme, at, component)
}

/// The ends of a text of 1 to 3 bytes that is a path without a `:` and without two `/` at its start, such a path after
/// a scheme of one letter, or a query or fragment without another delimiter and without an escape. Such texts are
/// common references, and a few lookups settle them.
#[inline]
pub(crate) const fn tiny(bytes: &[u8]) -> Option<Ends> {
    /// The bytes that decide nothing, `:` and `%` left out: bit 0 for those of a path and bit 1 for those of a query.
    const PLAIN_BYTES: [u8; 256] = {
        let mut table = [0; 256];
        let mut byte = 0;
        while byte < 128 {
            if CLASS[byte] & PATH != 0 && byte != b':' as usize {
                table[byte] = 3;
            } else if CLASS[byte] & QUERY != 0 {
                table[byte] = 2;
            }
            byte += 1;
        }
        table
    };
    let len = bytes.len();
    let (first, middle, last) = (bytes[0], bytes[len / 2], bytes[len - 1]);
    let rest = PLAIN_BYTES[last as usize] & if len == 3 { PLAIN_BYTES[middle as usize] } else { 3 };
    if PLAIN_BYTES[first as usize] & rest & 1 != 0 && !(first == b'/' && len > 1 && bytes[1] == b'/') {
        return Some(Ends::new(0, 0, len, len));
    }
    if len > 1 && bytes[1] == b':' && first.is_ascii_alphabetic() && (len == 2 || PLAIN_BYTES[last as usize] & 1 != 0) {
        return Some(Ends::new(2, 2, len, len));
    }
    let is_query = first == b'?';
    if (is_query || first == b'#') && (len == 1 || rest & 2 != 0) {
        let end = if is_query { len } else { 0 };
        return Some(Ends::new(0, 0, 0, end));
    }
    None
}

/// Whether the plain bytes from `start` to `at` are a user info and its `@`.
pub(crate) fn is_user_info(bytes: &[u8], start: usize, at: usize) -> bool {
    bytes
        .get(start..at)
        .and_then(<[u8]>::split_last)
        .is_some_and(|(&last, user_info)| last == b'@' && !user_info.iter().any(|byte| matches!(byte, b'/' | b'@')))
}

/// The offset of the first character beyond ASCII that its component may not hold, or the length of the text. An IRI
/// may hold a `ucschar` in any component that has other characters than digits, and an `iprivate` in its query.
#[cold]
#[inline(never)]
pub(crate) fn first_unfit(bytes: &[u8], path_end: usize, query_end: usize) -> usize {
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] < 0x80 {
            at += 1;
            continue;
        }
        let (code, width) = decode(bytes, at);
        if !(is_ucschar(code) || is_iprivate(code) && path_end < at && at < query_end) {
            break;
        }
        at += width;
    }
    at.min(bytes.len())
}

/// Whether the `len` bytes from `from`, those of an IP literal after its `[`, are an `IPv6address` that ends in an
/// `IPv4address`. That stands for the last two groups, so the rest is tested with two groups of one digit in its place.
#[cold]
#[inline(never)]
pub(crate) const fn ends_in_ipv4(bytes: &[u8], from: usize, colons: u64, digits: u64, len: u32) -> bool {
    let before = colons & ((1 << len) - 1);
    if before == 0 {
        return false;
    }
    let start = u64::BITS - before.leading_zeros();
    let below = (1 << start) - 1;
    start + 3 <= len
        && ipv4(bytes, from + start as usize, from + len as usize).is_some()
        && is_ipv6(before | 1 << (start + 1), digits & below | 1 << start | 1 << (start + 2), start + 3)
}

/// Whether the `len` bytes after the `[` of an IP literal are an `IPv6address` (RFC 3986 section 3.2.2) without an
/// `IPv4address`, from the bitmaps of its `:` and its hex digits. `len` is less than 64.
///
/// The address has no other byte, no five digits in a row, at most one `::`, no single `:` at an end, and eight groups
/// of digits, or at most seven with a `::`.
#[inline]
pub(crate) const fn is_ipv6(colons: u64, digits: u64, len: u32) -> bool {
    let all = (1 << len) - 1;
    let (colons, digits) = (colons & all, digits & all);
    let doubles = colons & colons >> 1;
    let singles = colons & !(doubles | doubles << 1);
    let groups = (digits & !(digits << 1)).count_ones();
    let first_and_last = 1 | 1 << (len.saturating_sub(1));
    colons | digits == all
        && digits & digits >> 1 & digits >> 2 & digits >> 3 & digits >> 4 == 0
        && doubles & doubles.wrapping_sub(1) == 0
        && singles & first_and_last == 0
        && if doubles == 0 { groups == 8 } else { groups <= 7 }
}

/// Checks `ends`, what the scan `name` gave for `text` as a reference of `C`, against the scanner of constant
/// evaluation, which has no such scan. A layout is that of the scanner and fits the text, and a fault has its offset.
#[cfg(any(test, iri_rs_fuzzing))]
#[track_caller]
pub(crate) fn assert_ends<C: Charset>(text: &str, ends: Ends, name: &str) {
    let expected = constant::scan::<C, Reference, Checked>(text);
    if let Some(layout) = ends.layout() {
        assert_eq!(expected, Ok(layout), "{name} of {text:?}");
        assert!(layout.fits_text(text), "{name} of {text:?} gave {layout:?}, which does not fit");
    } else if let Some((_, at, _)) = ends.fault() {
        assert_eq!(expected.map_err(|error| error.offset()), Err(at), "{name} of {text:?}");
    }
}

/// Writes the scan of one level, whose functions run with `$features`, into the module that defines them.
macro_rules! whole_scan {
    ($(#[$features:meta])*) => {
        use crate::{
            charset::Unicode,
            scan::{
                class::{HEX, SCHEME},
                kernels::{
                    Ends,
                    simd::{
                        Tables,
                        whole::{
                            ALONE,
                            PLAIN,
                            TEXT,
                            authority,
                            ends_in_ipv4,
                            fault,
                            first_unfit,
                            first_word,
                            hierarchical,
                            is_authority,
                            is_ipv6,
                            is_urn,
                            is_user_info,
                            port,
                            tiny,
                        },
                    },
                },
                runtime,
            },
        };

        /// How far from the start of a text `stop` looks for the end of the authority.
        const REACH: usize = 64;

        /// The scan of a text of 1 to [`Ends::LONGEST`] bytes. With `U` it takes characters beyond ASCII, and the bytes
        /// must be UTF-8.
        #[inline(never)]
        $(#[$features])*
        pub(crate) fn whole<const U: bool>(bytes: &[u8]) -> Ends {
            let Some(text) = AtLeast::new(bytes) else {
                return small::<U>(bytes);
            };
            let len = bytes.len();
            let word = first_word(bytes);
            let scheme = hierarchical(word);
            if scheme == 0 {
                return if is_urn(word) { opaque::<U>(text, 4) } else { general::<U>(text) };
            }
            let start = scheme + 2;
            let (head, repeated) = head(text);
            let first = classify(head, &PLAIN);
            let found = plain_until::<U>(text, head, first);
            let mut stop = first_mark(marks(first), start, repeated);
            // Where the first 32 bytes hold no mark, `stop` is 32, and a `/` there is the first mark all the same.
            if found == len && bytes.get(stop) == Some(&b'/') {
                return Ends::new(scheme, stop, len, len);
            }
            if stop == 32
                && let Some(text) = AtLeast::new(bytes)
            {
                stop = later_mark(text);
            }
            if found == len {
                if stop >= len {
                    return Ends::new(scheme, len, len, len);
                }
                if stop < REACH && bytes[stop] == b'/' {
                    return Ends::new(scheme, stop, len, len);
                }
            } else if bytes[start] == b'[' {
                return literal::<U>(bytes, scheme, start);
            }
            marked_text::<U>(bytes, found, scheme, start, stop)
        }

        /// The offset of the first byte from `start` that `marks`, the marks of the 32 bytes of `head`, names, or 32 or
        /// the length of a shorter text. The second 16 bytes start with `repeated` bytes of the first.
        #[inline]
        $(#[$features])*
        fn first_mark(marks: u64, start: usize, repeated: usize) -> usize {
            let again = ((1 << (repeated << SHIFT)) - 1) << (16 << SHIFT);
            let marks = marks & !again & u64::MAX << (start << SHIFT);
            let at = (marks.trailing_zeros() >> SHIFT) as usize;
            if at < 16 { at } else { at - repeated }
        }

        /// The offset of the first mark from 32 on in the first [`REACH`] bytes of a text of more than 32 bytes, or
        /// [`REACH`] or the length of a shorter text.
        #[inline]
        $(#[$features])*
        fn later_mark(text: AtLeast<'_, 33>) -> usize {
            let bytes = text.bytes();
            let from = bytes.len().min(REACH) - 32;
            // SAFETY: the text has more than 32 bytes, so `from + 32` is at most its length.
            let marks = marks(classify(unsafe { load(bytes, from) }, &PLAIN)) & u64::MAX << ((32 - from) << SHIFT);
            // On a level with 2 bits per byte no bit is left to stand for the end.
            from + if marks == 0 { 32 } else { (marks.trailing_zeros() >> SHIFT) as usize }
        }

        /// The length of a plain text. For another text of more than 64 bytes, the offset of its first byte that is not
        /// plain, and 0 for a shorter one, where with `U` a character beyond ASCII that is surely a `ucschar` is plain
        /// too. The offset has the mark [`ALONE`] where the other bytes of its step of 64 are plain. `first` holds the
        /// classes of `start`, the bytes that `head` gave.
        #[inline]
        $(#[$features])*
        fn plain_until<const U: bool>(text: AtLeast<'_, 17>, start: Half, first: Half) -> usize {
            let bytes = text.bytes();
            let len = bytes.len();
            if len <= 64 {
                let end = tail(text);
                let last = classify(end, &PLAIN);
                let plain = all(least(first, last))
                    || U && beyond_ascii(start, end) && all(least(settled(first, start), settled(last, end))) && !doubtful(start, end);
                return if plain { len } else { 0 };
            }
            // SAFETY: the text has more than 64 bytes.
            let mut classes = (first, classify(unsafe { load(bytes, 32) }, &PLAIN));
            let mut from = 0;
            while all(least(classes.0, classes.1)) {
                from += 64;
                if from == len {
                    return len;
                }
                // The last step ends where the text does.
                from = from.min(len - 64);
                // SAFETY: the text has more than 64 bytes, and `from` is at least 64 bytes before its end.
                let text = unsafe { load64(bytes, from) };
                classes = (classify(text.0, &PLAIN), classify(text.1, &PLAIN));
            }
            let others = !members(classes.0, classes.1, 32);
            let alone = if others & (others - 1) == 0 { ALONE } else { 0 };
            from + others.trailing_zeros() as usize | alone
        }

        /// The scan of a text without an authority, whose scheme ends at `scheme`.
        #[inline(never)]
        $(#[$features])*
        fn opaque<const U: bool>(text: AtLeast<'_, 17>, scheme: usize) -> Ends {
            let bytes = text.bytes();
            let len = bytes.len();
            let (head, _) = head(text);
            let found = plain_until::<U>(text, head, classify(head, &PLAIN));
            if found == len {
                return Ends::new(scheme, scheme, len, len);
            }
            marked_text::<U>(bytes, found, scheme, scheme, scheme)
        }

        /// The scan of a text with any scheme of up to 13 bytes, or none.
        #[inline(never)]
        $(#[$features])*
        fn general<const U: bool>(text: AtLeast<'_, 17>) -> Ends {
            let bytes = text.bytes();
            let len = bytes.len();
            if len <= 64 {
                return general_64::<U>(text);
            }
            let (head, repeated) = head(text);
            let first = classify(head, &PLAIN);
            let found = plain_until::<U>(text, head, first);
            let marks = marks(first);
            let mut stop = first_mark(marks, 0, repeated);
            let mut scheme = 0;
            let plain = found & !ALONE;
            if plain < stop && matches!(bytes[plain], b'?' | b'#') {
                // The path ends before the first `/` and the first `:`, so there is no scheme and no authority.
            } else if stop < 13 && bytes[stop] == b':' {
                let others = zeros(classify(head, &Tables::<SCHEME, false>::NIBBLES));
                if (others.trailing_zeros() >> SHIFT) as usize != stop || !bytes[0].is_ascii_alphabetic() {
                    return Ends::UNSETTLED;
                }
                scheme = stop + 1;
            } else if stop < len && (stop >= 32 || bytes[stop] != b'/') {
                // A `:` after an `@`, or none in the first 32 bytes, may still end a scheme that breaks its rule.
                return Ends::UNSETTLED;
            }
            let mut start = scheme;
            if bytes[scheme] == b'/' && bytes[scheme + 1] == b'/' {
                start += 2;
                stop = first_mark(marks, start, repeated);
            } else {
                stop = scheme;
            }
            if found == len {
                if start == scheme || bytes.get(stop) == Some(&b'/') {
                    return Ends::new(scheme, stop, len, len);
                }
                if stop >= len {
                    return Ends::new(scheme, len, len, len);
                }
            }
            marked_text::<U>(bytes, found, scheme, start, stop)
        }

        /// [`general`] for a text of up to 64 bytes. It makes all bitmaps at once and asks for no plain text first, so
        /// no branch depends on whether the text has a query or a fragment.
        #[inline]
        $(#[$features])*
        fn general_64<const U: bool>(text: AtLeast<'_, 17>) -> Ends {
            let bytes = text.bytes();
            let len = bytes.len();
            let (first, last, second) = first_64(bytes);
            let classes = (classify(first, &TEXT), classify(last, &TEXT));
            let (mut faults, mut doubt) = (0, false);
            if !all(least(classes.0, classes.1)) {
                (faults, doubt) = if U && beyond_ascii(first, last) {
                    outsiders((first, last), classes, second)
                } else {
                    (!members(classes.0, classes.1, second), false)
                };
                faults &= u64::MAX >> (64 - len);
            }
            // Unlike in a longer text, no branch asks whether there are any. A CPU would mispredict it.
            let (question, hash, percent) = delimiters(classes.0, classes.1, second);
            // The bit after the last byte, which a text of 64 bytes does not need: the searches then end at 64 by
            // themselves.
            let end = 2 << (len - 1);
            let path_end = (question | hash | end).trailing_zeros() as usize;
            let query_end = (hash | end).trailing_zeros() as usize;
            faults |= hash & hash.wrapping_sub(1);
            if percent != 0 {
                let digits = hex_digits(first, last, second);
                faults |= percent & !(digits >> 1 & digits >> 2);
            }
            // The first `/` and the first `:` of the first 32 bytes, or 32 or more where they hold none.
            let slash = (same(first, b'/').trailing_zeros() >> SHIFT) as usize;
            let colon = (same(first, b':').trailing_zeros() >> SHIFT) as usize;
            let mut scheme = 0;
            if colon < slash.min(path_end) {
                let others = zeros(classify(first, &Tables::<SCHEME, false>::NIBBLES));
                // `with_authority` looks for the marks in the first 64 bytes, so the authority has to start well
                // before.
                if colon >= 13 || (others.trailing_zeros() >> SHIFT) as usize != colon || !bytes[0].is_ascii_alphabetic() {
                    return Ends::UNSETTLED;
                }
                scheme = colon + 1;
            } else if slash >= 32 && path_end > 32 && equal(first, last, second, b':') != 0 {
                // A `:` further on may still end a scheme that breaks its rule.
                return Ends::UNSETTLED;
            }
            let (mut start, mut stop, mut authority_end) = (scheme, scheme, scheme);
            if bytes[scheme..].starts_with(b"//") {
                start += 2;
                let from = u64::MAX << start;
                let ends = (equal(first, last, second, b'/') | question | hash | end) & from;
                let specials = (equal(first, last, second, b':') | equal(first, last, second, b'@')) & from;
                authority_end = (ends.trailing_zeros() as usize).min(len);
                stop = (specials.trailing_zeros() as usize).min(authority_end);
            }
            if faults != 0 || doubt {
                let at = if faults == 0 { len } else { faults.trailing_zeros() as usize };
                return doubted(bytes, scheme, start, stop, (path_end, query_end), at, doubt);
            }
            if stop < authority_end {
                return with_authority(bytes, scheme, start, path_end, query_end);
            }
            Ends::new(scheme, authority_end, path_end, query_end)
        }

        /// The scan of a text of more than 16 bytes, for which `plain_until` gave `found`. The scheme ends at `scheme`,
        /// and the authority starts at `start`, or there is none where the two are equal. `stop` is the first mark of
        /// [`PLAIN`] from `start`, or 32 bytes or more, or the length, where there is none before.
        #[inline]
        $(#[$features])*
        fn marked_text<const U: bool>(bytes: &[u8], found: usize, scheme: usize, start: usize, stop: usize) -> Ends {
            let len = bytes.len();
            if found == len {
                with_authority(bytes, scheme, start, len, len)
            } else if let Some(text) = AtLeast::new(bytes) {
                let plain = found & !ALONE;
                let byte = bytes[plain];
                if matches!(byte, b'?' | b'#' | b'%') {
                    beyond_64::<U>(text, found, scheme, start, stop)
                } else if U && byte >= 0x80 {
                    beyond_ascii_and_64(text, plain, scheme, start, stop)
                } else {
                    outsider::<U>(bytes, scheme, start, stop, plain)
                }
            } else {
                up_to_64::<U>(bytes, scheme, start, stop)
            }
        }

        /// The ends of a text whose bytes and escapes are right, from those of its path and its query.
        #[inline]
        $(#[$features])*
        fn settle(bytes: &[u8], scheme: usize, start: usize, stop: usize, path_end: usize, query_end: usize) -> Ends {
            if path_end < start {
                // A `?` or `#` before the first `:` makes the text a relative reference.
                return Ends::UNSETTLED;
            }
            if start == scheme {
                return Ends::new(scheme, scheme, path_end, query_end);
            }
            if stop >= path_end && path_end <= 32 {
                return Ends::new(scheme, path_end, path_end, query_end);
            }
            if stop < path_end && stop < REACH && bytes[stop] == b'/' {
                return Ends::new(scheme, stop, path_end, query_end);
            }
            with_authority(bytes, scheme, start, path_end, query_end)
        }

        /// The ends of a text whose bytes and escapes are right and whose authority holds user info, a port or many
        /// bytes.
        #[inline(never)]
        $(#[$features])*
        fn with_authority(bytes: &[u8], scheme: usize, start: usize, path_end: usize, query_end: usize) -> Ends {
            /// The lowest bit of each byte in a mask.
            const BYTES: u64 = u64::MAX / ((1 << (1 << SHIFT)) - 1);
            // SAFETY: the text has 32 bytes.
            let text = if bytes.len() < 32 { partial(bytes) } else { unsafe { load(bytes, 0) } };
            let from = BYTES & u64::MAX << (start << SHIFT);
            let end = (((same(text, b'/') & from).trailing_zeros() >> SHIFT) as usize).min(path_end);
            if end < 32 {
                let inside = from & !(u64::MAX << (end << SHIFT));
                let (at_signs, colons) = (same(text, b'@') & inside, same(text, b':') & inside);
                return if is_authority(at_signs, colons, digits(text), inside) {
                    Ends::new(scheme, end, path_end, query_end)
                } else {
                    Ends::UNSETTLED
                };
            }
            let (first, last, second) = first_64(bytes);
            let from = u64::MAX << start;
            let mut end = ((equal(first, last, second, b'/') & from).trailing_zeros() as usize).min(path_end);
            if end < 64 {
                let inside = from & !(u64::MAX << end);
                let at_signs = equal(first, last, second, b'@') & inside;
                let colons = equal(first, last, second, b':') & inside;
                let digits = members(digit_bytes(first), digit_bytes(last), second);
                if !is_authority(at_signs, colons, digits, inside) {
                    return Ends::UNSETTLED;
                }
            } else {
                let Ok(found) = runtime::authority::<Unicode>(bytes, start) else {
                    return Ends::UNSETTLED;
                };
                end = found;
            }
            Ends::new(scheme, end, path_end, query_end)
        }

        /// The first 64 bytes, or all of a shorter text of 16 bytes or more, as two halves and the offset of the
        /// second.
        #[inline]
        $(#[$features])*
        fn first_64(bytes: &[u8]) -> (Half, Half, usize) {
            let len = bytes.len();
            if len < 32 {
                return (partial(bytes), fill(), 32);
            }
            let second = len.min(64) - 32;
            // SAFETY: the text has 32 bytes.
            let first = unsafe { load(bytes, 0) };
            // SAFETY: `second + 32` is at most the length of the text.
            (first, unsafe { load(bytes, second) }, second)
        }

        /// The bitmap of the hex digits of two halves, the second at `second`.
        #[inline]
        $(#[$features])*
        fn hex_digits(first: Half, last: Half, second: usize) -> u64 {
            let digits = &Tables::<HEX, false>::NIBBLES;
            members(classify(first, digits), classify(last, digits), second)
        }

        /// The bitmap of the bytes of two halves that no component may hold, where some class is 0 and a byte may be
        /// beyond ASCII, and whether a character beyond ASCII is left to [`first_unfit`].
        #[inline]
        $(#[$features])*
        fn outsiders(text: (Half, Half), classes: (Half, Half), second: usize) -> (u64, bool) {
            let (first, last) = (settled(classes.0, text.0), settled(classes.1, text.1));
            let outsiders = if all(least(first, last)) { 0 } else { !members(first, last, second) };
            (outsiders, doubtful(text.0, text.1))
        }

        /// The offset of the first byte of a text of up to 64 bytes that no component may hold, where no `?`, `#` or
        /// `%` comes before it. One bitmap then answers for a faulty text, and the scan needs none of the others.
        #[inline]
        $(#[$features])*
        fn first_outsider(bytes: &[u8], classes: (Half, Half), second: usize) -> Option<usize> {
            let at = members(odd(classes.0), odd(classes.1), second).trailing_zeros() as usize;
            bytes.get(at).is_some_and(|byte| !matches!(byte, b'?' | b'#' | b'%')).then_some(at)
        }

        /// [`marked_text`] for a text of up to 64 bytes. The second half of a text of less than 32 bytes is a constant,
        /// so the compiler works out its part of [`halves`] in advance.
        #[inline(never)]
        $(#[$features])*
        fn up_to_64<const U: bool>(bytes: &[u8], scheme: usize, start: usize, stop: usize) -> Ends {
            let len = bytes.len();
            if len < 32 {
                return halves::<U>(bytes, (partial(bytes), fill()), 32, scheme, start, stop);
            }
            let (first, last, second) = first_64(bytes);
            halves::<U>(bytes, (first, last), second, scheme, start, stop)
        }

        /// [`up_to_64`] for the two halves `text`, the second of which starts at `second`.
        #[inline]
        $(#[$features])*
        fn halves<const U: bool>(bytes: &[u8], text: (Half, Half), second: usize, scheme: usize, start: usize, stop: usize) -> Ends {
            let len = bytes.len();
            let classes = (classify(text.0, &TEXT), classify(text.1, &TEXT));
            let (mut faults, mut doubt, mut delimited) = (0, false, true);
            if !all(least(classes.0, classes.1)) {
                if U && beyond_ascii(text.0, text.1) {
                    (faults, doubt) = outsiders(text, classes, second);
                    delimited = marked(classes.0, classes.1);
                } else if let Some(at) = first_outsider(bytes, classes, second) {
                    return outsider::<U>(bytes, scheme, start, stop, at);
                } else {
                    faults = !members(classes.0, classes.1, second);
                }
                faults &= u64::MAX >> (64 - len);
            }
            let (question, hash, percent) = if delimited { delimiters(classes.0, classes.1, second) } else { (0, 0, 0) };
            // The bit after the last byte, which a text of 64 bytes does not need: the search then ends at 64 by
            // itself.
            let end = 2 << (len - 1);
            let path_end = (question | hash | end).trailing_zeros() as usize;
            let query_end = (hash | end).trailing_zeros() as usize;
            faults |= hash & hash.wrapping_sub(1);
            if percent != 0 {
                let digits = hex_digits(text.0, text.1, second);
                faults |= percent & !(digits >> 1 & digits >> 2);
            }
            if faults != 0 || doubt {
                let at = if faults == 0 { len } else { faults.trailing_zeros() as usize };
                return doubted(bytes, scheme, start, stop, (path_end, query_end), at, doubt);
            }
            settle(bytes, scheme, start, stop, path_end, query_end)
        }

        /// The answer for a text with its first fault at `at`, which is the length where there is none, and with
        /// characters beyond ASCII that a component may not hold where `doubt` is set. `ends` are those of the path and
        /// the query.
        #[inline(never)]
        $(#[$features])*
        fn doubted(bytes: &[u8], scheme: usize, start: usize, stop: usize, ends: (usize, usize), at: usize, doubt: bool) -> Ends {
            let (path_end, query_end) = ends;
            let at = if doubt && !characters(bytes) { at.min(first_unfit(bytes, path_end, query_end)) } else { at };
            if at < bytes.len() {
                return fault(bytes, scheme, start, stop, path_end, query_end, at);
            }
            settle(bytes, scheme, start, stop, path_end, query_end)
        }

        /// [`marked_text`] for a longer text, in steps of 64 bytes. The last step ends where the text does, and its
        /// bitmaps are shifted to its first new byte. `found` is what `plain_until` gave.
        #[inline(never)]
        $(#[$features])*
        fn beyond_64<const U: bool>(text: AtLeast<'_, 65>, found: usize, scheme: usize, start: usize, stop: usize) -> Ends {
            let bytes = text.bytes();
            let len = bytes.len();
            let last_step = len - 64;
            let (mut path_end, mut query_end) = (len, len);
            let mut doubt = false;
            // The first bytes of the next step that must be hex digits, for an escape that the end of a step cuts.
            let mut wanted = 0;
            let plain = found & !ALONE;
            // A step from `calm` on is first asked whether it is plain. After two steps the text is long, and most of a
            // long text is plain.
            let (mut from, calm) = if found == plain || bytes[plain] == b'%' {
                (plain, plain + 128)
            } else {
                // A `?` or a `#` alone among plain bytes ends the path, and its step is done. `plain_until` starts a
                // step at each multiple of 64 that leaves 64 bytes, and its last one ends where the text does.
                path_end = plain;
                if bytes[plain] == b'#' {
                    query_end = plain;
                }
                ((plain | 63) + 1, plain + 1)
            };
            while from < len {
                let at = from.min(last_step);
                let shift = from - at;
                // SAFETY: the text has more than 64 bytes, and `at` is at least 64 bytes before its end.
                let text = unsafe { load64(bytes, at) };
                if wanted == 0 && at >= calm && all(least(classify(text.0, &PLAIN), classify(text.1, &PLAIN))) {
                    from += 64;
                    continue;
                }
                let classes = (classify(text.0, &TEXT), classify(text.1, &TEXT));
                let (mut faults, mut delimited) = (0, true);
                if !all(least(classes.0, classes.1)) {
                    if U && beyond_ascii(text.0, text.1) {
                        let (outsiders, more) = outsiders(text, classes, 32);
                        (faults, doubt) = (outsiders, doubt | more);
                        delimited = marked(classes.0, classes.1);
                    } else {
                        faults = !members(classes.0, classes.1, 32);
                    }
                    faults >>= shift;
                }
                let (question, hash, percent) = if delimited { delimiters(classes.0, classes.1, 32) } else { (0, 0, 0) };
                let (ends, hash, percent) = ((question | hash) >> shift, hash >> shift, percent >> shift);
                if ends != 0 && path_end == len {
                    path_end = from + ends.trailing_zeros() as usize;
                }
                if hash != 0 {
                    faults |= if query_end == len { hash & (hash - 1) } else { hash };
                    query_end = query_end.min(from + hash.trailing_zeros() as usize);
                }
                if percent | wanted != 0 {
                    let digits = hex_digits(text.0, text.1, 32) >> shift;
                    if wanted & !digits != 0 {
                        return Ends::UNSETTLED;
                    }
                    faults |= percent & !((digits >> 1 | 1 << 63) & (digits >> 2 | 3 << 62));
                    wanted = percent >> 63 | percent >> 62;
                }
                if faults != 0 {
                    let at = from + faults.trailing_zeros() as usize;
                    return doubted(bytes, scheme, start, stop, (path_end, query_end), at, doubt);
                }
                from += 64;
            }
            if wanted != 0 {
                return Ends::UNSETTLED;
            }
            if doubt {
                return doubted(bytes, scheme, start, stop, (path_end, query_end), len, true);
            }
            settle(bytes, scheme, start, stop, path_end, query_end)
        }

        /// [`beyond_64`] for an IRI whose first byte that is not plain is beyond ASCII. Most such texts hold no `?`,
        /// `#` or `%`, and need no bitmaps then.
        #[inline(never)]
        $(#[$features])*
        fn beyond_ascii_and_64(text: AtLeast<'_, 65>, plain: usize, scheme: usize, start: usize, stop: usize) -> Ends {
            let bytes = text.bytes();
            let len = bytes.len();
            let (mut from, mut doubt) = (plain, false);
            while from < len {
                // SAFETY: the text has more than 64 bytes, and the load starts at least 64 bytes before its end.
                let step = unsafe { load64(bytes, from.min(len - 64)) };
                let first = settled(classify(step.0, &PLAIN), step.0);
                let last = settled(classify(step.1, &PLAIN), step.1);
                if !all(least(first, last)) {
                    return beyond_64::<true>(text, plain, scheme, start, stop);
                }
                doubt |= doubtful(step.0, step.1);
                from += 64;
            }
            if doubt {
                return doubted(bytes, scheme, start, stop, (len, len), len, true);
            }
            settle(bytes, scheme, start, stop, len, len)
        }

        /// Whether every character beyond ASCII of a text of more than 16 bytes is surely a `ucschar`.
        #[inline(never)]
        $(#[$features])*
        fn characters(bytes: &[u8]) -> bool {
            let len = bytes.len();
            if len < 33 {
                // `partial` tests that both parts have 16 bytes.
                return !suspect(partial(&bytes[..len - 1]), partial(&bytes[1..]));
            }
            let mut at = 1;
            loop {
                // SAFETY: `at + 32` is at most the length of the text.
                let first = unsafe { load(bytes, at - 1) };
                // SAFETY: `at + 32` is at most the length of the text.
                let second = unsafe { load(bytes, at) };
                if suspect(first, second) {
                    return false;
                }
                if at + 32 == len {
                    return true;
                }
                at = (at + 32).min(len - 32);
            }
        }

        /// The answer for a text whose first byte that is not plain is the one at `at`, which no component may hold but
        /// an IP literal.
        #[inline]
        $(#[$features])*
        fn outsider<const U: bool>(bytes: &[u8], scheme: usize, start: usize, stop: usize, at: usize) -> Ends {
            if start == scheme || stop < at && bytes[stop] == b'/' {
                Ends::faulty(scheme, at, 0)
            } else {
                in_authority::<U>(bytes, scheme, start, stop, at)
            }
        }

        /// [`outsider`] for a byte that may lie in the authority. After the `@` of a user info, a `[` starts an IP
        /// literal.
        #[cold]
        #[inline(never)]
        $(#[$features])*
        fn in_authority<const U: bool>(bytes: &[u8], scheme: usize, start: usize, stop: usize, at: usize) -> Ends {
            if bytes[at] == b'[' && is_user_info(bytes, start, at) {
                literal::<U>(bytes, scheme, at)
            } else {
                fault(bytes, scheme, start, stop, bytes.len(), bytes.len(), at)
            }
        }

        /// The scan of a text of more than 16 bytes with an IP literal at `at`, before which the authority is right.
        #[inline(never)]
        $(#[$features])*
        fn literal<const U: bool>(bytes: &[u8], scheme: usize, at: usize) -> Ends {
            let len = bytes.len();
            let (first, last, second) = first_64(bytes);
            let from = at + 1;
            if from >= 64 {
                return Ends::UNSETTLED;
            }
            let close = equal(first, last, second, b']') >> from;
            let size = close.trailing_zeros();
            let (colons, digits) = (equal(first, last, second, b':') >> from, hex_digits(first, last, second) >> from);
            if close == 0 || !is_ipv6(colons, digits, size) && !ends_in_ipv4(bytes, from, colons, digits, size) {
                return Ends::UNSETTLED;
            }
            let mut end = from + size as usize + 1;
            if end < len && bytes[end] == b':' {
                end = port(bytes, end + 1);
            }
            if end == len {
                return Ends::new(scheme, len, len, len);
            }
            // The rest is a relative reference, whose path, query and fragment follow the same rules. Alone, a `//` at
            // its start would begin an authority, and here it belongs to the path.
            let rest = &bytes[end..];
            if !matches!(rest[0], b'/' | b'?' | b'#') || rest.starts_with(b"//") {
                return Ends::UNSETTLED;
            }
            let ends = match AtLeast::new(rest) {
                Some(rest) => general::<U>(rest),
                None => small::<U>(rest),
            };
            ends.after(scheme, end)
        }

        /// The scan of a text of 1 to 16 bytes, which computes every mask at once.
        #[inline(never)]
        $(#[$features])*
        fn small<const U: bool>(bytes: &[u8]) -> Ends {
            /// The bits of the first byte of a mask.
            const ONE: u64 = (2 << ((1 << SHIFT16) - 1)) - 1;
            /// The bits of a byte less, for a shift.
            const STEP: u32 = 1 << SHIFT16;
            let len = bytes.len();
            if len <= 3 && let Some(ends) = tiny(bytes) {
                return ends;
            }
            let text = single(bytes);
            let scheme = hierarchical(first_word(bytes));
            if scheme != 0 {
                let classes = classify16(text, &PLAIN);
                if zeros16(classes) == 0 {
                    // The authority starts at offset 8 at the latest, so the shift stays below the width of the mask.
                    let marks = marks16(classes) & u64::MAX << ((scheme + 2) << SHIFT16);
                    let stop = ((marks.trailing_zeros() >> SHIFT16) as usize).min(len);
                    if stop == len || bytes[stop] == b'/' {
                        return Ends::new(scheme, stop, len, len);
                    }
                }
            }
            let mut faults = zeros16(classify16(text, &TEXT));
            let hash = equal16(text, b'#');
            let slash = equal16(text, b'/');
            let colon = equal16(text, b':');
            // The byte after the text. 16 bytes leave no bit for it, and the searches then find nothing.
            let end = ONE << ((len - 1) << SHIFT16) << STEP;
            let ends = hash | equal16(text, b'?') | end;
            let path_end = ((ends.trailing_zeros() >> SHIFT16) as usize).min(len);
            let query_end = (((hash | end).trailing_zeros() >> SHIFT16) as usize).min(len);
            let mut scheme = 0;
            if colon != 0 && (colon ^ colon.wrapping_sub(1)) & (ends | slash) == 0 {
                let others = zeros16(classify16(text, &Tables::<SCHEME, false>::NIBBLES));
                let at = colon.trailing_zeros() >> SHIFT16;
                if others.trailing_zeros() >> SHIFT16 != at || !bytes[0].is_ascii_alphabetic() {
                    return Ends::UNSETTLED;
                }
                scheme = at as usize + 1;
            }
            let mut authority_end = scheme;
            // Without two bytes after the scheme there is no `//`, and the shift stays below the width of the mask.
            if scheme + 2 <= len && slash >> (scheme << SHIFT16) & (ONE | ONE << STEP) == ONE | ONE << STEP {
                let after = u64::MAX << ((scheme + 1) << SHIFT16) << STEP;
                authority_end = ((((ends | slash) & after).trailing_zeros() >> SHIFT16) as usize).min(len);
                let special = (colon | equal16(text, b'@')) & after;
                if ((special.trailing_zeros() >> SHIFT16) as usize) < authority_end {
                    if faults != 0 {
                        return Ends::UNSETTLED;
                    }
                    authority_end = authority::<SHIFT16>(bytes, scheme + 2, special | (ends | slash) & after, path_end);
                    if authority_end == 0 {
                        return Ends::UNSETTLED;
                    }
                }
            }
            if query_end < len {
                faults |= hash & !(ONE << (query_end << SHIFT16));
            }
            let percent = equal16(text, b'%');
            if percent != 0 {
                let others = zeros16(classify16(text, &Tables::<HEX, false>::NIBBLES));
                // The filling is no hex digit, and neither is what follows 16 bytes.
                faults |= percent & (others >> STEP | others >> (2 * STEP) | u64::MAX << (14 << SHIFT16));
            }
            if faults != 0 {
                let at = (faults.trailing_zeros() >> SHIFT16) as usize;
                if U && bytes[at] >= 0x80 || at < authority_end && authority_end > scheme {
                    return Ends::UNSETTLED;
                }
                return fault(bytes, scheme, scheme, scheme, path_end, query_end, at);
            }
            if path_end < scheme { Ends::UNSETTLED } else { Ends::new(scheme, authority_end, path_end, query_end) }
        }
    };
}

pub(crate) use whole_scan;

#[cfg(test)]
mod tests;
