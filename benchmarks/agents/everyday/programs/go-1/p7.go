package main

import (
	"bufio"
	"fmt"
	"os"
	"regexp"
	"strconv"
	"strings"
)

// The pattern is checked and rewritten into the syntax of package regexp.
type parser struct {
	s   string
	i   int
	bad bool
	out strings.Builder
}

func (p *parser) peek() byte {
	if p.i < len(p.s) {
		return p.s[p.i]
	}
	return 0
}

func (p *parser) lit(c byte) {
	fmt.Fprintf(&p.out, `\x{%x}`, c)
}

func (p *parser) alt() {
	for !p.bad {
		for !p.bad && p.i < len(p.s) && p.s[p.i] != '|' && p.s[p.i] != ')' {
			p.item()
		}
		if p.i < len(p.s) && p.s[p.i] == '|' {
			p.out.WriteByte('|')
			p.i++
			continue
		}
		return
	}
}

func isQuant(c byte) bool {
	return c == '*' || c == '+' || c == '?'
}

func (p *parser) item() {
	c := p.s[p.i]
	p.i++
	anchor := false
	switch c {
	case '(':
		p.out.WriteString("(?:")
		p.alt()
		if p.peek() != ')' {
			p.bad = true
			return
		}
		p.i++
		p.out.WriteByte(')')
	case '[':
		p.class()
	case '\\':
		if p.i >= len(p.s) || !strings.ContainsRune(`\.[]()|*+?^$`, rune(p.s[p.i])) {
			p.bad = true
			return
		}
		p.lit(p.s[p.i])
		p.i++
	case '.':
		p.out.WriteByte('.')
	case '^', '$':
		p.out.WriteByte(c)
		anchor = true
	case ']', '*', '+', '?':
		p.bad = true
	default:
		p.lit(c)
	}
	if p.bad || p.i >= len(p.s) || !isQuant(p.s[p.i]) {
		return
	}
	if anchor {
		p.bad = true
		return
	}
	p.out.WriteByte(p.s[p.i])
	p.i++
	if p.i < len(p.s) && isQuant(p.s[p.i]) {
		p.bad = true
	}
}

func (p *parser) classChar() byte {
	if p.i >= len(p.s) {
		p.bad = true
		return 0
	}
	c := p.s[p.i]
	p.i++
	switch c {
	case ']', '-':
		p.bad = true
	case '\\':
		if p.i >= len(p.s) || !strings.ContainsRune(`\]-^`, rune(p.s[p.i])) {
			p.bad = true
			return 0
		}
		c = p.s[p.i]
		p.i++
	}
	return c
}

func (p *parser) class() {
	p.out.WriteByte('[')
	if p.peek() == '^' {
		p.out.WriteByte('^')
		p.i++
	}
	members := 0
	for !p.bad {
		if p.i >= len(p.s) {
			p.bad = true
			return
		}
		if p.s[p.i] == ']' {
			p.i++
			break
		}
		a := p.classChar()
		p.lit(a)
		if p.peek() == '-' {
			p.i++
			b := p.classChar()
			if p.bad || a > b {
				p.bad = true
				return
			}
			p.out.WriteByte('-')
			p.lit(b)
		}
		members++
	}
	if members == 0 {
		p.bad = true
	}
	p.out.WriteByte(']')
}

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Buffer(make([]byte, 1<<16), 1<<22)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	sc.Scan()
	head := strings.Fields(sc.Text())
	np, _ := strconv.Atoi(head[0])
	nt, _ := strconv.Atoi(head[1])
	pats := make([]string, np)
	for i := range pats {
		sc.Scan()
		pats[i] = sc.Text()
	}
	text := make([]string, nt)
	for i := range text {
		sc.Scan()
		text[i] = sc.Text()
	}
	for _, s := range pats {
		p := &parser{s: s}
		p.out.WriteString("(?s)")
		p.alt()
		if p.bad || p.i < len(s) {
			fmt.Fprintln(out, "bad")
			continue
		}
		re := regexp.MustCompile(p.out.String())
		re.Longest()
		m, l, col, n := 0, 0, 0, 0
		for i, line := range text {
			loc := re.FindStringIndex(line)
			if loc == nil {
				continue
			}
			m++
			if m == 1 {
				l, col, n = i+1, loc[0]+1, loc[1]-loc[0]
			}
		}
		if m == 0 {
			fmt.Fprintln(out, 0)
		} else {
			fmt.Fprintln(out, m, l, col, n)
		}
	}
}
