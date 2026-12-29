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
	word := func() string { sc.Scan(); return sc.Text() }
	num := func(s string) int64 { v, _ := strconv.ParseInt(s, 10, 64); return v }
	G := num(word())
	F := num(word())
	H := num(word())
	D := num(word())
	in := map[string]int64{}
	var total int64
	k := 0
	for sc.Scan() {
		t := num(sc.Text())
		op := word()
		p := word()
		k++
		u, ok := in[p]
		if (op == "in") == ok {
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
		if s > G {
			q := s / 1440
			r := s - 1440*q
			var c int64
			if r > 60 {
				c = F + H*((r-60+29)/30)
			} else if r >= 1 {
				c = F
			}
			fee = q*D + min(D, c)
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
