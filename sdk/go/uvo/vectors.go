package uvo

import (
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"math/big"
	"os"
	"path/filepath"
)

type encodingFile struct {
	Kind  string         `json:"kind"`
	Cases []encodingCase `json:"cases"`
}

type encodingCase struct {
	ID           string          `json:"id"`
	Value        json.RawMessage `json:"value"`
	CanonicalHex string          `json:"canonical_hex"`
}

type rejectionsFile struct {
	Kind  string          `json:"kind"`
	Cases []rejectionCase `json:"cases"`
}

type rejectionCase struct {
	ID           string `json:"id"`
	CanonicalHex string `json:"canonical_hex"`
	Reason       string `json:"reason"`
}

// jsonNode is one typed value in a vector file: a type tag t and a raw payload
// v whose JSON shape depends on t.
type jsonNode struct {
	T string          `json:"t"`
	V json.RawMessage `json:"v"`
}

// VerifyVectors runs the frozen vector files in dir against this implementation:
// encoding.json (value-level cases), encoding-bodies.json (the canonical TxBody
// maps whose hash is the transaction id, one per transaction instruction) and
// rejections.json. It returns whether every case passed, and one human-readable
// line per case.
//
// An encoding case passes when the encoder produces exactly the canonical bytes
// and those bytes decode back to the same value. A rejection case passes when
// the decoder refuses the given bytes.
//
// encoding.json and rejections.json are required. encoding-bodies.json is
// optional: when it is absent the runner still verifies the other two and says
// it skipped the bodies file, so a checkout without it is not a failure.
func VerifyVectors(dir string) (bool, []string) {
	var messages []string
	ok := true

	encRaw, err := os.ReadFile(filepath.Join(dir, "encoding.json"))
	if err != nil {
		return false, []string{fmt.Sprintf("FAIL read encoding.json: %v", err)}
	}
	var enc encodingFile
	if err := json.Unmarshal(encRaw, &enc); err != nil {
		return false, []string{fmt.Sprintf("FAIL parse encoding.json: %v", err)}
	}
	encOK, encMessages := verifyEncodingCases(enc.Cases, "encoding")
	messages = append(messages, encMessages...)
	ok = ok && encOK

	// encoding-bodies.json pins the canonical bytes of the TxBody maps whose
	// hash is the transaction id — the nine instructions added to UVO-0005,
	// kinds 7..15. It shares encoding.json's shape, so the same codec and the
	// same assertions apply. The file is optional.
	values := len(enc.Cases)
	bodies := 0
	bodyPath := filepath.Join(dir, "encoding-bodies.json")
	if _, statErr := os.Stat(bodyPath); statErr != nil {
		if os.IsNotExist(statErr) {
			messages = append(messages, fmt.Sprintf("skip encoding-bodies.json: not present in %s", dir))
		} else {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL read encoding-bodies.json: %v", statErr))
		}
	} else {
		bodyRaw, err := os.ReadFile(bodyPath)
		if err != nil {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL read encoding-bodies.json: %v", err))
		} else {
			var bodiesFile encodingFile
			if err := json.Unmarshal(bodyRaw, &bodiesFile); err != nil {
				ok = false
				messages = append(messages, fmt.Sprintf("FAIL parse encoding-bodies.json: %v", err))
			} else {
				bodyOK, bodyMessages := verifyEncodingCases(bodiesFile.Cases, "encoding-body")
				messages = append(messages, bodyMessages...)
				ok = ok && bodyOK
				bodies = len(bodiesFile.Cases)
			}
		}
	}

	rejRaw, err := os.ReadFile(filepath.Join(dir, "rejections.json"))
	if err != nil {
		return false, append(messages, fmt.Sprintf("FAIL read rejections.json: %v", err))
	}
	var rej rejectionsFile
	if err := json.Unmarshal(rejRaw, &rej); err != nil {
		return false, append(messages, fmt.Sprintf("FAIL parse rejections.json: %v", err))
	}
	for _, c := range rej.Cases {
		raw, err := hex.DecodeString(c.CanonicalHex)
		if err != nil {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL rejections %s: canonical_hex: %v", c.ID, err))
			continue
		}
		if _, err := DecodeValue(raw); err == nil {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL rejections %s: decoded, must be refused (%s)", c.ID, c.Reason))
			continue
		}
		messages = append(messages, fmt.Sprintf("ok   rejections %s", c.ID))
	}

	if ok {
		messages = append(messages, fmt.Sprintf(
			"PASS uvo-sdk-go: %d encoding cases (%d values + %d bodies) and %d rejections in %s",
			values+bodies, values, bodies, len(rej.Cases), dir))
	}

	return ok, messages
}

// verifyEncodingCases applies the encoding assertions to one file's cases: the
// value must encode to exactly its canonical bytes, and those bytes must decode
// back to the same value. label names the source file in each line so the
// value-level and body-level cases stay distinguishable.
func verifyEncodingCases(cases []encodingCase, label string) (bool, []string) {
	ok := true
	var messages []string
	for _, c := range cases {
		value, err := nodeToValue(c.Value)
		if err != nil {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL %s %s: value: %v", label, c.ID, err))
			continue
		}
		got, err := EncodeValue(value)
		if err != nil {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL %s %s: encode: %v", label, c.ID, err))
			continue
		}
		if gotHex := hex.EncodeToString(got); gotHex != c.CanonicalHex {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL %s %s: encoded %s, want %s", label, c.ID, gotHex, c.CanonicalHex))
			continue
		}
		canonical, err := hex.DecodeString(c.CanonicalHex)
		if err != nil {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL %s %s: canonical_hex: %v", label, c.ID, err))
			continue
		}
		back, err := DecodeValue(canonical)
		if err != nil {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL %s %s: decode back: %v", label, c.ID, err))
			continue
		}
		if !valueEqual(back, value) {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL %s %s: round-trip mismatch", label, c.ID))
			continue
		}
		messages = append(messages, fmt.Sprintf("ok   %s %s", label, c.ID))
	}
	return ok, messages
}

// nodeToValue converts a vector-file node into a Value.
func nodeToValue(raw json.RawMessage) (Value, error) {
	var n jsonNode
	if err := json.Unmarshal(raw, &n); err != nil {
		return Value{}, err
	}
	switch n.T {
	case "uint", "quantity":
		s, err := jsonIntString(n.V)
		if err != nil {
			return Value{}, err
		}
		i, ok := new(big.Int).SetString(s, 10)
		if !ok {
			return Value{}, fmt.Errorf("invalid integer %q", s)
		}
		return Value{Type: TypeUint, Uint: i}, nil
	case "bytes", "hash32":
		var h string
		if err := json.Unmarshal(n.V, &h); err != nil {
			return Value{}, err
		}
		b, err := hex.DecodeString(h)
		if err != nil {
			return Value{}, err
		}
		return Value{Type: TypeBytes, Bytes: b}, nil
	case "text":
		var s string
		if err := json.Unmarshal(n.V, &s); err != nil {
			return Value{}, err
		}
		return Value{Type: TypeText, Text: s}, nil
	case "bool":
		var b bool
		if err := json.Unmarshal(n.V, &b); err != nil {
			return Value{}, err
		}
		return Value{Type: TypeBool, Bool: b}, nil
	case "null":
		return Value{Type: TypeNull}, nil
	case "array":
		var items []json.RawMessage
		if err := json.Unmarshal(n.V, &items); err != nil {
			return Value{}, err
		}
		arr := make([]Value, 0, len(items))
		for _, it := range items {
			v, err := nodeToValue(it)
			if err != nil {
				return Value{}, err
			}
			arr = append(arr, v)
		}
		return Value{Type: TypeArray, Array: arr}, nil
	case "map":
		var rawPairs []json.RawMessage
		if err := json.Unmarshal(n.V, &rawPairs); err != nil {
			return Value{}, err
		}
		entries := make([]MapEntry, 0, len(rawPairs))
		for _, rp := range rawPairs {
			var kv []json.RawMessage
			if err := json.Unmarshal(rp, &kv); err != nil {
				return Value{}, err
			}
			if len(kv) != 2 {
				return Value{}, errors.New("map entry must be a key/value pair")
			}
			key, err := nodeToValue(kv[0])
			if err != nil {
				return Value{}, err
			}
			val, err := nodeToValue(kv[1])
			if err != nil {
				return Value{}, err
			}
			entries = append(entries, MapEntry{Key: key, Value: val})
		}
		return Value{Type: TypeMap, Map: entries}, nil
	}
	return Value{}, fmt.Errorf("unknown value type %q", n.T)
}

// jsonIntString returns the decimal text of a JSON number or a JSON string.
func jsonIntString(raw json.RawMessage) (string, error) {
	if len(raw) == 0 {
		return "", errors.New("missing integer")
	}
	if raw[0] == '"' {
		var s string
		if err := json.Unmarshal(raw, &s); err != nil {
			return "", err
		}
		return s, nil
	}
	return string(raw), nil
}
