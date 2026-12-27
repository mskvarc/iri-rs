//! The IP literals of RFC 3986 section 3.2.2: `IPv6address` with its nine alternatives, `IPv4address` with `dec-octet`
//! and no leading zeros, and `IPvFuture`. Every function reads `bytes[start..end]` and runs in constant evaluation too.

use crate::scan::class::{HEX, USER_INFO, is};

/// Whether `bytes[start..end]` is a `dec-octet`: `0` to `255` without leading zeros.
#[inline]
const fn dec_octet(bytes: &[u8], start: usize, end: usize) -> bool {
    match end - start {
        1 => bytes[start].is_ascii_digit(),
        2 => matches!(bytes[start], b'1'..=b'9') && bytes[start + 1].is_ascii_digit(),
        3 => match bytes[start] {
            b'1' => bytes[start + 1].is_ascii_digit() && bytes[start + 2].is_ascii_digit(),
            b'2' => match bytes[start + 1] {
                b'0'..=b'4' => bytes[start + 2].is_ascii_digit(),
                b'5' => matches!(bytes[start + 2], b'0'..=b'5'),
                _ => false,
            },
            _ => false,
        },
        _ => false,
    }
}

/// The value of the `dec-octet` `bytes[start..end]`, which [`dec_octet`] accepts.
#[inline]
const fn octet_value(bytes: &[u8], start: usize, end: usize) -> u8 {
    let mut value: u8 = 0;
    let mut at = start;
    while at < end {
        value = value.wrapping_mul(10).wrapping_add(bytes[at].wrapping_sub(b'0'));
        at += 1;
    }
    value
}

/// The four octets of `bytes[start..end]` when it is an `IPv4address`: four `dec-octet`s joined by `.`.
#[inline]
pub(crate) const fn ipv4(bytes: &[u8], start: usize, end: usize) -> Option<[u8; 4]> {
    let mut octets = [0; 4];
    let mut count = 0;
    let mut first = start;
    let mut at = start;
    while at <= end {
        if at == end || bytes[at] == b'.' {
            if count == 4 || !dec_octet(bytes, first, at) {
                return None;
            }
            octets[count] = octet_value(bytes, first, at);
            count += 1;
            first = at + 1;
        }
        at += 1;
    }
    if count == 4 { Some(octets) } else { None }
}

/// The value of each hex digit, and [`NOT_HEX`] for every other byte, so one lookup both tests and reads a digit.
const HEX_VALUE: [u8; 256] = {
    let mut table = [NOT_HEX; 256];
    let mut byte: u8 = 0;
    loop {
        table[byte as usize] = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            b'A'..=b'F' => byte - b'A' + 10,
            _ => NOT_HEX,
        };
        if byte == u8::MAX {
            break table;
        }
        byte += 1;
    }
};

/// The entry of [`HEX_VALUE`] for a byte that is no hex digit.
const NOT_HEX: u8 = 0xFF;

/// The eight 16-bit pieces of `bytes[start..end]` when it is an `IPv6address`.
///
/// The nine alternatives of RFC 3986 section 3.2.2 come down to this: `h16 = 1*4HEXDIG` pieces joined by `:`, at most
/// one `::` that stands for one or more zero pieces, an `IPv4address` only as the last two pieces, and eight pieces in
/// all without `::` or at most seven with it.
#[inline]
pub(crate) const fn ipv6(bytes: &[u8], start: usize, end: usize) -> Option<[u16; 8]> {
    let mut head = [0u16; 8];
    let mut tail = [0u16; 8];
    let mut head_count = 0;
    let mut tail_count = 0;
    let mut compressed = false;
    let mut at = start;
    if end - start >= 2 && bytes[start] == b':' && bytes[start + 1] == b':' {
        compressed = true;
        at += 2;
        if at == end {
            return Some(head);
        }
    } else if end > start && bytes[start] == b':' {
        return None;
    }
    loop {
        if head_count + tail_count >= 8 {
            return None;
        }
        let first = at;
        let mut value = 0u16;
        while at < end && at - first < 4 && HEX_VALUE[bytes[at] as usize] != NOT_HEX {
            value = (value << 4) | HEX_VALUE[bytes[at] as usize] as u16;
            at += 1;
        }
        if at < end && (bytes[at] == b'.' || HEX_VALUE[bytes[at] as usize] != NOT_HEX) {
            if bytes[at] == b'.'
                && head_count + tail_count <= 6
                && let Some(octets) = ipv4(bytes, first, end)
            {
                let high = ((octets[0] as u16) << 8) | octets[1] as u16;
                let low = ((octets[2] as u16) << 8) | octets[3] as u16;
                if compressed {
                    tail[tail_count] = high;
                    tail[tail_count + 1] = low;
                    tail_count += 2;
                } else {
                    head[head_count] = high;
                    head[head_count + 1] = low;
                    head_count += 2;
                }
                break;
            }
            return None;
        }
        if at == first {
            return None;
        }
        if compressed {
            tail[tail_count] = value;
            tail_count += 1;
        } else {
            head[head_count] = value;
            head_count += 1;
        }
        if at == end {
            break;
        }
        if bytes[at] != b':' {
            return None;
        }
        at += 1;
        if at < end && bytes[at] == b':' {
            if compressed {
                return None;
            }
            compressed = true;
            at += 1;
            if at == end {
                break;
            }
        } else if at == end {
            return None;
        }
    }
    let count = head_count + tail_count;
    if (compressed && count > 7) || (!compressed && count != 8) {
        return None;
    }
    let mut index = 0;
    while index < tail_count {
        head[8 - tail_count + index] = tail[index];
        index += 1;
    }
    Some(head)
}

/// Whether `bytes[start..end]` is an `IPvFuture`: `"v" 1*HEXDIG "." 1*( unreserved / sub-delims / ":" )`, with `v` in
/// either case.
#[inline]
pub(crate) const fn ipv_future(bytes: &[u8], start: usize, end: usize) -> bool {
    if end <= start || !matches!(bytes[start], b'v' | b'V') {
        return false;
    }
    let mut at = start + 1;
    while at < end && is(bytes[at], HEX) {
        at += 1;
    }
    if at == start + 1 || at == end || bytes[at] != b'.' {
        return false;
    }
    at += 1;
    if at == end {
        return false;
    }
    while at < end {
        if !is(bytes[at], USER_INFO) {
            return false;
        }
        at += 1;
    }
    true
}

#[cfg(test)]
mod tests;
