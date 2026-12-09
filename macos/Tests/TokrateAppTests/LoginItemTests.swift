import ServiceManagement
import XCTest
@testable import TokrateApp

final class LoginItemTests: XCTestCase {
    @MainActor
    func testDecliningLeavesAnUnregisteredAppOffAndAcceptingRegistersItOnce() {
        let service = TestLoginItemService()
        let item = LoginItem(service: service)

        XCTAssertNil(item.setEnabled(false))
        XCTAssertEqual(service.status, .notRegistered)
        XCTAssertEqual(service.registrations, 0)
        XCTAssertNil(item.setEnabled(true))
        XCTAssertNil(item.setEnabled(true))
        XCTAssertEqual(service.status, .enabled)
        XCTAssertEqual(service.registrations, 1)
        XCTAssertNil(item.setEnabled(false))
        XCTAssertEqual(service.status, .notRegistered)
    }

    @MainActor
    func testApprovalIsReportedWithoutReregistering() {
        let service = TestLoginItemService()
        service.registeredStatus = .requiresApproval
        let item = LoginItem(service: service)

        XCTAssertEqual(item.setEnabled(true), .approvalRequired)
        XCTAssertEqual(item.setEnabled(true), .approvalRequired)
        XCTAssertEqual(service.registrations, 1)
    }

    @MainActor
    func testFailedRegistrationIsReported() {
        let service = TestLoginItemService()
        service.shouldFailRegistration = true
        let item = LoginItem(service: service)

        XCTAssertEqual(item.setEnabled(true), .couldNotEnable)
        XCTAssertEqual(service.status, .notRegistered)
    }
}

@MainActor
private final class TestLoginItemService: LoginItemService {
    private(set) var registrations = 0
    var status: SMAppService.Status = .notRegistered
    var registeredStatus: SMAppService.Status = .enabled
    var shouldFailRegistration = false

    func register() throws {
        registrations += 1
        if shouldFailRegistration { throw CocoaError(.featureUnsupported) }
        status = registeredStatus
    }

    func unregister() {
        status = .notRegistered
    }
}
