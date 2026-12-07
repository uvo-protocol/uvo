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

// VerifyVectors runs the two frozen vector files in dir — encoding.json and
// rejections.json — against this implementation. It returns whether every case
// passed, and one human-readable line per case.
//
// An encoding case passes when the encoder produces exactly the canonical bytes
// and those bytes decode back to the same value. A rejection case passes when
// the decoder refuses the given bytes.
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
	for _, c := range enc.Cases {
		value, err := nodeToValue(c.Value)
		if err != nil {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL encoding %s: value: %v", c.ID, err))
			continue
		}
		got, err := EncodeValue(value)
		if err != nil {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL encoding %s: encode: %v", c.ID, err))
			continue
		}
		if gotHex := hex.EncodeToString(got); gotHex != c.CanonicalHex {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL encoding %s: encoded %s, want %s", c.ID, gotHex, c.CanonicalHex))
			continue
		}
		canonical, err := hex.DecodeString(c.CanonicalHex)
		if err != nil {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL encoding %s: canonical_hex: %v", c.ID, err))
			continue
		}
		back, err := DecodeValue(canonical)
		if err != nil {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL encoding %s: decode back: %v", c.ID, err))
			continue
		}
		if !valueEqual(back, value) {
			ok = false
			messages = append(messages, fmt.Sprintf("FAIL encoding %s: round-trip mismatch", c.ID))
			continue
		}
		messages = append(messages, fmt.Sprintf("ok   encoding %s", c.ID))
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
