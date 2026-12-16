/// Blanks comments so rules only see code. Newlines are kept, so line numbers stay exact.
/// shortcut: a hand-written scanner, not a Swift parser; it handles line and nested block comments, plain,
/// multi-line and raw string literals, and nothing else. Upgrade to SwiftSyntax if rules need more.
enum SourceLexer {
    /// Comments and string contents become spaces. Use for rules that must ignore text inside strings.
    static func code(_ text: String) -> String {
        strip(text, keepStrings: false)
    }

    /// Only comments become spaces. Use for rules that look for literal values.
    static func codeAndStrings(_ text: String) -> String {
        strip(text, keepStrings: true)
    }

    private static func strip(_ text: String, keepStrings: Bool) -> String {
        let scalars = Array(text.unicodeScalars)
        var out = String.UnicodeScalarView()
        var i = 0
        while i < scalars.count {
            let current = scalars[i]
            let next = i + 1 < scalars.count ? scalars[i + 1] : nil
            if current == "/", next == "/" {
                while i < scalars.count, scalars[i] != "\n" {
                    blank(scalars[i], into: &out)
                    i += 1
                }
            } else if current == "/", next == "*" {
                i = copyBlockComment(scalars, from: i, into: &out)
            } else if current == "\"" || current == "#" {
                i = copyStringLiteral(scalars, from: i, keepStrings: keepStrings, into: &out)
            } else {
                out.append(current)
                i += 1
            }
        }
        return String(out)
    }

    /// Swift block comments nest. Returns the index after the outermost `*/`.
    private static func copyBlockComment(
        _ scalars: [Unicode.Scalar], from start: Int, into out: inout String.UnicodeScalarView
    ) -> Int {
        var i = start
        var depth = 0
        repeat {
            if scalars[i] == "/", i + 1 < scalars.count, scalars[i + 1] == "*" {
                depth += 1
                blank(scalars[i], into: &out)
                blank(scalars[i + 1], into: &out)
                i += 2
            } else if scalars[i] == "*", i + 1 < scalars.count, scalars[i + 1] == "/" {
                depth -= 1
                blank(scalars[i], into: &out)
                blank(scalars[i + 1], into: &out)
                i += 2
            } else {
                blank(scalars[i], into: &out)
                i += 1
            }
        } while depth > 0 && i < scalars.count
        return i
    }

    /// Copies `#…#"…"…"#` literals, or just the leading `#` run when no quote follows (`#if`, `#selector`).
    private static func copyStringLiteral(
        _ scalars: [Unicode.Scalar], from start: Int, keepStrings: Bool,
        into out: inout String.UnicodeScalarView
    ) -> Int {
        var i = start
        var hashes = 0
        while i < scalars.count, scalars[i] == "#" {
            hashes += 1
            out.append(scalars[i])
            i += 1
        }
        guard i < scalars.count, scalars[i] == "\"" else { return i }

        let multiline = i + 2 < scalars.count && scalars[i + 1] == "\"" && scalars[i + 2] == "\""
        let quotes = multiline ? 3 : 1
        let closing =
            Array(repeating: Unicode.Scalar("\""), count: quotes)
            + Array(repeating: Unicode.Scalar("#"), count: hashes)
        for _ in 0..<quotes {
            out.append(scalars[i])
            i += 1
        }
        while i < scalars.count {
            if matches(closing, at: i, in: scalars) {
                for offset in 0..<closing.count {
                    out.append(scalars[i + offset])
                }
                return i + closing.count
            }
            if hashes == 0, scalars[i] == "\\", i + 1 < scalars.count {
                emit(scalars[i], keep: keepStrings, into: &out)
                emit(scalars[i + 1], keep: keepStrings, into: &out)
                i += 2
            } else {
                emit(scalars[i], keep: keepStrings, into: &out)
                i += 1
            }
        }
        return i
    }

    private static func matches(
        _ pattern: [Unicode.Scalar], at index: Int, in scalars: [Unicode.Scalar]
    ) -> Bool {
        guard index + pattern.count <= scalars.count else { return false }
        return pattern.indices.allSatisfy { scalars[index + $0] == pattern[$0] }
    }

    private static func emit(
        _ scalar: Unicode.Scalar, keep: Bool, into out: inout String.UnicodeScalarView
    ) {
        if keep {
            out.append(scalar)
        } else {
            blank(scalar, into: &out)
        }
    }

    private static func blank(_ scalar: Unicode.Scalar, into out: inout String.UnicodeScalarView) {
        out.append(scalar == "\n" ? "\n" : " ")
    }
}
