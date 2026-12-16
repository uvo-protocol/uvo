//! Canonical binary encoding for UVO — deterministic CBOR (RFC 8949 §4.2.1).
//!
//! The codec is **strict on both ends**: it only ever *writes* the one
//! canonical form, and it *refuses to read* anything that is not already in
//! that exact form. This is not cosmetic. A signature is made over bytes; if
//! two encoders can produce two byte strings for the same value, that is a
//! signature-malleability bug (RFC 8949 §10). UVO therefore adopts the core
//! deterministic encoding requirements and **rejects**:
//!
//! * non-shortest integer / length headers,
//! * indefinite-length items,
//! * map keys that are not in ascending order, or that repeat,
//! * a bignum (tag 2) used for a value that fits in a plain unsigned integer,
//! * bignums with a leading zero byte,
//! * floats, tags other than tag 2, and any byte after the top-level value.
//!
//! A value that round-trips through [`from_canonical`] and [`to_canonical`]
//! yields the identical bytes — that identity is the property test that makes
//! the byte-for-byte agreement between independent implementations checkable.

use core::fmt::Write as _;
use uvo_types::{Hash32, Quantity, UvoError};

/// Largest byte string or text string this decoder will accept (DoS guard).
pub const MAX_BYTES: u64 = 1 << 20;
/// Largest array or map this decoder will accept.
pub const MAX_ITEMS: u64 = 1 << 16;

/// Anything that can be written in canonical CBOR.
pub trait Encode {
    /// Write `self` into `encoder`.
    fn encode(&self, encoder: &mut Encoder);
}

/// Anything that can be read from canonical CBOR.
pub trait Decode: Sized {
    /// Parse one value from `decoder`.
    fn decode(decoder: &mut Decoder<'_>) -> Result<Self, UvoError>;
}

/// Serialise a value to its canonical bytes.
pub fn to_canonical<T: Encode + ?Sized>(value: &T) -> Vec<u8> {
    let mut encoder = Encoder::new();
    value.encode(&mut encoder);
    encoder.into_bytes()
}

/// Parse a value from canonical bytes, refusing trailing input.
pub fn from_canonical<T: Decode>(bytes: &[u8]) -> Result<T, UvoError> {
    let mut decoder = Decoder::new(bytes);
    let value = T::decode(&mut decoder)?;
    decoder.finish()?;
    Ok(value)
}

/// A canonical CBOR writer. There is exactly one byte string per value.
#[derive(Debug, Default)]
pub struct Encoder {
    buffer: Vec<u8>,
}

impl Encoder {
    /// An empty encoder.
    pub fn new() -> Self {
        Encoder { buffer: Vec::new() }
    }

    /// Consume the encoder and return the bytes written so far.
    pub fn into_bytes(self) -> Vec<u8> {
        self.buffer
    }

    fn write_head(&mut self, major: u8, value: u64) {
        let major_bits = major << 5;
        if value < 24 {
            self.buffer.push(major_bits | value as u8);
        } else if value <= u8::MAX as u64 {
            self.buffer.push(major_bits | 24);
            self.buffer.push(value as u8);
        } else if value <= u16::MAX as u64 {
            self.buffer.push(major_bits | 25);
            self.buffer.extend_from_slice(&(value as u16).to_be_bytes());
        } else if value <= u32::MAX as u64 {
            self.buffer.push(major_bits | 26);
            self.buffer.extend_from_slice(&(value as u32).to_be_bytes());
        } else {
            self.buffer.push(major_bits | 27);
            self.buffer.extend_from_slice(&value.to_be_bytes());
        }
    }

    /// Write an unsigned integer (or a tag-2 bignum when it exceeds `u64`).
    pub fn uint(&mut self, value: u64) {
        self.write_head(0, value);
    }

    /// Write an exact 128-bit quantity in canonical form.
    pub fn u128(&mut self, value: u128) {
        if value <= u64::MAX as u128 {
            self.uint(value as u64);
        } else {
            self.write_head(6, 2);
            let bytes = value.to_be_bytes();
            let first = bytes.iter().position(|byte| *byte != 0).unwrap_or(16);
            self.bytes(&bytes[first..]);
        }
    }

    /// Write a definite-length byte string.
    pub fn bytes(&mut self, value: &[u8]) {
        self.write_head(2, value.len() as u64);
        self.buffer.extend_from_slice(value);
    }

    /// Write a definite-length UTF-8 text string.
    pub fn text(&mut self, value: &str) {
        self.write_head(3, value.len() as u64);
        self.buffer.extend_from_slice(value.as_bytes());
    }

    /// Begin an array of exactly `len` items.
    pub fn array(&mut self, len: u64) {
        self.write_head(4, len);
    }

    /// Begin a map of exactly `len` pairs. Keys must be written in ascending
    /// order by the caller.
    pub fn map(&mut self, len: u64) {
        self.write_head(5, len);
    }

    /// Write a boolean.
    pub fn bool(&mut self, value: bool) {
        self.buffer.push(0xf4 | u8::from(value));
    }

    /// Write null.
    pub fn null(&mut self) {
        self.buffer.push(0xf6);
    }
}

/// A strict canonical CBOR reader.
#[derive(Debug)]
pub struct Decoder<'a> {
    input: &'a [u8],
    pos: usize,
}

impl<'a> Decoder<'a> {
    /// Wrap a byte slice.
    pub fn new(input: &'a [u8]) -> Self {
        Decoder { input, pos: 0 }
    }

    /// Offset of the next unread byte.
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Borrow a consumed byte range of the input (for canonical key checks).
    pub fn raw_slice(&self, start: usize, end: usize) -> &'a [u8] {
        self.input.get(start..end).unwrap_or(&[])
    }

    /// True when every byte has been consumed.
    pub fn is_empty(&self) -> bool {
        self.pos >= self.input.len()
    }

    /// Refuse trailing input.
    pub fn finish(&self) -> Result<(), UvoError> {
        if self.pos == self.input.len() {
            Ok(())
        } else {
            Err(UvoError::NonCanonical(
                "trailing bytes after the top-level value",
            ))
        }
    }

    fn read_byte(&mut self) -> Result<u8, UvoError> {
        let byte = *self
            .input
            .get(self.pos)
            .ok_or(UvoError::Malformed("unexpected end of input"))?;
        self.pos += 1;
        Ok(byte)
    }

    fn read_n(&mut self, n: usize) -> Result<&'a [u8], UvoError> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or(UvoError::Malformed("length overflow"))?;
        let slice = self
            .input
            .get(self.pos..end)
            .ok_or(UvoError::Malformed("unexpected end of input"))?;
        self.pos = end;
        Ok(slice)
    }

    /// Read an initial byte and its argument, enforcing shortest form.
    fn read_head(&mut self) -> Result<(u8, u64), UvoError> {
        let initial = self.read_byte()?;
        let major = initial >> 5;
        let additional = initial & 0x1f;
        let value = match additional {
            0..=23 => additional as u64,
            24 => {
                let v = self.read_byte()? as u64;
                if v < 24 {
                    return Err(UvoError::NonCanonical("non-shortest integer encoding"));
                }
                v
            }
            25 => {
                let v = u16::from_be_bytes(self.read_n(2)?.try_into().expect("2 bytes")) as u64;
                if v <= u8::MAX as u64 {
                    return Err(UvoError::NonCanonical("non-shortest integer encoding"));
                }
                v
            }
            26 => {
                let v = u32::from_be_bytes(self.read_n(4)?.try_into().expect("4 bytes")) as u64;
                if v <= u16::MAX as u64 {
                    return Err(UvoError::NonCanonical("non-shortest integer encoding"));
                }
                v
            }
            27 => {
                let v = u64::from_be_bytes(self.read_n(8)?.try_into().expect("8 bytes"));
                if v <= u32::MAX as u64 {
                    return Err(UvoError::NonCanonical("non-shortest integer encoding"));
                }
                v
            }
            28..=30 => return Err(UvoError::Malformed("reserved additional information")),
            _ => return Err(UvoError::NonCanonical("indefinite-length item")),
        };
        Ok((major, value))
    }

    /// Read an unsigned integer.
    pub fn uint(&mut self) -> Result<u64, UvoError> {
        let (major, value) = self.read_head()?;
        if major != 0 {
            return Err(UvoError::Malformed("expected an unsigned integer"));
        }
        Ok(value)
    }

    /// Read an exact 128-bit quantity (plain integer or tag-2 bignum).
    pub fn u128(&mut self) -> Result<u128, UvoError> {
        let start = self.pos;
        let peek = *self
            .input
            .get(start)
            .ok_or(UvoError::Malformed("unexpected end of input"))?;
        if peek >> 5 == 6 {
            let (major, tag) = self.read_head()?;
            debug_assert_eq!(major, 6);
            if tag != 2 {
                return Err(UvoError::Malformed(
                    "only tag 2 (positive bignum) is allowed",
                ));
            }
            let bytes = self.bytes()?;
            if bytes.is_empty() {
                return Err(UvoError::NonCanonical(
                    "zero bignum must be a plain integer",
                ));
            }
            if bytes[0] == 0 {
                return Err(UvoError::NonCanonical("bignum with a leading zero byte"));
            }
            if bytes.len() > 16 {
                return Err(UvoError::Malformed("quantity exceeds 128 bits"));
            }
            let mut buf = [0u8; 16];
            buf[16 - bytes.len()..].copy_from_slice(bytes);
            let value = u128::from_be_bytes(buf);
            if value <= u64::MAX as u128 {
                return Err(UvoError::NonCanonical(
                    "bignum used for a value that fits in u64",
                ));
            }
            Ok(value)
        } else {
            Ok(self.uint()? as u128)
        }
    }

    /// Read a definite-length byte string.
    pub fn bytes(&mut self) -> Result<&'a [u8], UvoError> {
        let (major, len) = self.read_head()?;
        if major != 2 {
            return Err(UvoError::Malformed("expected a byte string"));
        }
        if len > MAX_BYTES {
            return Err(UvoError::Malformed("byte string exceeds the size limit"));
        }
        self.read_n(len as usize)
    }

    /// Read a definite-length UTF-8 text string.
    pub fn text(&mut self) -> Result<&'a str, UvoError> {
        let (major, len) = self.read_head()?;
        if major != 3 {
            return Err(UvoError::Malformed("expected a text string"));
        }
        if len > MAX_BYTES {
            return Err(UvoError::Malformed("text string exceeds the size limit"));
        }
        let slice = self.read_n(len as usize)?;
        core::str::from_utf8(slice).map_err(|_| UvoError::Malformed("text is not valid UTF-8"))
    }

    /// Read an array header and return its item count.
    pub fn array(&mut self) -> Result<u64, UvoError> {
        let (major, len) = self.read_head()?;
        if major != 4 {
            return Err(UvoError::Malformed("expected an array"));
        }
        if len > MAX_ITEMS {
            return Err(UvoError::Malformed("array exceeds the item limit"));
        }
        Ok(len)
    }

    /// Read a map header and return its pair count.
    pub fn map(&mut self) -> Result<u64, UvoError> {
        let (major, len) = self.read_head()?;
        if major != 5 {
            return Err(UvoError::Malformed("expected a map"));
        }
        if len > MAX_ITEMS {
            return Err(UvoError::Malformed("map exceeds the pair limit"));
        }
        Ok(len)
    }

    /// Read a boolean.
    pub fn bool(&mut self) -> Result<bool, UvoError> {
        match self.read_byte()? {
            0xf4 => Ok(false),
            0xf5 => Ok(true),
            _ => Err(UvoError::Malformed("expected a boolean")),
        }
    }

    /// Read null.
    pub fn null(&mut self) -> Result<(), UvoError> {
        if self.read_byte()? == 0xf6 {
            Ok(())
        } else {
            Err(UvoError::Malformed("expected null"))
        }
    }

    /// True when the next item is null.
    pub fn peek_null(&self) -> bool {
        self.input.get(self.pos) == Some(&0xf6)
    }
}

/// A canonical map that enforces ascending, unique integer keys.
///
/// Struct maps in UVO always use small integer keys, so "ascending numeric
/// order" and "ascending encoded-byte order" coincide — which is exactly the
/// RFC 8949 §4.2.1 requirement, checked in the cheapest possible way.
#[derive(Debug)]
pub struct MapReader {
    remaining: u64,
    last_key: Option<u64>,
}

impl MapReader {
    /// Begin reading a struct map whose declared length is `len`.
    pub fn begin(decoder: &mut Decoder<'_>, len: u64) -> Result<Self, UvoError> {
        // `len` was already read by `Decoder::map`.
        let _ = decoder;
        Ok(MapReader {
            remaining: len,
            last_key: None,
        })
    }

    /// Read the next key, enforcing strictly ascending order.
    pub fn key(&mut self, decoder: &mut Decoder<'_>) -> Result<Option<u64>, UvoError> {
        if self.remaining == 0 {
            return Ok(None);
        }
        let key = decoder.uint()?;
        if let Some(last) = self.last_key {
            if key <= last {
                return Err(UvoError::NonCanonical(
                    "map keys are not strictly ascending",
                ));
            }
        }
        self.last_key = Some(key);
        self.remaining -= 1;
        Ok(Some(key))
    }

    /// True when every declared pair has been read.
    pub fn done(&self) -> bool {
        self.remaining == 0
    }

    /// Refuse an early end.
    pub fn finish(&self) -> Result<(), UvoError> {
        if self.remaining == 0 {
            Ok(())
        } else {
            Err(UvoError::Malformed("map ended before its declared length"))
        }
    }
}

impl Encode for u64 {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.uint(*self);
    }
}

impl Decode for u64 {
    fn decode(decoder: &mut Decoder<'_>) -> Result<Self, UvoError> {
        decoder.uint()
    }
}

impl Encode for Quantity {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.u128(self.value());
    }
}

impl Decode for Quantity {
    fn decode(decoder: &mut Decoder<'_>) -> Result<Self, UvoError> {
        Ok(Quantity::new(decoder.u128()?))
    }
}

impl Encode for Hash32 {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.bytes(self.as_bytes());
    }
}

impl Decode for Hash32 {
    fn decode(decoder: &mut Decoder<'_>) -> Result<Self, UvoError> {
        let bytes = decoder.bytes()?;
        if bytes.len() != uvo_types::HASH_LEN {
            return Err(UvoError::InvalidLength {
                expected: uvo_types::HASH_LEN,
                actual: bytes.len(),
            });
        }
        let mut out = [0u8; uvo_types::HASH_LEN];
        out.copy_from_slice(bytes);
        Ok(Hash32(out))
    }
}

impl Encode for bool {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.bool(*self);
    }
}

impl Decode for bool {
    fn decode(decoder: &mut Decoder<'_>) -> Result<Self, UvoError> {
        decoder.bool()
    }
}

impl Encode for String {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.text(self);
    }
}

impl Decode for String {
    fn decode(decoder: &mut Decoder<'_>) -> Result<Self, UvoError> {
        Ok(decoder.text()?.to_owned())
    }
}

impl<T: Encode> Encode for Option<T> {
    fn encode(&self, encoder: &mut Encoder) {
        match self {
            Some(value) => value.encode(encoder),
            None => encoder.null(),
        }
    }
}

impl<T: Decode> Decode for Option<T> {
    fn decode(decoder: &mut Decoder<'_>) -> Result<Self, UvoError> {
        if decoder.peek_null() {
            decoder.null()?;
            Ok(None)
        } else {
            Ok(Some(T::decode(decoder)?))
        }
    }
}

impl<T: Encode> Encode for Vec<T> {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.array(self.len() as u64);
        for item in self {
            item.encode(encoder);
        }
    }
}

impl<T: Encode> Encode for [T] {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.array(self.len() as u64);
        for item in self {
            item.encode(encoder);
        }
    }
}

impl<T: Decode> Decode for Vec<T> {
    fn decode(decoder: &mut Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.array()?;
        let mut out = Vec::new();
        for _ in 0..len {
            out.push(T::decode(decoder)?);
        }
        Ok(out)
    }
}

use std::collections::{BTreeMap, BTreeSet};

// A set is an array of its members (a `BTreeSet` iterates in `Ord` order, which
// for the 32-byte id newtypes is also the encoded order).
impl<T: Encode> Encode for BTreeSet<T> {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.array(self.len() as u64);
        for item in self {
            item.encode(encoder);
        }
    }
}

impl<T: Decode + Ord> Decode for BTreeSet<T> {
    fn decode(decoder: &mut Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.array()?;
        let mut out = BTreeSet::new();
        for _ in 0..len {
            out.insert(T::decode(decoder)?);
        }
        Ok(out)
    }
}

// Maps in UVO are keyed only by fixed-length 32-byte ids, whose `Ord` order is
// the same as their encoded byte-string order, so `BTreeMap` iteration already
// satisfies the RFC 8949 §4.2.1 key-ordering requirement.
impl<K: Encode, V: Encode> Encode for BTreeMap<K, V> {
    fn encode(&self, encoder: &mut Encoder) {
        encoder.map(self.len() as u64);
        for (key, value) in self {
            key.encode(encoder);
            value.encode(encoder);
        }
    }
}

impl<K: Decode + Ord, V: Decode> Decode for BTreeMap<K, V> {
    fn decode(decoder: &mut Decoder<'_>) -> Result<Self, UvoError> {
        let len = decoder.map()?;
        let mut out = BTreeMap::new();
        let mut last: Option<Vec<u8>> = None;
        for _ in 0..len {
            let start = decoder.position();
            let key = K::decode(decoder)?;
            let encoded = decoder_input(decoder, start);
            if let Some(previous) = &last {
                if encoded <= previous.as_slice() {
                    return Err(UvoError::NonCanonical(
                        "map keys are not strictly ascending",
                    ));
                }
            }
            last = Some(encoded.to_vec());
            let value = V::decode(decoder)?;
            out.insert(key, value);
        }
        Ok(out)
    }
}

// A tiny accessor so the map decoder can compare raw key bytes without making
// `Decoder`'s input public.
fn decoder_input<'a>(decoder: &Decoder<'a>, start: usize) -> &'a [u8] {
    let end = decoder.position();
    decoder.raw_slice(start, end)
}

/// Implement `Encode`/`Decode` for a 32-byte id newtype as a byte string.
#[macro_export]
macro_rules! impl_id_codec {
    ($t:ty) => {
        impl $crate::Encode for $t {
            fn encode(&self, encoder: &mut $crate::Encoder) {
                encoder.bytes(self.as_bytes());
            }
        }
        impl $crate::Decode for $t {
            fn decode(decoder: &mut $crate::Decoder<'_>) -> Result<Self, ::uvo_types::UvoError> {
                let bytes = decoder.bytes()?;
                if bytes.len() != ::uvo_types::HASH_LEN {
                    return Err(::uvo_types::UvoError::InvalidLength {
                        expected: ::uvo_types::HASH_LEN,
                        actual: bytes.len(),
                    });
                }
                let mut out = [0u8; ::uvo_types::HASH_LEN];
                out.copy_from_slice(bytes);
                Ok(<$t>::from_bytes(out))
            }
        }
    };
}

// The id newtypes live in `uvo-types`, but `Encode`/`Decode` are local to this
// crate, so the orphan rule allows these impls here and nowhere else.
use uvo_types::{
    AssetClassId, ChainId, DeviceId, DomainId, EntityId, LockId, MandateId, ObjectId, TxId,
};
crate::impl_id_codec!(AssetClassId);
crate::impl_id_codec!(ChainId);
crate::impl_id_codec!(DeviceId);
crate::impl_id_codec!(DomainId);
crate::impl_id_codec!(EntityId);
crate::impl_id_codec!(LockId);
crate::impl_id_codec!(MandateId);
crate::impl_id_codec!(ObjectId);
crate::impl_id_codec!(TxId);

/// Hex helper used by tests and the CLI.
pub fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// A parsed canonical CBOR value, used by the conformance vectors and by any
/// code that must inspect an encoding without knowing its schema.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CborValue {
    /// An unsigned integer (or tag-2 bignum).
    Uint(u128),
    /// A byte string.
    Bytes(Vec<u8>),
    /// A text string.
    Text(String),
    /// A boolean.
    Bool(bool),
    /// Null.
    Null,
    /// An array.
    Array(Vec<CborValue>),
    /// A map, in canonical (ascending) key order.
    Map(Vec<(CborValue, CborValue)>),
}

impl Encode for CborValue {
    fn encode(&self, encoder: &mut Encoder) {
        match self {
            CborValue::Uint(value) => encoder.u128(*value),
            CborValue::Bytes(bytes) => encoder.bytes(bytes),
            CborValue::Text(text) => encoder.text(text),
            CborValue::Bool(value) => encoder.bool(*value),
            CborValue::Null => encoder.null(),
            CborValue::Array(items) => {
                encoder.array(items.len() as u64);
                for item in items {
                    item.encode(encoder);
                }
            }
            CborValue::Map(pairs) => {
                encoder.map(pairs.len() as u64);
                for (key, value) in pairs {
                    key.encode(encoder);
                    value.encode(encoder);
                }
            }
        }
    }
}

/// Parse a canonical CBOR value, enforcing every rule the encoder guarantees:
/// shortest forms, definite lengths, ascending unique map keys.
pub fn decode_value(bytes: &[u8]) -> Result<CborValue, UvoError> {
    let mut decoder = Decoder::new(bytes);
    let value = decode_value_inner(&mut decoder)?;
    decoder.finish()?;
    Ok(value)
}

impl Decode for CborValue {
    fn decode(decoder: &mut Decoder<'_>) -> Result<Self, UvoError> {
        decode_value_inner(decoder)
    }
}

fn decode_value_inner(decoder: &mut Decoder<'_>) -> Result<CborValue, UvoError> {
    let peek = *decoder
        .input
        .get(decoder.pos)
        .ok_or(UvoError::Malformed("unexpected end of input"))?;
    match peek >> 5 {
        0 => Ok(CborValue::Uint(decoder.uint()? as u128)),
        2 => Ok(CborValue::Bytes(decoder.bytes()?.to_vec())),
        3 => Ok(CborValue::Text(decoder.text()?.to_owned())),
        4 => {
            let len = decoder.array()?;
            let mut items = Vec::new();
            for _ in 0..len {
                items.push(decode_value_inner(decoder)?);
            }
            Ok(CborValue::Array(items))
        }
        5 => {
            let len = decoder.map()?;
            let mut pairs = Vec::new();
            let mut last: Option<Vec<u8>> = None;
            for _ in 0..len {
                let start = decoder.position();
                let key = decode_value_inner(decoder)?;
                let key_bytes = decoder.raw_slice(start, decoder.position());
                if let Some(previous) = &last {
                    if key_bytes <= previous.as_slice() {
                        return Err(UvoError::NonCanonical(
                            "map keys are not strictly ascending",
                        ));
                    }
                }
                last = Some(key_bytes.to_vec());
                let value = decode_value_inner(decoder)?;
                pairs.push((key, value));
            }
            Ok(CborValue::Map(pairs))
        }
        6 => Ok(CborValue::Uint(decoder.u128()?)),
        7 => match peek {
            0xf4 => {
                decoder.read_byte()?;
                Ok(CborValue::Bool(false))
            }
            0xf5 => {
                decoder.read_byte()?;
                Ok(CborValue::Bool(true))
            }
            0xf6 => {
                decoder.null()?;
                Ok(CborValue::Null)
            }
            _ => Err(UvoError::Malformed("unsupported simple value")),
        },
        _ => Err(UvoError::Malformed("unsupported major type")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_ints_use_shortest_headers() {
        let mut e = Encoder::new();
        e.uint(0);
        e.uint(23);
        e.uint(24);
        e.uint(255);
        e.uint(256);
        assert_eq!(
            e.into_bytes(),
            vec![0x00, 0x17, 0x18, 0x18, 0x18, 0xff, 0x19, 0x01, 0x00]
        );
    }

    #[test]
    fn uint_roundtrip_and_trailing_refused() {
        let bytes = to_canonical(&1234567u64);
        assert_eq!(from_canonical::<u64>(&bytes).unwrap(), 1234567);
        let mut with_trailer = bytes.clone();
        with_trailer.push(0x00);
        assert!(from_canonical::<u64>(&with_trailer).is_err());
    }

    #[test]
    fn non_shortest_integer_is_refused() {
        // 0x1800 is `24` written as a one-byte argument: non-canonical.
        assert!(from_canonical::<u64>(&[0x18, 0x00]).is_err());
    }

    #[test]
    fn indefinite_length_is_refused() {
        // 0x9f = array with break; must be refused.
        assert!(from_canonical::<Vec<u64>>(&[0x9f, 0xff]).is_err());
    }

    #[test]
    fn u128_roundtrip_plain_and_bignum() {
        let small = Quantity::new(42);
        assert_eq!(
            from_canonical::<Quantity>(&to_canonical(&small)).unwrap(),
            small
        );
        let big = Quantity::new(u128::MAX);
        let bytes = to_canonical(&big);
        assert_eq!(bytes[0] >> 5, 6, "big values use tag 2");
        assert_eq!(from_canonical::<Quantity>(&bytes).unwrap(), big);
    }

    #[test]
    fn bignum_for_small_value_is_refused() {
        // tag 2, byte string of length 1 with value 1 — must be a plain int.
        assert!(from_canonical::<Quantity>(&[0xc2, 0x41, 0x01]).is_err());
    }

    #[test]
    fn map_keys_must_be_ascending() {
        // map(2): key 2 -> 0, key 1 -> 0  (descending => refused)
        let bytes = [0xa2, 0x02, 0x00, 0x01, 0x00];
        let mut d = Decoder::new(&bytes);
        let len = d.map().unwrap();
        let mut m = MapReader::begin(&mut d, len).unwrap();
        assert_eq!(m.key(&mut d).unwrap(), Some(2));
        assert!(m.key(&mut d).is_err());
    }

    #[test]
    fn duplicate_map_key_is_refused() {
        let bytes = [0xa2, 0x01, 0x00, 0x01, 0x00];
        let mut d = Decoder::new(&bytes);
        let len = d.map().unwrap();
        let mut m = MapReader::begin(&mut d, len).unwrap();
        assert_eq!(m.key(&mut d).unwrap(), Some(1));
        assert!(m.key(&mut d).is_err());
    }

    #[test]
    fn leading_zero_bignum_is_refused() {
        // tag 2, byte string [0x00, 0xff...] -> leading zero
        let mut bytes = vec![0xc2, 0x49, 0x00];
        bytes.extend_from_slice(&[0xff; 8]);
        assert!(from_canonical::<Quantity>(&bytes).is_err());
    }
}

// Kani proof harnesses (see `kani_proofs.rs`). Compiled only under
// `cargo kani`; normal builds never see the module.
#[cfg(kani)]
mod kani_proofs;
