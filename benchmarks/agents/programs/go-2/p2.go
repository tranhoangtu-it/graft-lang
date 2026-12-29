package main

import "fmt"

func main() {
	var n, a, b, c, d int64
	fmt.Scan(&n, &a, &b, &c, &d)
	cnt := make([]int64, n+1)
	for y := int64(1); y <= n; y++ {
		// numerators x with a/b < x/y < c/d, reduced or not
		cnt[y] = (y*c+d-1)/d - 1 - y*a/b
	}
	total := int64(0)
	for y := int64(1); y <= n; y++ {
		total += cnt[y]
		for m := 2 * y; m <= n; m += y {
			cnt[m] -= cnt[y]
		}
	}
	fmt.Println(total)
}
