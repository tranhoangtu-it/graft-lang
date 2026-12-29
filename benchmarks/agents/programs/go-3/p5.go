package main

import (
	"fmt"
	"math/big"
)

func main() {
	var n int64
	fmt.Scan(&n)
	f, sum := big.NewInt(1), big.NewInt(0)
	for i := int64(1); i <= n; i++ {
		f.Mul(f, big.NewInt(i))
		sum.Add(sum, f)
	}
	s := sum.String()
	digits := 0
	for _, c := range s {
		digits += int(c - '0')
	}
	fmt.Println(len(s), digits)
}
