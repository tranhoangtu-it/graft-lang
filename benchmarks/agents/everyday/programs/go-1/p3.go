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

func atoi(s string) int {
	v, _ := strconv.Atoi(s)
	return v
}

func addr(s string) uint32 {
	var v uint32
	for _, p := range strings.Split(s, ".") {
		v = v<<8 | uint32(atoi(p))
	}
	return v
}

func parseNet(s string) net {
	if s == "any" {
		return net{0, 0}
	}
	a, n, _ := strings.Cut(s, "/")
	return net{addr(a), atoi(n)}
}

func (m net) has(a uint32) bool {
	// A shift by 32 gives 0 in Go, so /0 holds every address.
	return (a^m.addr)>>(32-m.n) == 0
}

func (m net) covers(o net) bool {
	return m.n <= o.n && m.has(o.addr)
}

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Split(bufio.ScanWords)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	word := func() string {
		sc.Scan()
		return sc.Text()
	}
	r, p := atoi(word()), atoi(word())
	def := word()
	rules := make([]rule, r)
	for i := range rules {
		x := &rules[i]
		x.action, x.proto = word(), word()
		x.src = parseNet(word())
		x.dst = parseNet(word())
		s := word()
		if s == "any" {
			x.lo, x.hi = 0, 65535
		} else if a, b, ok := strings.Cut(s, "-"); ok {
			x.lo, x.hi = atoi(a), atoi(b)
		} else {
			x.lo = atoi(s)
			x.hi = x.lo
		}
	}
	hits := make([]int, r)
	for ; p > 0; p-- {
		proto := word()
		s := addr(word())
		d := addr(word())
		port := atoi(word())
		found := false
		for i := range rules {
			x := &rules[i]
			if (x.proto == "any" || x.proto == proto) && port >= x.lo && port <= x.hi && x.src.has(s) && x.dst.has(d) {
				hits[i]++
				fmt.Fprintln(out, x.action, i+1)
				found = true
				break
			}
		}
		if !found {
			fmt.Fprintln(out, def, "default")
		}
	}
	for j, y := range rules {
		fmt.Fprintf(out, "rule %d hits %d", j+1, hits[j])
		for i := 0; i < j; i++ {
			x := rules[i]
			if (x.proto == "any" || x.proto == y.proto) && x.lo <= y.lo && y.hi <= x.hi && x.src.covers(y.src) && x.dst.covers(y.dst) {
				fmt.Fprintf(out, " covered %d", i+1)
				break
			}
		}
		fmt.Fprintln(out)
	}
}
