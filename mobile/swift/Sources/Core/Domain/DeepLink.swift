import Foundation

/// The only links the app acts on. Parsing is strict and yields an enum: a URL is never forwarded.
/// shortcut: a custom scheme with two routes and no universal links, move to associated domains before links are shared outside the app.
public enum DeepLink: Sendable, Equatable {
    case list
    case todo(id: UUID)

    public static let scheme = "todos://"
    public static let maxLength = 128

    /// Accepts `todos://list` and `todos://todo/<uuid>` only, lowercase, ASCII, no percent-encoding,
    /// no query, fragment, port, user info or trailing segments.
    public init?(_ raw: String) {
        guard raw.utf8.count <= Self.maxLength, raw.utf8.allSatisfy(Self.isRouteByte),
            raw.hasPrefix(Self.scheme)
        else {
            return nil
        }
        let segments = raw.dropFirst(Self.scheme.count).split(
            separator: "/", omittingEmptySubsequences: false)
        switch segments.count {
        case 1 where segments[0] == "list":
            self = .list
        case 2 where segments[0] == "todo":
            guard let id = UUID(uuidString: String(segments[1])) else { return nil }
            self = .todo(id: id)
        default:
            return nil
        }
    }

    private static func isRouteByte(_ byte: UInt8) -> Bool {
        switch byte {
        case UInt8(ascii: "a")...UInt8(ascii: "z"), UInt8(ascii: "0")...UInt8(ascii: "9"),
            UInt8(ascii: "A")...UInt8(ascii: "F"), UInt8(ascii: "-"), UInt8(ascii: "/"),
            UInt8(ascii: ":"):
            true
        default:
            false
        }
    }
}
