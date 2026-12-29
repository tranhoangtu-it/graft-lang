package main

import "fmt"

var k int
var m int64

type matrix [12][12]int64

func mul(x, y *matrix) matrix {
	var r matrix
	for i := 0; i < k; i++ {
		for j := 0; j < k; j++ {
			s := int64(0)
			for t := 0; t < k; t++ {
				s = (s + x[i][t]*y[t][j]) % m
			}
			r[i][j] = s
		}
	}
	return r
}

func main() {
	var n int64
	fmt.Scan(&k, &n, &m)
	var step, result matrix
	for i := 0; i < k; i++ {
		var c int64
		fmt.Scan(&c)
		step[0][i] = (c%m + m) % m
	}
	a := make([]int64, k)
	for i := range a {
		fmt.Scan(&a[i])
		a[i] = (a[i]%m + m) % m
	}
	if n < int64(k) {
		fmt.Println(a[n])
		return
	}
	for i := 1; i < k; i++ {
		step[i][i-1] = 1 % m
	}
	for i := 0; i < k; i++ {
		result[i][i] = 1 % m
	}
	for e := n - int64(k) + 1; e > 0; e >>= 1 {
		if e&1 == 1 {
			result = mul(&result, &step)
		}
		step = mul(&step, &step)
	}
	s := int64(0)
	for i := 0; i < k; i++ {
		s = (s + result[0][i]*a[k-1-i]) % m
	}
	fmt.Println(s)
}
