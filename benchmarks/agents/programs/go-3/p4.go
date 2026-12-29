package main

import (
	"fmt"
	"math/big"
	"math/bits"
	"slices"
	"strings"
)

func mulmod(a, b, m uint64) uint64 {
	hi, lo := bits.Mul64(a, b)
	return bits.Rem64(hi, lo, m)
}

func gcd(a, b uint64) uint64 {
	for b != 0 {
		a, b = b, a%b
	}
	return a
}

// rho returns a proper divisor of the odd composite n.
func rho(n uint64) uint64 {
	for c := uint64(1); ; c++ {
		x, y, g := uint64(2), uint64(2), uint64(1)
		for g == 1 {
			x = (mulmod(x, x, n) + c) % n
			y = (mulmod(y, y, n) + c) % n
			y = (mulmod(y, y, n) + c) % n
			d := x - y
			if y > x {
				d = y - x
			}
			g = gcd(d, n)
		}
		if g != n {
			return g
		}
	}
}

func factor(n uint64, out *[]uint64) {
	if n == 1 {
		return
	}
	// ProbablyPrime is exact for numbers below 2^64
	if new(big.Int).SetUint64(n).ProbablyPrime(0) {
		*out = append(*out, n)
		return
	}
	d := rho(n)
	factor(d, out)
	factor(n/d, out)
}

func main() {
	var n uint64
	for {
		if _, err := fmt.Scan(&n); err != nil {
			return
		}
		primes := []uint64{}
		rest := n
		for p := uint64(2); p < 1000; p++ {
			for rest%p == 0 {
				primes = append(primes, p)
				rest /= p
			}
		}
		factor(rest, &primes)
		slices.Sort(primes)
		parts := []string{}
		for i := 0; i < len(primes); {
			j := i
			for j < len(primes) && primes[j] == primes[i] {
				j++
			}
			if j-i > 1 {
				parts = append(parts, fmt.Sprintf("%d^%d", primes[i], j-i))
			} else {
				parts = append(parts, fmt.Sprint(primes[i]))
			}
			i = j
		}
		fmt.Printf("%d = %s\n", n, strings.Join(parts, " * "))
	}
}
