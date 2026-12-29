package main

import (
	"bufio"
	"fmt"
	"io"
	"math/big"
	"os"
	"strings"
)

type parser struct {
	s            string
	pos          int
	bad, divZero bool
}

func (p *parser) peek() byte {
	for p.pos < len(p.s) && p.s[p.pos] == ' ' {
		p.pos++
	}
	if p.pos < len(p.s) {
		return p.s[p.pos]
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
		p.pos++
		w := p.term()
		if p.divZero {
			continue
		}
		if op == '+' {
			v.Add(v, w)
		} else {
			v.Sub(v, w)
		}
	}
	return v
}

func (p *parser) term() *big.Rat {
	v := p.factor()
	for !p.bad {
		op := p.peek()
		if op != '*' && op != '/' {
			break
		}
		p.pos++
		w := p.factor()
		if p.divZero {
			continue
		}
		if op == '*' {
			v.Mul(v, w)
		} else if w.Sign() == 0 {
			p.divZero = true
		} else {
			v.Quo(v, w)
		}
	}
	return v
}

func (p *parser) factor() *big.Rat {
	v := new(big.Rat)
	c := p.peek()
	switch {
	case c == '-':
		p.pos++
		return v.Neg(p.factor())
	case c == '(':
		p.pos++
		v = p.expr()
		if p.peek() != ')' {
			p.bad = true
		} else {
			p.pos++
		}
	case c >= '0' && c <= '9':
		start := p.pos
		for p.pos < len(p.s) && p.s[p.pos] >= '0' && p.s[p.pos] <= '9' {
			p.pos++
		}
		n, ok := new(big.Int).SetString(p.s[start:p.pos], 10)
		if !ok {
			p.bad = true
			return v
		}
		v.SetInt(n)
	default:
		p.bad = true
	}
	return v
}

func main() {
	in := bufio.NewReader(os.Stdin)
	for {
		line, err := in.ReadString('\n')
		if line != "" {
			p := &parser{s: strings.TrimRight(line, "\r\n")}
			v := p.expr()
			p.peek()
			switch {
			case p.bad || p.pos < len(p.s):
				fmt.Println("syntax error")
			case p.divZero:
				fmt.Println("division by zero")
			default:
				fmt.Println(v.RatString())
			}
		}
		if err == io.EOF || err != nil {
			return
		}
	}
}
