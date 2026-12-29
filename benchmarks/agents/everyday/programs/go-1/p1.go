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
	word := func() (string, bool) {
		if !sc.Scan() {
			return "", false
		}
		return sc.Text(), true
	}
	num := func() int64 {
		s, _ := word()
		v, _ := strconv.ParseInt(s, 10, 64)
		return v
	}
	g, f, h, d := num(), num(), num(), num()
	in := map[string]int64{}
	var total int64
	for k := 1; ; k++ {
		ts, ok := word()
		if !ok {
			break
		}
		t, _ := strconv.ParseInt(ts, 10, 64)
		op, _ := word()
		p, _ := word()
		u, present := in[p]
		if (op == "in") == present {
			fmt.Fprintf(out, "error %d\n", k)
			continue
		}
		if op == "in" {
			in[p] = t
			continue
		}
		delete(in, p)
		s := t - u
		var fee int64
		if s > g {
			q := s / 1440
			r := s % 1440
			var c int64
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
	fmt.Fprintf(out, "total %d\ninside %d\n", total, len(in))
	keys := make([]string, 0, len(in))
	for p := range in {
		keys = append(keys, p)
	}
	sort.Strings(keys)
	for _, p := range keys {
		fmt.Fprintf(out, "%s %d\n", p, in[p])
	}
}
