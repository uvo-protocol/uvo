//! Canonical framing (UVO-0008 NR-9..NR-12).
//!
//! A frame is exactly one canonical CBOR value (UVO-0002,
//! `uvo_format::to_canonical`); the bytes a peer verifies are the bytes it hashed
//! and signed (NR-9). This module defines:
//!
//! * [`encode`] — the one canonical encoding of a message, as a [`Frame`];
//! * [`decode`] — read a message back, refusing a frame that is not canonical,
//!   not codec-canonical, over a resource bound, or more than one top-level
//!   value;
//! * [`validate`] — the structural check alone, without decoding the message.
//!
//! ## Why a transport-level scan
//!
//! `uvo_format::from_canonical` is the authority on canonical form, but it
//! reports one undifferentiated error for "not canonical" and "malformed". The
//! specification needs three *distinct* refusals at the transport boundary —
//! R-4 (a frame that is not a canonical UVO frame), R-5 (a codec refusal, whose
//! listed reasons are enumerated in UVO-0008 §3), and R-6 (a resource bound) —
//! plus R-7 (more than one top-level value, which `from_canonical` calls
//! "trailing bytes"). [`validate`] therefore walks the frame with a bounded,
//! depth-limited scanner that classifies each defect, and [`decode`] then hands
//! the bytes to the real codec, which stays the authority on the decoded value.
//!
//! The scanner's mapping is honest about the one genuinely ambiguous boundary:
//! bytes that follow the first top-level value are R-7 only when they themselves
//! form a complete value, and R-5 ("trailing bytes") otherwise.

use uvo_format::{from_canonical, to_canonical, Decode, Encode};

use crate::refusal::{Bound, Refusal};

/// The largest declared byte- or text-string length a frame may carry: the
/// codec's own `MAX_BYTES` (UVO-0002 §8), reused so the transport and the codec
/// bound the same quantity.
pub const MAX_FRAME_BYTES: u64 = uvo_format::MAX_BYTES;

/// The largest declared array or map a frame may carry: the codec's own
/// `MAX_ITEMS` (UVO-0002 §8).
pub const MAX_FRAME_ITEMS: u64 = uvo_format::MAX_ITEMS;

/// The deepest nesting a frame may reach (NR-11). The codec has no depth bound
/// of its own, so the transport supplies one; it is far above any real UVO
/// message (a transaction nests a handful of levels).
pub const MAX_FRAME_DEPTH: usize = 64;

/// One framed message: the exact canonical bytes on the wire.
///
/// The bytes a peer hashes and signs are [`Frame::as_bytes`]; there is exactly
/// one `Frame` for a given message (NR-9).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Frame(Vec<u8>);

impl Frame {
    /// The frame's bytes — simultaneously the wire bytes and the hashed bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The frame's length in bytes.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// True when the frame is empty (it never is: a frame is one value).
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Consume the frame, returning its bytes.
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

/// Encode `message` to the one canonical frame that carries it.
///
/// This is `uvo_format::to_canonical`, so the frame's bytes equal the bytes of
/// the value and equal the bytes a signature would cover (NR-9).
pub fn encode<T: Encode + ?Sized>(message: &T) -> Frame {
    Frame(to_canonical(message))
}

/// Decode a message from a frame, refusing anything that is not one canonical
/// UVO frame.
///
/// A frame that passes [`validate`] but is not a valid encoding of `T` (the
/// canonical bytes of a different shape) is refused as
/// [`Refusal::R4NotCanonical`].
pub fn decode<T: Decode>(bytes: &[u8]) -> Result<T, Refusal> {
    validate(bytes)?;
    from_canonical(bytes).map_err(|_| Refusal::R4NotCanonical { offset: 0 })
}

/// Check that `bytes` are exactly one canonical UVO frame, without decoding a
/// message from it.
///
/// Refuses R-4 (not a canonical UVO frame), R-5 (a codec refusal from the
/// UVO-0008 §3 list), R-6 (a resource bound) and R-7 (more than one top-level
/// value).
pub fn validate(bytes: &[u8]) -> Result<(), Refusal> {
    scan_top(bytes).map(|_| ())
}

/// Scan the first top-level value and classify what follows it.
fn scan_top(bytes: &[u8]) -> Result<usize, Refusal> {
    let end = scan_item(bytes, 0, 0)?;
    if end == bytes.len() {
        return Ok(end);
    }
    // Bytes remain after the first top-level value. They are a second value
    // (R-7) when they themselves form a complete one, and trailing bytes (R-5)
    // when they do not.
    match scan_item(bytes, end, 0) {
        Ok(_) => Err(Refusal::R7MultiValueFrame {
            second_value_offset: end,
        }),
        Err(_) => Err(Refusal::R5CodecRefused {
            offset: end,
            reason: "trailing bytes after the top-level value",
        }),
    }
}

/// Read `n` big-endian bytes starting at `pos` (the argument of a CBOR head).
fn read_be(bytes: &[u8], pos: usize, n: usize) -> Result<u64, Refusal> {
    let end = pos
        .checked_add(n)
        .ok_or(Refusal::R4NotCanonical { offset: pos })?;
    let slice = bytes
        .get(pos..end)
        .ok_or(Refusal::R4NotCanonical { offset: bytes.len() })?;
    let mut value = 0u64;
    for byte in slice {
        value = (value << 8) | u64::from(*byte);
    }
    Ok(value)
}

/// Scan one item from `start`, returning the offset just past it.
///
/// `depth` is the nesting depth already entered; exceeding [`MAX_FRAME_DEPTH`]
/// is R-6.
fn scan_item(bytes: &[u8], start: usize, depth: usize) -> Result<usize, Refusal> {
    if depth > MAX_FRAME_DEPTH {
        return Err(Refusal::R6ResourceBound {
            bound: Bound::Depth,
            limit: MAX_FRAME_DEPTH as u64,
            found: depth as u64,
        });
    }
    let initial = *bytes
        .get(start)
        .ok_or(Refusal::R4NotCanonical { offset: start })?;
    let major = initial >> 5;
    let additional = initial & 0x1f;
    let mut pos = start + 1;
    let value = match additional {
        0..=23 => u64::from(additional),
        24 => {
            let byte = *bytes
                .get(pos)
                .ok_or(Refusal::R4NotCanonical { offset: pos })?;
            pos += 1;
            if byte < 24 {
                return Err(Refusal::R5CodecRefused {
                    offset: start,
                    reason: "non-shortest integer encoding",
                });
            }
            u64::from(byte)
        }
        25 => {
            let v = read_be(bytes, pos, 2)?;
            pos += 2;
            if v <= u64::from(u8::MAX) {
                return Err(Refusal::R5CodecRefused {
                    offset: start,
                    reason: "non-shortest integer encoding",
                });
            }
            v
        }
        26 => {
            let v = read_be(bytes, pos, 4)?;
            pos += 4;
            if v <= u64::from(u16::MAX) {
                return Err(Refusal::R5CodecRefused {
                    offset: start,
                    reason: "non-shortest integer encoding",
                });
            }
            v
        }
        27 => {
            let v = read_be(bytes, pos, 8)?;
            pos += 8;
            if v <= u64::from(u32::MAX) {
                return Err(Refusal::R5CodecRefused {
                    offset: start,
                    reason: "non-shortest integer encoding",
                });
            }
            v
        }
        28..=30 => {
            return Err(Refusal::R5CodecRefused {
                offset: start,
                reason: "reserved additional information",
            })
        }
        _ => {
            return Err(Refusal::R5CodecRefused {
                offset: start,
                reason: "indefinite-length item",
            })
        }
    };
    match major {
        // Unsigned integer: a leaf.
        0 => Ok(pos),
        // Negative integer: canonical CBOR, but outside the UVO profile (there
        // are no negative quantities on the wire).
        1 => Err(Refusal::R4NotCanonical { offset: start }),
        // Byte or text string: bounded by MAX_BYTES.
        2 | 3 => {
            if value > MAX_FRAME_BYTES {
                return Err(Refusal::R6ResourceBound {
                    bound: Bound::Bytes,
                    limit: MAX_FRAME_BYTES,
                    found: value,
                });
            }
            let end = pos
                .checked_add(value as usize)
                .ok_or(Refusal::R4NotCanonical { offset: pos })?;
            if end > bytes.len() {
                return Err(Refusal::R4NotCanonical {
                    offset: bytes.len(),
                });
            }
            Ok(end)
        }
        // Array: bounded by MAX_ITEMS, then recurse.
        4 => {
            if value > MAX_FRAME_ITEMS {
                return Err(Refusal::R6ResourceBound {
                    bound: Bound::Items,
                    limit: MAX_FRAME_ITEMS,
                    found: value,
                });
            }
            let mut cursor = pos;
            for _ in 0..value {
                cursor = scan_item(bytes, cursor, depth + 1)?;
            }
            Ok(cursor)
        }
        // Map: bounded by MAX_ITEMS; keys must be strictly ascending.
        5 => {
            if value > MAX_FRAME_ITEMS {
                return Err(Refusal::R6ResourceBound {
                    bound: Bound::Items,
                    limit: MAX_FRAME_ITEMS,
                    found: value,
                });
            }
            scan_map(bytes, pos, value, depth)
        }
        // Tag: only tag 2 (a positive bignum) is allowed.
        6 => scan_tag(bytes, pos, value),
        // Boolean and null are the only simple values; floats are forbidden.
        7 => match initial {
            0xf4..=0xf6 => Ok(pos),
            _ => Err(Refusal::R5CodecRefused {
                offset: start,
                reason: "floats and unsupported simple values are forbidden",
            }),
        },
        _ => Err(Refusal::R4NotCanonical { offset: start }),
    }
}

/// Scan a map body, enforcing strictly ascending keys (NR-10).
fn scan_map(bytes: &[u8], pos: usize, pairs: u64, depth: usize) -> Result<usize, Refusal> {
    let mut cursor = pos;
    let mut previous: Option<(usize, usize)> = None;
    for _ in 0..pairs {
        let key_start = cursor;
        let key_end = scan_item(bytes, cursor, depth + 1)?;
        if let Some((previous_start, previous_end)) = previous {
            let key = &bytes[key_start..key_end];
            let prior = &bytes[previous_start..previous_end];
            if key <= prior {
                return Err(Refusal::R5CodecRefused {
                    offset: key_start,
                    reason: "map keys are not strictly ascending",
                });
            }
        }
        previous = Some((key_start, key_end));
        cursor = scan_item(bytes, key_end, depth + 1)?;
    }
    Ok(cursor)
}

/// Scan a tag head; only tag 2 (a positive bignum) is allowed. `bs_head` is the
/// offset of the byte-string head that follows the tag.
fn scan_tag(bytes: &[u8], bs_head: usize, tag: u64) -> Result<usize, Refusal> {
    if tag != 2 {
        return Err(Refusal::R5CodecRefused {
            offset: bs_head,
            reason: "a forbidden tag (only tag 2, a positive bignum, is allowed)",
        });
    }
    let (len, payload) = bignum_head(bytes, bs_head)?;
    let end = payload
        .checked_add(len as usize)
        .ok_or(Refusal::R4NotCanonical { offset: payload })?;
    if end > bytes.len() {
        return Err(Refusal::R4NotCanonical {
            offset: bytes.len(),
        });
    }
    // The minimal-form rules the codec pins (UVO-0002 §4).
    if len == 0 {
        return Err(Refusal::R5CodecRefused {
            offset: payload,
            reason: "zero bignum must be a plain integer",
        });
    }
    if bytes[payload] == 0 {
        return Err(Refusal::R5CodecRefused {
            offset: payload,
            reason: "bignum with a leading zero byte",
        });
    }
    if len <= 8 {
        return Err(Refusal::R5CodecRefused {
            offset: payload,
            reason: "bignum used for a value that fits in u64",
        });
    }
    if len > 16 {
        return Err(Refusal::R4NotCanonical { offset: payload });
    }
    Ok(end)
}

/// Parse the byte-string head at `head` that follows tag 2, returning its
/// declared length and the offset of its payload. Enforces shortest form and is
/// bounded by `MAX_FRAME_BYTES`.
fn bignum_head(bytes: &[u8], head: usize) -> Result<(u64, usize), Refusal> {
    let initial = *bytes
        .get(head)
        .ok_or(Refusal::R4NotCanonical { offset: head })?;
    if initial >> 5 != 2 {
        return Err(Refusal::R5CodecRefused {
            offset: head,
            reason: "tag 2 must be followed by a byte string",
        });
    }
    let additional = initial & 0x1f;
    let (len, payload) = match additional {
        0..=23 => (u64::from(additional), head + 1),
        24 => {
            let byte = *bytes
                .get(head + 1)
                .ok_or(Refusal::R4NotCanonical { offset: head + 1 })?;
            if byte < 24 {
                return Err(Refusal::R5CodecRefused {
                    offset: head,
                    reason: "non-shortest integer encoding",
                });
            }
            (u64::from(byte), head + 2)
        }
        25 => {
            let v = read_be(bytes, head + 1, 2)?;
            if v <= u64::from(u8::MAX) {
                return Err(Refusal::R5CodecRefused {
                    offset: head,
                    reason: "non-shortest integer encoding",
                });
            }
            (v, head + 3)
        }
        26 => {
            let v = read_be(bytes, head + 1, 4)?;
            if v <= u64::from(u16::MAX) {
                return Err(Refusal::R5CodecRefused {
                    offset: head,
                    reason: "non-shortest integer encoding",
                });
            }
            (v, head + 5)
        }
        27 => {
            let v = read_be(bytes, head + 1, 8)?;
            if v <= u64::from(u32::MAX) {
                return Err(Refusal::R5CodecRefused {
                    offset: head,
                    reason: "non-shortest integer encoding",
                });
            }
            (v, head + 9)
        }
        28..=30 => {
            return Err(Refusal::R5CodecRefused {
                offset: head,
                reason: "reserved additional information",
            })
        }
        _ => {
            return Err(Refusal::R5CodecRefused {
                offset: head,
                reason: "indefinite-length item",
            })
        }
    };
    if len > MAX_FRAME_BYTES {
        return Err(Refusal::R6ResourceBound {
            bound: Bound::Bytes,
            limit: MAX_FRAME_BYTES,
            found: len,
        });
    }
    Ok((len, payload))
}
