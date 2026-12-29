package main

import "fmt"

func main() {
	var n int
	fmt.Scan(&n)
	count, run, best, start := 0, 0, 0, 0
	for i := 1; i <= n; i++ {
		s := 0
		for v := i; v > 0; v /= 10 {
			s += v % 10
		}
		if i%s != 0 {
			run = 0
			continue
		}
		count++
		run++
		if run > best {
			best, start = run, i-run+1
		}
	}
	fmt.Println(count, best, start)
}
