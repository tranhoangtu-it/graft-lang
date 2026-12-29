package main

import (
	"bufio"
	"fmt"
	"math/big"
	"os"
	"strings"
)

type parser struct {
	s       string
	i       int
	bad     bool
	divZero bool
}

func (p *parser) peek() byte {
	for p.i < len(p.s) && p.s[p.i] == ' ' {
		p.i++
	}
	if p.i < len(p.s) {
		return p.s[p.i]
	}
	return 0
}

func (p *parser) expr() *big.Rat {
	v := p.term()
	for !p.bad {
		op := p.peek()
		if op != '+' && op != '-' {
			break
		}
		p.i++
		w := p.term()
		if op == '+' {
			v = new(big.Rat).Add(v, w)
		} else {
			v = new(big.Rat).Sub(v, w)
		}
	}
	return v
}

func (p *parser) term() *big.Rat {
	v := p.unary()
	for !p.bad {
		op := p.peek()
		if op != '*' && op != '/' {
			break
		}
		p.i++
		w := p.unary()
		switch {
		case op == '*':
			v = new(big.Rat).Mul(v, w)
		case w.Sign() == 0:
			p.divZero = true
			v = new(big.Rat)
		default:
			v = new(big.Rat).Quo(v, w)
		}
	}
	return v
}

func (p *parser) unary() *big.Rat {
	c := p.peek()
	switch {
	case c == '-':
		p.i++
		return new(big.Rat).Neg(p.unary())
	case c == '(':
		p.i++
		v := p.expr()
		if p.peek() != ')' {
			p.bad = true
		} else {
			p.i++
		}
		return v
	case c >= '0' && c <= '9':
		start := p.i
		for p.i < len(p.s) && p.s[p.i] >= '0' && p.s[p.i] <= '9' {
			p.i++
		}
		n, _ := new(big.Int).SetString(p.s[start:p.i], 10)
		return new(big.Rat).SetInt(n)
	}
	p.bad = true
	return new(big.Rat)
}

func main() {
	in := bufio.NewReader(os.Stdin)
	for {
		line, err := in.ReadString('\n')
		if line == "" && err != nil {
			break
		}
		p := &parser{s: strings.TrimRight(line, "\r\n")}
		v := p.expr()
		p.peek()
		switch {
		case p.bad || p.i < len(p.s):
			fmt.Println("syntax error")
		case p.divZero:
			fmt.Println("division by zero")
		default:
			fmt.Println(v.RatString())
		}
	}
}
