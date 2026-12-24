import XCTest

/// The settings sheet.
final class SettingsUITests: LanguageUITestCase {
    static let voiceSourceLicenceName: String = "Creative Commons Attribution 4.0 International"
    static let voiceSourceDatasetUrl: String = "https://huggingface.co/datasets/google/fleurs-r"

    func testSettingsShowTheVoiceCreditsWithTheLicenceAndTheSource() throws {
        XCTAssertTrue(app.buttons["unit-\(Self.practicedUnitId)"].waitForExistence(timeout: 20))

        app.buttons["settings"].firstMatch.tap()

        XCTAssertTrue(app.links[Self.voiceSourceLicenceName].waitForExistence(timeout: 10))
        XCTAssertTrue(app.links[Self.voiceSourceDatasetUrl].exists)
        app.swipeUp()
        saveScreenshot("30-settings-voice-credits")
    }
}
