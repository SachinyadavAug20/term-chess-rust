package chess

import "testing"

func FuzzParseSquare(f *testing.F) {
	f.Add("e4")
	f.Add("a1")
	f.Add("h8")
	f.Add("zz")
	f.Fuzz(func(t *testing.T, s string) {
		_, _ = ParseSquare(s)
	})
}

func FuzzParseFEN(f *testing.F) {
	f.Add("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1")
	f.Add("")
	f.Fuzz(func(t *testing.T, s string) {
		_, _ = ParseFEN(s)
	})
}

func FuzzParseSAN(f *testing.F) {
	f.Add("e4")
	f.Add("Nf6")
	f.Add("Qxf7#")
	f.Add("O-O")
	f.Fuzz(func(t *testing.T, s string) {
		_, _ = NewGame().ParseSAN(s)
	})
}
