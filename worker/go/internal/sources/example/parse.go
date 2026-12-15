package example

import (
	"encoding/json"
	"errors"
	"fmt"
	"strings"
)

type item struct {
	Code   string `json:"code"`
	Title  string `json:"title"`
	Status string `json:"status"`
}

// parseItem is pure: bytes in, normalized data out. Provider changes are absorbed here and
// pinned by testdata/, so a source breaking shows up in a test before it shows up in production.
func parseItem(body []byte, wantCode string) (map[string]string, error) {
	var parsed item
	if err := json.Unmarshal(body, &parsed); err != nil {
		return nil, errors.New("not valid JSON")
	}
	if !strings.EqualFold(parsed.Code, wantCode) {
		// An answer about another item must never be stored as this one's result.
		return nil, fmt.Errorf("response is for a different item")
	}
	if strings.TrimSpace(parsed.Title) == "" {
		return nil, errors.New("missing title")
	}
	return map[string]string{"code": strings.ToUpper(parsed.Code), "title": strings.TrimSpace(parsed.Title), "status": strings.ToLower(parsed.Status)}, nil
}
