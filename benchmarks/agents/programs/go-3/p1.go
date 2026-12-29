package main

import "fmt"

func main() {
	var n int
	fmt.Scan(&n)
	count, run, best, bestStart := 0, 0, 0, 0
	for i := 1; i <= n; i++ {
		s := 0
		for v := i; v > 0; v /= 10 {
			s += v % 10
		}
		if i%s == 0 {
			count++
			run++
			if run > best {
				best = run
				bestStart = i - run + 1
			}
		} else {
			run = 0
		}
	}
	fmt.Println(count, best, bestStart)
}
