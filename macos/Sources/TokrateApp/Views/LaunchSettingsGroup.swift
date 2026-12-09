import ServiceManagement
import SwiftUI

struct LaunchSettingsGroup: View {
    @State private var status = SMAppService.mainApp.status
    @State private var errorMessage: String?

    var body: some View {
        SettingsGroup(
            title: "Launch",
            footer: "Tokrate runs in the menu bar and starts monitoring whenever it opens. Local history keeps seven days of completed turns."
        ) {
            Toggle("Open at Login", isOn: Binding(
                get: { status == .enabled },
                set: setOpenAtLogin
            ))
            .toggleStyle(.switch)

            if status == .requiresApproval {
                Text("Allow Tokrate in System Settings to open it at login.")
                    .font(DashboardStyle.Typography.footnote)
                    .foregroundStyle(DashboardStyle.muted)
                Button("Open Login Items Settings…") {
                    SMAppService.openSystemSettingsLoginItems()
                }
                .buttonStyle(SecondaryButtonStyle())
            }

            if let errorMessage {
                Label(errorMessage, systemImage: "exclamationmark.triangle")
                    .font(DashboardStyle.Typography.footnote)
                    .foregroundStyle(DashboardStyle.warn)
            }
        }
        .onAppear { refreshStatus() }
        .onReceive(NotificationCenter.default.publisher(for: NSWindow.didBecomeKeyNotification)) { _ in
            refreshStatus()
        }
    }

    private func refreshStatus() {
        let currentStatus = SMAppService.mainApp.status
        if status != currentStatus { errorMessage = nil }
        status = currentStatus
    }

    private func setOpenAtLogin(_ enabled: Bool) {
        let service = SMAppService.mainApp
        refreshStatus()
        errorMessage = nil
        guard enabled != (status == .enabled) else { return }
        if status == .requiresApproval {
            SMAppService.openSystemSettingsLoginItems()
            return
        }

        do {
            if enabled { try service.register() } else { try service.unregister() }
            refreshStatus()
        } catch {
            refreshStatus()
            if status != .requiresApproval && enabled != (status == .enabled) {
                errorMessage = enabled
                    ? "macOS couldn’t enable Open at Login."
                    : "macOS couldn’t disable Open at Login."
            }
        }
    }
}
