import XCTest

@testable import LegacyNotes

class LegacyNotesTests: XCTestCase {
    func testNoteKeepsItsTitle() {
        let n = Note(id: "1", title: "milk", body: "2 liters", updatedAt: Date())
        XCTAssertEqual(n.title, "milk")
    }
}
