import XCTest
@testable import StudioKit

final class QuestionTests: XCTestCase {
    func testScopedBody() throws {
        var r = ReviewedRequest(instruction:"Why?",facts:"Frame 16",attachments:["Rule":"open"],image:nil,allowed:nil)
        let raw = try XCTUnwrap(JSONSerialization.jsonObject(with:r.body()) as? [String:Any])
        XCTAssertEqual(raw["store"] as? Bool, false)
        XCTAssertEqual((raw["tools"] as? [String])?.count,0)
        XCTAssertNil(raw["previous_response_id"])
        for forbidden in ["sk-abc123456789000", "/Users/example", "password = HIDDEN"] {
            r.attachments["Rule"] = forbidden
            XCTAssertThrowsError(try r.body())
        }
        XCTAssertThrowsError(try CodexConnection.decode(Data("{}".utf8)))
    }
    @MainActor
    func testCancelAndReconnect() async throws {
        let model = Conversation()
        let r = ReviewedRequest(instruction:"new",facts:"Door",attachments:[:],image:nil,allowed:nil)
        model.draft = "keep"
        model.key = "credential-marker"
        model.send(r) { _,_ in try? await Task.sleep(nanoseconds:50000000); return "cancelled-marker" }
        model.cancel()
        model.key = "new-credential"
        try await Task.sleep(nanoseconds:65000000)
        XCTAssertEqual(model.draft,"keep")
        XCTAssertEqual(model.reply,"")
        XCTAssertFalse(model.sending)
        model.send(r) { data,_ in
            XCTAssertFalse(String(decoding:data,as:UTF8.self).contains("marker"))
            return "new answer"
        }
        try await Task.sleep(nanoseconds:20000000)
        XCTAssertEqual(model.reply,"new answer")
    }
}
