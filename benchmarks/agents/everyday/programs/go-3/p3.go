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

func (a net) has(x uint32) bool {
	return a.n == 0 || (x^a.addr)>>(32-a.n) == 0
}

type rule struct {
	action, proto string
	src, dst      net
	lo, hi        int
	hits          int
}

func atoi(s string) int {
	v, _ := strconv.Atoi(s)
	return v
}

func addr(s string) uint32 {
	var x uint32
	for _, p := range strings.Split(s, ".") {
		x = x<<8 | uint32(atoi(p))
	}
	return x
}

func parseNet(s string) net {
	if s == "any" {
		return net{}
	}
	a, n, _ := strings.Cut(s, "/")
	return net{addr(a), atoi(n)}
}

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Split(bufio.ScanWords)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	next := func() string { sc.Scan(); return sc.Text() }
	r := atoi(next())
	p := atoi(next())
	def := next()
	rules := make([]rule, r)
	for i := range rules {
		x := &rules[i]
		x.action = next()
		x.proto = next()
		x.src = parseNet(next())
		x.dst = parseNet(next())
		s := next()
		if s == "any" {
			x.lo, x.hi = 0, 65535
		} else {
			a, b, ok := strings.Cut(s, "-")
			x.lo = atoi(a)
			x.hi = x.lo
			if ok {
				x.hi = atoi(b)
			}
		}
	}
	for ; p > 0; p-- {
		proto := next()
		s := addr(next())
		d := addr(next())
		port := atoi(next())
		found := false
		for i := range rules {
			x := &rules[i]
			if (x.proto == "any" || x.proto == proto) && port >= x.lo && port <= x.hi && x.src.has(s) && x.dst.has(d) {
				x.hits++
				fmt.Fprintf(out, "%s %d\n", x.action, i+1)
				found = true
				break
			}
		}
		if !found {
			fmt.Fprintf(out, "%s default\n", def)
		}
	}
	inside := func(j, i net) bool { return i.n <= j.n && i.has(j.addr) }
	for j, y := range rules {
		fmt.Fprintf(out, "rule %d hits %d", j+1, y.hits)
		for i := 0; i < j; i++ {
			x := rules[i]
			if (x.proto == "any" || x.proto == y.proto) && x.lo <= y.lo && y.hi <= x.hi && inside(y.src, x.src) && inside(y.dst, x.dst) {
				fmt.Fprintf(out, " covered %d", i+1)
				break
			}
		}
		fmt.Fprintln(out)
	}
}
