package main

import (
	"bufio"
	"fmt"
	"os"
	"strings"
)

type frac struct{ n, d int64 }

var (
	text         string
	pos          int
	bad, divZero bool
)

func gcd(a, b int64) int64 {
	if a < 0 {
		a = -a
	}
	for b != 0 {
		a, b = b, a%b
	}
	if a < 0 {
		return -a
	}
	return a
}

func make_(n, d int64) frac {
	if d < 0 {
		n, d = -n, -d
	}
	g := gcd(n, d)
	return frac{n / g, d / g}
}

func peek() byte {
	for pos < len(text) && text[pos] == ' ' {
		pos++
	}
	if pos < len(text) {
		return text[pos]
	}
	return 0
}

func apply(a, b frac, op byte) frac {
	if op == '/' && b.n == 0 {
		divZero = true
	}
	// once a division by zero is seen, only the syntax is still checked
	if divZero || bad {
		return frac{0, 1}
	}
	switch op {
	case '+':
		return make_(a.n*b.d+b.n*a.d, a.d*b.d)
	case '-':
		return make_(a.n*b.d-b.n*a.d, a.d*b.d)
	case '*':
		return make_(a.n*b.n, a.d*b.d)
	}
	return make_(a.n*b.d, a.d*b.n)
}

func expr() frac {
	v := term()
	for !bad && (peek() == '+' || peek() == '-') {
		op := text[pos]
		pos++
		v = apply(v, term(), op)
	}
	return v
}

func term() frac {
	v := factor()
	for !bad && (peek() == '*' || peek() == '/') {
		op := text[pos]
		pos++
		v = apply(v, factor(), op)
	}
	return v
}

func factor() frac {
	negative := false
	for peek() == '-' {
		negative = !negative
		pos++
	}
	v := frac{0, 1}
	c := peek()
	switch {
	case c == '(':
		pos++
		v = expr()
		if peek() == ')' {
			pos++
		} else {
			bad = true
		}
	case c >= '0' && c <= '9':
		x := int64(0)
		for pos < len(text) && text[pos] >= '0' && text[pos] <= '9' {
			x = x*10 + int64(text[pos]-'0')
			pos++
		}
		v = frac{x, 1}
	default:
		bad = true
	}
	if negative {
		v.n = -v.n
	}
	return v
}

func main() {
	in := bufio.NewReader(os.Stdin)
	for {
		line, err := in.ReadString('\n')
		if line == "" && err != nil {
			return
		}
		text = strings.TrimRight(line, "\r\n")
		pos, bad, divZero = 0, false, false
		v := expr()
		peek()
		switch {
		case bad || pos != len(text):
			fmt.Println("syntax error")
		case divZero:
			fmt.Println("division by zero")
		case v.d == 1:
			fmt.Println(v.n)
		default:
			fmt.Printf("%d/%d\n", v.n, v.d)
		}
	}
}
