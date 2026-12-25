import SwiftUI

// MARK: - Full-Canvas Materialized Generative Surface (v0.7.0 Zero-Chrome)

/// Renders a materialized `.generated(EphemeralCard)` surface directly on the Qelya spatial canvas.
/// Zero dimming modal scrim, zero redundant close chrome (handled by the whisper-quiet top bar),
/// full 21 Atomic Pre-Verified Primitives (`0x01..=0x15`), and smooth swipe-left dissolve.
public struct GeneratedSurfaceView: View {
    @Bindable var store: LiquidCoreStore
    public let card: EphemeralCard

    @State private var dragOffsetX: CGFloat = 0

    public init(store: LiquidCoreStore, card: EphemeralCard) {
        self.store = store
        self.card = card
    }

    public var body: some View {
        let isPinned = store.isCardPinned(card.cardId)

        ScrollView(.vertical, showsIndicators: false) {
            VStack(alignment: .leading, spacing: LiquidTokens.Layout.sectionSpacing) {
                // Refined Minimal Surface Header
                HStack(alignment: .top, spacing: 12) {
                    VStack(alignment: .leading, spacing: 4) {
                        HStack(spacing: 6) {
                            Circle()
                                .fill(LiquidTokens.Colors.accent(for: card.tone))
                                .frame(width: 6, height: 6)
                            if let prompt = store.lastUserPrompt, !prompt.isEmpty {
                                Text("« \(prompt) »")
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary.opacity(0.85))
                                    .lineLimit(1)
                            }
                        }

                        Text(card.title)
                            .font(LiquidTokens.Typography.cardTitle)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)

                        Text(card.subtitle)
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    }

                    Spacer(minLength: 8)

                    Button {
                        withAnimation(LiquidTokens.Motion.microTap) {
                            store.togglePinCard(card.cardId)
                        }
                    } label: {
                        Image(systemName: isPinned ? "pin.fill" : "pin")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(
                                isPinned
                                    ? LiquidTokens.Colors.accentAlert
                                    : LiquidTokens.Colors.textSecondary.opacity(0.75)
                            )
                            .frame(width: 30, height: 30)
                            .background(
                                Circle().fill(
                                    isPinned
                                        ? LiquidTokens.Colors.accentAlert.opacity(0.16)
                                        : LiquidTokens.Colors.cardElevated.opacity(0.85)
                                )
                            )
                            .overlay(
                                Circle().strokeBorder(
                                    isPinned
                                        ? LiquidTokens.Colors.accentAlert.opacity(0.55)
                                        : LiquidTokens.Colors.cardBorder.opacity(0.8),
                                    lineWidth: 1
                                )
                            )
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(isPinned ? "Retirer des favoris" : "Épingler cette surface")
                }

                // All 21 Atomic Pre-Verified Primitives
                ForEach(card.nodes) { node in
                    EphemeralPrimitiveNodeView(store: store, card: card, node: node)
                }
            }
            .padding(LiquidTokens.Layout.cardPadding)
            .padding(.bottom, 18)
        }
        .liquidCardSurface(
            cornerRadius: LiquidTokens.Layout.cardCornerRadius,
            borderColor: LiquidTokens.Colors.accent(for: card.tone).opacity(0.36)
        )
        .offset(x: dragOffsetX)
        .opacity(max(0.3, 1.0 - Double(abs(min(0, dragOffsetX))) / 280.0))
        .gesture(
            DragGesture(minimumDistance: 22)
                .onChanged { value in
                    if value.translation.width < 0 && abs(value.translation.width) > abs(value.translation.height) {
                        dragOffsetX = value.translation.width
                    }
                }
                .onEnded { value in
                    if value.translation.width < -110 || value.predictedEndTranslation.width < -180 {
                        LiquidTokens.Haptics.light()
                        withAnimation(LiquidTokens.Motion.ephemeralDissolve) {
                            dragOffsetX = 0
                            store.navigateBackSurface()
                        }
                    } else {
                        withAnimation(LiquidTokens.Motion.ephemeralPresent) {
                            dragOffsetX = 0
                        }
                    }
                }
        )
    }
}

// MARK: - Ephemeral Card Stack Overlay (Backward-Compatible Wrapper)

/// Floating Ephemeral Card Overlay.
/// Dispatches all 21 Atomic Pre-Verified Primitives (`0x01..=0x15`) cleanly with zero developer jargon,
/// swipe-left dissolve physics, 1-tap Pin/Favorite, and built-in French Voice Mutation (`QelyaSpeechDictationController`).
public struct EphemeralCardOverlay: View {
    @Bindable var store: LiquidCoreStore
    @State private var dragOffsetX: CGFloat = 0
    @State private var voiceController = QelyaSpeechDictationController()

    public init(store: LiquidCoreStore) {
        self.store = store
    }

    public var body: some View {
        if let card = store.ephemeralStack.last {
            let isPinned = store.isCardPinned(card.cardId)

            ZStack {
                LiquidTokens.Colors.overlayScrim
                    .ignoresSafeArea()
                    .onTapGesture {
                        dissolveCard()
                    }

                VStack(spacing: 0) {
                    HStack(alignment: .center, spacing: 10) {
                        VStack(alignment: .leading, spacing: 2) {
                            HStack(spacing: 6) {
                                Circle()
                                    .fill(LiquidTokens.Colors.accent(for: card.tone))
                                    .frame(width: 7, height: 7)
                                Text("CARTE INSTANTANÉE")
                                    .font(LiquidTokens.Typography.eyebrow)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            }
                            Text(card.title)
                                .font(LiquidTokens.Typography.cardTitle)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            Text(card.subtitle)
                                .font(LiquidTokens.Typography.caption)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        }

                        Spacer()

                        HStack(spacing: 8) {
                            Button {
                                withAnimation(LiquidTokens.Motion.microTap) {
                                    store.togglePinCard(card.cardId)
                                }
                            } label: {
                                Image(systemName: isPinned ? "pin.fill" : "pin")
                                    .font(.system(size: 13, weight: .semibold))
                                    .foregroundStyle(isPinned ? LiquidTokens.Colors.accentAlert : LiquidTokens.Colors.textSecondary)
                                    .frame(width: 32, height: 32)
                                    .background(
                                        Circle().fill(
                                            isPinned
                                                ? LiquidTokens.Colors.accentAlert.opacity(0.18)
                                                : LiquidTokens.Colors.cardElevated
                                        )
                                    )
                                    .overlay(
                                        Circle().strokeBorder(
                                            isPinned ? LiquidTokens.Colors.accentAlert.opacity(0.6) : LiquidTokens.Colors.cardBorder,
                                            lineWidth: 1
                                        )
                                    )
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel(isPinned ? "Retirer des favoris" : "Épingler la carte")

                            Button {
                                dissolveCard()
                            } label: {
                                Image(systemName: "xmark")
                                    .font(.system(size: 13, weight: .bold))
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                    .frame(width: 32, height: 32)
                                    .background(Circle().fill(LiquidTokens.Colors.cardElevated))
                                    .overlay(Circle().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel("Fermer la carte")
                        }
                    }
                    .padding(.horizontal, LiquidTokens.Layout.cardPadding)
                    .padding(.top, LiquidTokens.Layout.cardPadding)
                    .padding(.bottom, 12)

                    Divider()
                        .overlay(LiquidTokens.Colors.cardBorder)

                    ScrollView(.vertical, showsIndicators: false) {
                        VStack(alignment: .leading, spacing: LiquidTokens.Layout.sectionSpacing) {
                            ForEach(card.nodes) { node in
                                EphemeralPrimitiveNodeView(store: store, card: card, node: node)
                            }

                            voiceMutationStrip(for: card)

                            HStack(spacing: 5) {
                                Image(systemName: "arrow.left")
                                Text("Glisser vers la gauche pour fermer")
                            }
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary.opacity(0.75))
                            .frame(maxWidth: .infinity, alignment: .center)
                            .padding(.top, 2)
                        }
                        .padding(LiquidTokens.Layout.cardPadding)
                    }
                }
                .liquidCardSurface(
                    cornerRadius: LiquidTokens.Layout.cardCornerRadius,
                    borderColor: LiquidTokens.Colors.accent(for: card.tone).opacity(0.45)
                )
                .padding(.horizontal, 14)
                .padding(.top, 12)
                .padding(.bottom, 118)
                .offset(x: dragOffsetX)
                .opacity(max(0.25, 1.0 - Double(abs(min(0, dragOffsetX))) / 260.0))
                .rotationEffect(.degrees(Double(min(0, dragOffsetX)) / 42.0))
                .gesture(
                    DragGesture(minimumDistance: 18)
                        .onChanged { value in
                            if value.translation.width < 0 && abs(value.translation.width) > abs(value.translation.height) {
                                dragOffsetX = value.translation.width
                            }
                        }
                        .onEnded { value in
                            if value.translation.width < -110 || value.predictedEndTranslation.width < -180 {
                                dissolveCard()
                            } else {
                                withAnimation(LiquidTokens.Motion.ephemeralPresent) {
                                    dragOffsetX = 0
                                }
                            }
                        }
                )
                .transition(.asymmetric(
                    insertion: .move(edge: .bottom).combined(with: .opacity),
                    removal: .move(edge: .leading).combined(with: .opacity)
                ))
                .onDisappear {
                    voiceController.stopListening()
                }
            }
        }
    }

    @ViewBuilder
    private func voiceMutationStrip(for card: EphemeralCard) -> some View {
        let chips = contextualMutationChips(for: card)
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                Button {
                    LiquidTokens.Haptics.medium()
                    voiceController.toggleListening(fallbackHint: chips.first) { transcript in
                        Task { await store.triggerVoiceMutation(transcript: transcript) }
                    }
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: voiceController.isListening ? "waveform.circle.fill" : "mic.fill")
                            .font(.system(size: 13, weight: .semibold))
                        Text(voiceController.isListening ? "À l'écoute… (toucher pour envoyer)" : "Ajuster à la voix")
                            .font(LiquidTokens.Typography.caption.weight(.semibold))
                    }
                    .foregroundStyle(voiceController.isListening ? LiquidTokens.Colors.canvasBackground : LiquidTokens.Colors.accentAction)
                    .padding(.horizontal, 11)
                    .padding(.vertical, 7)
                    .background(
                        Capsule().fill(
                            voiceController.isListening
                                ? LiquidTokens.Colors.accentAction
                                : LiquidTokens.Colors.accentAction.opacity(0.14)
                        )
                    )
                    .overlay(
                        Capsule().strokeBorder(LiquidTokens.Colors.accentAction.opacity(0.45), lineWidth: 1)
                    )
                }
                .buttonStyle(.plain)

                if !voiceController.liveTranscript.isEmpty {
                    Text("« \(voiceController.liveTranscript) »")
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        .lineLimit(1)
                }
                Spacer()
            }

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 7) {
                    ForEach(chips, id: \.self) { suggestion in
                        Button {
                            LiquidTokens.Haptics.light()
                            Task { await store.triggerVoiceMutation(transcript: suggestion) }
                        } label: {
                            Text("« \(suggestion) »")
                                .font(LiquidTokens.Typography.caption)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 6)
                                .background(Capsule().fill(LiquidTokens.Colors.cardElevated))
                                .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
        }
        .padding(.top, 4)
    }

    private func contextualMutationChips(for card: EphemeralCard) -> [String] {
        let lower = card.title.lowercased()
        if lower.contains("partage") || lower.contains("addition") {
            return ["Partager à parts égales", "Inclure un pourboire de 10 %", "Convertir en euros"]
        }
        if lower.contains("météo") {
            return ["Météo Tokyo", "Déjeuner abrité dans le Marais", "Itinéraire Ligne 14"]
        }
        if lower.contains("déjeuner") || lower.contains("marais") {
            return ["Moins de 15 €", "Partager l'addition", "Option la plus rapide"]
        }
        return ["Partager à parts égales", "Simuler un prêt", "Météo Paris", "Quiz Tokyo"]
    }

    private func dissolveCard() {
        voiceController.stopListening()
        withAnimation(LiquidTokens.Motion.ephemeralDissolve) {
            dragOffsetX = 0
            store.dismissTopEphemeralCard()
        }
    }
}

// MARK: - Complete 21 Atomic Primitives Dispatcher (`0x01..=0x15`)

private struct EphemeralPrimitiveNodeView: View {
    @Bindable var store: LiquidCoreStore
    let card: EphemeralCard
    let node: PrimitiveNode

    var body: some View {
        switch node {
        case .headerStat(_, let data):
            HeaderStatPrimitiveView(data: data)

        case .spatialMiniMap(_, let data):
            SpatialMiniMapPrimitiveView(data: data)

        case .optionSelector(let nodeId, let data):
            OptionSelectorPrimitiveView(data: data) { optionId in
                withAnimation(LiquidTokens.Motion.microTap) {
                    store.selectOption(cardId: card.cardId, nodeId: nodeId, optionId: optionId)
                }
            }

        case .splitAllocator(let nodeId, let data):
            SplitAllocatorPrimitiveView(data: data) { participantId, newShareMinor in
                Task {
                    await store.updateSplitParticipant(
                        cardId: card.cardId,
                        nodeId: nodeId,
                        participantId: participantId,
                        newShareMinor: newShareMinor
                    )
                }
            }

        case .timeSlotPicker(let nodeId, let data):
            TimeSlotPickerPrimitiveView(data: data) { slotId in
                withAnimation(LiquidTokens.Motion.microTap) {
                    store.selectTimeSlot(cardId: card.cardId, nodeId: nodeId, slotId: slotId)
                }
            }

        case .verifiedPayTrigger(_, let data):
            VerifiedPayTriggerView(data: data) { trigger in
                try await store.authorizeAndSettlePayment(trigger: trigger)
            }

        case .subscriptionGuard(_, let data):
            SubscriptionGuardPrimitiveView(data: data) {
                Task { await store.toggleSubscriptionFreeze(subscriptionId: data.subscriptionId) }
            }

        case .timelineStream(_, let data):
            TimelineStreamPrimitiveView(data: data)

        case .projectMicroAction(_, let data):
            ProjectMicroActionPrimitiveView(data: data) {
                Task { await store.toggleExecutionMicroAction(projectId: data.projectId) }
            }

        case .priceComparator(_, let data):
            PriceComparatorPrimitiveView(data: data)

        case .filteredList(_, let data):
            FilteredListPrimitiveView(data: data)

        case .qrPayBadge(_, let data):
            QrPayBadgePrimitiveView(data: data)

        case .alertBanner(_, let data):
            AlertBannerPrimitiveView(data: data) { intent in
                Task { await store.submitIntent(intent) }
            }

        case .progressSkeleton(_, let data):
            ProgressSkeletonPrimitiveView(data: data)

        case .actionChipRow(_, let chips):
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    ForEach(chips) { chip in
                        Button {
                            LiquidTokens.Haptics.light()
                            Task { await store.submitIntent(chip.intentCommand) }
                        } label: {
                            Text(chip.label)
                                .font(LiquidTokens.Typography.caption)
                                .foregroundStyle(LiquidTokens.Colors.accent(for: chip.tone))
                                .padding(.horizontal, 12)
                                .padding(.vertical, 7)
                                .background(
                                    Capsule().fill(LiquidTokens.Colors.accent(for: chip.tone).opacity(0.14))
                                )
                                .overlay(
                                    Capsule().strokeBorder(LiquidTokens.Colors.accent(for: chip.tone).opacity(0.45), lineWidth: 1)
                                )
                        }
                        .buttonStyle(.plain)
                    }
                }
            }

        case .weatherWidget(_, let data):
            WeatherWidgetView(data: data)

        case .calculatorCard(_, let data):
            CalculatorCardView(data: data)

        case .quizCard(_, let data):
            QuizCardView(data: data, currentStreak: store.quizStreak) { score, total in
                store.recordQuizResult(score: score, total: total)
            }

        case .knowledgeCard(_, let data):
            KnowledgeCardView(data: data)

        case .dataTable(_, let data):
            DataTableView(data: data)

        case .permissionGateCard(_, let data):
            PermissionGateCardView(data: data) { decision in
                Task {
                    await store.resolvePermission(requestId: data.requestId, decision: decision)
                }
            }
        }
    }
}

// MARK: - 0x01 HeaderStat

private struct HeaderStatPrimitiveView: View {
    let data: HeaderStatData

    var body: some View {
        HStack(alignment: .center) {
            VStack(alignment: .leading, spacing: 3) {
                Text(data.title)
                    .font(LiquidTokens.Typography.eyebrow)
                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                HStack(alignment: .firstTextBaseline, spacing: 8) {
                    Text(data.value)
                        .font(LiquidTokens.Typography.heroMetric)
                        .foregroundStyle(LiquidTokens.Colors.accent(for: data.tone))
                    Text(data.unit)
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                }
            }
            Spacer()
            if let badge = data.deltaBadge {
                Text(badge)
                    .font(LiquidTokens.Typography.monoLabel)
                    .foregroundStyle(LiquidTokens.Colors.accent(for: data.tone))
                    .padding(.horizontal, 9)
                    .padding(.vertical, 5)
                    .background(Capsule().fill(LiquidTokens.Colors.accent(for: data.tone).opacity(0.16)))
            }
        }
        .padding(14)
        .background(
            RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                .fill(LiquidTokens.Colors.cardElevated)
        )
    }
}

// MARK: - 0x02 SpatialMiniMap

private struct SpatialMiniMapPrimitiveView: View {
    let data: SpatialMiniMapData

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            GeometryReader { geo in
                ZStack {
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .fill(LiquidTokens.Colors.canvasBackground)

                    Canvas { ctx, size in
                        var route = Path()
                        route.move(to: CGPoint(x: size.width * 0.18, y: size.height * 0.72))
                        route.addQuadCurve(
                            to: CGPoint(x: size.width * 0.76, y: size.height * 0.34),
                            control: CGPoint(x: size.width * 0.48, y: size.height * 0.62)
                        )
                        ctx.stroke(
                            route,
                            with: .color(LiquidTokens.Colors.accentAction),
                            style: StrokeStyle(lineWidth: 2.5, lineCap: .round, dash: [5, 4])
                        )

                        let originRect = CGRect(x: size.width * 0.18 - 4, y: size.height * 0.72 - 4, width: 8, height: 8)
                        ctx.fill(Path(ellipseIn: originRect), with: .color(LiquidTokens.Colors.textPrimary))
                    }

                    ForEach(Array(data.markers.enumerated()), id: \.element.id) { idx, marker in
                        let pos = CGPoint(
                            x: geo.size.width * (idx == 0 ? 0.74 : idx == 1 ? 0.50 : 0.34),
                            y: geo.size.height * (idx == 0 ? 0.34 : idx == 1 ? 0.58 : 0.28)
                        )
                        Text("\(marker.priceLabel) • \(marker.etaMin) min")
                            .font(LiquidTokens.Typography.monoLabel)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            .padding(.horizontal, 8)
                            .padding(.vertical, 4)
                            .background(Capsule().fill(LiquidTokens.Colors.cardSurface))
                            .overlay(
                                Capsule().strokeBorder(
                                    marker.highlight ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.cardBorder,
                                    lineWidth: 1
                                )
                            )
                            .position(pos)
                    }
                }
                .overlay(
                    RoundedRectangle(cornerRadius: 14, style: .continuous)
                        .strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1)
                )
            }
            .frame(height: 122)

            HStack {
                Image(systemName: "figure.walk")
                    .foregroundStyle(LiquidTokens.Colors.accentAction)
                Text(data.routeLabel)
                    .font(LiquidTokens.Typography.caption)
                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                Spacer()
            }
        }
    }
}

// MARK: - 0x03 OptionSelector

private struct OptionSelectorPrimitiveView: View {
    let data: OptionSelectorData
    let onSelect: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(data.prompt)
                .font(LiquidTokens.Typography.eyebrow)
                .foregroundStyle(LiquidTokens.Colors.textSecondary)

            ForEach(data.options) { option in
                let isSelected = option.id == data.selectedId
                Button {
                    LiquidTokens.Haptics.light()
                    onSelect(option.id)
                } label: {
                    HStack(spacing: 10) {
                        Image(systemName: isSelected ? "checkmark.circle.fill" : "circle")
                            .font(.system(size: 17, weight: .semibold))
                            .foregroundStyle(
                                isSelected ? LiquidTokens.Colors.accentAction : LiquidTokens.Colors.textSecondary
                            )

                        VStack(alignment: .leading, spacing: 2) {
                            HStack(spacing: 6) {
                                Text(option.title)
                                    .font(LiquidTokens.Typography.headline)
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                if let badge = option.badge {
                                    Text(badge)
                                        .font(LiquidTokens.Typography.monoLabel)
                                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 2)
                                        .background(Capsule().fill(LiquidTokens.Colors.accentAction.opacity(0.15)))
                                }
                            }
                            Text("\(option.subtitle) • \(option.metric)")
                                .font(LiquidTokens.Typography.caption)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        }

                        Spacer()

                        Text(LiquidCurrency.format(minor: option.priceMinor, currency: option.currency))
                            .font(LiquidTokens.Typography.numericBody)
                            .foregroundStyle(
                                isSelected ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.textPrimary
                            )
                    }
                    .padding(12)
                    .background(
                        RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                            .fill(isSelected ? LiquidTokens.Colors.accentAction.opacity(0.12) : LiquidTokens.Colors.cardElevated)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                            .strokeBorder(
                                isSelected ? LiquidTokens.Colors.accentAction : LiquidTokens.Colors.cardBorder,
                                lineWidth: 1
                            )
                    )
                }
                .buttonStyle(.plain)
            }
        }
    }
}

// MARK: - 0x04 SplitAllocator (Cent-Exact Conservation)

private struct SplitAllocatorPrimitiveView: View {
    let data: SplitAllocatorData
    let onAdjustShare: (String, Int64) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("RÉPARTITION AU CENTIME PRÈS")
                    .font(LiquidTokens.Typography.eyebrow)
                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                Spacer()
                Text(data.isExactSumValid ? "TOTAL EXACT" : "AJUSTEMENT")
                    .font(LiquidTokens.Typography.monoLabel)
                    .foregroundStyle(
                        data.isExactSumValid ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.accentAlert
                    )
            }

            ForEach(data.participants) { participant in
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Text(participant.name)
                            .font(LiquidTokens.Typography.headline)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        if participant.paid {
                            Text("HÔTE")
                                .font(LiquidTokens.Typography.monoLabel)
                                .foregroundStyle(LiquidTokens.Colors.accentFinance)
                        }
                        Spacer()
                        Text(LiquidCurrency.format(minor: participant.shareMinor, currency: data.currency))
                            .font(LiquidTokens.Typography.numericBody)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    }

                    HStack(spacing: 8) {
                        Button {
                            LiquidTokens.Haptics.light()
                            onAdjustShare(participant.id, max(0, participant.shareMinor - 200))
                        } label: {
                            Text("-2 €")
                                .font(LiquidTokens.Typography.monoLabel)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 5)
                                .background(Capsule().fill(LiquidTokens.Colors.cardSurface))
                                .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                        }
                        .buttonStyle(.plain)

                        GeometryReader { geo in
                            let ratio = data.totalMinor > 0
                                ? CGFloat(participant.shareMinor) / CGFloat(data.totalMinor)
                                : 0
                            ZStack(alignment: .leading) {
                                Capsule().fill(LiquidTokens.Colors.cardBorder)
                                Capsule()
                                    .fill(LiquidTokens.Colors.accentFinance)
                                    .frame(width: geo.size.width * min(1.0, max(0.0, ratio)))
                            }
                        }
                        .frame(height: 6)

                        Button {
                            LiquidTokens.Haptics.light()
                            onAdjustShare(participant.id, min(data.totalMinor, participant.shareMinor + 200))
                        } label: {
                            Text("+2 €")
                                .font(LiquidTokens.Typography.monoLabel)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 5)
                                .background(Capsule().fill(LiquidTokens.Colors.cardSurface))
                                .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                        }
                        .buttonStyle(.plain)
                    }
                }
                .padding(12)
                .background(
                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                        .fill(LiquidTokens.Colors.cardElevated)
                )
            }
        }
    }
}

// MARK: - 0x05 TimeSlotPicker

private struct TimeSlotPickerPrimitiveView: View {
    let data: TimeSlotPickerData
    let onSelectSlot: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(data.dateLabel)
                .font(LiquidTokens.Typography.eyebrow)
                .foregroundStyle(LiquidTokens.Colors.textSecondary)

            HStack(spacing: 8) {
                ForEach(data.slots) { slot in
                    let isSelected = slot.id == data.selectedSlotId
                    Button {
                        LiquidTokens.Haptics.light()
                        onSelectSlot(slot.id)
                    } label: {
                        VStack(spacing: 4) {
                            Text(slot.timeLabel)
                                .font(LiquidTokens.Typography.numericBody)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            Text(slot.marginLabel)
                                .font(LiquidTokens.Typography.monoLabel)
                                .foregroundStyle(
                                    slot.conflict
                                        ? LiquidTokens.Colors.accentAlert
                                        : (slot.recommended ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.textSecondary)
                                )
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 10)
                        .background(
                            RoundedRectangle(cornerRadius: 12, style: .continuous)
                                .fill(isSelected ? LiquidTokens.Colors.accentAction.opacity(0.18) : LiquidTokens.Colors.cardElevated)
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: 12, style: .continuous)
                                .strokeBorder(
                                    isSelected ? LiquidTokens.Colors.accentAction : LiquidTokens.Colors.cardBorder,
                                    lineWidth: 1
                                )
                        )
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }
}

// MARK: - 0x0A PriceComparator

private struct PriceComparatorPrimitiveView: View {
    let data: PriceComparatorData

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(data.productName)
                        .font(LiquidTokens.Typography.headline)
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    Text("Meilleur prix vérifié : \(data.merchantOnline)")
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                }
                Spacer()
                Text("-\(LiquidCurrency.format(minor: data.savingsMinor, currency: data.currency))")
                    .font(LiquidTokens.Typography.monoLabel)
                    .foregroundStyle(LiquidTokens.Colors.accentFinance)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 4)
                    .background(Capsule().fill(LiquidTokens.Colors.accentFinance.opacity(0.16)))
            }

            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("PRIX MAGASIN")
                        .font(LiquidTokens.Typography.monoLabel)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    Text(LiquidCurrency.format(minor: data.storePriceMinor, currency: data.currency))
                        .font(LiquidTokens.Typography.numericBody)
                        .foregroundStyle(LiquidTokens.Colors.accentAlert)
                        .strikethrough(true, color: LiquidTokens.Colors.accentAlert)
                }
                Spacer()
                VStack(alignment: .trailing, spacing: 2) {
                    Text("EN LIGNE VÉRIFIÉ")
                        .font(LiquidTokens.Typography.monoLabel)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    Text(LiquidCurrency.format(minor: data.bestOnlineMinor, currency: data.currency))
                        .font(LiquidTokens.Typography.cardTitle.monospacedDigit())
                        .foregroundStyle(LiquidTokens.Colors.accentFinance)
                }
            }

            if !data.priceHistory.isEmpty {
                let maxPrice = max(1, data.priceHistory.map(\.priceMinor).max() ?? 1)
                let minPrice = data.priceHistory.map(\.priceMinor).min() ?? 0
                let span = max(1, maxPrice - minPrice)

                HStack(alignment: .bottom, spacing: 8) {
                    ForEach(data.priceHistory) { pt in
                        let norm = CGFloat(pt.priceMinor - minPrice) / CGFloat(span)
                        VStack(spacing: 4) {
                            RoundedRectangle(cornerRadius: 4, style: .continuous)
                                .fill(
                                    pt.priceMinor == data.bestOnlineMinor
                                        ? LiquidTokens.Colors.accentFinance
                                        : LiquidTokens.Colors.accentAction.opacity(0.55)
                                )
                                .frame(height: 16 + norm * 34)
                            Text(pt.dateLabel)
                                .font(LiquidTokens.Typography.monoLabel)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        }
                        .frame(maxWidth: .infinity)
                    }
                }
                .padding(.top, 4)
            }
        }
        .padding(14)
        .background(
            RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                .fill(LiquidTokens.Colors.cardElevated)
        )
    }
}

// MARK: - 0x0B FilteredList

private struct FilteredListPrimitiveView: View {
    let data: FilteredListData
    @State private var selectedTag: String? = nil

    private var filteredItems: [FilteredListItem] {
        guard let selectedTag else { return data.items }
        return data.items.filter { $0.tags.contains(selectedTag) }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(data.heading)
                .font(LiquidTokens.Typography.eyebrow)
                .foregroundStyle(LiquidTokens.Colors.textSecondary)

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    filterChip(label: "Tout", active: selectedTag == nil) {
                        selectedTag = nil
                    }
                    ForEach(data.filterTags, id: \.self) { tag in
                        filterChip(label: tag, active: selectedTag == tag) {
                            selectedTag = (selectedTag == tag) ? nil : tag
                        }
                    }
                }
            }

            ForEach(filteredItems) { item in
                HStack(spacing: 10) {
                    Circle()
                        .fill(item.compatible ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.accentAlert)
                        .frame(width: 7, height: 7)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(item.title)
                            .font(LiquidTokens.Typography.headline)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        Text(item.subtitle)
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    }
                    Spacer()
                    Text(item.priceLabel)
                        .font(LiquidTokens.Typography.numericBody)
                        .foregroundStyle(
                            item.compatible ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.textSecondary
                        )
                }
                .padding(10)
                .background(
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .fill(LiquidTokens.Colors.cardElevated)
                )
            }
        }
    }

    @ViewBuilder
    private func filterChip(label: String, active: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(label)
                .font(LiquidTokens.Typography.caption)
                .foregroundStyle(active ? LiquidTokens.Colors.textPrimary : LiquidTokens.Colors.textSecondary)
                .padding(.horizontal, 10)
                .padding(.vertical, 5)
                .background(
                    Capsule().fill(active ? LiquidTokens.Colors.accentAction.opacity(0.28) : LiquidTokens.Colors.cardElevated)
                )
                .overlay(
                    Capsule().strokeBorder(
                        active ? LiquidTokens.Colors.accentAction : LiquidTokens.Colors.cardBorder,
                        lineWidth: 1
                    )
                )
        }
        .buttonStyle(.plain)
    }
}

// MARK: - 0x0D AlertBanner

private struct AlertBannerPrimitiveView: View {
    let data: AlertBannerData
    let onAction: (String) -> Void

    var body: some View {
        let color = LiquidTokens.Colors.accent(for: data.tone)
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                Image(systemName: data.tone == .alert ? "exclamationmark.triangle.fill" : "checkmark.seal.fill")
                    .foregroundStyle(color)
                Text(data.title)
                    .font(LiquidTokens.Typography.headline)
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
            }
            Text(data.message)
                .font(LiquidTokens.Typography.body)
                .foregroundStyle(LiquidTokens.Colors.textSecondary)

            if let label = data.actionLabel, let intent = data.actionIntent {
                Button {
                    onAction(intent)
                } label: {
                    Text(label)
                        .font(LiquidTokens.Typography.caption.weight(.semibold))
                        .foregroundStyle(color)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(Capsule().fill(color.opacity(0.18)))
                }
                .buttonStyle(.plain)
                .padding(.top, 2)
            }
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(
            RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                .fill(color.opacity(0.10))
        )
        .overlay(
            RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                .strokeBorder(color.opacity(0.5), lineWidth: 1)
        )
    }
}

// MARK: - 0x0E ProgressSkeleton

private struct ProgressSkeletonPrimitiveView: View {
    let data: ProgressSkeletonData

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack {
                Text(data.stageLabel)
                    .font(LiquidTokens.Typography.caption)
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                Spacer()
                Text("\(data.progressPct) %")
                    .font(LiquidTokens.Typography.monoLabel)
                    .foregroundStyle(LiquidTokens.Colors.accentAction)
            }
            GeometryReader { geo in
                ZStack(alignment: .leading) {
                    Capsule().fill(LiquidTokens.Colors.cardBorder)
                    Capsule()
                        .fill(LiquidTokens.Colors.accentAction)
                        .frame(width: geo.size.width * (CGFloat(min(100, max(0, data.progressPct))) / 100.0))
                }
            }
            .frame(height: 5)
        }
        .padding(12)
        .background(
            RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                .fill(LiquidTokens.Colors.cardElevated)
        )
    }
}
