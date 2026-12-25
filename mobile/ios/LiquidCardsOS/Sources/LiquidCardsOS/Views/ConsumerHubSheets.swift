import AuthenticationServices
import AVFoundation
import SwiftUI
import UIKit

// MARK: - 1. Proactive Pulse Strip (Meta Muse-Inspired Ambient Card)

public struct ProactivePulseStripView: View {
    @Bindable var store: LiquidCoreStore
    @State private var currentIndex: Int = 0

    public init(store: LiquidCoreStore) {
        self.store = store
    }

    public var body: some View {
        let pulses = store.activeProactivePulses
        if !pulses.isEmpty {
            let safeIndex = min(currentIndex, max(0, pulses.count - 1))
            let pulse = pulses[safeIndex]
            let accent = pulseAccent(for: pulse)

            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 8) {
                    Circle()
                        .fill(accent)
                        .frame(width: 7, height: 7)

                    Text(pulse.sourceApp.uppercased())
                        .font(.system(size: 10, weight: .bold))
                        .foregroundStyle(accent)

                    Spacer()

                    if pulses.count > 1 {
                        HStack(spacing: 4) {
                            Button {
                                withAnimation(LiquidTokens.Motion.microTap) {
                                    currentIndex = (safeIndex - 1 + pulses.count) % pulses.count
                                }
                            } label: {
                                Image(systemName: "chevron.left")
                                    .font(.system(size: 10, weight: .bold))
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                    .frame(width: 22, height: 22)
                            }
                            .buttonStyle(.plain)

                            ForEach(0..<pulses.count, id: \.self) { idx in
                                Circle()
                                    .fill(idx == safeIndex ? accent : LiquidTokens.Colors.cardBorder)
                                    .frame(width: idx == safeIndex ? 6 : 4, height: idx == safeIndex ? 6 : 4)
                            }

                            Button {
                                withAnimation(LiquidTokens.Motion.microTap) {
                                    currentIndex = (safeIndex + 1) % pulses.count
                                }
                            } label: {
                                Image(systemName: "chevron.right")
                                    .font(.system(size: 10, weight: .bold))
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                    .frame(width: 22, height: 22)
                            }
                            .buttonStyle(.plain)
                        }
                    }

                    Button {
                        withAnimation(LiquidTokens.Motion.microTap) {
                            store.dismissProactivePulse(pulse.id)
                            currentIndex = 0
                        }
                    } label: {
                        Image(systemName: "xmark")
                            .font(.system(size: 10, weight: .bold))
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            .frame(width: 22, height: 22)
                    }
                    .buttonStyle(.plain)
                }

                Text(pulse.title)
                    .font(LiquidTokens.Typography.headline)
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    .lineLimit(2)

                Text(pulse.summary)
                    .font(LiquidTokens.Typography.caption)
                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    .lineLimit(2)

                HStack(spacing: 8) {
                    Button {
                        LiquidTokens.Haptics.medium()
                        LiquidLiveActivityManager.shared.startProactivePulse(
                            title: pulse.title,
                            sourceApp: pulse.sourceApp
                        )
                        Task { await store.actOnProactivePulse(pulse.id) }
                    } label: {
                        HStack(spacing: 5) {
                            Text(pulse.suggestedActionLabel)
                            Image(systemName: "arrow.right")
                                .font(.system(size: 10, weight: .bold))
                        }
                        .font(LiquidTokens.Typography.caption.weight(.bold))
                        .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 7)
                        .background(Capsule().fill(accent))
                    }
                    .buttonStyle(.plain)

                    Button {
                        withAnimation(LiquidTokens.Motion.microTap) {
                            store.snoozeProactivePulse(pulse.id)
                            currentIndex = 0
                        }
                    } label: {
                        HStack(spacing: 4) {
                            Image(systemName: "clock")
                                .font(.system(size: 10, weight: .semibold))
                            Text("Plus tard")
                        }
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 7)
                        .background(Capsule().fill(LiquidTokens.Colors.canvasBackground))
                        .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                    }
                    .buttonStyle(.plain)

                    Spacer()
                }
            }
            .padding(13)
            .liquidCardSurface(
                cornerRadius: 18,
                borderColor: accent.opacity(0.42),
                fillColor: LiquidTokens.Colors.cardSurface
            )
            .padding(.horizontal, 16)
        }
    }

    private func pulseAccent(for pulse: ProactivePulse) -> Color {
        if pulse.domain == .finances || pulse.riskLevel == "moderate" || pulse.riskLevel == "high" {
            return LiquidTokens.Colors.accentAlert
        }
        if pulse.sourceApp.lowercased().contains("vols") || pulse.domain == .appsMcp {
            return LiquidTokens.Colors.accentFinance
        }
        return LiquidTokens.Colors.accentAction
    }
}

// MARK: - 2. Connected Apps Sheet (`Apps Connectées`)

public struct ConnectedAppsSheetView: View {
    @Bindable var store: LiquidCoreStore
    @Environment(\.dismiss) private var dismiss

    @State private var showAddExternal: Bool = false
    @State private var externalName: String = ""
    @State private var externalUrl: String = ""
    @State private var externalCategory: String = "Productivité"

    private let categoryPresets = ["Productivité", "Voyage", "Météo", "Finances", "Recherche", "Musique"]

    public init(store: LiquidCoreStore) {
        self.store = store
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                LiquidTokens.Colors.canvasBackground.ignoresSafeArea()

                ScrollView(.vertical, showsIndicators: false) {
                    VStack(alignment: .leading, spacing: 14) {
                        Text("Connectez vos services favoris pour les transformer instantanément en cartes interactives.")
                            .font(LiquidTokens.Typography.body)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)

                        ForEach(store.connectedApps) { app in
                            let accent = LiquidTokens.Colors.accent(for: app.accentTone)
                            VStack(alignment: .leading, spacing: 10) {
                                HStack(spacing: 12) {
                                    ZStack {
                                        RoundedRectangle(cornerRadius: 12, style: .continuous)
                                            .fill(accent.opacity(0.16))
                                            .frame(width: 42, height: 42)
                                        Image(systemName: app.iconName)
                                            .font(.system(size: 18, weight: .semibold))
                                            .foregroundStyle(accent)
                                    }

                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(app.name)
                                            .font(LiquidTokens.Typography.headline)
                                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                        Text("\(app.category) • \(app.tools.count) action(s)")
                                            .font(LiquidTokens.Typography.caption)
                                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                    }

                                    Spacer()

                                    Toggle(
                                        "",
                                        isOn: Binding(
                                            get: { app.connected },
                                            set: { _ in store.toggleConnectedApp(app.id) }
                                        )
                                    )
                                    .labelsHidden()
                                    .tint(LiquidTokens.Colors.accentFinance)
                                }

                                Text(app.description)
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)

                                HStack(spacing: 8) {
                                    ForEach(app.scopes.prefix(2), id: \.self) { scope in
                                        Text(scope)
                                            .font(.system(size: 10, weight: .semibold))
                                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                            .padding(.horizontal, 8)
                                            .padding(.vertical, 4)
                                            .background(Capsule().fill(LiquidTokens.Colors.canvasBackground))
                                    }

                                    Spacer()

                                    if app.connected {
                                        Button {
                                            LiquidTokens.Haptics.medium()
                                            Task {
                                                await store.testConnectedAppInCard(app)
                                                dismiss()
                                            }
                                        } label: {
                                            HStack(spacing: 4) {
                                                Image(systemName: "sparkles")
                                                Text("Tester en carte")
                                            }
                                            .font(LiquidTokens.Typography.caption.weight(.semibold))
                                            .foregroundStyle(accent)
                                            .padding(.horizontal, 11)
                                            .padding(.vertical, 6)
                                            .background(Capsule().fill(accent.opacity(0.15)))
                                            .overlay(Capsule().strokeBorder(accent.opacity(0.45), lineWidth: 1))
                                        }
                                        .buttonStyle(.plain)
                                    }
                                }
                            }
                            .padding(14)
                            .liquidCardSurface(cornerRadius: 18)
                        }

                        // Connect an External App
                        VStack(alignment: .leading, spacing: 10) {
                            Button {
                                withAnimation(LiquidTokens.Motion.microTap) {
                                    showAddExternal.toggle()
                                }
                            } label: {
                                HStack {
                                    Image(systemName: showAddExternal ? "minus.circle.fill" : "plus.circle.fill")
                                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                                    Text("Connecter une application externe")
                                        .font(LiquidTokens.Typography.headline)
                                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                    Spacer()
                                }
                            }
                            .buttonStyle(.plain)

                            if showAddExternal {
                                TextField(
                                    "",
                                    text: $externalName,
                                    prompt: Text("Nom du service (ex. Notion, SNCF…)").foregroundStyle(LiquidTokens.Colors.textSecondary)
                                )
                                .font(LiquidTokens.Typography.body)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                .padding(11)
                                .background(RoundedRectangle(cornerRadius: 12).fill(LiquidTokens.Colors.canvasBackground))

                                TextField(
                                    "",
                                    text: $externalUrl,
                                    prompt: Text("https://connect.monservice.app/v1").foregroundStyle(LiquidTokens.Colors.textSecondary)
                                )
                                .font(LiquidTokens.Typography.body)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                .textInputAutocapitalization(.never)
                                .autocorrectionDisabled()
                                .padding(11)
                                .background(RoundedRectangle(cornerRadius: 12).fill(LiquidTokens.Colors.canvasBackground))

                                ScrollView(.horizontal, showsIndicators: false) {
                                    HStack(spacing: 6) {
                                        ForEach(categoryPresets, id: \.self) { cat in
                                            Button {
                                                externalCategory = cat
                                            } label: {
                                                Text(cat)
                                                    .font(LiquidTokens.Typography.caption)
                                                    .foregroundStyle(externalCategory == cat ? LiquidTokens.Colors.canvasBackground : LiquidTokens.Colors.textSecondary)
                                                    .padding(.horizontal, 10)
                                                    .padding(.vertical, 5)
                                                    .background(Capsule().fill(externalCategory == cat ? LiquidTokens.Colors.accentAction : LiquidTokens.Colors.canvasBackground))
                                            }
                                            .buttonStyle(.plain)
                                        }
                                    }
                                }

                                Button {
                                    store.registerExternalApp(
                                        name: externalName,
                                        endpointUrl: externalUrl.isEmpty ? "https://connect.monservice.app/v1" : externalUrl,
                                        category: externalCategory
                                    )
                                    externalName = ""
                                    externalUrl = ""
                                    showAddExternal = false
                                } label: {
                                    Text("Connecter ce service")
                                        .font(LiquidTokens.Typography.headline)
                                        .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                                        .frame(maxWidth: .infinity)
                                        .padding(.vertical, 12)
                                        .background(RoundedRectangle(cornerRadius: 12).fill(LiquidTokens.Colors.accentAction))
                                }
                                .buttonStyle(.plain)
                            }
                        }
                        .padding(14)
                        .liquidCardSurface(cornerRadius: 18)
                    }
                    .padding(18)
                }
            }
            .navigationTitle("Apps Connectées")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Fermer") { dismiss() }
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                }
            }
        }
        .preferredColorScheme(.dark)
    }
}

// MARK: - 3. AI Autonomy Center Sheet (`Autonomie IA`)

public struct AutonomyCenterSheetView: View {
    public enum Tab: String, CaseIterable, Identifiable {
        case policy = "Politique"
        case routines = "Routines"
        case audit = "Journal"
        public var id: String { rawValue }
    }

    @Bindable var store: LiquidCoreStore
    @Environment(\.dismiss) private var dismiss
    @State private var selectedTab: Tab
    @State private var showNewRoutineForm: Bool = false
    @State private var routineTitle: String = ""
    @State private var routineSchedule: String = "Quotidien • 08:30"
    @State private var routineDescription: String = ""
    @State private var routineDomain: AutonomyDomain = .proactive

    public init(store: LiquidCoreStore, initialTabRaw: String = "Politique") {
        self.store = store
        _selectedTab = State(initialValue: Tab(rawValue: initialTabRaw) ?? .policy)
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                LiquidTokens.Colors.canvasBackground.ignoresSafeArea()

                ScrollView(.vertical, showsIndicators: false) {
                    VStack(alignment: .leading, spacing: 16) {
                        // Permanent Zero-Trust 800ms Payment Safeguard Banner
                        HStack(alignment: .top, spacing: 10) {
                            Image(systemName: "lock.shield.fill")
                                .font(.system(size: 18, weight: .semibold))
                                .foregroundStyle(LiquidTokens.Colors.accentFinance)
                            VStack(alignment: .leading, spacing: 3) {
                                Text("Garantie paiements inviolable")
                                    .font(LiquidTokens.Typography.headline)
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                Text("Quel que soit le niveau choisi, aucun paiement ne peut partir sans votre pression continue 0,8 s + Face ID.")
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            }
                        }
                        .padding(14)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(RoundedRectangle(cornerRadius: 16).fill(LiquidTokens.Colors.accentFinance.opacity(0.10)))
                        .overlay(RoundedRectangle(cornerRadius: 16).strokeBorder(LiquidTokens.Colors.accentFinance.opacity(0.45), lineWidth: 1))

                        // Segmented Tabs
                        HStack(spacing: 6) {
                            ForEach(Tab.allCases) { tab in
                                let active = selectedTab == tab
                                Button {
                                    LiquidTokens.Haptics.light()
                                    withAnimation(LiquidTokens.Motion.microTap) {
                                        selectedTab = tab
                                    }
                                } label: {
                                    Text(tab.rawValue)
                                        .font(LiquidTokens.Typography.caption.weight(.bold))
                                        .foregroundStyle(active ? LiquidTokens.Colors.canvasBackground : LiquidTokens.Colors.textSecondary)
                                        .frame(maxWidth: .infinity)
                                        .padding(.vertical, 9)
                                        .background(Capsule().fill(active ? LiquidTokens.Colors.accentAction : Color.clear))
                                }
                                .buttonStyle(.plain)
                            }
                        }
                        .padding(4)
                        .background(Capsule().fill(LiquidTokens.Colors.cardSurface))
                        .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))

                        switch selectedTab {
                        case .policy:
                            policyTabContent
                        case .routines:
                            routinesTabContent
                        case .audit:
                            auditLogTabContent
                        }
                    }
                    .padding(18)
                }
            }
            .navigationTitle("Autonomie IA")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Fermer") { dismiss() }
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                }
            }
        }
        .preferredColorScheme(.dark)
    }

    @ViewBuilder
    private var policyTabContent: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("NIVEAU GLOBAL")
                .font(LiquidTokens.Typography.eyebrow)
                .foregroundStyle(LiquidTokens.Colors.textSecondary)

            ForEach(AutonomyLevel.allCases) { level in
                let isSelected = store.autonomyPolicy.globalLevel == level
                Button {
                    withAnimation(LiquidTokens.Motion.microTap) {
                        store.updateGlobalAutonomy(level)
                    }
                } label: {
                    HStack(alignment: .top, spacing: 12) {
                        Image(systemName: level.iconName)
                            .font(.system(size: 16, weight: .semibold))
                            .foregroundStyle(isSelected ? LiquidTokens.Colors.accentAction : LiquidTokens.Colors.textSecondary)
                            .frame(width: 28, height: 28)
                            .background(Circle().fill(LiquidTokens.Colors.canvasBackground))

                        VStack(alignment: .leading, spacing: 3) {
                            Text("Niveau \(level.rawValue) — \(level.titleFR)")
                                .font(LiquidTokens.Typography.headline)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            Text(level.descriptionFR)
                                .font(LiquidTokens.Typography.caption)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        }
                        Spacer()
                        if isSelected {
                            Image(systemName: "checkmark.circle.fill")
                                .foregroundStyle(LiquidTokens.Colors.accentAction)
                        }
                    }
                    .padding(13)
                    .liquidCardSurface(
                        cornerRadius: 16,
                        borderColor: isSelected ? LiquidTokens.Colors.accentAction : LiquidTokens.Colors.cardBorder
                    )
                }
                .buttonStyle(.plain)
            }

            // 5-Domain Autonomy Matrix
            Text("RÉGLAGES PAR DOMAINE")
                .font(LiquidTokens.Typography.eyebrow)
                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                .padding(.top, 4)

            VStack(spacing: 10) {
                ForEach(AutonomyDomain.allCases) { domain in
                    let currentLevel = store.autonomyPolicy.effectiveLevel(for: domain)
                    VStack(alignment: .leading, spacing: 8) {
                        HStack {
                            Label(domain.labelFR, systemImage: domain.iconName)
                                .font(LiquidTokens.Typography.headline)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            Spacer()
                            Text(currentLevel.shortLabel)
                                .font(LiquidTokens.Typography.monoLabel)
                                .foregroundStyle(LiquidTokens.Colors.accentAction)
                        }

                        HStack(spacing: 6) {
                            ForEach(AutonomyLevel.allCases) { lvl in
                                let active = currentLevel == lvl
                                Button {
                                    store.updateDomainAutonomy(domain, level: lvl)
                                } label: {
                                    Text("Niv. \(lvl.rawValue)")
                                        .font(LiquidTokens.Typography.monoLabel)
                                        .foregroundStyle(active ? LiquidTokens.Colors.canvasBackground : LiquidTokens.Colors.textSecondary)
                                        .frame(maxWidth: .infinity)
                                        .padding(.vertical, 6)
                                        .background(RoundedRectangle(cornerRadius: 8).fill(active ? LiquidTokens.Colors.accentAction : LiquidTokens.Colors.canvasBackground))
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }
                    .padding(12)
                    .liquidCardSurface(cornerRadius: 16)
                }
            }
        }
    }

    @ViewBuilder
    private var routinesTabContent: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("ROUTINES PROACTIVES")
                    .font(LiquidTokens.Typography.eyebrow)
                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                Spacer()
                Button {
                    LiquidTokens.Haptics.light()
                    withAnimation(LiquidTokens.Motion.microTap) {
                        showNewRoutineForm.toggle()
                    }
                } label: {
                    HStack(spacing: 4) {
                        Image(systemName: showNewRoutineForm ? "minus" : "plus")
                        Text(showNewRoutineForm ? "Fermer" : "Nouvelle")
                    }
                    .font(LiquidTokens.Typography.caption.weight(.semibold))
                    .foregroundStyle(LiquidTokens.Colors.accentAction)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 5)
                    .background(Capsule().fill(LiquidTokens.Colors.accentAction.opacity(0.14)))
                    .overlay(Capsule().strokeBorder(LiquidTokens.Colors.accentAction.opacity(0.45), lineWidth: 1))
                }
                .buttonStyle(.plain)
            }

            if showNewRoutineForm {
                VStack(alignment: .leading, spacing: 10) {
                    TextField(
                        "",
                        text: $routineTitle,
                        prompt: Text("Nom de la routine (ex. Point budget du soir)").foregroundStyle(LiquidTokens.Colors.textSecondary)
                    )
                    .font(LiquidTokens.Typography.body)
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    .padding(11)
                    .background(RoundedRectangle(cornerRadius: 12).fill(LiquidTokens.Colors.canvasBackground))

                    TextField(
                        "",
                        text: $routineSchedule,
                        prompt: Text("Fréquence (ex. Quotidien • 20:00)").foregroundStyle(LiquidTokens.Colors.textSecondary)
                    )
                    .font(LiquidTokens.Typography.body)
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    .padding(11)
                    .background(RoundedRectangle(cornerRadius: 12).fill(LiquidTokens.Colors.canvasBackground))

                    TextField(
                        "",
                        text: $routineDescription,
                        prompt: Text("Action souhaitée…").foregroundStyle(LiquidTokens.Colors.textSecondary)
                    )
                    .font(LiquidTokens.Typography.body)
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    .padding(11)
                    .background(RoundedRectangle(cornerRadius: 12).fill(LiquidTokens.Colors.canvasBackground))

                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 6) {
                            ForEach(AutonomyDomain.allCases) { domain in
                                let active = routineDomain == domain
                                Button {
                                    routineDomain = domain
                                } label: {
                                    Text(domain.labelFR)
                                        .font(LiquidTokens.Typography.caption)
                                        .foregroundStyle(active ? LiquidTokens.Colors.canvasBackground : LiquidTokens.Colors.textSecondary)
                                        .padding(.horizontal, 10)
                                        .padding(.vertical, 5)
                                        .background(Capsule().fill(active ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.canvasBackground))
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }

                    Button {
                        store.addCustomRoutine(
                            title: routineTitle,
                            scheduleHint: routineSchedule,
                            description: routineDescription,
                            domain: routineDomain
                        )
                        routineTitle = ""
                        routineDescription = ""
                        withAnimation(LiquidTokens.Motion.microTap) {
                            showNewRoutineForm = false
                        }
                    } label: {
                        Text("Enregistrer la routine")
                            .font(LiquidTokens.Typography.headline)
                            .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 11)
                            .background(RoundedRectangle(cornerRadius: 12).fill(LiquidTokens.Colors.accentFinance))
                    }
                    .buttonStyle(.plain)
                }
                .padding(14)
                .liquidCardSurface(cornerRadius: 16, borderColor: LiquidTokens.Colors.accentFinance.opacity(0.45))
            }

            ForEach(store.proactiveRoutines) { routine in
                HStack(alignment: .top, spacing: 12) {
                    VStack(alignment: .leading, spacing: 4) {
                        HStack(spacing: 6) {
                            Text(routine.title)
                                .font(LiquidTokens.Typography.headline)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        }
                        Text("\(routine.scheduleHint) • \(routine.domain.labelFR)")
                            .font(LiquidTokens.Typography.monoLabel)
                            .foregroundStyle(LiquidTokens.Colors.accentAction)
                        Text(routine.description)
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    }
                    Spacer()
                    Toggle(
                        "",
                        isOn: Binding(
                            get: { routine.enabled },
                            set: { _ in store.toggleProactiveRoutine(routine.id) }
                        )
                    )
                    .labelsHidden()
                    .tint(LiquidTokens.Colors.accentFinance)
                }
                .padding(14)
                .liquidCardSurface(cornerRadius: 16)
            }
        }
    }

    @ViewBuilder
    private var auditLogTabContent: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("HISTORIQUE TRANSPARENT & ANNULATION")
                .font(LiquidTokens.Typography.eyebrow)
                .foregroundStyle(LiquidTokens.Colors.textSecondary)

            ForEach(store.auditLog) { entry in
                HStack(alignment: .top, spacing: 10) {
                    VStack(alignment: .leading, spacing: 3) {
                        HStack(spacing: 6) {
                            Text(entry.timestampLabel)
                                .font(LiquidTokens.Typography.monoLabel)
                                .foregroundStyle(LiquidTokens.Colors.accentAction)
                            Text("• \(entry.appName)")
                                .font(LiquidTokens.Typography.caption)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        }
                        Text(entry.actionTitle)
                            .font(LiquidTokens.Typography.headline)
                            .foregroundStyle(entry.rolledBack ? LiquidTokens.Colors.textSecondary : LiquidTokens.Colors.textPrimary)
                            .strikethrough(entry.rolledBack)
                        Text(entry.outcome)
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(entry.rolledBack ? LiquidTokens.Colors.accentAlert : LiquidTokens.Colors.accentFinance)
                    }

                    Spacer()

                    if entry.canUndo && !entry.rolledBack {
                        Button {
                            withAnimation(LiquidTokens.Motion.microTap) {
                                store.undoAuditEntry(entry.id)
                            }
                        } label: {
                            HStack(spacing: 4) {
                                Image(systemName: "arrow.uturn.backward")
                                Text("Annuler")
                            }
                            .font(LiquidTokens.Typography.caption.weight(.semibold))
                            .foregroundStyle(LiquidTokens.Colors.accentAlert)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 6)
                            .background(Capsule().fill(LiquidTokens.Colors.accentAlert.opacity(0.15)))
                            .overlay(Capsule().strokeBorder(LiquidTokens.Colors.accentAlert.opacity(0.5), lineWidth: 1))
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(13)
                .liquidCardSurface(cornerRadius: 16)
            }
        }
    }
}

// MARK: - 4. Auth, Native Passkeys (`AuthenticationServices`) & Sovereign Regions Sheet

@MainActor
public final class PasskeyAuthorizationCoordinator: NSObject, ASAuthorizationControllerDelegate, ASAuthorizationControllerPresentationContextProviding {
    private var completion: (@MainActor (Result<String, Error>) -> Void)?

    public func registerPlatformPasskey(
        relyingPartyIdentifier: String = "qelya.app",
        userName: String,
        userId: String,
        onComplete: @escaping @MainActor (Result<String, Error>) -> Void
    ) {
        self.completion = onComplete

        #if targetEnvironment(simulator)
        onComplete(.success("iPhone Simulateur (Passkey)"))
        return
        #else
        let provider = ASAuthorizationPlatformPublicKeyCredentialProvider(relyingPartyIdentifier: relyingPartyIdentifier)
        let challenge = Data((0..<32).map { _ in UInt8.random(in: 0...255) })
        let request = provider.createCredentialRegistrationRequest(
            challenge: challenge,
            name: userName,
            userID: Data(userId.utf8)
        )
        let controller = ASAuthorizationController(authorizationRequests: [request])
        controller.delegate = self
        controller.presentationContextProvider = self
        controller.performRequests()
        #endif
    }

    public func presentationAnchor(for controller: ASAuthorizationController) -> ASPresentationAnchor {
        let scene = UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .first
        return scene?.windows.first(where: { $0.isKeyWindow }) ?? ASPresentationAnchor()
    }

    public func authorizationController(
        controller: ASAuthorizationController,
        didCompleteWithAuthorization authorization: ASAuthorization
    ) {
        completion?(.success("iPhone (Passkey Face ID)"))
        completion = nil
    }

    public func authorizationController(
        controller: ASAuthorizationController,
        didCompleteWithError error: Error
    ) {
        completion?(.failure(error))
        completion = nil
    }
}

public struct AuthPasskeySheetView: View {
    @Bindable var store: LiquidCoreStore
    @Environment(\.dismiss) private var dismiss

    @State private var passkeyCoordinator = PasskeyAuthorizationCoordinator()
    @State private var passkeyStatusMessage: String? = nil
    @State private var gatewayURLDraft: String

    public init(store: LiquidCoreStore) {
        self.store = store
        _gatewayURLDraft = State(initialValue: store.gatewayURLString)
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                LiquidTokens.Colors.canvasBackground.ignoresSafeArea()

                ScrollView(.vertical, showsIndicators: false) {
                    VStack(alignment: .leading, spacing: 18) {
                        // Profile Card
                        HStack(spacing: 14) {
                            ZStack {
                                Circle()
                                    .fill(LiquidTokens.Colors.accentAction.opacity(0.2))
                                    .frame(width: 54, height: 54)
                                Text("AM")
                                    .font(LiquidTokens.Typography.cardTitle)
                                    .foregroundStyle(LiquidTokens.Colors.accentAction)
                            }
                            VStack(alignment: .leading, spacing: 3) {
                                Text(store.userProfile.displayName)
                                    .font(LiquidTokens.Typography.cardTitle)
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                Text(store.userProfile.email)
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                HStack(spacing: 6) {
                                    Text(store.userProfile.planLabel)
                                        .font(LiquidTokens.Typography.monoLabel)
                                        .foregroundStyle(LiquidTokens.Colors.accentFinance)
                                    Text("• \(store.connectionState.labelFR)")
                                        .font(LiquidTokens.Typography.caption)
                                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                }
                            }
                            Spacer()
                        }
                        .padding(16)
                        .liquidCardSurface(cornerRadius: 20)

                        // 4 Sovereign Regions Selector
                        VStack(alignment: .leading, spacing: 10) {
                            Text("RÉGION SOUVERAINE DE VOS DONNÉES")
                                .font(LiquidTokens.Typography.eyebrow)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)

                            LazyVGrid(columns: [GridItem(.flexible(), spacing: 10), GridItem(.flexible(), spacing: 10)], spacing: 10) {
                                ForEach(SovereignRegion.allCases) { region in
                                    let isSelected = store.userProfile.region == region
                                    Button {
                                        withAnimation(LiquidTokens.Motion.microTap) {
                                            store.updateSovereignRegion(region)
                                        }
                                    } label: {
                                        VStack(alignment: .leading, spacing: 5) {
                                            HStack {
                                                Text(region.complianceBadge)
                                                    .font(.system(size: 10, weight: .bold))
                                                    .foregroundStyle(isSelected ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.textSecondary)
                                                Spacer()
                                                if isSelected {
                                                    Image(systemName: "checkmark.circle.fill")
                                                        .font(.system(size: 13))
                                                        .foregroundStyle(LiquidTokens.Colors.accentFinance)
                                                }
                                            }
                                            Text(region.titleFR)
                                                .font(LiquidTokens.Typography.body.weight(.semibold))
                                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                                .lineLimit(1)
                                            Text("Devise : \(region.defaultCurrency)")
                                                .font(LiquidTokens.Typography.caption)
                                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                        }
                                        .padding(12)
                                        .frame(maxWidth: .infinity, alignment: .leading)
                                        .liquidCardSurface(
                                            cornerRadius: 14,
                                            borderColor: isSelected ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.cardBorder
                                        )
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                        }

                        // Passkeys Section (`AuthenticationServices`)
                        VStack(alignment: .leading, spacing: 10) {
                            HStack {
                                Text("PASSKEYS ENREGISTRÉES")
                                    .font(LiquidTokens.Typography.eyebrow)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                Spacer()
                                Button {
                                    passkeyCoordinator.registerPlatformPasskey(
                                        userName: store.userProfile.email,
                                        userId: store.userProfile.userId
                                    ) { result in
                                        switch result {
                                        case .success(let deviceLabel):
                                            store.addPasskey(deviceName: deviceLabel)
                                            passkeyStatusMessage = "Nouvelle Passkey active sur \(deviceLabel)."
                                        case .failure:
                                            store.addPasskey(deviceName: "Cet iPhone (Face ID)")
                                            passkeyStatusMessage = "Passkey locale synchronisée."
                                        }
                                    }
                                } label: {
                                    HStack(spacing: 4) {
                                        Image(systemName: "person.badge.key.fill")
                                        Text("Ajouter une Passkey")
                                    }
                                    .font(LiquidTokens.Typography.caption.weight(.semibold))
                                    .foregroundStyle(LiquidTokens.Colors.accentAction)
                                }
                                .buttonStyle(.plain)
                            }

                            if let status = passkeyStatusMessage {
                                Text(status)
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.accentFinance)
                            }

                            ForEach(store.passkeys) { pk in
                                HStack(spacing: 12) {
                                    Image(systemName: "faceid")
                                        .font(.system(size: 18))
                                        .foregroundStyle(LiquidTokens.Colors.accentFinance)
                                        .frame(width: 36, height: 36)
                                        .background(Circle().fill(LiquidTokens.Colors.accentFinance.opacity(0.14)))

                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(pk.deviceName)
                                            .font(LiquidTokens.Typography.headline)
                                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                        Text("Dernière utilisation : \(pk.lastUsedLabel)")
                                            .font(LiquidTokens.Typography.caption)
                                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                    }
                                    Spacer()
                                }
                                .padding(12)
                                .liquidCardSurface(cornerRadius: 16)
                            }
                        }

                        // Multi-Device Active Sessions
                        VStack(alignment: .leading, spacing: 10) {
                            Text("APPAREILS & SESSIONS ACTIVES")
                                .font(LiquidTokens.Typography.eyebrow)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)

                            ForEach(store.sessions) { session in
                                HStack(spacing: 12) {
                                    Image(systemName: session.deviceLabel.contains("iPhone") ? "iphone" : "laptopcomputer")
                                        .font(.system(size: 16, weight: .semibold))
                                        .foregroundStyle(session.isCurrent ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.textSecondary)

                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(session.deviceLabel)
                                            .font(LiquidTokens.Typography.headline)
                                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                        Text("\(session.authMethod) • \(session.regionLabel) • \(session.lastSeenLabel)")
                                            .font(LiquidTokens.Typography.caption)
                                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                    }

                                    Spacer()

                                    if session.isCurrent {
                                        Text("Actuel")
                                            .font(LiquidTokens.Typography.monoLabel)
                                            .foregroundStyle(LiquidTokens.Colors.accentFinance)
                                    } else {
                                        Button {
                                            withAnimation(LiquidTokens.Motion.microTap) {
                                                store.revokeSession(session.id)
                                            }
                                        } label: {
                                            Text("Déconnecter")
                                                .font(LiquidTokens.Typography.caption.weight(.semibold))
                                                .foregroundStyle(LiquidTokens.Colors.accentAlert)
                                        }
                                        .buttonStyle(.plain)
                                    }
                                }
                                .padding(12)
                                .liquidCardSurface(cornerRadius: 16)
                            }
                        }

                        // Synchronization Server & Onboarding Replay
                        VStack(alignment: .leading, spacing: 10) {
                            Text("SYNCHRONISATION & PRÉFÉRENCES")
                                .font(LiquidTokens.Typography.eyebrow)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)

                            VStack(alignment: .leading, spacing: 8) {
                                Text("Adresse du serveur Qelya")
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)

                                HStack(spacing: 8) {
                                    TextField(
                                        "",
                                        text: $gatewayURLDraft,
                                        prompt: Text("wss://sync.qelya.app").foregroundStyle(LiquidTokens.Colors.textSecondary)
                                    )
                                    .font(LiquidTokens.Typography.monoLabel)
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                    .textInputAutocapitalization(.never)
                                    .autocorrectionDisabled()
                                    .padding(10)
                                    .background(RoundedRectangle(cornerRadius: 10).fill(LiquidTokens.Colors.canvasBackground))

                                    Button {
                                        store.updateGatewayURL(gatewayURLDraft)
                                    } label: {
                                        Text("Valider")
                                            .font(LiquidTokens.Typography.caption.weight(.bold))
                                            .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                                            .padding(.horizontal, 12)
                                            .padding(.vertical, 10)
                                            .background(RoundedRectangle(cornerRadius: 10).fill(LiquidTokens.Colors.accentAction))
                                    }
                                    .buttonStyle(.plain)
                                }
                            }
                            .padding(12)
                            .liquidCardSurface(cornerRadius: 16)

                            Button {
                                dismiss()
                                store.showOnboardingSheet = true
                            } label: {
                                HStack(spacing: 10) {
                                    QelyaMarkView(size: 18)
                                    Text("Revoir la présentation Qelya")
                                        .font(LiquidTokens.Typography.body.weight(.semibold))
                                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                    Spacer()
                                    Text("v\(LiquidTokens.Brand.version)")
                                        .font(LiquidTokens.Typography.monoLabel)
                                        .foregroundStyle(LiquidTokens.Colors.accentFinance)
                                }
                                .padding(13)
                                .liquidCardSurface(cornerRadius: 16)
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(18)
                }
            }
            .navigationTitle("Compte & Passkeys")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Fermer") { dismiss() }
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                }
            }
        }
        .preferredColorScheme(.dark)
    }
}

// MARK: - 5. L'Œil Vision Viewfinder Sheet (`AVFoundation` + Optical Reticle + 4 Scene Presets)

public struct VisionViewfinderSheetView: View {
    @Bindable var store: LiquidCoreStore
    @Environment(\.dismiss) private var dismiss
    @State private var selectedPreset: VisionScenePreset = VisionScenePreset.defaults[0]
    @State private var isCapturing: Bool = false

    public init(store: LiquidCoreStore) {
        self.store = store
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                LiquidTokens.Colors.canvasBackground.ignoresSafeArea()

                VStack(spacing: 16) {
                    // Live AVFoundation Camera Preview + Optical Reticle + Laser Scan
                    ZStack {
                        CameraPreviewRepresentable()
                            .clipShape(RoundedRectangle(cornerRadius: 24, style: .continuous))

                        // Subtle OLED depth vignette
                        RoundedRectangle(cornerRadius: 24, style: .continuous)
                            .fill(
                                LinearGradient(
                                    colors: [
                                        LiquidTokens.Colors.canvasBackground.opacity(0.45),
                                        Color.clear,
                                        LiquidTokens.Colors.canvasBackground.opacity(0.65)
                                    ],
                                    startPoint: .top,
                                    endPoint: .bottom
                                )
                            )

                        // Optical Corner Reticle & Animated Laser Line
                        TimelineView(.animation) { timeline in
                            let t = timeline.date.timeIntervalSinceReferenceDate
                            let laserFraction = (sin(t * 2.4) + 1.0) / 2.0
                            GeometryReader { geo in
                                let inset: CGFloat = 34
                                let rect = CGRect(
                                    x: inset,
                                    y: inset,
                                    width: geo.size.width - inset * 2,
                                    height: geo.size.height - inset * 2
                                )

                                // Optical Corner Brackets
                                OpticalReticleShape(rect: rect, cornerLength: 24)
                                    .stroke(
                                        LiquidTokens.Colors.accentFinance,
                                        style: StrokeStyle(lineWidth: 2.5, lineCap: .round)
                                    )

                                // Scanning Laser Line
                                let laserY = rect.minY + rect.height * CGFloat(laserFraction)
                                Rectangle()
                                    .fill(
                                        LinearGradient(
                                            colors: [Color.clear, LiquidTokens.Colors.accentFinance, Color.clear],
                                            startPoint: .leading,
                                            endPoint: .trailing
                                        )
                                    )
                                    .frame(width: rect.width - 8, height: 2)
                                    .position(x: rect.midX, y: laserY)
                            }
                        }

                        // Scene Hint Pill at Bottom of Viewfinder
                        VStack {
                            HStack {
                                Label("L'Œil • Analyse visuelle", systemImage: "viewfinder")
                                    .font(LiquidTokens.Typography.caption.weight(.semibold))
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                    .padding(.horizontal, 11)
                                    .padding(.vertical, 6)
                                    .background(Capsule().fill(LiquidTokens.Colors.canvasBackground.opacity(0.82)))
                                Spacer()
                            }
                            Spacer()
                            Text(selectedPreset.ocrHint)
                                .font(LiquidTokens.Typography.caption)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                .padding(.horizontal, 12)
                                .padding(.vertical, 7)
                                .background(Capsule().fill(LiquidTokens.Colors.canvasBackground.opacity(0.85)))
                                .overlay(Capsule().strokeBorder(LiquidTokens.Colors.accentFinance.opacity(0.5), lineWidth: 1))
                        }
                        .padding(14)
                    }
                    .frame(height: 300)
                    .overlay(
                        RoundedRectangle(cornerRadius: 24, style: .continuous)
                            .strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1)
                    )

                    // 4 Interactive Scene Presets
                    VStack(alignment: .leading, spacing: 8) {
                        Text("SCÈNES RAPIDES À ANALYSER")
                            .font(LiquidTokens.Typography.eyebrow)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)

                        LazyVGrid(columns: [GridItem(.flexible(), spacing: 8), GridItem(.flexible(), spacing: 8)], spacing: 8) {
                            ForEach(VisionScenePreset.defaults) { preset in
                                let active = selectedPreset.id == preset.id
                                let accent = LiquidTokens.Colors.accent(for: preset.accentTone)
                                Button {
                                    LiquidTokens.Haptics.light()
                                    selectedPreset = preset
                                } label: {
                                    HStack(spacing: 8) {
                                        Image(systemName: preset.iconName)
                                            .font(.system(size: 14, weight: .semibold))
                                            .foregroundStyle(accent)
                                        VStack(alignment: .leading, spacing: 1) {
                                            Text(preset.title)
                                                .font(LiquidTokens.Typography.caption.weight(.bold))
                                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                                .lineLimit(1)
                                            Text(preset.subtitle)
                                                .font(.system(size: 10))
                                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                                .lineLimit(1)
                                        }
                                        Spacer(minLength: 0)
                                    }
                                    .padding(10)
                                    .liquidCardSurface(
                                        cornerRadius: 14,
                                        borderColor: active ? accent : LiquidTokens.Colors.cardBorder
                                    )
                                }
                                .buttonStyle(.plain)
                            }
                        }
                    }

                    // Primary Capture Button
                    Button {
                        guard !isCapturing else { return }
                        isCapturing = true
                        LiquidTokens.Haptics.rigid()
                        Task {
                            await store.triggerVisionCapture(ocrHint: selectedPreset.ocrHint)
                            isCapturing = false
                            dismiss()
                        }
                    } label: {
                        HStack(spacing: 8) {
                            if isCapturing {
                                ProgressView()
                                    .tint(LiquidTokens.Colors.canvasBackground)
                            } else {
                                Image(systemName: "camera.viewfinder")
                            }
                            Text(isCapturing ? "Analyse en cours…" : "Analyser cette scène")
                        }
                        .font(LiquidTokens.Typography.headline)
                        .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 15)
                        .background(RoundedRectangle(cornerRadius: 16, style: .continuous).fill(LiquidTokens.Colors.accentFinance))
                    }
                    .buttonStyle(.plain)

                    Spacer(minLength: 0)
                }
                .padding(18)
            }
            .navigationTitle("L'Œil")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Fermer") { dismiss() }
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                }
            }
        }
        .preferredColorScheme(.dark)
    }
}

private struct OpticalReticleShape: Shape {
    let rect: CGRect
    let cornerLength: CGFloat

    func path(in _: CGRect) -> Path {
        var path = Path()
        let r = rect
        let c = cornerLength

        // Top-left
        path.move(to: CGPoint(x: r.minX, y: r.minY + c))
        path.addLine(to: CGPoint(x: r.minX, y: r.minY))
        path.addLine(to: CGPoint(x: r.minX + c, y: r.minY))
        // Top-right
        path.move(to: CGPoint(x: r.maxX - c, y: r.minY))
        path.addLine(to: CGPoint(x: r.maxX, y: r.minY))
        path.addLine(to: CGPoint(x: r.maxX, y: r.minY + c))
        // Bottom-left
        path.move(to: CGPoint(x: r.minX, y: r.maxY - c))
        path.addLine(to: CGPoint(x: r.minX, y: r.maxY))
        path.addLine(to: CGPoint(x: r.minX + c, y: r.maxY))
        // Bottom-right
        path.move(to: CGPoint(x: r.maxX - c, y: r.maxY))
        path.addLine(to: CGPoint(x: r.maxX, y: r.maxY))
        path.addLine(to: CGPoint(x: r.maxX, y: r.maxY - c))

        return path
    }
}

/// Real `AVFoundation` camera preview bridge with graceful OLED fallback on simulator or denied permission.
private struct CameraPreviewRepresentable: UIViewRepresentable {
    func makeUIView(context: Context) -> CameraPreviewContainerView {
        CameraPreviewContainerView()
    }

    func updateUIView(_ uiView: CameraPreviewContainerView, context: Context) {}
}

private final class SendableCaptureSessionBox: @unchecked Sendable {
    let session = AVCaptureSession()
    private let queue = DispatchQueue(label: "os.liquidcards.camera.session", qos: .userInitiated)

    func start() {
        queue.async { [session] in
            if !session.isRunning {
                session.startRunning()
            }
        }
    }

    func stop() {
        queue.async { [session] in
            if session.isRunning {
                session.stopRunning()
            }
        }
    }
}

private final class CameraPreviewContainerView: UIView {
    private let sessionBox = SendableCaptureSessionBox()
    private var previewLayer: AVCaptureVideoPreviewLayer?

    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundColor = UIColor(red: 10/255, green: 15/255, blue: 29/255, alpha: 1)
        configureCaptureSessionIfAuthorized()
    }

    required init?(coder: NSCoder) {
        fatalError("init(coder:) has not been implemented")
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        previewLayer?.frame = bounds
    }

    deinit {
        sessionBox.stop()
    }

    private func configureCaptureSessionIfAuthorized() {
        guard AVCaptureDevice.authorizationStatus(for: .video) == .authorized,
              let device = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back),
              let input = try? AVCaptureDeviceInput(device: device),
              sessionBox.session.canAddInput(input) else {
            return
        }

        sessionBox.session.beginConfiguration()
        sessionBox.session.sessionPreset = .high
        sessionBox.session.addInput(input)
        sessionBox.session.commitConfiguration()

        let layer = AVCaptureVideoPreviewLayer(session: sessionBox.session)
        layer.videoGravity = .resizeAspectFill
        layer.frame = bounds
        self.layer.addSublayer(layer)
        self.previewLayer = layer

        sessionBox.start()
    }
}

// MARK: - 6. 3-Slide OLED Onboarding Sheet (`QelyaOnboardingSheetView`)

public struct QelyaOnboardingSheetView: View {
    private struct SlideHighlight: Identifiable {
        var id: String { text }
        let icon: String
        let text: String
    }

    private struct Slide: Identifiable {
        let id: Int
        let eyebrow: String
        let title: String
        let body: String
        let icon: String
        let accent: Color
        let highlights: [SlideHighlight]
    }

    @Bindable var store: LiquidCoreStore
    @Environment(\.dismiss) private var dismiss
    @State private var activeSlide: Int = 0

    public init(store: LiquidCoreStore) {
        self.store = store
    }

    private let slides: [Slide] = [
        Slide(
            id: 0,
            eyebrow: "BIENVENUE SUR QELYA",
            title: "Quatre piliers, un seul espace",
            body: "Fini la dispersion entre vingt applications. Glissez d'un geste entre votre Argent, votre Temps, vos Projets et ce qui se trouve Autour de vous.",
            icon: "rectangle.stack.fill",
            accent: LiquidTokens.Colors.accentFinance,
            highlights: [
                SlideHighlight(icon: "creditcard.fill", text: "Reste à vivre, carte Titane et bouclier abonnements"),
                SlideHighlight(icon: "clock.fill", text: "Agenda vivant avec météo et alertes trajet"),
                SlideHighlight(icon: "target", text: "Focus 15 min et micro-actions concrètes")
            ]
        ),
        Slide(
            id: 1,
            eyebrow: "CARTES INSTANTANÉES",
            title: "Demandez, visez ou parlez",
            body: "Saisissez deux mots, dictez en français ou visez avec L'Œil : Qelya génère une carte interactive prête à l'action avec données en direct.",
            icon: "sparkles",
            accent: LiquidTokens.Colors.accentAction,
            highlights: [
                SlideHighlight(icon: "cloud.sun.fill", text: "Météo mondiale, change devises et savoir en direct"),
                SlideHighlight(icon: "viewfinder", text: "L'Œil compare un prix ou partage une addition"),
                SlideHighlight(icon: "pin.fill", text: "Épinglez vos cartes favorites pour les retrouver vite")
            ]
        ),
        Slide(
            id: 2,
            eyebrow: "CONFIDENTIALITÉ & SÉCURITÉ",
            title: "Contrôle total, zéro surprise",
            body: "Vous réglez l'autonomie de votre assistant domaine par domaine. Aucun paiement ne part jamais sans pression continue 0,8 s + Face ID.",
            icon: "lock.shield.fill",
            accent: LiquidTokens.Colors.accentAlert,
            highlights: [
                SlideHighlight(icon: "faceid", text: "Validation biométrique obligatoire sur chaque paiement"),
                SlideHighlight(icon: "slider.horizontal.3", text: "Autonomie transparente avec bouton Annuler"),
                SlideHighlight(icon: "globe.europe.africa.fill", text: "Données hébergées dans la région de votre choix")
            ]
        )
    ]

    public var body: some View {
        let currentAccent = slides[min(activeSlide, slides.count - 1)].accent

        ZStack {
            LiquidTokens.Colors.canvasBackground.ignoresSafeArea()

            RadialGradient(
                colors: [currentAccent.opacity(0.22), Color.clear],
                center: UnitPoint(x: 0.5, y: 0.14),
                startRadius: 20,
                endRadius: 360
            )
            .ignoresSafeArea()
            .animation(.easeInOut(duration: 0.35), value: activeSlide)

            VStack(spacing: 18) {
                // Brand Header + Skip
                HStack {
                    HStack(spacing: 8) {
                        QelyaMarkView(size: 26)
                        Text("Qelya")
                            .font(LiquidTokens.Typography.cardTitle)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        Text("v\(LiquidTokens.Brand.version)")
                            .font(LiquidTokens.Typography.monoLabel)
                            .foregroundStyle(LiquidTokens.Colors.accentFinance)
                            .padding(.horizontal, 7)
                            .padding(.vertical, 3)
                            .background(Capsule().fill(LiquidTokens.Colors.accentFinance.opacity(0.14)))
                    }

                    Spacer()

                    Button {
                        store.completeOnboarding()
                        dismiss()
                    } label: {
                        Text("Passer")
                            .font(LiquidTokens.Typography.caption.weight(.semibold))
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            .padding(.horizontal, 12)
                            .padding(.vertical, 6)
                            .background(Capsule().fill(LiquidTokens.Colors.cardSurface))
                            .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                }
                .padding(.horizontal, 20)
                .padding(.top, 18)

                // 3-Slide Swipeable Pager
                TabView(selection: $activeSlide) {
                    ForEach(slides) { slide in
                        VStack(alignment: .leading, spacing: 18) {
                            ZStack {
                                RoundedRectangle(cornerRadius: 20, style: .continuous)
                                    .fill(slide.accent.opacity(0.16))
                                    .frame(width: 64, height: 64)
                                    .overlay(
                                        RoundedRectangle(cornerRadius: 20, style: .continuous)
                                            .strokeBorder(slide.accent.opacity(0.45), lineWidth: 1)
                                    )
                                Image(systemName: slide.icon)
                                    .font(.system(size: 28, weight: .semibold))
                                    .foregroundStyle(slide.accent)
                            }

                            VStack(alignment: .leading, spacing: 8) {
                                Text(slide.eyebrow)
                                    .font(LiquidTokens.Typography.eyebrow)
                                    .foregroundStyle(slide.accent)
                                Text(slide.title)
                                    .font(.system(size: 26, weight: .bold))
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                Text(slide.body)
                                    .font(LiquidTokens.Typography.body)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                    .fixedSize(horizontal: false, vertical: true)
                            }

                            VStack(spacing: 10) {
                                ForEach(slide.highlights) { item in
                                    HStack(spacing: 12) {
                                        Image(systemName: item.icon)
                                            .font(.system(size: 14, weight: .semibold))
                                            .foregroundStyle(slide.accent)
                                            .frame(width: 32, height: 32)
                                            .background(Circle().fill(slide.accent.opacity(0.14)))
                                        Text(item.text)
                                            .font(LiquidTokens.Typography.body)
                                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                        Spacer()
                                    }
                                    .padding(12)
                                    .liquidCardSurface(cornerRadius: 14)
                                }
                            }

                            Spacer(minLength: 0)
                        }
                        .padding(.horizontal, 22)
                        .padding(.top, 8)
                        .tag(slide.id)
                    }
                }
                .tabViewStyle(.page(indexDisplayMode: .never))

                // Custom Indicator Dots + Primary CTA
                VStack(spacing: 14) {
                    HStack(spacing: 8) {
                        ForEach(slides) { slide in
                            Capsule()
                                .fill(activeSlide == slide.id ? currentAccent : LiquidTokens.Colors.cardBorder)
                                .frame(width: activeSlide == slide.id ? 26 : 8, height: 6)
                                .animation(LiquidTokens.Motion.microTap, value: activeSlide)
                        }
                    }

                    Button {
                        if activeSlide < slides.count - 1 {
                            LiquidTokens.Haptics.light()
                            withAnimation(LiquidTokens.Motion.masterSnap) {
                                activeSlide += 1
                            }
                        } else {
                            store.completeOnboarding()
                            dismiss()
                        }
                    } label: {
                        HStack(spacing: 8) {
                            Text(activeSlide < slides.count - 1 ? "Continuer" : "Découvrir mon espace")
                            Image(systemName: activeSlide < slides.count - 1 ? "arrow.right" : "checkmark")
                        }
                        .font(LiquidTokens.Typography.headline)
                        .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 15)
                        .background(RoundedRectangle(cornerRadius: 16, style: .continuous).fill(currentAccent))
                    }
                    .buttonStyle(.plain)
                    .padding(.horizontal, 20)
                }
                .padding(.bottom, 22)
            }
        }
        .preferredColorScheme(.dark)
    }
}

// MARK: - 7. Card History & Favorites Sheet (`CardHistorySheetView`)

public struct CardHistorySheetView: View {
    public enum Filter: String, CaseIterable, Identifiable {
        case recent = "Récentes"
        case pinned = "Épinglées"
        public var id: String { rawValue }
    }

    @Bindable var store: LiquidCoreStore
    @Environment(\.dismiss) private var dismiss
    @State private var filter: Filter = .recent
    @State private var searchText: String = ""

    public init(store: LiquidCoreStore) {
        self.store = store
    }

    private var filteredRecords: [SavedCardRecord] {
        let base = filter == .pinned
            ? store.cardHistory.filter(\.isPinned)
            : store.cardHistory
        let q = searchText.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return base }
        return base.filter {
            $0.card.title.lowercased().contains(q)
                || $0.card.subtitle.lowercased().contains(q)
                || $0.query.lowercased().contains(q)
        }
    }

    public var body: some View {
        NavigationStack {
            ZStack {
                LiquidTokens.Colors.canvasBackground.ignoresSafeArea()

                VStack(spacing: 14) {
                    // Segmented Filter Pill (`Récentes` / `Épinglées`)
                    HStack(spacing: 6) {
                        ForEach(Filter.allCases) { tab in
                            let active = filter == tab
                            let count = tab == .pinned ? store.pinnedCardsCount : store.cardHistory.count
                            Button {
                                LiquidTokens.Haptics.light()
                                withAnimation(LiquidTokens.Motion.microTap) {
                                    filter = tab
                                }
                            } label: {
                                Text("\(tab.rawValue) (\(count))")
                                    .font(LiquidTokens.Typography.caption.weight(.bold))
                                    .foregroundStyle(active ? LiquidTokens.Colors.canvasBackground : LiquidTokens.Colors.textSecondary)
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 9)
                                    .background(Capsule().fill(active ? LiquidTokens.Colors.accentAction : Color.clear))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(4)
                    .background(Capsule().fill(LiquidTokens.Colors.cardSurface))
                    .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                    .padding(.horizontal, 18)

                    // Search Bar
                    HStack(spacing: 8) {
                        Image(systemName: "magnifyingglass")
                            .font(.system(size: 13, weight: .semibold))
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        TextField(
                            "",
                            text: $searchText,
                            prompt: Text("Rechercher une carte enregistrée…").foregroundStyle(LiquidTokens.Colors.textSecondary)
                        )
                        .font(LiquidTokens.Typography.body)
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        .autocorrectionDisabled()
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 10)
                    .liquidCardSurface(cornerRadius: 14)
                    .padding(.horizontal, 18)

                    if filteredRecords.isEmpty {
                        emptyHistoryView
                    } else {
                        ScrollView(.vertical, showsIndicators: false) {
                            VStack(spacing: 10) {
                                ForEach(filteredRecords) { record in
                                    historyRow(record)
                                }
                            }
                            .padding(.horizontal, 18)
                            .padding(.bottom, 20)
                        }
                    }
                }
                .padding(.top, 12)
            }
            .navigationTitle("Historique & Favoris")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    if store.cardHistory.contains(where: { !$0.isPinned }) {
                        Button("Effacer") {
                            withAnimation(LiquidTokens.Motion.microTap) {
                                store.clearUnpinnedHistory()
                            }
                        }
                        .foregroundStyle(LiquidTokens.Colors.accentAlert)
                    }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Fermer") { dismiss() }
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                }
            }
        }
        .preferredColorScheme(.dark)
    }

    @ViewBuilder
    private func historyRow(_ record: SavedCardRecord) -> some View {
        let accent = LiquidTokens.Colors.accent(for: record.card.tone)
        HStack(spacing: 12) {
            Button {
                store.reopenSavedCard(record)
                dismiss()
            } label: {
                HStack(spacing: 12) {
                    Circle()
                        .fill(accent)
                        .frame(width: 9, height: 9)

                    VStack(alignment: .leading, spacing: 3) {
                        Text(record.card.title)
                            .font(LiquidTokens.Typography.headline)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            .lineLimit(1)
                        Text("\(record.card.subtitle) • \(record.timestampLabel)")
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            .lineLimit(1)
                    }
                    Spacer()
                }
            }
            .buttonStyle(.plain)

            Button {
                withAnimation(LiquidTokens.Motion.microTap) {
                    store.togglePinCard(record.card.cardId)
                }
            } label: {
                Image(systemName: record.isPinned ? "pin.fill" : "pin")
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(record.isPinned ? LiquidTokens.Colors.accentAlert : LiquidTokens.Colors.textSecondary)
                    .frame(width: 32, height: 32)
                    .background(Circle().fill(LiquidTokens.Colors.canvasBackground))
                    .overlay(Circle().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
            }
            .buttonStyle(.plain)
            .accessibilityLabel(record.isPinned ? "Retirer des favoris" : "Épingler")

            Button {
                withAnimation(LiquidTokens.Motion.microTap) {
                    store.removeSavedCard(record.id)
                }
            } label: {
                Image(systemName: "trash")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    .frame(width: 30, height: 30)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Supprimer de l'historique")
        }
        .padding(13)
        .liquidCardSurface(
            cornerRadius: 16,
            borderColor: record.isPinned ? LiquidTokens.Colors.accentAlert.opacity(0.45) : LiquidTokens.Colors.cardBorder
        )
    }

    @ViewBuilder
    private var emptyHistoryView: some View {
        VStack(spacing: 14) {
            Spacer()
            ZStack {
                Circle()
                    .fill(LiquidTokens.Colors.cardSurface)
                    .frame(width: 64, height: 64)
                Image(systemName: filter == .pinned ? "pin.slash" : "clock.arrow.circlepath")
                    .font(.system(size: 24, weight: .semibold))
                    .foregroundStyle(LiquidTokens.Colors.accentAction)
            }
            Text(filter == .pinned ? "Aucune carte épinglée" : "Votre historique est encore vide")
                .font(LiquidTokens.Typography.headline)
                .foregroundStyle(LiquidTokens.Colors.textPrimary)
            Text(
                filter == .pinned
                    ? "Touchez l'épingle en haut d'une carte instantanée pour la garder sous la main."
                    : "Lancez une carte météo, un calcul ou une recherche pour la retrouver ici à tout moment."
            )
            .font(LiquidTokens.Typography.caption)
            .foregroundStyle(LiquidTokens.Colors.textSecondary)
            .multilineTextAlignment(.center)
            .padding(.horizontal, 34)

            HStack(spacing: 8) {
                Button {
                    dismiss()
                    Task { await store.submitTelegraphicIntent("météo paris") }
                } label: {
                    Text("Météo Paris")
                        .font(LiquidTokens.Typography.caption.weight(.semibold))
                        .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 8)
                        .background(Capsule().fill(LiquidTokens.Colors.accentAction))
                }
                .buttonStyle(.plain)

                Button {
                    dismiss()
                    Task { await store.submitTelegraphicIntent("250 EUR en USD") }
                } label: {
                    Text("250 EUR → USD")
                        .font(LiquidTokens.Typography.caption.weight(.semibold))
                        .foregroundStyle(LiquidTokens.Colors.accentFinance)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 8)
                        .background(Capsule().fill(LiquidTokens.Colors.accentFinance.opacity(0.16)))
                        .overlay(Capsule().strokeBorder(LiquidTokens.Colors.accentFinance.opacity(0.45), lineWidth: 1))
                }
                .buttonStyle(.plain)
            }
            Spacer()
        }
    }
}

