/*
 * SimpMusic - https://github.com/maxrave-dev/SimpMusic
 * Copyright (C) 2023-present maxrave-dev and contributors
 *
 * Licensed under the GNU General Public License v3.0 with additional terms
 * under section 7 (see the LICENSE file). In short:
 * - Do not use this code in closed-source or non-GPL software. Any software
 *   that includes it and is distributed must be released, with its full
 *   source code, under the GPL v3.
 * - Keep this notice intact and show "Based on SimpMusic by maxrave-dev"
 *   in the app's About or Credits screen.
 * - Give modified versions a different name, application ID and icon, and do
 *   not use the SimpMusic name or logo.
 * - Do not use this code to train, fine-tune or evaluate AI models.
 *
 * Violations will be reported, including DMCA takedown notices to the
 * hosting service or app store.
 */

package com.maxrave.simpmusic.ui.component

import androidx.compose.animation.Crossfade
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.MarqueeAnimationMode
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import coil3.compose.AsyncImage
import coil3.compose.LocalPlatformContext
import coil3.request.CachePolicy
import coil3.request.ImageRequest
import coil3.request.crossfade
import com.maxrave.domain.mediaservice.handler.MediaPlayerHandler
import com.maxrave.domain.mediaservice.handler.RepeatState
import com.maxrave.simpmusic.expect.toggleMiniPlayer
import com.maxrave.simpmusic.expect.ui.PlatformBackdrop
import com.maxrave.simpmusic.expect.ui.layerBackdrop
import com.maxrave.simpmusic.extension.titleMarquee
import com.maxrave.simpmusic.ui.component.queue.QueueList
import com.maxrave.simpmusic.ui.component.queue.rememberQueueListState
import com.maxrave.simpmusic.ui.icon.Close
import com.maxrave.simpmusic.ui.icon.Favorite
import com.maxrave.simpmusic.ui.icon.FavoriteBorder
import com.maxrave.simpmusic.ui.icon.Fullscreen
import com.maxrave.simpmusic.ui.icon.KeyboardArrowRight
import com.maxrave.simpmusic.ui.icon.Lyrics
import com.maxrave.simpmusic.ui.icon.MoreVert
import com.maxrave.simpmusic.ui.icon.Pause
import com.maxrave.simpmusic.ui.icon.PictureInPictureAlt
import com.maxrave.simpmusic.ui.icon.PlayArrow
import com.maxrave.simpmusic.ui.icon.QueueMusic
import com.maxrave.simpmusic.ui.icon.Repeat
import com.maxrave.simpmusic.ui.icon.RepeatOne
import com.maxrave.simpmusic.ui.icon.Shuffle
import com.maxrave.simpmusic.ui.icon.SimpIcons
import com.maxrave.simpmusic.ui.icon.SkipNext
import com.maxrave.simpmusic.ui.icon.SkipPrevious
import com.maxrave.simpmusic.ui.icon.Star
import com.maxrave.simpmusic.ui.icon.StarBorder
import com.maxrave.simpmusic.ui.icon.VolumeOff
import com.maxrave.simpmusic.ui.icon.VolumeUp
import com.maxrave.simpmusic.ui.screen.player.content.NowPlayingContentActions
import com.maxrave.simpmusic.ui.screen.player.content.NowPlayingContentState
import com.maxrave.simpmusic.ui.theme.typo
import com.maxrave.simpmusic.viewModel.SharedViewModel
import com.maxrave.simpmusic.viewModel.UIEvent
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject
import simpmusic.composeapp.generated.resources.Res
import simpmusic.composeapp.generated.resources.crossfading
import simpmusic.composeapp.generated.resources.lyrics
import simpmusic.composeapp.generated.resources.queue
import simpmusic.composeapp.generated.resources.unavailable
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

private enum class StageRightTab {
    QUEUE,
    LYRICS,
}

private val STAGE_ARTWORK_CORNER = 14.dp
private val STAGE_BOTTOM_PILL_HEIGHT = 56.dp

private data class BokehParticle(
    val xFraction: Float,
    val yFraction: Float,
    val radiusPx: Float,
    val driftX: Float,
    val driftY: Float,
    val phase: Float,
    val alpha: Float,
)

private val STAGE_PARTICLES =
    listOf(
        BokehParticle(0.18f, 0.22f, 11f, 0.06f, 0.08f, 0.2f, 0.85f),
        BokehParticle(0.42f, 0.14f, 8f, -0.05f, 0.10f, 1.4f, 0.72f),
        BokehParticle(0.72f, 0.28f, 13f, 0.07f, -0.06f, 2.1f, 0.90f),
        BokehParticle(0.30f, 0.44f, 15f, -0.08f, 0.05f, 3.0f, 0.80f),
        BokehParticle(0.55f, 0.50f, 9f, 0.09f, 0.07f, 0.9f, 0.95f),
        BokehParticle(0.84f, 0.56f, 10f, -0.06f, -0.09f, 4.2f, 0.75f),
        BokehParticle(0.24f, 0.70f, 12f, 0.05f, -0.07f, 5.1f, 0.82f),
        BokehParticle(0.50f, 0.76f, 14f, -0.07f, -0.05f, 2.8f, 0.88f),
        BokehParticle(0.74f, 0.82f, 8f, 0.06f, -0.08f, 1.9f, 0.68f),
        BokehParticle(0.38f, 0.60f, 7f, 0.08f, 0.06f, 3.7f, 0.78f),
        BokehParticle(0.62f, 0.36f, 6f, -0.05f, 0.08f, 4.8f, 0.65f),
        BokehParticle(0.12f, 0.48f, 10f, 0.07f, -0.05f, 0.6f, 0.70f),
        BokehParticle(0.88f, 0.38f, 7f, -0.06f, 0.07f, 5.6f, 0.62f),
        BokehParticle(0.48f, 0.28f, 6f, 0.05f, 0.09f, 2.4f, 0.74f),
    )

/**
 * Additional Windows / Desktop fullscreen stage mode inspired by a dual-cover crossfade stage:
 * - Warm radial ambient backdrop tinted from the artwork palette color
 * - Top-left circular collapse chevron button and mode-switch button
 * - Two-column layout: dual side-by-side artwork with glowing bokeh particles + title/artist on the
 *   left, and tabbed Queue / Lyrics with soft edge fade on the right
 * - Floating glassmorphic bottom control pill with transport controls, mini track badge, and quick
 *   actions (like, queue/lyrics toggle, mini player, mute, close)
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun FullscreenWindowsStage(
    sharedViewModel: SharedViewModel,
    color: Color,
    state: NowPlayingContentState,
    actions: NowPlayingContentActions,
    backdrop: PlatformBackdrop,
    onSwitchMode: () -> Unit,
    onShowMoreSheet: () -> Unit,
    onDismiss: () -> Unit,
    musicServiceHandler: MediaPlayerHandler = koinInject(),
) {
    val controllerState = state.controllerState
    val screenData = state.screenData
    val isCrossfading = state.timelineState.isCrossfading
    val queue by musicServiceHandler.queueData.collectAsStateWithLifecycle()
    val queueListState = rememberQueueListState()

    var rightTab by rememberSaveable { mutableStateOf(StageRightTab.LYRICS) }
    var previousVolume by rememberSaveable {
        mutableFloatStateOf(controllerState.volume.takeIf { it > 0f } ?: 1f)
    }
    if (controllerState.volume > 0f && previousVolume != controllerState.volume) {
        previousVolume = controllerState.volume
    }

    val animatedSeed by animateColorAsState(
        targetValue = if (color == Color.Black) Color(0xFFB35A24) else color,
        animationSpec = tween(durationMillis = 1200, easing = FastOutSlowInEasing),
        label = "windowsStageSeed",
    )

    val nextQueueCover =
        remember(state.artworkQueue, state.currentOrderIndex) {
            state.artworkQueue.getOrNull(state.currentOrderIndex + 1)?.thumbnails?.maxByOrNull { it.width * it.height }?.url
        }
    val leftCoverUrl =
        when {
            isCrossfading && !state.outgoingCover.isNullOrBlank() -> state.outgoingCover
            else -> screenData.thumbnailURL
        }
    val rightCoverUrl =
        when {
            isCrossfading && !state.incomingCover.isNullOrBlank() -> state.incomingCover
            !nextQueueCover.isNullOrBlank() && nextQueueCover != leftCoverUrl -> nextQueueCover
            else -> null
        }

    val infinite = rememberInfiniteTransition(label = "stageBokeh")
    val phase =
        infinite.animateFloat(
            initialValue = 0f,
            targetValue = (2.0 * PI).toFloat(),
            animationSpec = infiniteRepeatable(tween(durationMillis = 9000, easing = LinearEasing)),
            label = "stageBokehPhase",
        )

    Box(modifier = Modifier.fillMaxSize()) {
        // Ambient radial backdrop marked as the glass backdrop source (sibling of floating pills).
        StageAmbientBackground(
            seedColor = animatedSeed,
            modifier = Modifier.fillMaxSize().layerBackdrop(backdrop),
        )

        // Top-left collapse chevron button & top-right switch back to classic landscape mode.
        Row(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .align(Alignment.TopCenter)
                    .padding(horizontal = 24.dp, vertical = 20.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            StageCircleButton(
                onClick = onDismiss,
                contentDescription = "Exit fullscreen",
            ) {
                Icon(
                    imageVector = SimpIcons.KeyboardArrowRight,
                    contentDescription = "Exit fullscreen",
                    tint = Color.White,
                    modifier = Modifier.size(20.dp),
                )
            }
            Spacer(modifier = Modifier.weight(1f))
            StageCircleButton(
                onClick = onSwitchMode,
                contentDescription = "Switch fullscreen mode",
            ) {
                Icon(
                    imageVector = SimpIcons.Fullscreen,
                    contentDescription = "Switch fullscreen mode",
                    tint = Color.White,
                    modifier = Modifier.size(18.dp),
                )
            }
        }

        // Main two-column stage
        Row(
            modifier =
                Modifier
                    .fillMaxSize()
                    .padding(
                        start = 48.dp,
                        end = 48.dp,
                        top = 72.dp,
                        bottom = 104.dp,
                    ),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            // Left column: Dual artwork + bokeh particles + status badge + track title/artist row
            Column(
                modifier =
                    Modifier
                        .weight(0.47f)
                        .fillMaxHeight()
                        .padding(end = 36.dp),
                verticalArrangement = Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                BoxWithConstraints(
                    modifier = Modifier.fillMaxWidth(),
                    contentAlignment = Alignment.Center,
                ) {
                    val hasDual = rightCoverUrl != null
                    val coverSize =
                        if (hasDual) {
                            minOf(maxWidth * 0.39f, maxHeight * 0.44f, 230.dp)
                        } else {
                            minOf(maxWidth * 0.62f, maxHeight * 0.50f, 340.dp)
                        }
                    val bridgeWidth = if (hasDual) minOf(maxWidth * 0.16f, 92.dp) else 0.dp

                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.Center,
                    ) {
                        StageArtworkCard(
                            url = leftCoverUrl,
                            modifier = Modifier.size(coverSize),
                        )
                        if (hasDual) {
                            StageParticleBridge(
                                phase = phase,
                                tintColor = lerp(animatedSeed, Color.White, 0.72f),
                                modifier =
                                    Modifier
                                        .width(bridgeWidth)
                                        .height(coverSize * 0.92f),
                            )
                            StageArtworkCard(
                                url = rightCoverUrl,
                                modifier = Modifier.size(coverSize),
                            )
                        }
                    }
                }

                Spacer(modifier = Modifier.height(26.dp))

                if (isCrossfading) {
                    Text(
                        text = stringResource(Res.string.crossfading),
                        style = typo().labelLarge.copy(fontWeight = FontWeight.SemiBold),
                        color = Color.White.copy(alpha = 0.92f),
                        textAlign = TextAlign.Center,
                    )
                    Spacer(modifier = Modifier.height(10.dp))
                }

                // Track title & artist + favorite star & more menu
                Row(
                    modifier =
                        Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = screenData.nowPlayingTitle.uppercase(),
                            style =
                                typo().headlineSmall.copy(
                                    fontWeight = FontWeight.Bold,
                                    letterSpacing = 0.4.sp,
                                ),
                            color = Color.White,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier =
                                Modifier
                                    .titleMarquee(
                                        iterations = Int.MAX_VALUE,
                                        animationMode = MarqueeAnimationMode.Immediately,
                                    ).focusable(),
                        )
                        Spacer(modifier = Modifier.height(4.dp))
                        Text(
                            text = screenData.artistName,
                            style = typo().bodyMedium,
                            color = Color.White.copy(alpha = 0.74f),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier =
                                Modifier.clickable {
                                    actions.onNavigateToArtist()
                                },
                        )
                    }
                    Spacer(modifier = Modifier.width(12.dp))
                    IconButton(onClick = { sharedViewModel.onUIEvent(UIEvent.ToggleLike) }) {
                        Icon(
                            imageVector = if (state.likeStatus) SimpIcons.Star else SimpIcons.StarBorder,
                            contentDescription = "Favorite",
                            tint = if (state.likeStatus) Color.White else Color.White.copy(alpha = 0.85f),
                            modifier = Modifier.size(22.dp),
                        )
                    }
                    IconButton(onClick = onShowMoreSheet) {
                        Icon(
                            imageVector = SimpIcons.MoreVert,
                            contentDescription = "More",
                            tint = Color.White.copy(alpha = 0.85f),
                            modifier = Modifier.size(22.dp),
                        )
                    }
                }
            }

            // Right column: Tab header (Queue / Lyrics) + active content with soft bottom fade
            Column(
                modifier =
                    Modifier
                        .weight(0.53f)
                        .fillMaxHeight()
                        .padding(start = 12.dp),
            ) {
                // Header tabs
                Row(
                    modifier =
                        Modifier
                            .fillMaxWidth()
                            .padding(bottom = 14.dp),
                    horizontalArrangement = Arrangement.Center,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    StageTabLabel(
                        title = stringResource(Res.string.queue).uppercase(),
                        selected = rightTab == StageRightTab.QUEUE,
                        onClick = { rightTab = StageRightTab.QUEUE },
                    )
                    Spacer(modifier = Modifier.width(28.dp))
                    StageTabLabel(
                        title = stringResource(Res.string.lyrics).uppercase(),
                        selected = rightTab == StageRightTab.LYRICS,
                        onClick = { rightTab = StageRightTab.LYRICS },
                    )
                }

                // Hairline divider under tabs
                Box(
                    modifier =
                        Modifier
                            .fillMaxWidth()
                            .height(1.dp)
                            .background(Color.White.copy(alpha = 0.14f)),
                )

                Spacer(modifier = Modifier.height(10.dp))

                Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                    Crossfade(
                        targetState = rightTab,
                        modifier = Modifier.fillMaxSize(),
                        label = "stageRightTab",
                    ) { tab ->
                        when (tab) {
                            StageRightTab.LYRICS -> {
                                val lyricsData = screenData.lyricsData
                                if (lyricsData != null) {
                                    LyricsView(
                                        lyricsData = lyricsData,
                                        timeLine = sharedViewModel.timeline,
                                        onLineClick = { progress ->
                                            sharedViewModel.onUIEvent(UIEvent.UpdateProgress(progress))
                                        },
                                        modifier = Modifier.fillMaxSize(),
                                        showScrollShadows = true,
                                        backgroundColor = animatedSeed,
                                    )
                                } else {
                                    Box(
                                        modifier = Modifier.fillMaxSize(),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Text(
                                            text = stringResource(Res.string.unavailable),
                                            style = typo().bodyLarge,
                                            color = Color.White.copy(alpha = 0.7f),
                                            textAlign = TextAlign.Center,
                                        )
                                    }
                                }
                            }

                            StageRightTab.QUEUE -> {
                                QueueList(
                                    queue = queue,
                                    fallbackIndex = state.currentOrderIndex,
                                    state = queueListState,
                                    handler = musicServiceHandler,
                                    shuffle = controllerState.isShuffle,
                                    onMore = { track -> actions.onQueueItemMore(track) },
                                    modifier = Modifier.fillMaxSize(),
                                    forceDark = true,
                                )
                            }
                        }
                    }

                    // Bottom gradient veil so distant lyric lines gently dissolve into the backdrop
                    Box(
                        modifier =
                            Modifier
                                .fillMaxWidth()
                                .height(64.dp)
                                .align(Alignment.BottomCenter)
                                .background(
                                    Brush.verticalGradient(
                                        colors =
                                            listOf(
                                                Color.Transparent,
                                                Color.Black.copy(alpha = 0.35f),
                                            ),
                                    ),
                                ),
                    )
                }
            }
        }

        // Bottom floating glassmorphic pill control bar
        StageFloatingControlPill(
            title = screenData.nowPlayingTitle,
            subtitle =
                if (isCrossfading) {
                    "${screenData.artistName} · ${stringResource(Res.string.crossfading)}"
                } else {
                    screenData.artistName
                },
            artworkUrl = screenData.thumbnailURL,
            isPlaying = controllerState.isPlaying,
            isShuffle = controllerState.isShuffle,
            repeatState = controllerState.repeatState,
            isLiked = state.likeStatus,
            isMuted = controllerState.volume <= 0f,
            isQueueVisible = rightTab == StageRightTab.QUEUE,
            onShuffle = { sharedViewModel.onUIEvent(UIEvent.Shuffle) },
            onPrevious = { sharedViewModel.onUIEvent(UIEvent.Previous) },
            onPlayPause = { sharedViewModel.onUIEvent(UIEvent.PlayPause) },
            onNext = { sharedViewModel.onUIEvent(UIEvent.Next) },
            onRepeat = { sharedViewModel.onUIEvent(UIEvent.Repeat) },
            onToggleLike = { sharedViewModel.onUIEvent(UIEvent.ToggleLike) },
            onToggleQueue = {
                rightTab =
                    if (rightTab == StageRightTab.QUEUE) {
                        StageRightTab.LYRICS
                    } else {
                        StageRightTab.QUEUE
                    }
            },
            onMiniPlayer = { toggleMiniPlayer() },
            onToggleMute = {
                if (controllerState.volume > 0f) {
                    sharedViewModel.onUIEvent(UIEvent.UpdateVolume(0f))
                } else {
                    sharedViewModel.onUIEvent(UIEvent.UpdateVolume(previousVolume.coerceIn(0.1f, 1f)))
                }
            },
            onClose = onDismiss,
            modifier =
                Modifier
                    .align(Alignment.BottomCenter)
                    .padding(horizontal = 32.dp, vertical = 22.dp),
        )
    }
}

@Composable
private fun StageAmbientBackground(
    seedColor: Color,
    modifier: Modifier = Modifier,
) {
    val warmCore = remember(seedColor) { lerp(seedColor, Color(0xFFFFB27A), 0.25f) }
    val deepMid = remember(seedColor) { lerp(seedColor, Color(0xFF1A0D06), 0.62f) }
    val edgeDark = Color(0xFF060403)

    Box(
        modifier =
            modifier
                .background(edgeDark)
                .background(
                    Brush.radialGradient(
                        colors =
                            listOf(
                                warmCore.copy(alpha = 0.90f),
                                seedColor.copy(alpha = 0.68f),
                                deepMid.copy(alpha = 0.88f),
                                edgeDark,
                            ),
                        center = Offset(0.28f * 1400f, 0.38f * 900f),
                        radius = 1250f,
                    ),
                ).background(
                    Brush.horizontalGradient(
                        colors =
                            listOf(
                                Color.Black.copy(alpha = 0.12f),
                                Color.Black.copy(alpha = 0.34f),
                                Color.Black.copy(alpha = 0.58f),
                            ),
                    ),
                ),
    )
}

@Composable
private fun StageArtworkCard(
    url: String?,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(STAGE_ARTWORK_CORNER)
    var resolvedUrl by remember(url) { mutableStateOf(url) }
    Box(
        modifier =
            modifier
                .shadow(elevation = 24.dp, shape = shape, clip = false)
                .clip(shape)
                .background(Color.White.copy(alpha = 0.08f))
                .border(1.dp, Color.White.copy(alpha = 0.12f), shape),
    ) {
        AsyncImage(
            model =
                ImageRequest
                    .Builder(LocalPlatformContext.current)
                    .data(resolvedUrl)
                    .diskCachePolicy(CachePolicy.ENABLED)
                    .diskCacheKey(resolvedUrl)
                    .crossfade(350)
                    .build(),
            placeholder = rememberHolderPainter(),
            error = rememberHolderPainter(),
            contentDescription = null,
            contentScale = ContentScale.Crop,
            onError = {
                val fallback = resolvedUrl?.replace("maxresdefault", "hqdefault")
                if (fallback != null && fallback != resolvedUrl) resolvedUrl = fallback
            },
            modifier = Modifier.fillMaxSize(),
        )
    }
}

@Composable
private fun StageParticleBridge(
    phase: State<Float>,
    tintColor: Color,
    modifier: Modifier = Modifier,
) {
    Canvas(modifier = modifier) {
        val t = phase.value
        STAGE_PARTICLES.forEach { p ->
            val cx = (p.xFraction + sin(t + p.phase) * p.driftX) * size.width
            val cy = (p.yFraction + cos(t * 0.9f + p.phase * 1.3f) * p.driftY) * size.height
            val twinkle = 0.55f + 0.45f * sin(t * 1.7f + p.phase * 2f)
            val radius = p.radiusPx * (0.85f + 0.25f * twinkle)
            val center = Offset(cx, cy)

            drawCircle(
                brush =
                    Brush.radialGradient(
                        colors =
                            listOf(
                                Color.White.copy(alpha = p.alpha * twinkle),
                                tintColor.copy(alpha = p.alpha * 0.45f * twinkle),
                                Color.Transparent,
                            ),
                        center = center,
                        radius = radius * 1.9f,
                    ),
                radius = radius * 1.9f,
                center = center,
            )
            drawCircle(
                color = Color.White.copy(alpha = (p.alpha * twinkle).coerceIn(0f, 1f)),
                radius = radius * 0.28f,
                center = center,
            )
        }
    }
}

@Composable
private fun StageTabLabel(
    title: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        modifier =
            Modifier
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    onClick = onClick,
                ).padding(horizontal = 8.dp, vertical = 2.dp),
    ) {
        Text(
            text = title,
            style =
                typo().labelMedium.copy(
                    fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                    letterSpacing = 1.1.sp,
                ),
            color = if (selected) Color.White else Color.White.copy(alpha = 0.48f),
        )
        Spacer(modifier = Modifier.height(6.dp))
        Box(
            modifier =
                Modifier
                    .width(28.dp)
                    .height(2.dp)
                    .clip(CircleShape)
                    .background(if (selected) Color.White else Color.Transparent),
        )
    }
}

@Composable
private fun StageCircleButton(
    onClick: () -> Unit,
    contentDescription: String,
    content: @Composable () -> Unit,
) {
    Box(
        modifier =
            Modifier
                .size(38.dp)
                .clip(CircleShape)
                .background(Color.Black.copy(alpha = 0.28f))
                .border(1.dp, Color.White.copy(alpha = 0.22f), CircleShape)
                .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        content()
    }
}

@Composable
private fun StageFloatingControlPill(
    title: String,
    subtitle: String,
    artworkUrl: String?,
    isPlaying: Boolean,
    isShuffle: Boolean,
    repeatState: RepeatState,
    isLiked: Boolean,
    isMuted: Boolean,
    isQueueVisible: Boolean,
    onShuffle: () -> Unit,
    onPrevious: () -> Unit,
    onPlayPause: () -> Unit,
    onNext: () -> Unit,
    onRepeat: () -> Unit,
    onToggleLike: () -> Unit,
    onToggleQueue: () -> Unit,
    onMiniPlayer: () -> Unit,
    onToggleMute: () -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier
                .height(STAGE_BOTTOM_PILL_HEIGHT)
                .widthIn(min = 560.dp, max = 920.dp)
                .clip(CircleShape)
                .background(Color(0xFF140B07).copy(alpha = 0.62f))
                .border(1.dp, Color.White.copy(alpha = 0.22f), CircleShape)
                .padding(horizontal = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // Transport controls
        IconButton(onClick = onShuffle, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = SimpIcons.Shuffle,
                contentDescription = "Shuffle",
                tint = if (isShuffle) Color.White else Color.White.copy(alpha = 0.6f),
                modifier = Modifier.size(18.dp),
            )
        }
        IconButton(onClick = onPrevious, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = SimpIcons.SkipPrevious,
                contentDescription = "Previous",
                tint = Color.White,
                modifier = Modifier.size(20.dp),
            )
        }
        IconButton(onClick = onPlayPause, modifier = Modifier.size(38.dp)) {
            Icon(
                imageVector = if (isPlaying) SimpIcons.Pause else SimpIcons.PlayArrow,
                contentDescription = if (isPlaying) "Pause" else "Play",
                tint = Color.White,
                modifier = Modifier.size(24.dp),
            )
        }
        IconButton(onClick = onNext, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = SimpIcons.SkipNext,
                contentDescription = "Next",
                tint = Color.White,
                modifier = Modifier.size(20.dp),
            )
        }
        IconButton(onClick = onRepeat, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = if (repeatState is RepeatState.One) SimpIcons.RepeatOne else SimpIcons.Repeat,
                contentDescription = "Repeat",
                tint = if (repeatState is RepeatState.None) Color.White.copy(alpha = 0.6f) else Color.White,
                modifier = Modifier.size(18.dp),
            )
        }

        StagePillDivider()

        // Mini artwork & track info
        Row(
            modifier = Modifier.weight(1f).padding(horizontal = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            AsyncImage(
                model =
                    ImageRequest
                        .Builder(LocalPlatformContext.current)
                        .data(artworkUrl)
                        .diskCachePolicy(CachePolicy.ENABLED)
                        .diskCacheKey(artworkUrl)
                        .crossfade(250)
                        .build(),
                placeholder = rememberHolderPainter(),
                error = rememberHolderPainter(),
                contentDescription = null,
                contentScale = ContentScale.Crop,
                modifier =
                    Modifier
                        .size(34.dp)
                        .clip(RoundedCornerShape(7.dp)),
            )
            Spacer(modifier = Modifier.width(10.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = title.uppercase(),
                    style = typo().labelMedium.copy(fontWeight = FontWeight.Bold),
                    color = Color.White,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = subtitle,
                    style = typo().labelSmall,
                    color = Color.White.copy(alpha = 0.68f),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }

        StagePillDivider()

        // Right quick actions
        IconButton(onClick = onToggleLike, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = if (isLiked) SimpIcons.Favorite else SimpIcons.FavoriteBorder,
                contentDescription = "Like",
                tint = if (isLiked) Color(0xFFFF5A5F) else Color.White.copy(alpha = 0.85f),
                modifier = Modifier.size(19.dp),
            )
        }
        IconButton(onClick = onToggleQueue, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = if (isQueueVisible) SimpIcons.Lyrics else SimpIcons.QueueMusic,
                contentDescription = if (isQueueVisible) "Lyrics" else "Queue",
                tint = Color.White.copy(alpha = 0.85f),
                modifier = Modifier.size(19.dp),
            )
        }
        IconButton(onClick = onMiniPlayer, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = SimpIcons.PictureInPictureAlt,
                contentDescription = "Mini Player",
                tint = Color.White.copy(alpha = 0.85f),
                modifier = Modifier.size(19.dp),
            )
        }
        IconButton(onClick = onToggleMute, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = if (isMuted) SimpIcons.VolumeOff else SimpIcons.VolumeUp,
                contentDescription = if (isMuted) "Unmute" else "Mute",
                tint = Color.White.copy(alpha = 0.85f),
                modifier = Modifier.size(19.dp),
            )
        }
        IconButton(onClick = onClose, modifier = Modifier.size(36.dp)) {
            Icon(
                imageVector = SimpIcons.Close,
                contentDescription = "Close",
                tint = Color.White.copy(alpha = 0.9f),
                modifier = Modifier.size(19.dp),
            )
        }
    }
}

@Composable
private fun StagePillDivider() {
    Box(
        modifier =
            Modifier
                .padding(horizontal = 8.dp)
                .width(1.dp)
                .height(26.dp)
                .background(Color.White.copy(alpha = 0.16f)),
    )
}
