/// A bearer credential. Its text is never printed or reflected; only the HTTP adapter reads it.
public struct AccessToken: Sendable, Equatable, CustomStringConvertible,
    CustomDebugStringConvertible, CustomReflectable
{
    public static let maxLength = 4_096

    private let value: String

    /// Accepts RFC 6750 token68 characters only, so CR, LF, spaces and quotes never reach a header.
    public init(_ raw: String) throws(DomainError) {
        guard (1...Self.maxLength).contains(raw.utf8.count), raw.utf8.allSatisfy(Self.isToken68Byte)
        else {
            throw .invalidToken
        }
        value = raw
    }

    public var bearerValue: String { value }

    public var description: String { "AccessToken(redacted)" }
    public var debugDescription: String { description }
    public var customMirror: Mirror { Mirror(self, children: [], displayStyle: .struct) }

    private static func isToken68Byte(_ byte: UInt8) -> Bool {
        switch byte {
        case UInt8(ascii: "a")...UInt8(ascii: "z"), UInt8(ascii: "A")...UInt8(ascii: "Z"),
            UInt8(ascii: "0")...UInt8(ascii: "9"):
            true
        case UInt8(ascii: "-"), UInt8(ascii: "."), UInt8(ascii: "_"), UInt8(ascii: "~"),
            UInt8(ascii: "+"), UInt8(ascii: "/"), UInt8(ascii: "="):
            true
        default:
            false
        }
    }
}
