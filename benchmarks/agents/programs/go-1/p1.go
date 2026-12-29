package main

import "fmt"

func main() {
	var n int
	fmt.Scan(&n)
	count, best, start, run := 0, 0, 0, 0
	var digits [10]int
	sum := 0
	for i := 1; i <= n; i++ {
		j := 0
		for digits[j] == 9 {
			digits[j] = 0
			sum -= 9
			j++
		}
		digits[j]++
		sum++
		if i%sum == 0 {
			count++
			run++
			if run > best {
				best = run
				start = i - run + 1
			}
		} else {
			run = 0
		}
	}
	fmt.Println(count, best, start)
}
