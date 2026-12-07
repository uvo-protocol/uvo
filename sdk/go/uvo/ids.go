package uvo

import (
	"crypto/sha256"
	"encoding/binary"
	"math/big"
)

// Domain separators fixed by the specification. Every hash is prefixed with the
// purpose it serves, so an id can never be confused with one derived for
// another structure.
const (
	// DomainAssetClass tags an asset-class id.
	DomainAssetClass = "UVO/1.0 asset-class"
	// DomainObject tags an object (unspent output) id.
	DomainObject = "UVO/1.0 object"
	// DomainLock tags a lock id.
	DomainLock = "UVO/1.0 lock"
)

// TaggedHash computes
//
//	sha256( u64be(len(domain)) || domain
//	        || for each part: u64be(len(part)) || part )
//
// where u64be is an 8-byte big-endian unsigned integer and len is a byte length.
// Prefixing every segment with its length makes the concatenation unambiguous:
// no two distinct argument lists can produce the same pre-image.
func TaggedHash(domain string, parts ...[]byte) [32]byte {
	h := sha256.New()
	var lenBuf [8]byte
	db := []byte(domain)
	binary.BigEndian.PutUint64(lenBuf[:], uint64(len(db)))
	h.Write(lenBuf[:])
	h.Write(db)
	for _, p := range parts {
		binary.BigEndian.PutUint64(lenBuf[:], uint64(len(p)))
		h.Write(lenBuf[:])
		h.Write(p)
	}
	var out [32]byte
	copy(out[:], h.Sum(nil))
	return out
}

// AssetClassID derives an asset-class id from its symbol, its number of decimal
// places, a 32-byte issuer id (all zero for an issuerless class) and the 32-byte
// domain id the class belongs to.
func AssetClassID(symbol string, decimals uint8, issuer [32]byte, domain [32]byte) [32]byte {
	return TaggedHash(DomainAssetClass,
		[]byte(symbol),
		[]byte{decimals},
		issuer[:],
		domain[:],
	)
}

// ObjectID derives the id of an unspent output from its asset class, the
// amount, the owner, the id of the transaction that created it and its index
// within that transaction. The amount is the low 128 bits, big-endian.
func ObjectID(asset [32]byte, amount *big.Int, owner [32]byte, createdBy [32]byte, index uint32) [32]byte {
	var idx [4]byte
	binary.BigEndian.PutUint32(idx[:], index)
	return TaggedHash(DomainObject,
		asset[:],
		u128be(amount),
		owner[:],
		createdBy[:],
		idx[:],
	)
}

// LockID derives a lock id from the locked object ids, the holder, a reason
// string and a nonce.
func LockID(objects [][32]byte, holder [32]byte, reason string, nonce uint64) [32]byte {
	parts := make([][]byte, 0, len(objects)+3)
	for i := range objects {
		parts = append(parts, objects[i][:])
	}
	parts = append(parts, holder[:], []byte(reason), u64be(nonce))
	return TaggedHash(DomainLock, parts...)
}

// u64be encodes a 64-bit unsigned integer big-endian.
func u64be(v uint64) []byte {
	b := make([]byte, 8)
	binary.BigEndian.PutUint64(b, v)
	return b
}

// u128be encodes the low 128 bits of a non-negative integer big-endian. A nil
// value encodes as sixteen zero bytes.
func u128be(v *big.Int) []byte {
	out := make([]byte, 16)
	t := new(big.Int)
	if v != nil {
		t.Set(v)
	}
	mask := big.NewInt(0xff)
	for i := 15; i >= 0; i-- {
		out[i] = byte(new(big.Int).And(t, mask).Uint64())
		t.Rsh(t, 8)
	}
	return out
}
