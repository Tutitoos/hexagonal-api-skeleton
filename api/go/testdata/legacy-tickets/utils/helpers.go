package utils

import (
	"strconv"
	"time"
)

func ParseID(s string) uint {
	n, _ := strconv.Atoi(s)
	return uint(n)
}

func Now() time.Time { return time.Now() }
