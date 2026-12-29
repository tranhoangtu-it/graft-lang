package main

import (
	"bufio"
	"fmt"
	"os"
	"strconv"
	"strings"
)

type net struct {
	addr uint32
	n    int
}

type rule struct {
	action, proto string
	src, dst      net
	lo, hi        int
}

func mask(n int) uint32 {
	if n == 0 {
		return 0
	}
	return ^uint32(0) << (32 - n)
}

func num(s string) int { v, _ := strconv.Atoi(s); return v }

func addr(s string) uint32 {
	var v uint32
	for _, p := range strings.Split(s, ".") {
		v = v<<8 | uint32(num(p))
	}
	return v
}

func parseNet(s string) net {
	if s == "any" {
		return net{}
	}
	a, n, _ := strings.Cut(s, "/")
	l := num(n)
	return net{addr(a) & mask(l), l}
}

func (a net) has(x uint32) bool { return x&mask(a.n) == a.addr }
func (a net) covers(b net) bool { return a.n <= b.n && a.has(b.addr) }

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Split(bufio.ScanWords)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	word := func() string { sc.Scan(); return sc.Text() }
	R := num(word())
	P := num(word())
	X := word()
	rs := make([]rule, R)
	for i := range rs {
		r := &rs[i]
		r.action = word()
		r.proto = word()
		r.src = parseNet(word())
		r.dst = parseNet(word())
		p := word()
		if p == "any" {
			r.lo, r.hi = 0, 65535
		} else {
			a, b, ok := strings.Cut(p, "-")
			r.lo = num(a)
			r.hi = r.lo
			if ok {
				r.hi = num(b)
			}
		}
	}
	hits := make([]int, R)
	for k := 0; k < P; k++ {
		proto := word()
		s := addr(word())
		d := addr(word())
		port := num(word())
		found := false
		for i := range rs {
			r := &rs[i]
			if (r.proto == "any" || r.proto == proto) && port >= r.lo && port <= r.hi && r.src.has(s) && r.dst.has(d) {
				hits[i]++
				fmt.Fprintf(out, "%s %d\n", r.action, i+1)
				found = true
				break
			}
		}
		if !found {
			fmt.Fprintf(out, "%s default\n", X)
		}
	}
	for j := range rs {
		b := &rs[j]
		fmt.Fprintf(out, "rule %d hits %d", j+1, hits[j])
		for i := 0; i < j; i++ {
			a := &rs[i]
			if (a.proto == "any" || a.proto == b.proto) && a.lo <= b.lo && a.hi >= b.hi && a.src.covers(b.src) && a.dst.covers(b.dst) {
				fmt.Fprintf(out, " covered %d", i+1)
				break
			}
		}
		fmt.Fprintln(out)
	}
}
