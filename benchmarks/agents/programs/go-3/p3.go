package main

import "fmt"

type matrix [12][12]int64

var k int
var m int64

func mul(a, b *matrix) matrix {
	var r matrix
	for i := 0; i < k; i++ {
		for j := 0; j < k; j++ {
			s := int64(0)
			for t := 0; t < k; t++ {
				s = (s + a[i][t]*b[t][j]) % m
			}
			r[i][j] = s
		}
	}
	return r
}

func norm(v int64) int64 {
	return (v%m + m) % m
}

func main() {
	var n int64
	fmt.Scan(&k, &n, &m)
	var step, result matrix
	for j := 0; j < k; j++ {
		var c int64
		fmt.Scan(&c)
		step[0][j] = norm(c)
	}
	start := make([]int64, k)
	for i := range start {
		fmt.Scan(&start[i])
		start[i] = norm(start[i])
	}
	for i := 1; i < k; i++ {
		step[i][i-1] = norm(1)
	}
	for i := 0; i < k; i++ {
		result[i][i] = norm(1)
	}
	for e := n; e > 0; e >>= 1 {
		if e&1 == 1 {
			result = mul(&result, &step)
		}
		step = mul(&step, &step)
	}
	// state is (a(n+k-1), ..., a(n)), so a(n) is its last entry
	answer := int64(0)
	for j := 0; j < k; j++ {
		answer = (answer + result[k-1][j]*start[k-1-j]) % m
	}
	fmt.Println(answer)
}
