import ServiceManagement

@MainActor
protocol LoginItemService {
    var status: SMAppService.Status { get }
    func register() throws
    func unregister() throws
}

extension SMAppService: LoginItemService {}

@MainActor
struct LoginItem {
    enum Issue: Equatable {
        case approvalRequired
        case couldNotEnable
        case couldNotDisable

        var message: String {
            switch self {
            case .approvalRequired: "Allow Tokrate in System Settings to open it at login."
            case .couldNotEnable: "macOS couldn’t enable Open at Login."
            case .couldNotDisable: "macOS couldn’t disable Open at Login."
            }
        }
    }

    private let service: any LoginItemService

    init(service: any LoginItemService = SMAppService.mainApp) {
        self.service = service
    }

    var status: SMAppService.Status { service.status }

    func setEnabled(_ enabled: Bool) -> Issue? {
        let currentStatus = status
        if enabled && currentStatus == .requiresApproval { return .approvalRequired }
        guard enabled != (currentStatus == .enabled) else { return nil }
        do {
            if enabled { try service.register() } else { try service.unregister() }
        } catch {
            // macOS may still have reached the requested state or marked the app for approval.
        }
        let updatedStatus = status
        if enabled && updatedStatus == .requiresApproval { return .approvalRequired }
        guard enabled != (updatedStatus == .enabled) else { return nil }
        return enabled ? .couldNotEnable : .couldNotDisable
    }

    static func openSystemSettings() {
        SMAppService.openSystemSettingsLoginItems()
    }
}
