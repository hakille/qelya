package os.liquidcards.ui

import android.content.Context
import android.content.Intent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Bookmark
import androidx.compose.material.icons.filled.BookmarkBorder
import androidx.compose.material.icons.filled.CenterFocusWeak
import androidx.compose.material.icons.filled.Fingerprint
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.Mic
import androidx.compose.material.icons.filled.PushPin
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.Shield
import androidx.compose.material.icons.filled.VerifiedUser
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import os.liquidcards.design.AmbientAuroraBackdrop
import os.liquidcards.design.LiquidTokens
import os.liquidcards.design.QelyaBrandMark

/**
 * Presentation model for the Card History & Favorites Sheet.
 */
data class HistoryCardUiItem(
    val id: String,
    val title: String,
    val subtitle: String,
    val query: String,
    val sourceLabel: String,
    val timestampLabel: String,
    val pinned: Boolean
)

/**
 * Opens the native Android share sheet (`Intent.ACTION_SEND`) for any Qelya card or summary.
 */
fun shareQelyaText(context: Context, title: String, body: String) {
    val shareIntent = Intent(Intent.ACTION_SEND).apply {
        type = "text/plain"
        putExtra(Intent.EXTRA_SUBJECT, "Qelya · $title")
        putExtra(Intent.EXTRA_TEXT, "$title\n$body\n\nPartagé depuis Qelya")
    }
    runCatching {
        context.startActivity(Intent.createChooser(shareIntent, "Partager avec…"))
    }
}

// ============================================================================
// CardHistoryBottomSheet — Recent Generated Cards, Pin/Unpin & Native Share
// ============================================================================

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CardHistoryBottomSheet(
    entries: List<HistoryCardUiItem>,
    onDismiss: () -> Unit,
    onReopenEntry: (HistoryCardUiItem) -> Unit,
    onTogglePin: (String) -> Unit
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val context = LocalContext.current
    var filterTab by remember { mutableIntStateOf(0) } // 0 = Récentes, 1 = Épinglées

    val displayed = remember(entries, filterTab) {
        if (filterTab == 1) entries.filter { it.pinned }
        else entries.sortedByDescending { it.pinned }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = LiquidTokens.Colors.CardSurface,
        contentColor = LiquidTokens.Colors.TextPrimary
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        text = "Cartes & Favoris",
                        style = LiquidTokens.TypographyTokens.CardTitle,
                        color = LiquidTokens.Colors.TextPrimary
                    )
                    Text(
                        text = "${entries.size} carte(s) récente(s) · ${entries.count { it.pinned }} épinglée(s)",
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = LiquidTokens.Colors.TextSecondary
                    )
                }
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(CircleShape)
                        .background(LiquidTokens.Colors.AccentAction.copy(alpha = 0.16f)),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        imageVector = Icons.Filled.History,
                        contentDescription = null,
                        tint = LiquidTokens.Colors.AccentAction,
                        modifier = Modifier.size(18.dp)
                    )
                }
            }

            // Segmented Switch: Toutes / Épinglées
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.CanvasBackground)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                    .padding(4.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                listOf("Toutes (${entries.size})", "Épinglées (${entries.count { it.pinned }})").forEachIndexed { idx, label ->
                    val active = filterTab == idx
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .clip(CircleShape)
                            .background(if (active) LiquidTokens.Colors.CardSurfaceElevated else Color.Transparent)
                            .clickable { filterTab = idx }
                            .padding(vertical = 8.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = label,
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = if (active) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.TextSecondary
                        )
                    }
                }
            }

            if (displayed.isEmpty()) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(16.dp))
                        .background(LiquidTokens.Colors.CanvasBackground)
                        .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(16.dp))
                        .padding(24.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Icon(
                        imageVector = Icons.Filled.BookmarkBorder,
                        contentDescription = null,
                        tint = LiquidTokens.Colors.TextSecondary,
                        modifier = Modifier.size(28.dp)
                    )
                    Text(
                        text = if (filterTab == 1) "Aucune carte épinglée" else "Aucune carte dans l'historique",
                        style = LiquidTokens.TypographyTokens.Headline,
                        color = LiquidTokens.Colors.TextPrimary
                    )
                    Text(
                        text = "Lancez une recherche météo, calcul, savoir ou quiz pour la retrouver ici en 1 geste.",
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = LiquidTokens.Colors.TextSecondary,
                        textAlign = TextAlign.Center
                    )
                }
            } else {
                displayed.forEach { item ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(16.dp))
                            .background(LiquidTokens.Colors.CanvasBackground)
                            .border(
                                width = 1.dp,
                                color = if (item.pinned) LiquidTokens.Colors.PillarArgent.copy(alpha = 0.45f)
                                else LiquidTokens.Colors.CardBorder,
                                shape = RoundedCornerShape(16.dp)
                            )
                            .clickable {
                                onDismiss()
                                onReopenEntry(item)
                            }
                            .padding(13.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Column(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(3.dp)
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                if (item.pinned) {
                                    Icon(
                                        imageVector = Icons.Filled.PushPin,
                                        contentDescription = "Épinglée",
                                        tint = LiquidTokens.Colors.PillarArgent,
                                        modifier = Modifier.size(12.dp)
                                    )
                                }
                                Text(
                                    text = item.sourceLabel.uppercase(),
                                    style = LiquidTokens.TypographyTokens.Eyebrow,
                                    color = if (item.pinned) LiquidTokens.Colors.PillarArgent else LiquidTokens.Colors.AccentAction,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                                Text(
                                    text = "· ${item.timestampLabel}",
                                    style = LiquidTokens.TypographyTokens.MonoTelemetry,
                                    color = LiquidTokens.Colors.TextSecondary
                                )
                            }
                            Text(
                                text = item.title,
                                style = LiquidTokens.TypographyTokens.Headline,
                                color = LiquidTokens.Colors.TextPrimary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            if (item.subtitle.isNotBlank()) {
                                Text(
                                    text = item.subtitle,
                                    style = LiquidTokens.TypographyTokens.Caption,
                                    color = LiquidTokens.Colors.TextSecondary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                        }

                        // Pin / Unpin button
                        Box(
                            modifier = Modifier
                                .size(34.dp)
                                .clip(CircleShape)
                                .background(
                                    if (item.pinned) LiquidTokens.Colors.PillarArgent.copy(alpha = 0.16f)
                                    else LiquidTokens.Colors.CardSurfaceElevated
                                )
                                .border(
                                    1.dp,
                                    if (item.pinned) LiquidTokens.Colors.PillarArgent else LiquidTokens.Colors.CardBorder,
                                    CircleShape
                                )
                                .clickable { onTogglePin(item.id) },
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(
                                imageVector = if (item.pinned) Icons.Filled.Bookmark else Icons.Filled.BookmarkBorder,
                                contentDescription = if (item.pinned) "Désépingler" else "Épingler",
                                tint = if (item.pinned) LiquidTokens.Colors.PillarArgent else LiquidTokens.Colors.TextSecondary,
                                modifier = Modifier.size(16.dp)
                            )
                        }

                        // Native Share button
                        Box(
                            modifier = Modifier
                                .size(34.dp)
                                .clip(CircleShape)
                                .background(LiquidTokens.Colors.CardSurfaceElevated)
                                .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                                .clickable {
                                    shareQelyaText(
                                        context = context,
                                        title = item.title,
                                        body = item.subtitle.ifBlank { item.query }
                                    )
                                },
                            contentAlignment = Alignment.Center
                        ) {
                            Icon(
                                imageVector = Icons.Filled.Share,
                                contentDescription = "Partager",
                                tint = LiquidTokens.Colors.TextPrimary,
                                modifier = Modifier.size(15.dp)
                            )
                        }
                    }
                }
            }
        }
    }
}

// ============================================================================
// QelyaOnboardingOverlay — 3-Slide Flagship OLED First-Launch Presentation
// ============================================================================

private data class OnboardingSlide(
    val eyebrow: String,
    val title: String,
    val description: String,
    val accent: Color,
    val highlights: List<Pair<String, String>>
)

private val OnboardingSlides = listOf(
    OnboardingSlide(
        eyebrow = "BIENVENUE SUR QELYA",
        title = "Votre vie quotidienne en quatre cartes fluides",
        description = "Glissez naturellement entre Argent, Temps, Projets et Autour. Chaque carte rassemble l'essentiel sans jamais encombrer votre écran.",
        accent = LiquidTokens.Colors.PillarArgent,
        highlights = listOf(
            "Argent" to "Reste-à-vivre, carte Titane 3D & bouclier abonnements",
            "Temps" to "Météo en direct, trajets ajustés & prochains moments",
            "Projets & Autour" to "Sprints focus 15 min & radar de quartier"
        )
    ),
    OnboardingSlide(
        eyebrow = "VOIX · CAMÉRA · SAVOIR",
        title = "Parlez, pointez, agissez en un seul geste",
        description = "Dictez en français, pointez L'Œil sur une addition ou lancez une météo, une conversion de devises ou une fiche encyclopédique en direct.",
        accent = LiquidTokens.Colors.PillarTemps,
        highlights = listOf(
            "Voix française" to "Touchez le micro pour créer ou ajuster une carte",
            "L'Œil instantané" to "Additions, menus, affiches & comparateur de prix",
            "En direct" to "Météo mondiale, taux de change & savoir instantané"
        )
    ),
    OnboardingSlide(
        eyebrow = "CONFIANCE MATÉRIELLE",
        title = "Vos paiements restent toujours sous votre contrôle",
        description = "Aucune transaction ne part sans votre maintien continu de 0,8 seconde et votre validation biométrique. Vos préférences restent sur votre appareil.",
        accent = LiquidTokens.Colors.PillarProjets,
        highlights = listOf(
            "Maintien 800 ms" to "Validation tactile + empreinte ou visage obligatoire",
            "Autonomie réglable" to "Choisissez exactement ce que Qelya peut préparer",
            "Hors ligne & Direct" to "Instantané partout, avec sauvegarde locale durable"
        )
    )
)

@Composable
fun QelyaOnboardingOverlay(
    onFinish: () -> Unit,
    modifier: Modifier = Modifier
) {
    val pagerState = rememberPagerState(pageCount = { OnboardingSlides.size })
    val scope = rememberCoroutineScope()
    val currentSlide = OnboardingSlides[pagerState.currentPage]

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(LiquidTokens.Colors.CanvasBackground)
    ) {
        AmbientAuroraBackdrop(accentColor = currentSlide.accent)

        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(horizontal = 22.dp, vertical = 18.dp),
            verticalArrangement = Arrangement.SpaceBetween
        ) {
            // Top bar: Qelya Brand Mark + Skip button
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    QelyaBrandMark(size = 28.dp, isLive = true)
                    Text(
                        text = "Qelya",
                        style = LiquidTokens.TypographyTokens.Headline,
                        color = LiquidTokens.Colors.TextPrimary
                    )
                }

                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(LiquidTokens.Colors.CardSurface)
                        .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                        .clickable(onClick = onFinish)
                        .padding(horizontal = 14.dp, vertical = 7.dp)
                ) {
                    Text(
                        text = "Passer",
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = LiquidTokens.Colors.TextSecondary
                    )
                }
            }

            // Center 3-Slide HorizontalPager
            HorizontalPager(
                state = pagerState,
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
            ) { pageIndex ->
                val slide = OnboardingSlides[pageIndex]
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(vertical = 20.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center
                ) {
                    // Hero Emblem Medallion
                    Box(
                        modifier = Modifier
                            .size(92.dp)
                            .clip(RoundedCornerShape(28.dp))
                            .background(
                                Brush.linearGradient(
                                    colors = listOf(
                                        slide.accent.copy(alpha = 0.22f),
                                        LiquidTokens.Colors.CardSurface
                                    )
                                )
                            )
                            .border(1.dp, slide.accent.copy(alpha = 0.5f), RoundedCornerShape(28.dp)),
                        contentAlignment = Alignment.Center
                    ) {
                        when (pageIndex) {
                            0 -> QelyaBrandMark(size = 54.dp, isLive = true)
                            1 -> Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                Icon(Icons.Filled.CenterFocusWeak, contentDescription = null, tint = LiquidTokens.Colors.PillarArgent, modifier = Modifier.size(28.dp))
                                Icon(Icons.Filled.Mic, contentDescription = null, tint = LiquidTokens.Colors.PillarTemps, modifier = Modifier.size(28.dp))
                            }
                            else -> Icon(
                                imageVector = Icons.Filled.VerifiedUser,
                                contentDescription = null,
                                tint = LiquidTokens.Colors.PillarArgent,
                                modifier = Modifier.size(44.dp)
                            )
                        }
                    }

                    Spacer(modifier = Modifier.height(24.dp))

                    Text(
                        text = slide.eyebrow,
                        style = LiquidTokens.TypographyTokens.Eyebrow,
                        color = slide.accent,
                        textAlign = TextAlign.Center
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                    Text(
                        text = slide.title,
                        style = LiquidTokens.TypographyTokens.CardTitle,
                        color = LiquidTokens.Colors.TextPrimary,
                        textAlign = TextAlign.Center
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                    Text(
                        text = slide.description,
                        style = LiquidTokens.TypographyTokens.Body,
                        color = LiquidTokens.Colors.TextSecondary,
                        textAlign = TextAlign.Center
                    )

                    Spacer(modifier = Modifier.height(22.dp))

                    // Highlight Cards
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        verticalArrangement = Arrangement.spacedBy(9.dp)
                    ) {
                        slide.highlights.forEachIndexed { idx, (hTitle, hDesc) ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(14.dp))
                                    .background(LiquidTokens.Colors.CardSurface.copy(alpha = 0.92f))
                                    .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(14.dp))
                                    .padding(horizontal = 14.dp, vertical = 11.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp)
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(28.dp)
                                        .clip(CircleShape)
                                        .background(slide.accent.copy(alpha = 0.16f)),
                                    contentAlignment = Alignment.Center
                                ) {
                                    when {
                                        pageIndex == 2 && idx == 0 -> Icon(Icons.Filled.Fingerprint, contentDescription = null, tint = slide.accent, modifier = Modifier.size(16.dp))
                                        pageIndex == 2 && idx == 1 -> Icon(Icons.Filled.Shield, contentDescription = null, tint = slide.accent, modifier = Modifier.size(16.dp))
                                        else -> Text("${idx + 1}", style = LiquidTokens.TypographyTokens.Caption, color = slide.accent)
                                    }
                                }
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(hTitle, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                                    Text(hDesc, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                                }
                            }
                        }
                    }
                }
            }

            // Bottom Pagination Dots + Primary CTA
            Column(
                modifier = Modifier.fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(16.dp)
            ) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    OnboardingSlides.indices.forEach { idx ->
                        val active = pagerState.currentPage == idx
                        val width by animateDpAsState(targetValue = if (active) 24.dp else 8.dp, label = "dotW")
                        val dotColor by animateColorAsState(
                            targetValue = if (active) currentSlide.accent else LiquidTokens.Colors.CardBorder,
                            label = "dotColor"
                        )
                        Box(
                            modifier = Modifier
                                .height(8.dp)
                                .width(width)
                                .clip(CircleShape)
                                .background(dotColor)
                        )
                    }
                }

                val isLastPage = pagerState.currentPage == OnboardingSlides.lastIndex
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(16.dp))
                        .background(
                            Brush.horizontalGradient(
                                colors = listOf(
                                    LiquidTokens.Colors.AccentAction,
                                    LiquidTokens.Colors.PillarArgent
                                )
                            )
                        )
                        .clickable {
                            if (isLastPage) {
                                onFinish()
                            } else {
                                scope.launch { pagerState.animateScrollToPage(pagerState.currentPage + 1) }
                            }
                        }
                        .padding(vertical = 15.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = if (isLastPage) "Commencer avec Qelya" else "Continuer",
                        style = LiquidTokens.TypographyTokens.Headline,
                        color = LiquidTokens.Colors.CanvasBackground
                    )
                }
            }
        }
    }
}
