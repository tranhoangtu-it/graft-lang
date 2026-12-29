package main

import "fmt"

func main() {
	var rows, cols int
	fmt.Scan(&rows, &cols)
	// bit j of the state: the cell of column j next in line is already taken.
	// Counts wrap modulo 2^64, which keeps the final answer exact.
	ways := make([]uint64, 1<<cols)
	ways[0] = 1
	board := make([]string, rows)
	for i := range board {
		fmt.Scan(&board[i])
	}
	for r := 0; r < rows; r++ {
		for c := 0; c < cols; c++ {
			next := make([]uint64, 1<<cols)
			bit := 1 << c
			for s, w := range ways {
				if w == 0 {
					continue
				}
				if s&bit != 0 {
					next[s^bit] += w
					continue
				}
				if board[r][c] == '#' {
					next[s] += w
					continue
				}
				if r+1 < rows && board[r+1][c] == '.' {
					next[s|bit] += w
				}
				if c+1 < cols && board[r][c+1] == '.' && s&(bit<<1) == 0 {
					next[s|bit<<1] += w
				}
			}
			ways = next
		}
	}
	fmt.Println(ways[0])
}
