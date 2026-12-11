// Command uvoharness is the conformance harness adapter for the Go SDK
// (github.com/uvo-protocol/uvo-sdk-go).
//
// The differential harness (conformance/harness/run.mjs) invokes each registered
// implementation ONCE PER VECTOR FILE and grades the LAST line of stdout as a
// single JSON object {passed, results:[{id, ok, detail}]}. The SDK's own runner
// (uvo.VerifyVectors) is directory-oriented and prints human-readable lines, so
// it cannot be registered directly. This adapter re-runs the SDK codec
// (uvo.EncodeValue / uvo.DecodeValue) over one file and emits the harness
// contract.
//
// It is registered for the "encoding" and "rejections" kinds only: the SDK is a
// codec binding, not an engine (see conformance/README.md).
//
// Usage: uvoharness <vector-file>
package main

import (
	"encoding/hex"
	"encoding/json"
	"fmt"
	"math/big"
	"os"
	"strings"

	"github.com/uvo-protocol/uvo-sdk-go/uvo"
)

type jsonNode struct {
	T string          `json:"t"`
	V json.RawMessage `json:"v"`
}

type jsonCase struct {
	ID           string   `json:"id"`
	Value        jsonNode `json:"value"`
	CanonicalHex string   `json:"canonical_hex"`
}

type vectorFile struct {
	Kind  string     `json:"kind"`
	Cases []jsonCase `json:"cases"`
}

type caseResult struct {
	ID     string  `json:"id"`
	OK     bool    `json:"ok"`
	Detail *string `json:"detail"`
}

type verdict struct {
	Impl    string       `json:"impl"`
	File    string       `json:"file"`
	Kind    string       `json:"kind"`
	Passed  bool         `json:"passed"`
	Results []caseResult `json:"results"`
}

func detailPtr(s string) *string { return &s }

// parseUint reads a JSON number or a JSON string as an arbitrary-precision
// integer (the vectors carry small uints as numbers and big quantities as
// strings).
func parseUint(raw json.RawMessage) (*big.Int, error) {
	s := strings.TrimSpace(string(raw))
	if strings.HasPrefix(s, "\"") {
		var str string
		if err := json.Unmarshal(raw, &str); err != nil {
			return nil, err
		}
		s = str
	}
	v := new(big.Int)
	if _, ok := v.SetString(s, 10); !ok {
		return nil, fmt.Errorf("bad integer %q", s)
	}
	return v, nil
}

// toValue converts one typed JSON vector value into the SDK's Value model.
func toValue(node jsonNode) (uvo.Value, error) {
	switch node.T {
	case "uint", "quantity":
		v, err := parseUint(node.V)
		if err != nil {
			return uvo.Value{}, err
		}
		return uvo.Value{Type: uvo.TypeUint, Uint: v}, nil
	case "bytes", "hash32":
		var s string
		if err := json.Unmarshal(node.V, &s); err != nil {
			return uvo.Value{}, err
		}
		b, err := hex.DecodeString(s)
		if err != nil {
			return uvo.Value{}, err
		}
		return uvo.Value{Type: uvo.TypeBytes, Bytes: b}, nil
	case "text":
		var s string
		if err := json.Unmarshal(node.V, &s); err != nil {
			return uvo.Value{}, err
		}
		return uvo.Value{Type: uvo.TypeText, Text: s}, nil
	case "bool":
		var b bool
		if err := json.Unmarshal(node.V, &b); err != nil {
			return uvo.Value{}, err
		}
		return uvo.Value{Type: uvo.TypeBool, Bool: b}, nil
	case "null":
		return uvo.Value{Type: uvo.TypeNull}, nil
	case "array":
		var items []jsonNode
		if err := json.Unmarshal(node.V, &items); err != nil {
			return uvo.Value{}, err
		}
		out := make([]uvo.Value, 0, len(items))
		for _, it := range items {
			v, err := toValue(it)
			if err != nil {
				return uvo.Value{}, err
			}
			out = append(out, v)
		}
		return uvo.Value{Type: uvo.TypeArray, Array: out}, nil
	case "map":
		var pairs [][]jsonNode
		if err := json.Unmarshal(node.V, &pairs); err != nil {
			return uvo.Value{}, err
		}
		out := make([]uvo.MapEntry, 0, len(pairs))
		for _, pair := range pairs {
			if len(pair) != 2 {
				return uvo.Value{}, fmt.Errorf("map entry is not a key/value pair")
			}
			k, err := toValue(pair[0])
			if err != nil {
				return uvo.Value{}, err
			}
			v, err := toValue(pair[1])
			if err != nil {
				return uvo.Value{}, err
			}
			out = append(out, uvo.MapEntry{Key: k, Value: v})
		}
		return uvo.Value{Type: uvo.TypeMap, Map: out}, nil
	default:
		return uvo.Value{}, fmt.Errorf("unknown vector node type %q", node.T)
	}
}

func verifyFile(document vectorFile) (bool, []caseResult, error) {
	switch document.Kind {
	case "encoding":
		results := make([]caseResult, 0, len(document.Cases))
		allOK := true
		for _, c := range document.Cases {
			id := c.ID
			if id == "" {
				id = "<unnamed>"
			}
			var err error
			value, verr := toValue(c.Value)
			if verr != nil {
				err = verr
			} else {
				var produced []byte
				produced, err = uvo.EncodeValue(value)
				if err == nil {
					expected := strings.ToLower(c.CanonicalHex)
					if hex.EncodeToString(produced) != expected {
						err = fmt.Errorf("produced %s, expected %s", hex.EncodeToString(produced), expected)
					} else {
						raw, derr := hex.DecodeString(expected)
						if derr != nil {
							err = derr
						} else if _, derr := uvo.DecodeValue(raw); derr != nil {
							err = derr
						}
					}
				}
			}
			ok := err == nil
			if !ok {
				allOK = false
			}
			var detail *string
			if err != nil {
				detail = detailPtr(err.Error())
			}
			results = append(results, caseResult{ID: id, OK: ok, Detail: detail})
		}
		return allOK, results, nil
	case "rejections":
		results := make([]caseResult, 0, len(document.Cases))
		allOK := true
		for _, c := range document.Cases {
			id := c.ID
			if id == "" {
				id = "<unnamed>"
			}
			ok := true
			var detail *string
			raw, err := hex.DecodeString(c.CanonicalHex)
			if err != nil {
				ok = false
				detail = detailPtr(fmt.Sprintf("bad hex: %v", err))
			} else if _, derr := uvo.DecodeValue(raw); derr == nil {
				ok = false
				detail = detailPtr("decoded, but must be refused")
			}
			if !ok {
				allOK = false
			}
			results = append(results, caseResult{ID: id, OK: ok, Detail: detail})
		}
		return allOK, results, nil
	default:
		return false, nil, fmt.Errorf("unsupported vector kind %q", document.Kind)
	}
}

func main() {
	if len(os.Args) < 2 {
		fmt.Fprintln(os.Stderr, "usage: uvoharness <vector-file>")
		os.Exit(2)
	}
	file := os.Args[1]
	raw, err := os.ReadFile(file)
	if err != nil {
		fmt.Fprintf(os.Stderr, "sdk-go harness: cannot read %s: %v\n", file, err)
		os.Exit(2)
	}
	var document vectorFile
	if err := json.Unmarshal(raw, &document); err != nil {
		fmt.Fprintf(os.Stderr, "sdk-go harness: cannot parse %s: %v\n", file, err)
		os.Exit(2)
	}
	passed, results, err := verifyFile(document)
	if err != nil {
		fmt.Fprintf(os.Stderr, "sdk-go harness: %v\n", err)
		os.Exit(2)
	}
	out, err := json.Marshal(verdict{Impl: "sdk-go", File: file, Kind: document.Kind, Passed: passed, Results: results})
	if err != nil {
		fmt.Fprintf(os.Stderr, "sdk-go harness: %v\n", err)
		os.Exit(2)
	}
	fmt.Println(string(out))
	if passed {
		os.Exit(0)
	}
	os.Exit(1)
}
