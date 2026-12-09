import ServiceManagement
import SwiftUI

struct LaunchSettingsGroup: View {
    private let loginItem = LoginItem()
    @State private var status = SMAppService.mainApp.status
    @State private var issue: LoginItem.Issue?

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
                Text(LoginItem.Issue.approvalRequired.message)
                    .font(DashboardStyle.Typography.footnote)
                    .foregroundStyle(DashboardStyle.muted)
                Button("Open Login Items Settings…") {
                    LoginItem.openSystemSettings()
                }
                .buttonStyle(SecondaryButtonStyle())
            }

            if let issue, issue != .approvalRequired {
                Label(issue.message, systemImage: "exclamationmark.triangle")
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
        let currentStatus = loginItem.status
        if status != currentStatus { issue = nil }
        status = currentStatus
    }

    private func setOpenAtLogin(_ enabled: Bool) {
        refreshStatus()
        let alreadyRequiresApproval = status == .requiresApproval
        let result = loginItem.setEnabled(enabled)
        refreshStatus()
        issue = result
        if alreadyRequiresApproval && result == .approvalRequired {
            LoginItem.openSystemSettings()
        }
    }
}
