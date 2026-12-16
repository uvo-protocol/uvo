// UVO - an INDEPENDENT implementation of the deterministic core and the
// canonical codec, written in Go from the specification. It imports no `uvo-*`
// crate and no third-party CBOR library: the codec, the id derivations and the
// economic engine are implemented here. A standard with one implementation is
// not a standard, so the differential harness runs this against the same frozen
// vectors as the Rust reference and the JavaScript implementation, and all three
// must agree.
//
// It implements, from scratch:
//   - canonical CBOR (RFC 8949 section 4.2.1) - encode and a strict decoder,
//   - every id derivation the specification fixes,
//   - the economic engine F(S, T) = S' with the same rejection codes.
//
// Convention: every identifier is a lowercase hex string in the model and is
// turned into bytes only inside the encoders.
//
// Usage: go run independent-go/main.go <vector-file>
package main

import (
	"bytes"
	"crypto/sha256"
	"encoding/binary"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"math/big"
	"os"
	"strings"
)

// --------------------------------------------------------------------------
// Hashing and id derivation
// --------------------------------------------------------------------------

func sha256b(b []byte) []byte {
	sum := sha256.Sum256(b)
	return sum[:]
}

func u64be(v uint64) []byte {
	var b [8]byte
	binary.BigEndian.PutUint64(b[:], v)
	return b[:]
}

func u32be(v uint32) []byte {
	var b [4]byte
	binary.BigEndian.PutUint32(b[:], v)
	return b[:]
}

// u128be encodes a big integer as a 16-byte big-endian value (zero padded).
func u128be(v *big.Int) []byte {
	out := make([]byte, 16)
	bb := v.Bytes()
	copy(out[16-len(bb):], bb)
	return out
}

// taggedHash = sha256( u64be(len(domain)) || domain || for each part: u64be(len(part)) || part )
func taggedHash(domain string, parts ...[]byte) []byte {
	h := sha256.New()
	h.Write(u64be(uint64(len(domain))))
	h.Write([]byte(domain))
	for _, p := range parts {
		h.Write(u64be(uint64(len(p))))
		h.Write(p)
	}
	return h.Sum(nil)
}

func hx(s string) []byte {
	b, err := hex.DecodeString(s)
	if err != nil {
		panic(fmt.Sprintf("bad hex %q: %v", s, err))
	}
	return b
}

func toHex(b []byte) string { return hex.EncodeToString(b) }

func entityOf(name string) string { return toHex(sha256b([]byte("UVO/scenario/entity/" + name))) }
func deviceOf(name string) string { return toHex(sha256b([]byte("UVO/scenario/device/" + name))) }
func rootOf(name string) string   { return toHex(sha256b([]byte("UVO/scenario/root/" + name))) }

func assetID(symbol string, decimals int, issuerHex *string, domainHex string) string {
	var issuer []byte
	if issuerHex != nil {
		issuer = hx(*issuerHex)
	} else {
		issuer = make([]byte, 32)
	}
	return toHex(taggedHash("UVO/1.0 asset-class", []byte(symbol), []byte{byte(decimals)}, issuer, hx(domainHex)))
}

func objectID(assetHex string, amount *big.Int, ownerHex, createdByHex string, index uint64) string {
	return toHex(taggedHash("UVO/1.0 object", hx(assetHex), u128be(amount), hx(ownerHex), hx(createdByHex), u32be(uint32(index))))
}

func lockID(objects []string, holderHex, reason string, nonce uint64) string {
	parts := make([][]byte, 0, len(objects)+3)
	for _, o := range objects {
		parts = append(parts, hx(o))
	}
	parts = append(parts, hx(holderHex), []byte(reason), u64be(nonce))
	return toHex(taggedHash("UVO/1.0 lock", parts...))
}

// --------------------------------------------------------------------------
// Canonical CBOR encoder
// --------------------------------------------------------------------------

type encoder struct{ buf []byte }

func (e *encoder) head(major byte, v uint64) {
	m := major << 5
	switch {
	case v < 24:
		e.buf = append(e.buf, m|byte(v))
	case v <= 0xff:
		e.buf = append(e.buf, m|24, byte(v))
	case v <= 0xffff:
		e.buf = append(e.buf, m|25)
		var b [2]byte
		binary.BigEndian.PutUint16(b[:], uint16(v))
		e.buf = append(e.buf, b[:]...)
	case v <= 0xffffffff:
		e.buf = append(e.buf, m|26)
		var b [4]byte
		binary.BigEndian.PutUint32(b[:], uint32(v))
		e.buf = append(e.buf, b[:]...)
	default:
		e.buf = append(e.buf, m|27)
		e.buf = append(e.buf, u64be(v)...)
	}
}

func (e *encoder) uint(v uint64) { e.head(0, v) }

// quantity writes a u128 as a plain unsigned integer, or tag-2 bignum when it
// exceeds u64::MAX.
func (e *encoder) quantity(v *big.Int) {
	if v.Sign() >= 0 && v.IsUint64() {
		e.head(0, v.Uint64())
		return
	}
	e.head(6, 2)
	bb := v.Bytes()
	e.head(2, uint64(len(bb)))
	e.buf = append(e.buf, bb...)
}

func (e *encoder) bytesOf(b []byte) { e.head(2, uint64(len(b))); e.buf = append(e.buf, b...) }

func (e *encoder) text(s string) {
	u := []byte(s)
	e.head(3, uint64(len(u)))
	e.buf = append(e.buf, u...)
}

func (e *encoder) arr(n int) { e.head(4, uint64(n)) }
func (e *encoder) mp(n int)  { e.head(5, uint64(n)) }

func (e *encoder) boolean(v bool) {
	if v {
		e.buf = append(e.buf, 0xf5)
	} else {
		e.buf = append(e.buf, 0xf4)
	}
}

func (e *encoder) null() { e.buf = append(e.buf, 0xf6) }

// --------------------------------------------------------------------------
// Strict canonical CBOR decoder
// --------------------------------------------------------------------------

type decoder struct {
	b   []byte
	pos int
}

func (d *decoder) byte() (byte, error) {
	if d.pos >= len(d.b) {
		return 0, fmt.Errorf("unexpected end of input")
	}
	v := d.b[d.pos]
	d.pos++
	return v, nil
}

func (d *decoder) take(n int) ([]byte, error) {
	if n < 0 || d.pos+n > len(d.b) {
		return nil, fmt.Errorf("unexpected end of input")
	}
	out := d.b[d.pos : d.pos+n]
	d.pos += n
	return out, nil
}

func (d *decoder) head() (byte, uint64, error) {
	initial, err := d.byte()
	if err != nil {
		return 0, 0, err
	}
	major := initial >> 5
	ai := initial & 0x1f
	switch {
	case ai <= 23:
		return major, uint64(ai), nil
	case ai == 24:
		b, err := d.byte()
		if err != nil {
			return 0, 0, err
		}
		v := uint64(b)
		if v < 24 {
			return 0, 0, fmt.Errorf("non-shortest integer encoding")
		}
		return major, v, nil
	case ai == 25:
		p, err := d.take(2)
		if err != nil {
			return 0, 0, err
		}
		v := uint64(binary.BigEndian.Uint16(p))
		if v <= 0xff {
			return 0, 0, fmt.Errorf("non-shortest integer encoding")
		}
		return major, v, nil
	case ai == 26:
		p, err := d.take(4)
		if err != nil {
			return 0, 0, err
		}
		v := uint64(binary.BigEndian.Uint32(p))
		if v <= 0xffff {
			return 0, 0, fmt.Errorf("non-shortest integer encoding")
		}
		return major, v, nil
	case ai == 27:
		p, err := d.take(8)
		if err != nil {
			return 0, 0, err
		}
		v := binary.BigEndian.Uint64(p)
		if v <= 0xffffffff {
			return 0, 0, fmt.Errorf("non-shortest integer encoding")
		}
		return major, v, nil
	case ai >= 28 && ai <= 30:
		return 0, 0, fmt.Errorf("reserved additional information")
	default:
		return 0, 0, fmt.Errorf("indefinite-length item")
	}
}

func (d *decoder) uint() (uint64, error) {
	major, v, err := d.head()
	if err != nil {
		return 0, err
	}
	if major != 0 {
		return 0, fmt.Errorf("expected an unsigned integer")
	}
	return v, nil
}

func (d *decoder) quantity() (*big.Int, error) {
	if d.pos < len(d.b) && d.b[d.pos]>>5 == 6 {
		major, v, err := d.head()
		if err != nil {
			return nil, err
		}
		if major != 6 || v != 2 {
			return nil, fmt.Errorf("only tag 2 is allowed")
		}
		payload, err := d.bytesOf()
		if err != nil {
			return nil, err
		}
		if len(payload) == 0 {
			return nil, fmt.Errorf("zero bignum must be a plain integer")
		}
		if payload[0] == 0 {
			return nil, fmt.Errorf("bignum with a leading zero byte")
		}
		if len(payload) > 16 {
			return nil, fmt.Errorf("quantity exceeds 128 bits")
		}
		out := new(big.Int).SetBytes(payload)
		if out.IsUint64() {
			return nil, fmt.Errorf("bignum used for a u64 value")
		}
		return out, nil
	}
	u, err := d.uint()
	if err != nil {
		return nil, err
	}
	return new(big.Int).SetUint64(u), nil
}

func (d *decoder) bytesOf() ([]byte, error) {
	major, v, err := d.head()
	if err != nil {
		return nil, err
	}
	if major != 2 {
		return nil, fmt.Errorf("expected a byte string")
	}
	return d.take(int(v))
}

func (d *decoder) text() (string, error) {
	major, v, err := d.head()
	if err != nil {
		return "", err
	}
	if major != 3 {
		return "", fmt.Errorf("expected a text string")
	}
	b, err := d.take(int(v))
	if err != nil {
		return "", err
	}
	return string(b), nil
}

func (d *decoder) decodeValueInner() error {
	if d.pos >= len(d.b) {
		return fmt.Errorf("unexpected end of input")
	}
	mt := d.b[d.pos] >> 5
	switch mt {
	case 0:
		_, err := d.uint()
		return err
	case 2:
		_, err := d.bytesOf()
		return err
	case 3:
		_, err := d.text()
		return err
	case 4:
		m, n, err := d.head()
		if err != nil {
			return err
		}
		if m != 4 {
			return fmt.Errorf("expected an array")
		}
		for i := uint64(0); i < n; i++ {
			if err := d.decodeValueInner(); err != nil {
				return err
			}
		}
		return nil
	case 5:
		m, n, err := d.head()
		if err != nil {
			return err
		}
		if m != 5 {
			return fmt.Errorf("expected a map")
		}
		var last []byte
		for i := uint64(0); i < n; i++ {
			start := d.pos
			if err := d.decodeValueInner(); err != nil {
				return err
			}
			key := d.b[start:d.pos]
			if last != nil && bytes.Compare(key, last) <= 0 {
				return fmt.Errorf("map keys are not strictly ascending")
			}
			last = append([]byte(nil), key...)
			if err := d.decodeValueInner(); err != nil {
				return err
			}
		}
		return nil
	case 6:
		_, err := d.quantity()
		return err
	default: // major 7 (simple/float) and major 1 (negative)
		peek := d.b[d.pos]
		if peek == 0xf4 || peek == 0xf5 || peek == 0xf6 {
			d.pos++
			return nil
		}
		return fmt.Errorf("unsupported simple value")
	}
}

func decodeValue(b []byte) error {
	d := &decoder{b: b}
	if err := d.decodeValueInner(); err != nil {
		return err
	}
	if d.pos != len(d.b) {
		return fmt.Errorf("trailing bytes")
	}
	return nil
}

// --------------------------------------------------------------------------
// Typed value tree (the encoding vectors)
// --------------------------------------------------------------------------

type node struct {
	T string          `json:"t"`
	V json.RawMessage `json:"v"`
}

type cborValue struct {
	t   string
	u   *big.Int
	b   []byte
	s   string
	bo  bool
	arr []cborValue
	m   [][2]cborValue
}

func parseBig(raw json.RawMessage) (*big.Int, error) {
	s := strings.TrimSpace(string(raw))
	if s == "" || s == "null" {
		return nil, nil
	}
	if len(s) >= 2 && s[0] == '"' && s[len(s)-1] == '"' {
		var str string
		if err := json.Unmarshal(raw, &str); err != nil {
			return nil, err
		}
		s = str
	}
	v, ok := new(big.Int).SetString(s, 10)
	if !ok {
		return nil, fmt.Errorf("bad integer %q", s)
	}
	return v, nil
}

func nodeToCbor(n node) (cborValue, error) {
	switch n.T {
	case "uint", "quantity":
		v, err := parseBig(n.V)
		if err != nil {
			return cborValue{}, err
		}
		return cborValue{t: "uint", u: v}, nil
	case "hash32", "bytes":
		var s string
		if err := json.Unmarshal(n.V, &s); err != nil {
			return cborValue{}, err
		}
		return cborValue{t: "bytes", b: hx(s)}, nil
	case "text":
		var s string
		if err := json.Unmarshal(n.V, &s); err != nil {
			return cborValue{}, err
		}
		return cborValue{t: "text", s: s}, nil
	case "bool":
		var b bool
		if err := json.Unmarshal(n.V, &b); err != nil {
			return cborValue{}, err
		}
		return cborValue{t: "bool", bo: b}, nil
	case "null":
		return cborValue{t: "null"}, nil
	case "array":
		var arr []node
		if err := json.Unmarshal(n.V, &arr); err != nil {
			return cborValue{}, err
		}
		out := make([]cborValue, len(arr))
		for i := range arr {
			v, err := nodeToCbor(arr[i])
			if err != nil {
				return cborValue{}, err
			}
			out[i] = v
		}
		return cborValue{t: "array", arr: out}, nil
	case "map":
		var pairs [][]node
		if err := json.Unmarshal(n.V, &pairs); err != nil {
			return cborValue{}, err
		}
		out := make([][2]cborValue, len(pairs))
		for i, pr := range pairs {
			if len(pr) != 2 {
				return cborValue{}, fmt.Errorf("map pair must have two members")
			}
			k, err := nodeToCbor(pr[0])
			if err != nil {
				return cborValue{}, err
			}
			v, err := nodeToCbor(pr[1])
			if err != nil {
				return cborValue{}, err
			}
			out[i] = [2]cborValue{k, v}
		}
		return cborValue{t: "map", m: out}, nil
	default:
		return cborValue{}, fmt.Errorf("unknown node type %q", n.T)
	}
}

func encodeValue(e *encoder, v cborValue) {
	switch v.t {
	case "uint":
		e.quantity(v.u)
	case "bytes":
		e.bytesOf(v.b)
	case "text":
		e.text(v.s)
	case "bool":
		e.boolean(v.bo)
	case "null":
		e.null()
	case "array":
		e.arr(len(v.arr))
		for _, x := range v.arr {
			encodeValue(e, x)
		}
	case "map":
		e.mp(len(v.m))
		for _, kv := range v.m {
			encodeValue(e, kv[0])
			encodeValue(e, kv[1])
		}
	}
}

// --------------------------------------------------------------------------
// Transaction encoding (must byte-match the reference: the id depends on it)
// --------------------------------------------------------------------------

const (
	kindIssue         = 0
	kindTransfer      = 1
	kindDelegate      = 2
	kindRevokeMandate = 3
	kindBindIdentity  = 4
	kindLock          = 5
	kindUnlock        = 6
	kindBurn          = 7
	kindConsume       = 8
	kindRedeem        = 9
	kindExchange      = 10
	kindLease         = 11
	kindPledge        = 12
	kindLend          = 13
	kindAttest        = 14
	kindProve         = 15
)

type recipient struct {
	kind string // "any", "only", "not"
	list []string
}

type mandate struct {
	id          string
	principal   string
	delegate    string
	permissions []uint64
	limit       *big.Int // nil when absent
	asset       *string  // nil when absent
	domain      string
	recipients  recipient
	validFrom   uint64
	expiresAt   *uint64
	nonce       uint64
	delegatable bool
	parent      *string
}

type output struct {
	to     string
	amount *big.Int
}

type txBody struct {
	kind string

	// Issue
	asset  string
	to     string
	amount *big.Int

	// Transfer
	inputs  []string
	outputs []output
	memo    *string

	// Delegate
	mandate *mandate

	// RevokeMandate
	mandateID string
	reason    *string

	// BindIdentity
	identity    string
	root        string
	devices     []string
	viaRecovery bool

	// Lock
	objects     []string
	lockReason  string
	lockExpires *uint64

	// Unlock
	lock string

	// Exchange
	legA leg
	legB leg

	// Lease
	object    string
	lessee    string
	expiresAt uint64

	// Pledge
	pledgee string

	// Lend
	borrower string
	due      uint64

	// Attest
	attester string
	subject  string
	digest   string

	// Prove
	attestation string
}

// leg is one half of an exchange: its inputs and the objects it creates.
type leg struct {
	inputs  []string
	outputs []output
}

type signer struct {
	identity string
	device   string
}

type tx struct {
	domain    string
	chain     string
	timestamp uint64
	nonce     uint64
	body      *txBody
	signers   []signer
}

func encRecipient(e *encoder, r recipient) {
	if r.kind == "any" {
		e.mp(1)
		e.uint(1)
		e.uint(0)
		return
	}
	e.mp(2)
	e.uint(1)
	if r.kind == "only" {
		e.uint(1)
	} else {
		e.uint(2)
	}
	e.uint(2)
	e.arr(len(r.list))
	for _, id := range r.list {
		e.bytesOf(hx(id))
	}
}

func encMandate(e *encoder, m *mandate) {
	e.mp(12)
	e.uint(1)
	e.bytesOf(hx(m.principal))
	e.uint(2)
	e.bytesOf(hx(m.delegate))
	e.uint(3)
	e.arr(len(m.permissions))
	for _, p := range m.permissions {
		e.uint(p)
	}
	e.uint(4)
	if m.limit == nil {
		e.null()
	} else {
		e.quantity(m.limit)
	}
	e.uint(5)
	if m.asset == nil {
		e.null()
	} else {
		e.bytesOf(hx(*m.asset))
	}
	e.uint(6)
	e.bytesOf(hx(m.domain))
	e.uint(7)
	encRecipient(e, m.recipients)
	e.uint(8)
	e.uint(m.validFrom)
	e.uint(9)
	if m.expiresAt == nil {
		e.null()
	} else {
		e.uint(*m.expiresAt)
	}
	e.uint(10)
	e.uint(m.nonce)
	e.uint(11)
	e.boolean(m.delegatable)
	e.uint(12)
	if m.parent == nil {
		e.null()
	} else {
		e.bytesOf(hx(*m.parent))
	}
}

func encTxBody(e *encoder, b *txBody) {
	switch b.kind {
	case "Issue":
		e.mp(4)
		e.uint(1)
		e.uint(kindIssue)
		e.uint(2)
		e.bytesOf(hx(b.asset))
		e.uint(3)
		e.bytesOf(hx(b.to))
		e.uint(4)
		e.quantity(b.amount)
	case "Transfer":
		e.mp(4)
		e.uint(1)
		e.uint(kindTransfer)
		e.uint(2)
		e.arr(len(b.inputs))
		for _, in := range b.inputs {
			e.bytesOf(hx(in))
		}
		e.uint(3)
		e.arr(len(b.outputs))
		for _, o := range b.outputs {
			e.mp(2)
			e.uint(1)
			e.bytesOf(hx(o.to))
			e.uint(2)
			e.quantity(o.amount)
		}
		e.uint(4)
		if b.memo == nil {
			e.null()
		} else {
			e.text(*b.memo)
		}
	case "Delegate":
		e.mp(2)
		e.uint(1)
		e.uint(kindDelegate)
		e.uint(2)
		encMandate(e, b.mandate)
	case "RevokeMandate":
		e.mp(3)
		e.uint(1)
		e.uint(kindRevokeMandate)
		e.uint(2)
		e.bytesOf(hx(b.mandateID))
		e.uint(3)
		if b.reason == nil {
			e.null()
		} else {
			e.text(*b.reason)
		}
	case "BindIdentity":
		e.mp(5)
		e.uint(1)
		e.uint(kindBindIdentity)
		e.uint(2)
		e.bytesOf(hx(b.identity))
		e.uint(3)
		e.bytesOf(hx(b.root))
		e.uint(4)
		e.arr(len(b.devices))
		for _, dv := range b.devices {
			e.bytesOf(hx(dv))
		}
		e.uint(5)
		e.boolean(b.viaRecovery)
	case "Lock":
		e.mp(4)
		e.uint(1)
		e.uint(kindLock)
		e.uint(2)
		e.arr(len(b.objects))
		for _, o := range b.objects {
			e.bytesOf(hx(o))
		}
		e.uint(3)
		e.text(b.lockReason)
		e.uint(4)
		if b.lockExpires == nil {
			e.null()
		} else {
			e.uint(*b.lockExpires)
		}
	case "Unlock":
		e.mp(2)
		e.uint(1)
		e.uint(kindUnlock)
		e.uint(2)
		e.bytesOf(hx(b.lock))
	case "Burn":
		e.mp(2)
		e.uint(1)
		e.uint(kindBurn)
		e.uint(2)
		e.arr(len(b.objects))
		for _, o := range b.objects {
			e.bytesOf(hx(o))
		}
	case "Consume":
		e.mp(2)
		e.uint(1)
		e.uint(kindConsume)
		e.uint(2)
		e.arr(len(b.objects))
		for _, o := range b.objects {
			e.bytesOf(hx(o))
		}
	case "Redeem":
		e.mp(2)
		e.uint(1)
		e.uint(kindRedeem)
		e.uint(2)
		e.arr(len(b.objects))
		for _, o := range b.objects {
			e.bytesOf(hx(o))
		}
	case "Exchange":
		e.mp(5)
		e.uint(1)
		e.uint(kindExchange)
		e.uint(2)
		e.arr(len(b.legA.inputs))
		for _, o := range b.legA.inputs {
			e.bytesOf(hx(o))
		}
		e.uint(3)
		e.arr(len(b.legA.outputs))
		for _, o := range b.legA.outputs {
			e.mp(2)
			e.uint(1)
			e.bytesOf(hx(o.to))
			e.uint(2)
			e.quantity(o.amount)
		}
		e.uint(4)
		e.arr(len(b.legB.inputs))
		for _, o := range b.legB.inputs {
			e.bytesOf(hx(o))
		}
		e.uint(5)
		e.arr(len(b.legB.outputs))
		for _, o := range b.legB.outputs {
			e.mp(2)
			e.uint(1)
			e.bytesOf(hx(o.to))
			e.uint(2)
			e.quantity(o.amount)
		}
	case "Lease":
		e.mp(4)
		e.uint(1)
		e.uint(kindLease)
		e.uint(2)
		e.bytesOf(hx(b.object))
		e.uint(3)
		e.bytesOf(hx(b.lessee))
		e.uint(4)
		e.uint(b.expiresAt)
	case "Pledge":
		e.mp(3)
		e.uint(1)
		e.uint(kindPledge)
		e.uint(2)
		e.bytesOf(hx(b.object))
		e.uint(3)
		e.bytesOf(hx(b.pledgee))
	case "Lend":
		e.mp(4)
		e.uint(1)
		e.uint(kindLend)
		e.uint(2)
		e.bytesOf(hx(b.object))
		e.uint(3)
		e.bytesOf(hx(b.borrower))
		e.uint(4)
		e.uint(b.due)
	case "Attest":
		e.mp(4)
		e.uint(1)
		e.uint(kindAttest)
		e.uint(2)
		e.bytesOf(hx(b.attester))
		e.uint(3)
		e.bytesOf(hx(b.subject))
		e.uint(4)
		e.bytesOf(hx(b.digest))
	case "Prove":
		e.mp(2)
		e.uint(1)
		e.uint(kindProve)
		e.uint(2)
		e.bytesOf(hx(b.attestation))
	}
}

// txIDOf: sha256 over the canonical encoding of the whole transaction.
func txIDOf(t *tx) string {
	e := &encoder{}
	e.mp(6)
	e.uint(1)
	e.bytesOf(hx(t.domain))
	e.uint(2)
	e.bytesOf(hx(t.chain))
	e.uint(3)
	e.uint(t.timestamp)
	e.uint(4)
	e.uint(t.nonce)
	e.uint(5)
	encTxBody(e, t.body)
	e.uint(6)
	e.arr(len(t.signers))
	for _, s := range t.signers {
		e.arr(2)
		e.bytesOf(hx(s.identity))
		e.bytesOf(hx(s.device))
	}
	return toHex(sha256b(e.buf))
}

func mandateIDOf(m *mandate) string {
	e := &encoder{}
	encMandate(e, m)
	return toHex(sha256b(e.buf))
}

// attestationIDOf derives an attestation's id from the statement it records,
// following the same tagged-hash house style as lockID: sha256 over
// u64be(len(tag)) || tag then u64be(len(part)) || part for each part. The digest
// is carried as its raw 32 bytes (the model keeps it as a lowercase hex string),
// so the id is a pure function of (attester, subject, digest).
func attestationIDOf(attesterHex, subjectHex, digestHex string) string {
	return toHex(taggedHash("UVO/1.0 attestation", hx(attesterHex), hx(subjectHex), hx(digestHex)))
}

// --------------------------------------------------------------------------
// The engine (F(S, T) = S')
// --------------------------------------------------------------------------

const (
	permTransfer      = 0
	permIssue         = 1
	permDelegate      = 2
	permRevokeMandate = 3
	permBindIdentity  = 4
	permLock          = 5
	permUnlock        = 6
)

type object struct {
	asset     string
	amount    *big.Int
	owner     string
	lock      *string
	state     int
	createdBy string
	index     uint64
}

type assetSnap struct {
	id     string
	issuer *string
}

type identSnap struct {
	root    string
	devices []string
	epoch   uint64
}

type lockSnap struct {
	objects   []string
	holder    string
	reason    string
	expiresAt *uint64
}

// loanSnap is one outstanding loan: the obligation a borrower owes its lender
// over one object until it comes home or the term is up. At most one per object.
type loanSnap struct {
	object   string
	lender   string
	borrower string
	due      uint64
}

// attestationSnap is one recorded attestation: a signed statement an identity
// published about a known identity. It is a statement, not value -- it holds no
// balance and encumbers nothing.
type attestationSnap struct {
	id       string
	attester string
	subject  string
	digest   string
}

type state struct {
	domain       string
	objects      map[string]*object
	assets       map[string]*assetSnap
	identities   map[string]*identSnap
	mandates     map[string]*mandate
	mandateOrder []string
	mandateSpent map[string]*big.Int
	revoked      map[string]bool
	locks        map[string]*lockSnap
	loans        map[string]*loanSnap
	attestations map[string]*attestationSnap
	applied      map[string]bool
}

func newState(domain string) *state {
	return &state{
		domain:       domain,
		objects:      map[string]*object{},
		assets:       map[string]*assetSnap{},
		identities:   map[string]*identSnap{},
		mandates:     map[string]*mandate{},
		mandateSpent: map[string]*big.Int{},
		revoked:      map[string]bool{},
		locks:        map[string]*lockSnap{},
		loans:        map[string]*loanSnap{},
		attestations: map[string]*attestationSnap{},
		applied:      map[string]bool{},
	}
}

func (s *state) clone() *state {
	n := newState(s.domain)
	n.mandateOrder = append([]string(nil), s.mandateOrder...)
	for k, v := range s.objects {
		cp := *v
		n.objects[k] = &cp
	}
	for k, v := range s.assets {
		cp := *v
		n.assets[k] = &cp
	}
	for k, v := range s.identities {
		cp := *v
		cp.devices = append([]string(nil), v.devices...)
		n.identities[k] = &cp
	}
	for k, v := range s.mandates {
		n.mandates[k] = v
	}
	for k, v := range s.mandateSpent {
		n.mandateSpent[k] = new(big.Int).Set(v)
	}
	for k := range s.revoked {
		n.revoked[k] = true
	}
	for k, v := range s.locks {
		cp := *v
		cp.objects = append([]string(nil), v.objects...)
		n.locks[k] = &cp
	}
	for k, v := range s.loans {
		cp := *v
		n.loans[k] = &cp
	}
	for k, v := range s.attestations {
		cp := *v
		n.attestations[k] = &cp
	}
	for k := range s.applied {
		n.applied[k] = true
	}
	return n
}

func (s *state) balanceOf(owner, asset string) *big.Int {
	total := new(big.Int)
	for _, o := range s.objects {
		if o.owner == owner && o.asset == asset && o.state == 0 {
			total.Add(total, o.amount)
		}
	}
	return total
}

func (s *state) totalSupply(asset string) *big.Int {
	total := new(big.Int)
	for _, o := range s.objects {
		if o.asset == asset && o.state == 0 {
			total.Add(total, o.amount)
		}
	}
	return total
}

type rejection struct {
	code   string
	detail string
}

func (r *rejection) Error() string { return r.code + ": " + r.detail }

func rej(code, detail string) *rejection { return &rejection{code: code, detail: detail} }

func trusted(s *state, identity, device string) bool {
	snap, ok := s.identities[identity]
	return ok && containsStr(snap.devices, device)
}

func identityAuthorised(s *state, identity string, signers []signer) bool {
	for _, sg := range signers {
		if sg.identity == identity && trusted(s, identity, sg.device) {
			return true
		}
	}
	return false
}

func hasTransfer(m *mandate) bool { return containsU64(m.permissions, permTransfer) }

func containsStr(list []string, v string) bool {
	for _, x := range list {
		if x == v {
			return true
		}
	}
	return false
}

func containsU64(list []uint64, v uint64) bool {
	for _, x := range list {
		if x == v {
			return true
		}
	}
	return false
}

// evaluate is the pure mandate check. It returns "" when allowed, else the
// denial code.
func evaluate(m *mandate, permission uint64, principal, delegate, asset string, amount *big.Int, recipient, domain string, now uint64, spent *big.Int) string {
	if m.domain != domain {
		return "DomainMismatch"
	}
	if m.principal != principal {
		return "PrincipalMismatch"
	}
	if m.delegate != delegate {
		return "NotDelegated"
	}
	if !containsU64(m.permissions, permission) {
		return "PermissionNotGranted"
	}
	if now < m.validFrom {
		return "NotYetValid"
	}
	if m.expiresAt != nil && now >= *m.expiresAt {
		return "Expired"
	}
	if amount.Sign() > 0 {
		if m.asset != nil && *m.asset != asset {
			return "AssetNotAllowed"
		}
		r := m.recipients
		if r.kind == "only" && !containsStr(r.list, recipient) {
			return "RecipientNotAllowed"
		}
		if r.kind == "not" && containsStr(r.list, recipient) {
			return "RecipientNotAllowed"
		}
		if m.limit != nil {
			sum := new(big.Int).Add(spent, amount)
			if sum.Cmp(m.limit) > 0 {
				return "LimitExceeded"
			}
		}
	}
	return ""
}

func apply(s *state, t *tx, auth map[string]bool) (*state, error) {
	if t.domain != s.domain {
		return nil, rej("DomainMismatch", "domain mismatch")
	}
	id := txIDOf(t)
	if s.applied[id] {
		return nil, rej("Replay", "already applied")
	}
	if len(t.signers) == 0 {
		return nil, rej("NoSigner", "no signers")
	}
	for _, sg := range t.signers {
		if !auth[sg.identity+":"+sg.device] {
			return nil, rej("SignatureMissing", fmt.Sprintf("no verified signature for %s::%s", sg.identity, sg.device))
		}
	}
	if t.body.kind != "BindIdentity" {
		for _, sg := range t.signers {
			if _, ok := s.identities[sg.identity]; ok && !trusted(s, sg.identity, sg.device) {
				return nil, rej("UntrustedDevice", fmt.Sprintf("device %s not trusted by %s", sg.device, sg.identity))
			}
		}
	}
	n := s.clone()
	var err error
	switch t.body.kind {
	case "Issue":
		err = issue(s, n, t, t.body)
	case "Transfer":
		err = transfer(s, n, t, t.body)
	case "Delegate":
		err = delegate(s, n, t, t.body)
	case "RevokeMandate":
		err = revokeMandate(s, n, t, t.body)
	case "BindIdentity":
		err = bindIdentity(s, n, t, t.body)
	case "Lock":
		err = doLock(s, n, t, t.body)
	case "Unlock":
		err = unlock(s, n, t, t.body)
	case "Burn":
		err = burn(s, n, t, t.body)
	case "Consume":
		err = consume(s, n, t, t.body)
	case "Redeem":
		err = redeem(s, n, t, t.body)
	case "Exchange":
		err = exchange(s, n, t, t.body)
	case "Lease":
		err = lease(s, n, t, t.body)
	case "Pledge":
		err = pledge(s, n, t, t.body)
	case "Lend":
		err = lend(s, n, t, t.body)
	case "Attest":
		err = attest(s, n, t, t.body)
	case "Prove":
		err = prove(s, n, t, t.body)
	default:
		err = fmt.Errorf("unknown body kind %q", t.body.kind)
	}
	if err != nil {
		return nil, err
	}
	n.applied[id] = true
	return n, nil
}

func issue(st *state, next *state, t *tx, body *txBody) error {
	cls, ok := st.assets[body.asset]
	if !ok {
		return rej("UnknownAsset", "asset "+body.asset+" unknown")
	}
	if cls.issuer == nil {
		return rej("UnauthorizedIssuance", "asset has no issuer")
	}
	if !identityAuthorised(st, *cls.issuer, t.signers) {
		return rej("UnauthorizedIssuance", "not the issuer")
	}
	if _, ok := st.identities[body.to]; !ok {
		return rej("UnknownIdentity", "unknown recipient")
	}
	if body.amount.Sign() == 0 {
		return rej("ZeroAmount", "zero amount")
	}
	txid := txIDOf(t)
	oid := objectID(body.asset, body.amount, body.to, txid, 0)
	next.objects[oid] = &object{asset: body.asset, amount: body.amount, owner: body.to, state: 0, createdBy: txid, index: 0}
	return nil
}

func transfer(st *state, next *state, t *tx, body *txBody) error {
	if len(body.inputs) == 0 {
		return rej("EmptyTransfer", "no inputs")
	}
	totalIn := new(big.Int)
	asset := ""
	haveAsset := false
	for _, input := range body.inputs {
		obj, ok := st.objects[input]
		if !ok {
			return rej("ObjectNotFound", "object "+input+" missing")
		}
		if obj.state != 0 {
			return rej("DoubleSpend", "object "+input+" already spent")
		}
		if obj.lock != nil {
			l, ok := st.locks[*obj.lock]
			active := !ok || l.expiresAt == nil || t.timestamp < *l.expiresAt
			if active {
				return rej("ObjectLocked", "object "+input+" locked")
			}
		}
		if !haveAsset {
			asset = obj.asset
			haveAsset = true
		} else if asset != obj.asset {
			return rej("AssetClassMismatch", "mixed asset classes")
		}
		totalIn.Add(totalIn, obj.amount)
	}
	totalOut := new(big.Int)
	for _, o := range body.outputs {
		if _, ok := st.identities[o.to]; !ok {
			return rej("UnknownIdentity", "unknown recipient")
		}
		if o.amount.Sign() == 0 {
			return rej("ZeroAmount", "zero amount")
		}
		totalOut.Add(totalOut, o.amount)
	}
	if totalIn.Cmp(totalOut) != 0 {
		return rej("ConservationViolation", fmt.Sprintf("in %s != out %s", totalIn.String(), totalOut.String()))
	}

	delegates := map[string]bool{}
	for _, sg := range t.signers {
		delegates[sg.identity] = true
	}
	spentMap := map[string]*big.Int{}
	for k, v := range st.mandateSpent {
		spentMap[k] = v
	}
	for _, input := range body.inputs {
		obj := st.objects[input]
		owner := obj.owner
		if identityAuthorised(st, owner, t.signers) {
			continue
		}
		var found *mandate
		for _, mid := range st.mandateOrder {
			m := st.mandates[mid]
			if m.principal == owner && delegates[m.delegate] && !st.revoked[m.id] && hasTransfer(m) {
				found = m
				break
			}
		}
		if found == nil {
			return rej("NoAuthority", "no signer is owner "+owner+" or a delegate")
		}
		if !identityAuthorised(st, found.delegate, t.signers) {
			return rej("UntrustedDevice", "delegate device not trusted")
		}
		spent := spentMap[found.id]
		if spent == nil {
			spent = new(big.Int)
		}
		for _, o := range body.outputs {
			if o.to == owner {
				continue
			}
			denied := evaluate(found, permTransfer, owner, found.delegate, obj.asset, o.amount, o.to, t.domain, t.timestamp, spent)
			if denied != "" {
				return rej("MandateDenied", "mandate denied: "+denied)
			}
			spent = new(big.Int).Add(spent, o.amount)
		}
		spentMap[found.id] = spent
	}

	for _, input := range body.inputs {
		if o, ok := next.objects[input]; ok {
			o.state = 1
		}
	}
	txid := txIDOf(t)
	for idx, o := range body.outputs {
		oid := objectID(asset, o.amount, o.to, txid, uint64(idx))
		next.objects[oid] = &object{asset: asset, amount: o.amount, owner: o.to, state: 0, createdBy: txid, index: uint64(idx)}
	}
	next.mandateSpent = spentMap

	// Discharge: a transfer that brings a loaned object home to its lender repays
	// the loan in kind. A transfer mints NEW object ids, so the repayment is
	// matched by the destination and the amount of an output against the spent
	// object (the outputs' asset class is the input asset class -- conservation
	// has already been enforced above), so comparing `to` and `amount` is enough.
	// The repaid loan is discharged: the borrower owes nothing any more. The
	// transfer itself is untouched -- the spent object stays spent and the minted
	// object is a new one.
	for _, loan := range st.loans {
		if !containsStr(body.inputs, loan.object) {
			continue
		}
		spent, ok := st.objects[loan.object]
		if !ok {
			continue
		}
		repaid := false
		for _, o := range body.outputs {
			if o.to == loan.lender && o.amount.Cmp(spent.amount) == 0 {
				repaid = true
				break
			}
		}
		if repaid {
			delete(next.loans, loan.object)
		}
	}
	return nil
}

func delegate(st *state, next *state, t *tx, body *txBody) error {
	m := body.mandate
	if !identityAuthorised(st, m.principal, t.signers) {
		return rej("NoAuthority", "only the principal may grant")
	}
	if m.parent != nil {
		parent, ok := st.mandates[*m.parent]
		if !ok {
			return rej("MandateMissing", "parent missing")
		}
		if st.revoked[parent.id] {
			return rej("MandateRevoked", "parent revoked")
		}
		if parent.delegate != m.principal {
			return rej("NoAuthority", "sub-mandate principal must be the parent delegate")
		}
		if !parent.delegatable {
			return rej("NoAuthority", "parent not delegatable")
		}
		for _, p := range m.permissions {
			if !containsU64(parent.permissions, p) {
				return rej("SubMandateAmplification", "permission amplification")
			}
		}
		if m.limit != nil && (parent.limit == nil || m.limit.Cmp(parent.limit) > 0) {
			return rej("SubMandateAmplification", "limit amplification")
		}
		if parent.expiresAt != nil && (m.expiresAt == nil || *m.expiresAt > *parent.expiresAt) {
			return rej("SubMandateAmplification", "expiry amplification")
		}
	}
	if _, exists := next.mandates[m.id]; !exists {
		next.mandateOrder = append(next.mandateOrder, m.id)
	}
	next.mandates[m.id] = m
	if _, ok := next.mandateSpent[m.id]; !ok {
		next.mandateSpent[m.id] = new(big.Int)
	}
	return nil
}

func revokeMandate(st *state, next *state, t *tx, body *txBody) error {
	m, ok := st.mandates[body.mandateID]
	if !ok {
		return rej("MandateMissing", "mandate missing")
	}
	if !identityAuthorised(st, m.principal, t.signers) {
		return rej("NoAuthority", "only the principal may revoke")
	}
	next.revoked[m.id] = true
	return nil
}

func bindIdentity(st *state, next *state, t *tx, body *txBody) error {
	if len(body.devices) == 0 {
		return rej("InvalidIdentityUpdate", "no devices")
	}
	existing, ok := st.identities[body.identity]
	if !ok {
		selfSigned := false
		for _, sg := range t.signers {
			if sg.identity == body.identity && containsStr(body.devices, sg.device) {
				selfSigned = true
				break
			}
		}
		if !selfSigned {
			return rej("InvalidIdentityUpdate", "founding bind not self-signed")
		}
		next.identities[body.identity] = &identSnap{root: body.root, devices: append([]string(nil), body.devices...), epoch: 0}
		return nil
	}
	if existing.root != body.root {
		return rej("InvalidIdentityUpdate", "root changed")
	}
	var authorised bool
	if body.viaRecovery {
		for _, sg := range t.signers {
			if sg.identity == body.identity && containsStr(body.devices, sg.device) {
				authorised = true
				break
			}
		}
	} else {
		for _, sg := range t.signers {
			if sg.identity == body.identity && containsStr(existing.devices, sg.device) {
				authorised = true
				break
			}
		}
	}
	if !authorised {
		return rej("InvalidIdentityUpdate", "update not authorised")
	}
	next.identities[body.identity] = &identSnap{root: body.root, devices: append([]string(nil), body.devices...), epoch: existing.epoch + 1}
	return nil
}

func doLock(st *state, next *state, t *tx, body *txBody) error {
	if len(body.objects) == 0 {
		return rej("ObjectNotFound", "no objects")
	}
	holder := ""
	haveHolder := false
	for _, id := range body.objects {
		obj, ok := st.objects[id]
		if !ok {
			return rej("ObjectNotFound", "object missing")
		}
		if !haveHolder {
			holder = obj.owner
			haveHolder = true
		} else if holder != obj.owner {
			return rej("NoAuthority", "mixed owners")
		}
	}
	if !identityAuthorised(st, holder, t.signers) {
		return rej("NoAuthority", "not the owner")
	}
	lockIDv := lockID(body.objects, holder, body.lockReason, t.nonce)
	next.locks[lockIDv] = &lockSnap{objects: append([]string(nil), body.objects...), holder: holder, reason: body.lockReason, expiresAt: body.lockExpires}
	for _, id := range body.objects {
		if o, ok := next.objects[id]; ok {
			lv := lockIDv
			o.lock = &lv
		}
	}
	return nil
}

func unlock(st *state, next *state, t *tx, body *txBody) error {
	l, ok := st.locks[body.lock]
	if !ok {
		return rej("LockNotFound", "lock missing")
	}
	if !identityAuthorised(st, l.holder, t.signers) {
		return rej("NotLockOwner", "not the holder")
	}
	delete(next.locks, body.lock)
	for _, id := range l.objects {
		if o, ok := next.objects[id]; ok && o.lock != nil && *o.lock == body.lock {
			o.lock = nil
		}
	}
	return nil
}

// resolveDestroyable validates the objects a burn or consume covers: each must
// exist, be unspent, and carry no active lock (a dangling lock is fail-closed).
func resolveDestroyable(st *state, t *tx, objects []string) ([]*object, error) {
	if len(objects) == 0 {
		return nil, rej("ObjectNotFound", "no objects")
	}
	resolved := make([]*object, 0, len(objects))
	for _, id := range objects {
		obj, ok := st.objects[id]
		if !ok {
			return nil, rej("ObjectNotFound", "object "+id+" missing")
		}
		if obj.state != 0 {
			return nil, rej("DoubleSpend", "object "+id+" already spent")
		}
		if obj.lock != nil {
			l, ok := st.locks[*obj.lock]
			active := !ok || l.expiresAt == nil || t.timestamp < *l.expiresAt
			if active {
				return nil, rej("ObjectLocked", "object "+id+" locked")
			}
		}
		resolved = append(resolved, obj)
	}
	return resolved, nil
}

// burn destroys objects of one asset class; only that class's issuer may.
func burn(st *state, next *state, t *tx, body *txBody) error {
	resolved, err := resolveDestroyable(st, t, body.objects)
	if err != nil {
		return err
	}
	asset := ""
	haveAsset := false
	for _, obj := range resolved {
		if !haveAsset {
			asset = obj.asset
			haveAsset = true
		} else if asset != obj.asset {
			return rej("AssetClassMismatch", "a burn may only cover one asset class")
		}
	}
	cls, ok := st.assets[asset]
	if !ok {
		return rej("UnknownAsset", "asset "+asset+" unknown")
	}
	if cls.issuer == nil {
		return rej("UnauthorizedBurn", "asset has no issuer")
	}
	if !identityAuthorised(st, *cls.issuer, t.signers) {
		return rej("UnauthorizedBurn", "not the issuer")
	}
	for _, id := range body.objects {
		if o, ok := next.objects[id]; ok {
			o.state = 1
		}
	}
	return nil
}

// consume extinguishes objects owned by one identity; only that owner may.
func consume(st *state, next *state, t *tx, body *txBody) error {
	resolved, err := resolveDestroyable(st, t, body.objects)
	if err != nil {
		return err
	}
	owner := ""
	haveOwner := false
	for _, obj := range resolved {
		if !haveOwner {
			owner = obj.owner
			haveOwner = true
		} else if owner != obj.owner {
			return rej("NoAuthority", "a consume may only cover one owner")
		}
	}
	if !identityAuthorised(st, owner, t.signers) {
		return rej("NoAuthority", "only the owner may consume")
	}
	for _, id := range body.objects {
		if o, ok := next.objects[id]; ok {
			o.state = 1
		}
	}
	return nil
}

// resolveLeg resolves, class-checks and conserves one leg of an exchange.
func resolveLeg(st *state, t *tx, l leg) (string, error) {
	totalIn := new(big.Int)
	asset := ""
	haveAsset := false
	for _, input := range l.inputs {
		obj, ok := st.objects[input]
		if !ok {
			return "", rej("ObjectNotFound", "object "+input+" missing")
		}
		if obj.state != 0 {
			return "", rej("DoubleSpend", "object "+input+" already spent")
		}
		if obj.lock != nil {
			lk, ok := st.locks[*obj.lock]
			active := !ok || lk.expiresAt == nil || t.timestamp < *lk.expiresAt
			if active {
				return "", rej("ObjectLocked", "object "+input+" locked")
			}
		}
		if !haveAsset {
			asset = obj.asset
			haveAsset = true
		} else if asset != obj.asset {
			return "", rej("AssetClassMismatch", "the inputs of one exchange leg belong to different asset classes")
		}
		totalIn.Add(totalIn, obj.amount)
	}
	totalOut := new(big.Int)
	for _, o := range l.outputs {
		if _, ok := st.identities[o.to]; !ok {
			return "", rej("UnknownIdentity", "unknown recipient")
		}
		if o.amount.Sign() == 0 {
			return "", rej("ZeroAmount", "zero amount")
		}
		totalOut.Add(totalOut, o.amount)
	}
	if totalIn.Cmp(totalOut) != 0 {
		return "", rej("ConservationViolation", fmt.Sprintf("a leg's inputs %s != outputs %s", totalIn.String(), totalOut.String()))
	}
	return asset, nil
}

// authoriseLeg authorises every input of one leg: its owner or a Transfer mandate.
func authoriseLeg(st *state, t *tx, l leg, spentMap map[string]*big.Int) error {
	delegates := map[string]bool{}
	for _, sg := range t.signers {
		delegates[sg.identity] = true
	}
	for _, input := range l.inputs {
		obj := st.objects[input]
		owner := obj.owner
		if identityAuthorised(st, owner, t.signers) {
			continue
		}
		var found *mandate
		for _, mid := range st.mandateOrder {
			m := st.mandates[mid]
			if m.principal == owner && delegates[m.delegate] && !st.revoked[m.id] && hasTransfer(m) {
				found = m
				break
			}
		}
		if found == nil {
			return rej("NoAuthority", "no signer is owner "+owner+" or a delegate")
		}
		if !identityAuthorised(st, found.delegate, t.signers) {
			return rej("UntrustedDevice", "delegate device not trusted")
		}
		spent := spentMap[found.id]
		if spent == nil {
			spent = new(big.Int)
		}
		for _, o := range l.outputs {
			if o.to == owner {
				continue
			}
			denied := evaluate(found, permTransfer, owner, found.delegate, obj.asset, o.amount, o.to, t.domain, t.timestamp, spent)
			if denied != "" {
				return rej("MandateDenied", "mandate denied: "+denied)
			}
			spent = new(big.Int).Add(spent, o.amount)
		}
		spentMap[found.id] = spent
	}
	return nil
}

// exchange is an atomic two-sided swap; both legs commit or fail together.
func exchange(st *state, next *state, t *tx, body *txBody) error {
	if len(body.legA.inputs) == 0 || len(body.legB.inputs) == 0 {
		return rej("EmptyTransfer", "an exchange has two legs, each with at least one input")
	}
	assetA, err := resolveLeg(st, t, body.legA)
	if err != nil {
		return err
	}
	assetB, err := resolveLeg(st, t, body.legB)
	if err != nil {
		return err
	}
	spentMap := map[string]*big.Int{}
	for k, v := range st.mandateSpent {
		spentMap[k] = v
	}
	if err := authoriseLeg(st, t, body.legA, spentMap); err != nil {
		return err
	}
	if err := authoriseLeg(st, t, body.legB, spentMap); err != nil {
		return err
	}
	for _, id := range body.legA.inputs {
		if o, ok := next.objects[id]; ok {
			o.state = 1
		}
	}
	for _, id := range body.legB.inputs {
		if o, ok := next.objects[id]; ok {
			o.state = 1
		}
	}
	txid := txIDOf(t)
	index := uint64(0)
	for _, o := range body.legA.outputs {
		oid := objectID(assetA, o.amount, o.to, txid, index)
		next.objects[oid] = &object{asset: assetA, amount: o.amount, owner: o.to, state: 0, createdBy: txid, index: index}
		index++
	}
	for _, o := range body.legB.outputs {
		oid := objectID(assetB, o.amount, o.to, txid, index)
		next.objects[oid] = &object{asset: assetB, amount: o.amount, owner: o.to, state: 0, createdBy: txid, index: index}
		index++
	}
	next.mandateSpent = spentMap
	return nil
}

// lease grants a time-bounded right of use over ONE object to a lessee. The
// object is encumbered for the term by a lock whose holder is the lessee, so
// the lessee -- not the owner -- is the one who may release it early (INV-13).
// Every gate that consults the object's lock refuses it while the lease is
// active. The term is mandatory and must lie in the future. Supply is unchanged.
func lease(st *state, next *state, t *tx, body *txBody) error {
	obj, ok := st.objects[body.object]
	if !ok {
		return rej("ObjectNotFound", "object "+body.object+" missing")
	}
	// This model carries no per-object domain (as in transfer/consume): the
	// object belongs to the state's domain, checked once in apply.
	if obj.state != 0 {
		return rej("DoubleSpend", "object "+body.object+" already spent")
	}
	if obj.lock != nil {
		l, ok := st.locks[*obj.lock]
		active := !ok || l.expiresAt == nil || t.timestamp < *l.expiresAt
		if active {
			return rej("ObjectLocked", "object "+body.object+" is already encumbered")
		}
	}
	owner := obj.owner
	if !identityAuthorised(st, owner, t.signers) {
		return rej("NoAuthority", "only the owner may lease its object")
	}
	if _, ok := st.identities[body.lessee]; !ok {
		return rej("UnknownIdentity", "unknown lessee")
	}
	if body.lessee == owner {
		return rej("LeaseToOwner", "a lease must name a counterparty other than the owner")
	}
	if body.expiresAt <= t.timestamp {
		return rej("LeaseExpired", "a lease's term must be in the future")
	}
	leaseIDv := lockID([]string{body.object}, body.lessee, "lease", t.nonce)
	expiresAt := body.expiresAt
	next.locks[leaseIDv] = &lockSnap{objects: []string{body.object}, holder: body.lessee, reason: "lease", expiresAt: &expiresAt}
	if o, ok := next.objects[body.object]; ok {
		lv := leaseIDv
		o.lock = &lv
	}
	return nil
}

// pledge encumbers ONE object as collateral in favour of a pledgee. It has no
// term at all: unlike a lease, a pledge does not lapse with time, so the object
// stays encumbered until the pledgee releases it (INV-13). The owner alone may
// place the pledge and the pledgee must be a known counterparty other than the
// owner. The engine records it as a lock whose holder is the pledgee, so every
// gate that consults the object's lock refuses it while the pledge is active.
// Ownership and supply are unchanged by a pledge.
func pledge(st *state, next *state, t *tx, body *txBody) error {
	obj, ok := st.objects[body.object]
	if !ok {
		return rej("ObjectNotFound", "object "+body.object+" missing")
	}
	// This model carries no per-object domain (as in transfer/consume/lease):
	// the object belongs to the state's domain, checked once in apply.
	if obj.state != 0 {
		return rej("DoubleSpend", "object "+body.object+" already spent")
	}
	if obj.lock != nil {
		l, ok := st.locks[*obj.lock]
		active := !ok || l.expiresAt == nil || t.timestamp < *l.expiresAt
		if active {
			return rej("ObjectLocked", "object "+body.object+" is already encumbered")
		}
	}
	owner := obj.owner
	if !identityAuthorised(st, owner, t.signers) {
		return rej("NoAuthority", "only the owner may pledge its object")
	}
	if _, ok := st.identities[body.pledgee]; !ok {
		return rej("UnknownIdentity", "unknown pledgee")
	}
	if body.pledgee == owner {
		return rej("PledgeToOwner", "a pledge must name a counterparty other than the owner")
	}
	pledgeIDv := lockID([]string{body.object}, body.pledgee, "pledge", t.nonce)
	next.locks[pledgeIDv] = &lockSnap{objects: []string{body.object}, holder: body.pledgee, reason: "pledge", expiresAt: nil}
	if o, ok := next.objects[body.object]; ok {
		lv := pledgeIDv
		o.lock = &lv
	}
	return nil
}

// lend moves POSSESSION for a term: the owner hands the object to a borrower,
// who may spend it (unlike a LEASE, which only encumbers without moving value,
// or a PLEDGE, which does not move anything). What the engine records is the
// OBLIGATION owed to the lender -- a loan entry {object, lender, borrower, due}.
// It is the owner's act, the borrower must be a known counterparty other than
// the owner, and the due date must be in the future. At most one loan per
// object; a borrower with a loan past its due date may not borrow again. The
// loan is discharged when the object comes home to the lender by a transfer (see
// transfer). Supply is unchanged: a loan creates no objects and spends none, it
// only moves value between two balances.
func lend(st *state, next *state, t *tx, body *txBody) error {
	obj, ok := st.objects[body.object]
	if !ok {
		return rej("ObjectNotFound", "object "+body.object+" missing")
	}
	// This model carries no per-object domain (as in transfer/consume/lease/
	// pledge): the object belongs to the state's domain, checked once in apply.
	if obj.state != 0 {
		return rej("DoubleSpend", "object "+body.object+" already spent")
	}
	if obj.lock != nil {
		l, ok := st.locks[*obj.lock]
		active := !ok || l.expiresAt == nil || t.timestamp < *l.expiresAt
		if active {
			return rej("ObjectLocked", "object "+body.object+" already encumbered")
		}
	}
	for _, loan := range st.loans {
		if loan.object == body.object {
			return rej("ObjectOnLoan", "the object is already on loan")
		}
	}
	owner := obj.owner
	if !identityAuthorised(st, owner, t.signers) {
		return rej("NoAuthority", "only the owner may lend its object")
	}
	if _, ok := st.identities[body.borrower]; !ok {
		return rej("UnknownIdentity", "unknown borrower")
	}
	if body.borrower == owner {
		return rej("LendToOwner", "a loan must name a counterparty other than the owner")
	}
	if body.due <= t.timestamp {
		return rej("LoanDue", "a loan's due date must be in the future")
	}
	for _, loan := range st.loans {
		if loan.borrower == body.borrower && loan.due <= t.timestamp {
			return rej("BorrowerInDefault", "the borrower has an outstanding loan past its due date")
		}
	}
	if o, ok := next.objects[body.object]; ok {
		o.owner = body.borrower
	}
	next.loans[body.object] = &loanSnap{object: body.object, lender: owner, borrower: body.borrower, due: body.due}
	return nil
}

// attest records a signed statement an identity publishes about a known
// identity. The digest it carries is opaque to the engine, so an attestation is
// a statement, not value: nothing here moves value, changes ownership or
// touches supply. The attester must be a known identity and one of the signers
// (the attester may attest about itself), the subject must be a known identity,
// and the same (attester, subject, digest) triple may be recorded only once. The
// record is keyed by an id derived from the triple (see attestationIDOf).
func attest(st *state, next *state, t *tx, body *txBody) error {
	if _, ok := st.identities[body.attester]; !ok {
		return rej("UnknownIdentity", "unknown attester")
	}
	if _, ok := st.identities[body.subject]; !ok {
		return rej("UnknownIdentity", "unknown subject")
	}
	if !identityAuthorised(st, body.attester, t.signers) {
		return rej("NoAuthority", "only the attester may attest")
	}
	attestationIDv := attestationIDOf(body.attester, body.subject, body.digest)
	if _, ok := st.attestations[attestationIDv]; ok {
		return rej("AttestationExists", "this attestation is already recorded")
	}
	next.attestations[attestationIDv] = &attestationSnap{id: attestationIDv, attester: body.attester, subject: body.subject, digest: body.digest}
	return nil
}

// prove presents an attestation that is ALREADY recorded, so the presentation
// enters the signed history. It is the attester's act, and it CHANGES NOTHING:
// unlike attest (which writes the registry entry), prove inserts nothing,
// deletes nothing and mutates no value -- it reads the registry, checks the
// presenter, and returns without touching `next`. Repeating it is therefore
// both legal and idempotent; the only trace is the transaction itself (its id
// in the applied set and the sequence number), which the runner records for
// every accepted transaction.
func prove(st *state, next *state, t *tx, body *txBody) error {
	record, ok := st.attestations[body.attestation]
	if !ok {
		return rej("AttestationNotFound", "the attestation is not recorded")
	}
	if !identityAuthorised(st, record.attester, t.signers) {
		return rej("NoAuthority", "only the attester may prove")
	}
	// PROVE has NO effect on the state at all: unlike ATTEST it records no
	// registry entry, moves no value and can be repeated as often as the
	// attester likes. Return without touching `next`.
	return nil
}

// redeem returns a claim to its issuer. It is a two-sided discharge: the holder
// surrenders (the Redeem right) and the issuer honours the claim, so BOTH must
// sign -- the one rule that distinguishes it from BURN (issuer only) and CONSUME
// (owner only). The class must name an issuer; one class and one owner per
// redemption; the covered objects become spent, so the supply falls.
func redeem(st *state, next *state, t *tx, body *txBody) error {
	resolved, err := resolveDestroyable(st, t, body.objects)
	if err != nil {
		return err
	}
	asset := ""
	haveAsset := false
	owner := ""
	haveOwner := false
	for _, obj := range resolved {
		if !haveAsset {
			asset = obj.asset
			haveAsset = true
		} else if asset != obj.asset {
			return rej("AssetClassMismatch", "a redemption may only cover one asset class")
		}
		if !haveOwner {
			owner = obj.owner
			haveOwner = true
		} else if owner != obj.owner {
			return rej("UnauthorizedRedemption", "a redemption may only cover one owner")
		}
	}
	cls, ok := st.assets[asset]
	if !ok {
		return rej("UnknownAsset", "asset "+asset+" unknown")
	}
	if cls.issuer == nil {
		return rej("UnauthorizedRedemption", "asset has no issuer")
	}
	if !identityAuthorised(st, owner, t.signers) {
		return rej("UnauthorizedRedemption", "only the owner may surrender this claim")
	}
	if !identityAuthorised(st, *cls.issuer, t.signers) {
		return rej("UnauthorizedRedemption", "only the issuer may honour this claim")
	}
	for _, id := range body.objects {
		if o, ok := next.objects[id]; ok {
			o.state = 1
		}
	}
	return nil
}

// --------------------------------------------------------------------------
// Vector runners
// --------------------------------------------------------------------------

type caseResult struct {
	ID     string  `json:"id"`
	Ok     bool    `json:"ok"`
	Detail *string `json:"detail"`
}

type outcome struct {
	passed  bool
	results []caseResult
}

type encCase struct {
	ID           string `json:"id"`
	Value        node   `json:"value"`
	CanonicalHex string `json:"canonical_hex"`
}

type encFile struct {
	Kind  string    `json:"kind"`
	Cases []encCase `json:"cases"`
}

func runEncoding(raw []byte) *outcome {
	var f encFile
	if err := json.Unmarshal(raw, &f); err != nil {
		return &outcome{passed: false, results: []caseResult{{ID: "parse", Ok: false, Detail: strptr(err.Error())}}}
	}
	results := []caseResult{}
	allOk := true
	for _, c := range f.Cases {
		ok := true
		var detail *string
		func() {
			defer func() {
				if r := recover(); r != nil {
					ok = false
					detail = strptr(fmt.Sprintf("%v", r))
				}
			}()
			cv, err := nodeToCbor(c.Value)
			if err != nil {
				ok = false
				detail = strptr(err.Error())
				return
			}
			e := &encoder{}
			encodeValue(e, cv)
			produced := toHex(e.buf)
			if produced != c.CanonicalHex {
				ok = false
				detail = strptr(fmt.Sprintf("encoded %s, expected %s", produced, c.CanonicalHex))
				return
			}
			if err := decodeValue(hx(c.CanonicalHex)); err != nil {
				ok = false
				detail = strptr(err.Error())
			}
		}()
		if !ok {
			allOk = false
		}
		results = append(results, caseResult{ID: c.ID, Ok: ok, Detail: detail})
	}
	return &outcome{passed: allOk, results: results}
}

type rejCase struct {
	ID           string `json:"id"`
	CanonicalHex string `json:"canonical_hex"`
	Reason       string `json:"reason"`
}

type rejFile struct {
	Kind  string    `json:"kind"`
	Cases []rejCase `json:"cases"`
}

func runRejections(raw []byte) *outcome {
	var f rejFile
	if err := json.Unmarshal(raw, &f); err != nil {
		return &outcome{passed: false, results: []caseResult{{ID: "parse", Ok: false, Detail: strptr(err.Error())}}}
	}
	results := []caseResult{}
	allOk := true
	for _, c := range f.Cases {
		ok := true
		var detail *string
		func() {
			defer func() {
				if r := recover(); r != nil {
					// A panic here is a refusal, which is the expected outcome.
					ok = true
				}
			}()
			if err := decodeValue(hx(c.CanonicalHex)); err == nil {
				ok = false
				detail = strptr("decoded, but must be refused")
			}
		}()
		if !ok {
			allOk = false
		}
		results = append(results, caseResult{ID: c.ID, Ok: ok, Detail: detail})
	}
	return &outcome{passed: allOk, results: results}
}

// --------------------------------------------------------------------------
// Scenario runner
// --------------------------------------------------------------------------

type assetDef struct {
	Name     string  `json:"name"`
	Symbol   string  `json:"symbol"`
	Decimals *int    `json:"decimals"`
	Issuer   *string `json:"issuer"`
}

type signerDef struct {
	Identity string `json:"identity"`
	Device   string `json:"device"`
}

type refDef struct {
	Op    string `json:"op"`
	Index int    `json:"index"`
}

// proveRef is how a prove op names the attestation it presents: either a
// reference to an earlier attest op (Op) or a literal 64-char hex id (ID).
type proveRef struct {
	Op string `json:"op"`
	ID string `json:"id"`
}

type legDef struct {
	Inputs  []refDef `json:"inputs"`
	Outputs []outDef `json:"outputs"`
}

type outDef struct {
	To     string          `json:"to"`
	Amount json.RawMessage `json:"amount"`
}

type expectOp struct {
	Ok   *bool   `json:"ok"`
	Code *string `json:"code"`
}

type opDef struct {
	ID string `json:"id"`
	Op string `json:"op"`

	Name    string      `json:"name"`
	Devices []string    `json:"devices"`
	Signers []signerDef `json:"signers"`
	Expect  *expectOp   `json:"expect"`

	Asset  string          `json:"asset"`
	To     string          `json:"to"`
	Amount json.RawMessage `json:"amount"`

	Inputs  []refDef `json:"inputs"`
	Outputs []outDef `json:"outputs"`

	Principal   string          `json:"principal"`
	Delegate    string          `json:"delegate"`
	Permissions []string        `json:"permissions"`
	Limit       json.RawMessage `json:"limit"`
	ExpiresAt   *uint64         `json:"expires_at"`
	Delegatable *bool           `json:"delegatable"`

	Objects []refDef `json:"objects"`
	Reason  string   `json:"reason"`

	LegA *legDef `json:"leg_a"`
	LegB *legDef `json:"leg_b"`

	Object   *refDef `json:"object"`
	Lessee   string  `json:"lessee"`
	Pledgee  string  `json:"pledgee"`
	Borrower string  `json:"borrower"`
	Due      uint64  `json:"due"`

	Attester string `json:"attester"`
	Subject  string `json:"subject"`
	Digest   string `json:"digest"`

	Attestation *proveRef `json:"attestation"`
	Lock        *proveRef `json:"lock"`
	Mandate     *proveRef `json:"mandate"`

	ViaRecovery      *bool    `json:"via_recovery"`
	SignatureInvalid []string `json:"signature_invalid"`
}

type expectDef struct {
	Final map[string]json.RawMessage `json:"final"`
	Total json.RawMessage            `json:"total"`
}

type scenarioFile struct {
	Kind   string     `json:"kind"`
	ID     string     `json:"id"`
	Assets []assetDef `json:"assets"`
	Ops    []opDef    `json:"ops"`
	Expect expectDef  `json:"expect"`
}

var permCode = map[string]uint64{
	"Transfer":      permTransfer,
	"Issue":         permIssue,
	"Delegate":      permDelegate,
	"RevokeMandate": permRevokeMandate,
	"BindIdentity":  permBindIdentity,
	"Lock":          permLock,
	"Unlock":        permUnlock,
}

type refOut struct {
	amount *big.Int
	to     string
}

type refEntry struct {
	asset string
	outs  []refOut
	txID  string
}

func runScenario(raw []byte) *outcome {
	var f scenarioFile
	if err := json.Unmarshal(raw, &f); err != nil {
		return &outcome{passed: false, results: []caseResult{{ID: "parse", Ok: false, Detail: strptr(err.Error())}}}
	}

	results := []caseResult{}
	allOk := true
	push := func(id string, ok bool, detail *string) {
		if !ok {
			allOk = false
		}
		results = append(results, caseResult{ID: id, Ok: ok, Detail: detail})
	}

	domain := toHex(sha256b([]byte("UVO/scenario/domain/" + f.ID)))
	chain := toHex(sha256b([]byte("UVO/scenario/chain/" + f.ID)))
	st := newState(domain)
	entities := map[string]string{}
	nameToAsset := map[string]string{}

	for _, a := range f.Assets {
		var issuer *string
		if a.Issuer != nil {
			v := entityOf(*a.Issuer)
			issuer = &v
		}
		symbol := a.Symbol
		if symbol == "" {
			symbol = a.Name
		}
		decimals := 0
		if a.Decimals != nil {
			decimals = *a.Decimals
		}
		classID := assetID(symbol, decimals, issuer, domain)
		nameToAsset[a.Name] = classID
		st.assets[classID] = &assetSnap{id: classID, issuer: issuer}
	}

	ensure := func(name string) string {
		if v, ok := entities[name]; ok {
			return v
		}
		v := entityOf(name)
		entities[name] = v
		return v
	}
	deviceName := func(names []string) []string {
		out := make([]string, len(names))
		for i, n := range names {
			out[i] = deviceOf(n)
		}
		return out
	}
	deviceNameOne := func(n string) string { return deviceOf(n) }

	refs := map[string]refEntry{}
	attested := map[string]string{}
	locks := map[string]string{}
	mandated := map[string]string{}
	var clock uint64

	for _, op := range f.Ops {
		clock++
		opID := op.ID
		expectOk := true
		var expectCode *string
		if op.Expect != nil {
			if op.Expect.Ok != nil {
				expectOk = *op.Expect.Ok
			}
			expectCode = op.Expect.Code
		}
		invalid := map[string]bool{}
		for _, d := range op.SignatureInvalid {
			invalid[d] = true
		}

		var body *txBody
		var created *refEntry
		var provedAttestation string
		var lockCreated, mandateCreated string
		buildErr := func() error {
			switch op.Op {
			case "identity", "identity_update":
				viaRecovery := op.ViaRecovery != nil && *op.ViaRecovery
				body = &txBody{kind: "BindIdentity", identity: ensure(op.Name), root: rootOf(op.Name), devices: deviceName(op.Devices), viaRecovery: viaRecovery}
			case "issue":
				assetIDv, ok := nameToAsset[op.Asset]
				if !ok {
					return fmt.Errorf("unknown asset %s", op.Asset)
				}
				to := ensure(op.To)
				amount, err := parseBig(op.Amount)
				if err != nil {
					return err
				}
				created = &refEntry{asset: assetIDv, outs: []refOut{{amount: amount, to: to}}}
				body = &txBody{kind: "Issue", asset: assetIDv, to: to, amount: amount}
			case "transfer":
				inputs := []string{}
				asset := ""
				haveAsset := false
				for _, ref := range op.Inputs {
					r, ok := refs[ref.Op]
					if !ok {
						return fmt.Errorf("unknown op ref %s", ref.Op)
					}
					ro := r.outs[ref.Index]
					asset = r.asset
					haveAsset = true
					inputs = append(inputs, objectID(r.asset, ro.amount, ro.to, r.txID, uint64(ref.Index)))
				}
				outputs := make([]output, 0, len(op.Outputs))
				outs := make([]refOut, 0, len(op.Outputs))
				for _, o := range op.Outputs {
					amt, err := parseBig(o.Amount)
					if err != nil {
						return err
					}
					to := ensure(o.To)
					outputs = append(outputs, output{to: to, amount: amt})
					outs = append(outs, refOut{amount: amt, to: to})
				}
				if haveAsset {
					created = &refEntry{asset: asset, outs: outs}
				}
				body = &txBody{kind: "Transfer", inputs: inputs, outputs: outputs, memo: nil}
			case "delegate":
				perms := op.Permissions
				if perms == nil {
					perms = []string{"Transfer"}
				}
				permissions := make([]uint64, 0, len(perms))
				for _, p := range perms {
					permissions = append(permissions, permCode[p])
				}
				limit, err := parseBig(op.Limit)
				if err != nil {
					return err
				}
				var assetPtr *string
				if op.Asset != "" {
					v := nameToAsset[op.Asset]
					assetPtr = &v
				}
				delegatable := op.Delegatable != nil && *op.Delegatable
				m := &mandate{
					principal:   ensure(op.Principal),
					delegate:    ensure(op.Delegate),
					permissions: permissions,
					limit:       limit,
					asset:       assetPtr,
					domain:      domain,
					recipients:  recipient{kind: "any"},
					validFrom:   0,
					expiresAt:   op.ExpiresAt,
					nonce:       clock,
					delegatable: delegatable,
					parent:      nil,
				}
				m.id = mandateIDOf(m)
				mandateCreated = m.id
				body = &txBody{kind: "Delegate", mandate: m}
			case "lock":
				objects := make([]string, 0, len(op.Objects))
				holder := ""
				for _, ref := range op.Objects {
					r, ok := refs[ref.Op]
					if !ok {
						return fmt.Errorf("unknown op ref %s", ref.Op)
					}
					ro := r.outs[ref.Index]
					if holder == "" {
						holder = ro.to
					}
					objects = append(objects, objectID(r.asset, ro.amount, ro.to, r.txID, uint64(ref.Index)))
				}
				reason := op.Reason
				if reason == "" {
					reason = "lock"
				}
				body = &txBody{kind: "Lock", objects: objects, lockReason: reason, lockExpires: nil}
				if holder != "" {
					lockCreated = lockID(objects, holder, reason, clock)
				}
			case "burn", "consume", "redeem":
				objects := make([]string, 0, len(op.Objects))
				for _, ref := range op.Objects {
					r, ok := refs[ref.Op]
					if !ok {
						return fmt.Errorf("unknown op ref %s", ref.Op)
					}
					ro := r.outs[ref.Index]
					objects = append(objects, objectID(r.asset, ro.amount, ro.to, r.txID, uint64(ref.Index)))
				}
				kind := "Burn"
				if op.Op == "consume" {
					kind = "Consume"
				} else if op.Op == "redeem" {
					kind = "Redeem"
				}
				body = &txBody{kind: kind, objects: objects}
			case "exchange":
				buildLeg := func(spec *legDef) (leg, error) {
					var l leg
					if spec != nil {
						for _, ref := range spec.Inputs {
							r, ok := refs[ref.Op]
							if !ok {
								return leg{}, fmt.Errorf("unknown op ref %s", ref.Op)
							}
							ro := r.outs[ref.Index]
							l.inputs = append(l.inputs, objectID(r.asset, ro.amount, ro.to, r.txID, uint64(ref.Index)))
						}
						for _, o := range spec.Outputs {
							amt, err := parseBig(o.Amount)
							if err != nil {
								return leg{}, err
							}
							l.outputs = append(l.outputs, output{to: ensure(o.To), amount: amt})
						}
					}
					return l, nil
				}
				legA, err := buildLeg(op.LegA)
				if err != nil {
					return err
				}
				legB, err := buildLeg(op.LegB)
				if err != nil {
					return err
				}
				body = &txBody{kind: "Exchange", legA: legA, legB: legB}
			case "lease":
				if op.Object == nil {
					return fmt.Errorf("lease requires an object reference")
				}
				r, ok := refs[op.Object.Op]
				if !ok {
					return fmt.Errorf("unknown op ref %s", op.Object.Op)
				}
				ro := r.outs[op.Object.Index]
				objectIDv := objectID(r.asset, ro.amount, ro.to, r.txID, uint64(op.Object.Index))
				expiresAt := uint64(0)
				if op.ExpiresAt != nil {
					expiresAt = *op.ExpiresAt
				}
				lessee := ensure(op.Lessee)
				body = &txBody{kind: "Lease", object: objectIDv, lessee: lessee, expiresAt: expiresAt}
				lockCreated = lockID([]string{objectIDv}, lessee, "lease", clock)
			case "pledge":
				if op.Object == nil {
					return fmt.Errorf("pledge requires an object reference")
				}
				r, ok := refs[op.Object.Op]
				if !ok {
					return fmt.Errorf("unknown op ref %s", op.Object.Op)
				}
				ro := r.outs[op.Object.Index]
				objectIDv := objectID(r.asset, ro.amount, ro.to, r.txID, uint64(op.Object.Index))
				pledgee := ensure(op.Pledgee)
				body = &txBody{kind: "Pledge", object: objectIDv, pledgee: pledgee}
				lockCreated = lockID([]string{objectIDv}, pledgee, "pledge", clock)
			case "lend":
				if op.Object == nil {
					return fmt.Errorf("lend requires an object reference")
				}
				r, ok := refs[op.Object.Op]
				if !ok {
					return fmt.Errorf("unknown op ref %s", op.Object.Op)
				}
				ro := r.outs[op.Object.Index]
				objectIDv := objectID(r.asset, ro.amount, ro.to, r.txID, uint64(op.Object.Index))
				body = &txBody{kind: "Lend", object: objectIDv, borrower: ensure(op.Borrower), due: op.Due}
			case "attest":
				attester := ensure(op.Attester)
				subject := ensure(op.Subject)
				body = &txBody{kind: "Attest", attester: attester, subject: subject, digest: op.Digest}
				provedAttestation = attestationIDOf(attester, subject, op.Digest)
			case "prove":
				if op.Attestation == nil {
					return fmt.Errorf("prove requires an attestation reference")
				}
				id := op.Attestation.ID
				if id == "" {
					found, ok := attested[op.Attestation.Op]
					if !ok {
						return fmt.Errorf("unknown attestation reference %s", op.Attestation.Op)
					}
					id = found
				}
				body = &txBody{kind: "Prove", attestation: id}
			case "unlock":
				if op.Lock == nil {
					return fmt.Errorf("unlock requires a lock reference")
				}
				id := op.Lock.ID
				if id == "" {
					found, ok := locks[op.Lock.Op]
					if !ok {
						return fmt.Errorf("unknown lock reference %s", op.Lock.Op)
					}
					id = found
				}
				body = &txBody{kind: "Unlock", lock: id}
			case "revoke_mandate":
				if op.Mandate == nil {
					return fmt.Errorf("revoke_mandate requires a mandate reference")
				}
				id := op.Mandate.ID
				if id == "" {
					found, ok := mandated[op.Mandate.Op]
					if !ok {
						return fmt.Errorf("unknown mandate reference %s", op.Mandate.Op)
					}
					id = found
				}
				body = &txBody{kind: "RevokeMandate", mandateID: id}
			default:
				return fmt.Errorf("unknown op %s", op.Op)
			}
			return nil
		}()
		if buildErr != nil {
			push(opID, false, strptr(buildErr.Error()))
			continue
		}

		signers := make([]signer, len(op.Signers))
		auth := map[string]bool{}
		for i, s := range op.Signers {
			signers[i] = signer{identity: ensure(s.Identity), device: deviceNameOne(s.Device)}
			if !invalid[s.Device] {
				auth[signers[i].identity+":"+signers[i].device] = true
			}
		}

		t := &tx{domain: domain, chain: chain, timestamp: clock, nonce: clock, body: body, signers: signers}
		id32 := txIDOf(t)

		accepted := false
		code := ""
		nxt, err := apply(st, t, auth)
		if err == nil {
			st = nxt
			accepted = true
		} else if rr, ok := err.(*rejection); ok {
			code = rr.code
		} else {
			push(opID, false, strptr("implementation error: "+err.Error()))
			continue
		}

		if accepted && created != nil {
			entry := *created
			entry.txID = id32
			refs[opID] = entry
		}
		if accepted && provedAttestation != "" {
			attested[opID] = provedAttestation
		}
		if accepted && lockCreated != "" {
			locks[opID] = lockCreated
		}
		if accepted && mandateCreated != "" {
			mandated[opID] = mandateCreated
		}

		switch {
		case expectOk && accepted:
			push(opID, true, nil)
		case !expectOk && !accepted && (expectCode == nil || *expectCode == code):
			push(opID, true, nil)
		case !expectOk && accepted:
			push(opID, false, strptr("expected a rejection but was accepted"))
		default:
			got := "accept"
			if !accepted {
				got = code
			}
			want := "accept"
			if !expectOk {
				if expectCode != nil {
					want = *expectCode
				} else {
					want = "reject"
				}
			}
			push(opID, false, strptr(fmt.Sprintf("expected %s, got %s", want, got)))
		}
	}

	for name, expRaw := range f.Expect.Final {
		expected, err := parseBig(expRaw)
		if err != nil {
			push("balance:"+name, false, strptr(err.Error()))
			continue
		}
		identity := entityOf(name)
		total := new(big.Int)
		for classID := range st.assets {
			total.Add(total, st.balanceOf(identity, classID))
		}
		if total.Cmp(expected) == 0 {
			push("balance:"+name, true, nil)
		} else {
			push("balance:"+name, false, strptr(fmt.Sprintf("expected %s, got %s", expected.String(), total.String())))
		}
	}
	if len(f.Expect.Total) > 0 {
		expected, err := parseBig(f.Expect.Total)
		if err != nil {
			push("supply:total", false, strptr(err.Error()))
		} else {
			total := new(big.Int)
			for classID := range st.assets {
				total.Add(total, st.totalSupply(classID))
			}
			if total.Cmp(expected) == 0 {
				push("supply:total", true, nil)
			} else {
				push("supply:total", false, strptr(fmt.Sprintf("expected %s, got %s", expected.String(), total.String())))
			}
		}
	}

	return &outcome{passed: allOk, results: results}
}

func strptr(s string) *string { return &s }

// --------------------------------------------------------------------------
// Entry point
// --------------------------------------------------------------------------

type verdict struct {
	Impl    string       `json:"impl"`
	File    string       `json:"file"`
	Kind    string       `json:"kind"`
	Passed  bool         `json:"passed"`
	Results []caseResult `json:"results"`
}

func main() {
	if len(os.Args) < 2 {
		fmt.Fprintln(os.Stderr, "usage: independent-go <vector-file>")
		os.Exit(2)
	}
	file := os.Args[1]
	raw, err := os.ReadFile(file)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(2)
	}
	var head struct {
		Kind string `json:"kind"`
	}
	if err := json.Unmarshal(raw, &head); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(2)
	}

	var out *outcome
	switch head.Kind {
	case "encoding":
		out = runEncoding(raw)
	case "rejections":
		out = runRejections(raw)
	case "scenario":
		out = runScenario(raw)
	default:
		fmt.Fprintf(os.Stderr, "unknown kind %q\n", head.Kind)
		os.Exit(2)
	}

	line, err := json.Marshal(verdict{Impl: "independent-go", File: file, Kind: head.Kind, Passed: out.passed, Results: out.results})
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(2)
	}
	// Write the JSON verdict, then set the exit code. os.Stdout writes go
	// straight to the file descriptor (no language-level buffer), so the line
	// is flushed before os.Exit; the harness parses the last line of stdout.
	os.Stdout.Write(append(line, '\n'))

	if out.passed {
		os.Exit(0)
	}
	os.Exit(1)
}
