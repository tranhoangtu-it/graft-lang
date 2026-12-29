package main

import (
	"bufio"
	"fmt"
	"math/bits"
	"os"
	"slices"
	"strings"
)

func mulmod(a, b, m uint64) uint64 {
	hi, lo := bits.Mul64(a, b)
	return bits.Rem64(hi, lo, m)
}

func isPrime(n uint64) bool {
	if n < 2 {
		return false
	}
	bases := []uint64{2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37}
	for _, p := range bases {
		if n%p == 0 {
			return n == p
		}
	}
	d, s := n-1, 0
	for d%2 == 0 {
		d /= 2
		s++
	}
next:
	for _, a := range bases {
		x, b := uint64(1), a
		for e := d; e > 0; e >>= 1 {
			if e&1 == 1 {
				x = mulmod(x, b, n)
			}
			b = mulmod(b, b, n)
		}
		if x == 1 || x == n-1 {
			continue
		}
		for i := 1; i < s; i++ {
			x = mulmod(x, x, n)
			if x == n-1 {
				continue next
			}
		}
		return false
	}
	return true
}

func gcd(a, b uint64) uint64 {
	for b != 0 {
		a, b = b, a%b
	}
	return a
}

func divisor(n uint64) uint64 {
	if n%2 == 0 {
		return 2
	}
	for c := uint64(1); ; c++ {
		x, y, d := uint64(2), uint64(2), uint64(1)
		f := func(v uint64) uint64 { return (mulmod(v, v, n) + c) % n }
		for d == 1 {
			x = f(x)
			y = f(f(y))
			diff := x - y
			if y > x {
				diff = y - x
			}
			d = gcd(diff, n)
		}
		if d != n {
			return d
		}
	}
}

func factor(n uint64, out *[]uint64) {
	if n == 1 {
		return
	}
	if isPrime(n) {
		*out = append(*out, n)
		return
	}
	d := divisor(n)
	factor(d, out)
	factor(n/d, out)
}

func main() {
	in := bufio.NewReader(os.Stdin)
	for {
		var n uint64
		if _, err := fmt.Fscan(in, &n); err != nil {
			return
		}
		var primes []uint64
		factor(n, &primes)
		slices.Sort(primes)
		var parts []string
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
