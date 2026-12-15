package main

import "testing"

func TestPricePattern(t *testing.T) {
	m := pricePattern.FindStringSubmatch(`<span class="price">12.50</span>`)
	if m == nil || m[1] != "12.50" {
		t.Fatalf("got %v", m)
	}
}
