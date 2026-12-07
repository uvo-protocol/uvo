// Package uvo implements the deterministic core of the UVO protocol: the
// canonical CBOR codec (RFC 8949 §4.2.1), a strict decoder that refuses every
// non-canonical encoding, and the identifier derivations the specification
// fixes.
//
// It is a client binding: it encodes, decodes and hashes values and holds no
// state of its own. It depends only on the Go standard library.
package uvo

import (
	"bytes"
	"encoding/binary"
	"errors"
	"math/big"
)

// ValueType enumerates the CBOR value kinds UVO permits in an economic payload.
type ValueType int

const (
	// TypeUint is an unsigned integer or a tag-2 bignum (a quantity).
	TypeUint ValueType = iota
	// TypeBytes is a byte string.
	TypeBytes
	// TypeText is a UTF-8 text string.
	TypeText
	// TypeBool is false or true.
	TypeBool
	// TypeNull is null.
	TypeNull
	// TypeArray is a definite-length array.
	TypeArray
	// TypeMap is a definite-length map with strictly ascending keys.
	TypeMap
)

// String returns a stable name for the value type.
func (t ValueType) String() string {
	switch t {
	case TypeUint:
		return "uint"
	case TypeBytes:
		return "bytes"
	case TypeText:
		return "text"
	case TypeBool:
		return "bool"
	case TypeNull:
		return "null"
	case TypeArray:
		return "array"
	case TypeMap:
		return "map"
	default:
		return "unknown"
	}
}

// Value is a decoded canonical-CBOR value. Only the field matching Type is
// meaningful: Uint for TypeUint (never nil), Bytes for TypeBytes, Text for
// TypeText, Bool for TypeBool, Array for TypeArray and Map for TypeMap.
type Value struct {
	Type  ValueType
	Uint  *big.Int
	Bytes []byte
	Text  string
	Bool  bool
	Array []Value
	Map   []MapEntry
}

// MapEntry is one ordered key/value pair of a Value of type TypeMap.
type MapEntry struct {
	Key   Value
	Value Value
}

// Encoder writes canonical CBOR. Methods append to an internal buffer; Out
// returns the completed byte string. A quantity is written as a plain unsigned
// integer when it fits in 64 bits and as a minimal tag-2 bignum above that, as
// the specification requires.
type Encoder struct {
	buf []byte
}

// NewEncoder returns an empty Encoder.
func NewEncoder() *Encoder { return &Encoder{} }

// head writes the initial byte of a data item: the major type and, in the
// smallest form that holds it, the argument.
func (e *Encoder) head(major uint64, v uint64) {
	m := major << 5
	switch {
	case v < 24:
		e.buf = append(e.buf, byte(m|v))
	case v <= 0xff:
		e.buf = append(e.buf, byte(m|24), byte(v))
	case v <= 0xffff:
		e.buf = append(e.buf, byte(m|25), byte(v>>8), byte(v))
	case v <= 0xffffffff:
		e.buf = append(e.buf, byte(m|26), byte(v>>24), byte(v>>16), byte(v>>8), byte(v))
	default:
		e.buf = append(e.buf, byte(m|27))
		var b [8]byte
		binary.BigEndian.PutUint64(b[:], v)
		e.buf = append(e.buf, b[:]...)
	}
}

// Uint writes an unsigned integer (major type 0).
func (e *Encoder) Uint(v uint64) { e.head(0, v) }

// Quantity writes an amount: a plain unsigned integer when it fits in 64 bits,
// otherwise a minimal tag-2 bignum. A nil or negative quantity is an error.
func (e *Encoder) Quantity(v *big.Int) error {
	if v == nil {
		return errors.New("cbor: nil quantity")
	}
	if v.Sign() < 0 {
		return errors.New("cbor: quantity must not be negative")
	}
	if v.IsUint64() {
		e.head(0, v.Uint64())
		return nil
	}
	bs := v.Bytes()
	e.head(6, 2)
	e.head(2, uint64(len(bs)))
	e.buf = append(e.buf, bs...)
	return nil
}

// Bytes writes a byte string (major type 2).
func (e *Encoder) Bytes(b []byte) {
	e.head(2, uint64(len(b)))
	e.buf = append(e.buf, b...)
}

// Text writes a UTF-8 text string (major type 3).
func (e *Encoder) Text(s string) {
	b := []byte(s)
	e.head(3, uint64(len(b)))
	e.buf = append(e.buf, b...)
}

// Array writes the header of a definite-length array (major type 4).
func (e *Encoder) Array(n int) { e.head(4, uint64(n)) }

// Map writes the header of a definite-length map (major type 5).
func (e *Encoder) Map(n int) { e.head(5, uint64(n)) }

// Bool writes false (0xf4) or true (0xf5).
func (e *Encoder) Bool(v bool) {
	if v {
		e.buf = append(e.buf, 0xf5)
		return
	}
	e.buf = append(e.buf, 0xf4)
}

// Null writes the null value (0xf6).
func (e *Encoder) Null() { e.buf = append(e.buf, 0xf6) }

// Out returns the encoded bytes.
func (e *Encoder) Out() []byte { return e.buf }

// EncodeValue encodes a Value as canonical CBOR. It returns an error for a
// value whose kind UVO does not permit (for example a negative quantity).
func EncodeValue(v Value) ([]byte, error) {
	e := NewEncoder()
	if err := encodeValue(e, v); err != nil {
		return nil, err
	}
	return e.Out(), nil
}

func encodeValue(e *Encoder, v Value) error {
	switch v.Type {
	case TypeUint:
		return e.Quantity(v.Uint)
	case TypeBytes:
		e.Bytes(v.Bytes)
	case TypeText:
		e.Text(v.Text)
	case TypeBool:
		e.Bool(v.Bool)
	case TypeNull:
		e.Null()
	case TypeArray:
		e.Array(len(v.Array))
		for _, it := range v.Array {
			if err := encodeValue(e, it); err != nil {
				return err
			}
		}
	case TypeMap:
		e.Map(len(v.Map))
		for _, kv := range v.Map {
			if err := encodeValue(e, kv.Key); err != nil {
				return err
			}
			if err := encodeValue(e, kv.Value); err != nil {
				return err
			}
		}
	default:
		return errors.New("cbor: unknown value type")
	}
	return nil
}

// maxInt is the largest int value on this platform.
const maxInt = int(^uint(0) >> 1)

// Decoder reads a byte string strictly, refusing every non-canonical encoding:
// non-shortest integers, indefinite lengths, reserved additional information,
// floats and undefined simple values, non-ascending or duplicate map keys, a
// non-minimal bignum, and trailing bytes.
type Decoder struct {
	b   []byte
	pos int
}

// NewDecoder returns a Decoder over b.
func NewDecoder(b []byte) *Decoder { return &Decoder{b: b} }

func (d *Decoder) readByte() (byte, error) {
	if d.pos >= len(d.b) {
		return 0, errors.New("unexpected end of input")
	}
	c := d.b[d.pos]
	d.pos++
	return c, nil
}

// take returns the next n bytes without copying.
func (d *Decoder) take(n int) ([]byte, error) {
	if n < 0 || n > len(d.b)-d.pos {
		return nil, errors.New("unexpected end of input")
	}
	out := d.b[d.pos : d.pos+n]
	d.pos += n
	return out, nil
}

// head reads one data-item header and returns its major type and argument.
func (d *Decoder) head() (major uint64, value uint64, err error) {
	initial, err := d.readByte()
	if err != nil {
		return 0, 0, err
	}
	major = uint64(initial >> 5)
	ai := initial & 0x1f
	switch {
	case ai <= 23:
		return major, uint64(ai), nil
	case ai == 24:
		b, err := d.readByte()
		if err != nil {
			return 0, 0, err
		}
		if b < 24 {
			return 0, 0, errors.New("non-shortest integer encoding")
		}
		return major, uint64(b), nil
	case ai == 25:
		bs, err := d.take(2)
		if err != nil {
			return 0, 0, err
		}
		v := uint64(binary.BigEndian.Uint16(bs))
		if v <= 0xff {
			return 0, 0, errors.New("non-shortest integer encoding")
		}
		return major, v, nil
	case ai == 26:
		bs, err := d.take(4)
		if err != nil {
			return 0, 0, err
		}
		v := uint64(binary.BigEndian.Uint32(bs))
		if v <= 0xffff {
			return 0, 0, errors.New("non-shortest integer encoding")
		}
		return major, v, nil
	case ai == 27:
		bs, err := d.take(8)
		if err != nil {
			return 0, 0, err
		}
		v := binary.BigEndian.Uint64(bs)
		if v <= 0xffffffff {
			return 0, 0, errors.New("non-shortest integer encoding")
		}
		return major, v, nil
	case ai >= 28 && ai <= 30:
		return 0, 0, errors.New("reserved additional information")
	default:
		return 0, 0, errors.New("indefinite-length item")
	}
}

func (d *Decoder) uintValue() (uint64, error) {
	major, v, err := d.head()
	if err != nil {
		return 0, err
	}
	if major != 0 {
		return 0, errors.New("expected an unsigned integer")
	}
	return v, nil
}

func (d *Decoder) bytesValue() ([]byte, error) {
	major, v, err := d.head()
	if err != nil {
		return nil, err
	}
	if major != 2 {
		return nil, errors.New("expected a byte string")
	}
	return d.take(int(v))
}

func (d *Decoder) textValue() (string, error) {
	major, v, err := d.head()
	if err != nil {
		return "", err
	}
	if major != 3 {
		return "", errors.New("expected a text string")
	}
	b, err := d.take(int(v))
	if err != nil {
		return "", err
	}
	return string(b), nil
}

func (d *Decoder) arrayLen() (int, error) {
	major, v, err := d.head()
	if err != nil {
		return 0, err
	}
	if major != 4 {
		return 0, errors.New("expected an array")
	}
	if v > uint64(maxInt) {
		return 0, errors.New("array length out of range")
	}
	return int(v), nil
}

func (d *Decoder) mapLen() (int, error) {
	major, v, err := d.head()
	if err != nil {
		return 0, err
	}
	if major != 5 {
		return 0, errors.New("expected a map")
	}
	if v > uint64(maxInt) {
		return 0, errors.New("map length out of range")
	}
	return int(v), nil
}

// Quantity reads a quantity: either a plain unsigned integer or a minimal
// tag-2 bignum strictly above the 64-bit range.
func (d *Decoder) Quantity() (*big.Int, error) {
	if d.pos < len(d.b) && d.b[d.pos]>>5 == 6 {
		major, tag, err := d.head()
		if err != nil {
			return nil, err
		}
		if major != 6 || tag != 2 {
			return nil, errors.New("only tag 2 is allowed")
		}
		bs, err := d.bytesValue()
		if err != nil {
			return nil, err
		}
		if len(bs) == 0 {
			return nil, errors.New("zero bignum must be a plain integer")
		}
		if bs[0] == 0 {
			return nil, errors.New("bignum with a leading zero byte")
		}
		if len(bs) > 16 {
			return nil, errors.New("quantity exceeds 128 bits")
		}
		out := new(big.Int).SetBytes(bs)
		if out.IsUint64() {
			return nil, errors.New("bignum used for a u64 value")
		}
		return out, nil
	}
	v, err := d.uintValue()
	if err != nil {
		return nil, err
	}
	return new(big.Int).SetUint64(v), nil
}

// DecodeValue decodes exactly one canonical-CBOR value and refuses trailing
// bytes.
func DecodeValue(b []byte) (Value, error) {
	d := NewDecoder(b)
	v, err := decodeValueInner(d)
	if err != nil {
		return Value{}, err
	}
	if d.pos != len(d.b) {
		return Value{}, errors.New("trailing bytes")
	}
	return v, nil
}

func decodeValueInner(d *Decoder) (Value, error) {
	if d.pos >= len(d.b) {
		return Value{}, errors.New("unexpected end of input")
	}
	peek := d.b[d.pos]
	major := peek >> 5
	switch {
	case major == 0:
		v, err := d.uintValue()
		if err != nil {
			return Value{}, err
		}
		return Value{Type: TypeUint, Uint: new(big.Int).SetUint64(v)}, nil
	case major == 2:
		b, err := d.bytesValue()
		if err != nil {
			return Value{}, err
		}
		return Value{Type: TypeBytes, Bytes: append([]byte(nil), b...)}, nil
	case major == 3:
		s, err := d.textValue()
		if err != nil {
			return Value{}, err
		}
		return Value{Type: TypeText, Text: s}, nil
	case major == 4:
		n, err := d.arrayLen()
		if err != nil {
			return Value{}, err
		}
		items := make([]Value, 0, n)
		for i := 0; i < n; i++ {
			it, err := decodeValueInner(d)
			if err != nil {
				return Value{}, err
			}
			items = append(items, it)
		}
		return Value{Type: TypeArray, Array: items}, nil
	case major == 5:
		n, err := d.mapLen()
		if err != nil {
			return Value{}, err
		}
		pairs := make([]MapEntry, 0, n)
		var last []byte
		for i := 0; i < n; i++ {
			start := d.pos
			key, err := decodeValueInner(d)
			if err != nil {
				return Value{}, err
			}
			keyBytes := d.b[start:d.pos]
			if last != nil && bytes.Compare(keyBytes, last) <= 0 {
				return Value{}, errors.New("map keys are not strictly ascending")
			}
			last = append([]byte(nil), keyBytes...)
			val, err := decodeValueInner(d)
			if err != nil {
				return Value{}, err
			}
			pairs = append(pairs, MapEntry{Key: key, Value: val})
		}
		return Value{Type: TypeMap, Map: pairs}, nil
	case major == 6:
		q, err := d.Quantity()
		if err != nil {
			return Value{}, err
		}
		return Value{Type: TypeUint, Uint: q}, nil
	}
	switch peek {
	case 0xf4:
		d.pos++
		return Value{Type: TypeBool, Bool: false}, nil
	case 0xf5:
		d.pos++
		return Value{Type: TypeBool, Bool: true}, nil
	case 0xf6:
		d.pos++
		return Value{Type: TypeNull}, nil
	}
	return Value{}, errors.New("unsupported simple value")
}

// valueEqual reports whether two decoded values are the same value. It compares
// big integers numerically rather than by identity.
func valueEqual(a, b Value) bool {
	if a.Type != b.Type {
		return false
	}
	switch a.Type {
	case TypeUint:
		return a.Uint != nil && b.Uint != nil && a.Uint.Cmp(b.Uint) == 0
	case TypeBytes:
		return bytes.Equal(a.Bytes, b.Bytes)
	case TypeText:
		return a.Text == b.Text
	case TypeBool:
		return a.Bool == b.Bool
	case TypeNull:
		return true
	case TypeArray:
		if len(a.Array) != len(b.Array) {
			return false
		}
		for i := range a.Array {
			if !valueEqual(a.Array[i], b.Array[i]) {
				return false
			}
		}
		return true
	case TypeMap:
		if len(a.Map) != len(b.Map) {
			return false
		}
		for i := range a.Map {
			if !valueEqual(a.Map[i].Key, b.Map[i].Key) || !valueEqual(a.Map[i].Value, b.Map[i].Value) {
				return false
			}
		}
		return true
	}
	return false
}
