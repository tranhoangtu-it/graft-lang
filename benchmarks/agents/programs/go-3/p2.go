package main

import "fmt"

func main() {
	var n, a, b, c, d int64
	fmt.Scan(&n, &a, &b, &c, &d)
	f := make([]int64, n+1)
	for y := int64(1); y <= n; y++ {
		// numerators x with a/b < x/y < c/d, reduced or not
		f[y] = (c*y+d-1)/d - 1 - a*y/b
	}
	total := int64(0)
	for y := int64(1); y <= n; y++ {
		total += f[y]
		for m := 2 * y; m <= n; m += y {
			f[m] -= f[y]
		}
	}
	fmt.Println(total)
}
