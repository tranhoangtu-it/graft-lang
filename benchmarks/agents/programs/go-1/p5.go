package main

import (
	"fmt"
	"math/big"
)

func main() {
	var n int
	fmt.Scan(&n)
	f, s := big.NewInt(1), new(big.Int)
	for i := 1; i <= n; i++ {
		f.Mul(f, big.NewInt(int64(i)))
		s.Add(s, f)
	}
	text := s.String()
	sum := 0
	for _, c := range text {
		sum += int(c - '0')
	}
	fmt.Println(len(text), sum)
}
