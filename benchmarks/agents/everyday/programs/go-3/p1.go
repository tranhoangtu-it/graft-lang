package main

import (
	"bufio"
	"fmt"
	"os"
	"sort"
	"strconv"
)

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Split(bufio.ScanWords)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	next := func() string { sc.Scan(); return sc.Text() }
	num := func(s string) int64 { v, _ := strconv.ParseInt(s, 10, 64); return v }
	g := num(next())
	f := num(next())
	h := num(next())
	d := num(next())
	inside := map[string]int64{}
	total := int64(0)
	for k := 1; sc.Scan(); k++ {
		t := num(sc.Text())
		op := next()
		p := next()
		u, ok := inside[p]
		if (op == "in") == ok {
			fmt.Fprintf(out, "error %d\n", k)
			continue
		}
		if op == "in" {
			inside[p] = t
			continue
		}
		delete(inside, p)
		s := t - u
		fee := int64(0)
		if s > g {
			q := s / 1440
			r := s - 1440*q
			c := int64(0)
			if r > 60 {
				c = f + h*((r-60+29)/30)
			} else if r >= 1 {
				c = f
			}
			fee = q*d + min(d, c)
		}
		total += fee
		fmt.Fprintf(out, "%s %d %d\n", p, s, fee)
	}
	fmt.Fprintf(out, "total %d\ninside %d\n", total, len(inside))
	keys := make([]string, 0, len(inside))
	for p := range inside {
		keys = append(keys, p)
	}
	sort.Strings(keys)
	for _, p := range keys {
		fmt.Fprintf(out, "%s %d\n", p, inside[p])
	}
}
