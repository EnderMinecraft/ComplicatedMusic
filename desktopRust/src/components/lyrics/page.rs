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

//! How the lyrics share the window with the song (FullscreenLyricsContent.kt, landscape).

use crate::{
    artwork::Picture,
    components::{pad_inline, text::Text, window_bar},
    theme::{metrics::ARTWORK_RADIUS, typography::Role},
};
use gpui_kit::{
    base::{LayoutDirection, TestSupportExt as _},
    prelude::FluentBuilder as _,
    *,
};

const TOP: f32 = 72.;
const BOTTOM: f32 = 32.;
/// The share of the window the song has.
const SONG: f32 = 0.45;

/// The whole page: the song at one side and its lyrics at the other, over the backdrop and under the chrome.
#[derive(IntoElement)]
pub struct SongColumn {
    pub backdrop: AnyElement,
    pub chrome: AnyElement,
    pub song: AnyElement,
    pub lyrics: AnyElement,
}

impl SongColumn {
    /// What the rows of every style leave at their sides.
    pub const GUTTER: f32 = 20.;

    /// How large the cover is in a window this large.
    pub fn cover_side(window: Size<Pixels>) -> f32 {
        let height = (f32::from(window.height) - TOP - BOTTOM).max(0.);
        (f32::from(window.width) * SONG * 0.75)
            .min(height * 0.5)
            .min(420.)
    }

    /// The cover with the rows of the style under it. A window too low for all of it scrolls.
    pub fn song(
        cover: Picture,
        side: f32,
        track: AnyElement,
        playback: AnyElement,
    ) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("fullscreen-lyrics-song")
                    .test_support()
                    .w(px(side + 2. * Self::GUTTER))
                    .max_h_full()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .w(px(side + 2. * Self::GUTTER))
                            .h(px(side))
                            .px(px(Self::GUTTER))
                            .child(cover.paint("fullscreen-lyrics-cover", ARTWORK_RADIUS)),
                    )
                    .child(div().pt(px(20.)).child(track))
                    .child(playback),
            )
    }
}

impl RenderOnce for SongColumn {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let rtl = LayoutDirection::global(cx).is_rtl();
        div()
            .size_full()
            .relative()
            .bg(black())
            .child(div().absolute().inset_0().child(self.backdrop))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .pt(px(TOP))
                    .pb(px(BOTTOM))
                    .flex()
                    .when(rtl, |row| row.flex_row_reverse())
                    .child(
                        div()
                            .w(relative(SONG))
                            .h_full()
                            .flex_shrink_0()
                            .child(self.song),
                    )
                    .child(
                        pad_inline(div(), 0., 32., rtl)
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(self.lyrics),
                    ),
            )
            // The page covers the bar the window is moved by.
            .child(window_bar::drag_area("lyrics-window-bar", window, cx))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .child(self.chrome),
            )
    }
}

/// The lines with what floats over their foot: the line of the remote config where reading starts, the timing where
/// it ends.
#[derive(IntoElement)]
pub struct LyricsPageFrame {
    pub sheet: AnyElement,
    pub promo: Option<AnyElement>,
    pub offset: Option<AnyElement>,
    /// Of the page that has the window; a tab of the panel has smaller controls and other margins.
    pub glass: bool,
    /// How much of the controls shows.
    pub controls: f32,
    /// How high the timing control stands over the others of its column.
    pub lift: f32,
    pub rtl: bool,
}

impl RenderOnce for LyricsPageFrame {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let rtl = self.rtl;
        let (bottom, start, reach, end) = if self.glass {
            (12., 12., 72., 0.)
        } else {
            (16., 20., 70., 20.)
        };
        let (shown, lift) = (self.controls, self.lift);
        let over = |el: Div| {
            el.absolute()
                .bottom(px(bottom))
                .when(shown < 1., |el| el.layer_opacity(shown))
        };
        let promo = self.promo.filter(|_| shown > 0.).map(|promo| {
            over(pad_inline(div(), start, reach, rtl))
                .left_0()
                .right_0()
                .flex()
                .when(rtl, |row| row.flex_row_reverse())
                .child(promo)
        });
        let offset = self.offset.filter(|_| shown > 0.).map(|offset| {
            over(pad_inline(div(), 0., end, rtl))
                .bottom(px(bottom + lift))
                .when(rtl, |el| el.left_0())
                .when(!rtl, |el| el.right_0())
                .child(offset)
        });
        div()
            .size_full()
            .relative()
            .child(self.sheet)
            .children(promo)
            .children(offset)
    }
}

/// What stands in the place of lyrics that are not there.
#[derive(IntoElement)]
pub struct LyricsMessage(pub SharedString);

impl RenderOnce for LyricsMessage {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id("lyrics-message")
            .test_support()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                Text::new(self.0)
                    .role(Role::BodyMedium)
                    .color(white())
                    .align(TextAlign::Center),
            )
    }
}

/// Tab shown on the right side of [`StageLayout`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageTab {
    Queue,
    Lyrics,
}

/// Alternate fullscreen layout:
/// - Left: song cover (or dual side-by-side covers with blinking, drifting bokeh particles when crossfading),
///   with song title and artist placed lower and slightly larger underneath.
/// - Right: 2 tabs — Queue and Lyrics.
/// - Leaves bottom clearance for the main screen controls bar (`PlayerBar`), which shell.rs draws on top.
#[derive(IntoElement)]
pub struct StageLayout {
    pub backdrop: AnyElement,
    pub chrome: AnyElement,
    pub song: AnyElement,
    pub queue_tab_label: SharedString,
    pub lyrics_tab_label: SharedString,
    pub tab: StageTab,
    pub on_tab: std::rc::Rc<dyn Fn(StageTab, &mut Window, &mut App)>,
    pub right_content: AnyElement,
}

/// Live-tunable parameters for [`StageLayout`]'s crossfade animation and typography.
/// Persisted locally in `stage_anim.json` so tweaks survive restarts without server changes.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct StageAnimConfig {
    pub duration_ms: u32,
    pub single_side: f32,
    pub dual_side: f32,
    pub bridge_width: f32,
    pub in_dx: f32,
    pub in_dy: f32,
    pub in_scale: f32,
    pub in_blur: f32,
    pub out_blur: f32,
    pub dot_count: usize,
    pub dot_speed: f32,
    pub blink_speed: f32,
    pub dot_radius_scale: f32,
    pub title_size: f32,
    pub artist_size: f32,
    pub meta_gap: f32,
}

impl Default for StageAnimConfig {
    fn default() -> Self {
        Self {
            duration_ms: 650,
            single_side: 244.,
            dual_side: 200.,
            bridge_width: 92.,
            in_dx: 64.,
            in_dy: 46.,
            in_scale: 0.84,
            in_blur: 21.,
            out_blur: 10.,
            dot_count: 23,
            dot_speed: 0.7,
            blink_speed: 2.4,
            dot_radius_scale: 1.0,
            title_size: 23.,
            artist_size: 16.,
            meta_gap: 80.,
        }
    }
}

impl Global for StageAnimConfig {}

impl StageAnimConfig {
    fn path() -> Option<std::path::PathBuf> {
        let base = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
        Some(base.join("SimpMusic").join("stage_anim.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(p) = Self::path() {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Ok(json) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(p, json);
            }
        }
    }

    pub fn ensure(cx: &mut App) {
        if cx.try_global::<Self>().is_none() {
            cx.set_global(Self::load());
        }
    }

    pub fn current(cx: &App) -> Self {
        cx.try_global::<Self>().cloned().unwrap_or_default()
    }

    pub fn update(cx: &mut App, f: impl FnOnce(&mut Self)) {
        Self::ensure(cx);
        let mut next = Self::current(cx);
        f(&mut next);
        next.save();
        cx.set_global(next);
    }

    pub fn reset(cx: &mut App) {
        let next = Self::default();
        next.save();
        cx.set_global(next);
    }
}

/// (x_frac, y_frac, radius, base_alpha, drift_x, drift_y, speed, blink_mult, phase)
const BOKEH_DOTS: &[(f32, f32, f32, f32, f32, f32, f32, f32, f32)] = &[
    (0.18, 0.14, 5.0, 0.85, 0.08, 0.06, 0.9, 0.92, 0.2),
    (0.58, 0.10, 4.0, 0.72, -0.07, 0.08, 1.1, 1.16, 1.4),
    (0.76, 0.24, 6.0, 0.90, 0.06, -0.07, 0.8, 0.80, 2.1),
    (0.32, 0.30, 7.0, 0.82, -0.09, 0.05, 1.0, 1.04, 3.0),
    (0.50, 0.42, 4.5, 0.95, 0.09, 0.07, 1.3, 1.28, 0.9),
    (0.84, 0.48, 5.0, 0.74, -0.06, -0.09, 0.7, 0.84, 4.2),
    (0.20, 0.56, 6.0, 0.84, 0.07, -0.06, 1.2, 1.08, 5.1),
    (0.46, 0.64, 7.0, 0.88, -0.08, -0.05, 0.9, 0.96, 2.8),
    (0.72, 0.72, 4.0, 0.70, 0.06, -0.08, 1.1, 1.25, 1.9),
    (0.30, 0.80, 5.0, 0.78, 0.08, 0.06, 0.8, 1.00, 3.7),
    (0.60, 0.86, 4.5, 0.75, -0.07, 0.07, 1.0, 1.20, 4.8),
    (0.14, 0.36, 4.0, 0.68, 0.07, -0.05, 1.2, 0.88, 0.6),
    (0.86, 0.30, 4.0, 0.64, -0.06, 0.08, 0.9, 1.12, 5.6),
    (0.42, 0.22, 3.5, 0.80, 0.05, 0.09, 1.4, 1.35, 2.4),
    (0.64, 0.56, 4.5, 0.86, -0.08, 0.06, 1.0, 0.92, 1.1),
    (0.08, 0.24, 4.2, 0.76, 0.06, 0.07, 0.85, 0.95, 0.4),
    (0.26, 0.46, 5.5, 0.80, -0.05, 0.06, 1.05, 1.10, 1.7),
    (0.52, 0.16, 4.8, 0.78, 0.07, -0.06, 1.15, 0.86, 2.9),
    (0.68, 0.38, 6.2, 0.84, -0.06, -0.07, 0.95, 1.22, 3.5),
    (0.38, 0.74, 5.2, 0.74, 0.08, -0.05, 0.88, 1.05, 4.4),
    (0.80, 0.64, 4.4, 0.72, -0.07, 0.06, 1.12, 0.90, 5.0),
    (0.22, 0.88, 3.8, 0.70, 0.05, -0.08, 1.24, 1.18, 1.2),
    (0.92, 0.78, 4.6, 0.68, -0.06, 0.05, 0.92, 1.02, 2.6),
];

impl StageLayout {
    /// Renders the cover with smooth crossfade transition:
    /// - Entering crossfade: scales cover down into the left slot while the incoming cover fades/scales in
    ///   with a subtle opposing tilt/sway and blinking, drifting bokeh particles between them.
    /// - Completing crossfade: fades out the outgoing cover and dots while smoothly scaling the incoming
    ///   (second) cover back up to the original full single-cover size.
    #[allow(clippy::too_many_arguments)]
    pub fn song(
        window: Size<Pixels>,
        cover: Picture,
        crossfading: bool,
        crossfade_progress: f32,
        time_s: f32,
        crossfade_covers: [Picture; 2],
        crossfade_label: Option<SharedString>,
        title: SharedString,
        artist: SharedString,
        anim: &StageAnimConfig,
    ) -> impl IntoElement {
        let p = crossfade_progress.clamp(0., 1.);
        let avail_w = f32::from(window.width) * 0.46 - 88.;
        let avail_h = (f32::from(window.height) - TOP - 108.).max(160.);
        let single_side = anim.single_side.min(avail_w * 0.9).min(avail_h * 0.7).max(120.);
        let dual_side = anim.dual_side.min(avail_w * 0.45).min(avail_h * 0.58).max(96.);
        let bridge_w_full = anim.bridge_width.min(avail_w * 0.30).max(24.);

        let art = if p > 0.005 {
            let [outgoing, incoming] = crossfade_covers;
            let current_side = single_side + (dual_side - single_side) * p;
            let bridge_w = bridge_w_full * p;
            let bridge_h = dual_side * 0.92;
            let sway = (time_s * 1.15).sin();
            let pulse = 1.0 + 0.025 * (time_s * 1.8).sin() * p;
            let out_scale = (0.94 + 0.06 * pulse).min(1.04);
            let in_scale = if crossfading {
                anim.in_scale + (1.0 - anim.in_scale) * p * pulse
            } else {
                // Scaling the second cover smoothly back to its original single-cover size.
                1.0
            };
            // Fly-in offsets (diagonal glide to suggest an angled entrance without Div rotate),
            // opacity ramp, and Gaussian blur sharpening as covers settle.
            let out_dx = -16. * (1. - p);
            let in_dx = if crossfading { anim.in_dx * (1. - p) } else { 0. };
            let in_dy = if crossfading { anim.in_dy * (1. - p) } else { 0. } - sway * 5. * p;
            let out_dy = if crossfading { 0. } else { 10. * (1. - p) } + sway * 5. * p;
            let out_blur = anim.out_blur * (1. - p);
            let in_blur = if crossfading { anim.in_blur * (1. - p) } else { 0. };
            let in_opacity = if crossfading {
                (p * 1.15).clamp(0., 1.)
            } else {
                1.0
            };

            let particles = div()
                .w(px(bridge_w))
                .h(px(bridge_h))
                .relative()
                .flex_shrink_0()
                .layer_opacity(p)
                .children(
                    BOKEH_DOTS
                        .iter()
                        .take(anim.dot_count.min(BOKEH_DOTS.len()))
                        .map(|&(xf, yf, r, a, _dx, dy, spd, bmult, ph)| {
                            // Stream continuously left -> right from outgoing cover into incoming cover.
                            let travel = (xf + time_s * spd * anim.dot_speed).rem_euclid(1.0);
                            let cx = travel * bridge_w;
                            let cy = (yf + (time_s * spd * 0.9 + ph * 1.3).sin() * dy) * bridge_h;
                            // Smooth fade-in leaving the first cover and fade-out entering the second cover.
                            let edge = (travel * (1.0 - travel) * 4.0).clamp(0., 1.);
                            let twinkle = 0.3
                                + 0.7
                                    * (0.5
                                        + 0.5 * (time_s * anim.blink_speed * bmult + ph * 2.0).sin());
                            let rr = r * anim.dot_radius_scale * (0.7 + 0.4 * twinkle);
                    let alpha = (a * twinkle * edge * p).clamp(0., 1.);
                    div()
                        .absolute()
                        .left(px(cx - rr))
                        .top(px(cy - rr))
                        .size(px(rr * 2.))
                        .rounded_full()
                        .bg(white().opacity(alpha * 0.48))
                        .child(
                            div()
                                .absolute()
                                .left(px(rr * 0.55))
                                .top(px(rr * 0.55))
                                .size(px(rr * 0.9))
                                .rounded_full()
                                .bg(white().opacity(alpha)),
                        )
                }));

            // Outgoing cover fades away smoothly when crossfade completes.
            let out_card = div()
                .w(px(dual_side * p))
                .h(px(current_side))
                .flex_shrink_0()
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .layer_opacity(p)
                .child(
                    div()
                        .size(px(dual_side))
                        .flex_shrink_0()
                        .rounded(px(ARTWORK_RADIUS))
                        .overflow_hidden()
                        .border_1()
                        .border_color(white().opacity(0.14))
                        .layer_scale(out_scale)
                        .layer_translate(point(px(out_dx), px(out_dy)))
                        .when(out_blur > 0.2, |el| el.blur(px(out_blur)))
                        .child(outgoing.paint("stage-crossfade-out", ARTWORK_RADIUS)),
                );

            // Incoming (second) cover grows back to `single_side` smoothly as `p` returns to 0.
            let in_card = div()
                .size(px(current_side))
                .flex_shrink_0()
                .rounded(px(ARTWORK_RADIUS))
                .overflow_hidden()
                .border_1()
                .border_color(white().opacity(0.14))
                .layer_opacity(in_opacity)
                .layer_scale(in_scale)
                .layer_translate(point(px(in_dx), px(in_dy)))
                .when(in_blur > 0.2, |el| el.blur(px(in_blur)))
                .child(incoming.paint("stage-crossfade-in", ARTWORK_RADIUS));

            div()
                .flex()
                .items_center()
                .justify_center()
                .child(out_card)
                .child(particles)
                .child(in_card)
                .into_any_element()
        } else {
            div()
                .size(px(single_side))
                .rounded(px(ARTWORK_RADIUS))
                .overflow_hidden()
                .border_1()
                .border_color(white().opacity(0.12))
                .child(cover.paint("stage-cover", ARTWORK_RADIUS))
                .into_any_element()
        };

        let meta_w = if p > 0.005 {
            dual_side * p + bridge_w_full * p + (single_side + (dual_side - single_side) * p)
        } else {
            single_side
        };

        div()
            .id("stage-song-side")
            .test_support()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .px(px(28.))
            .child(art)
            .children(crossfade_label.filter(|_| p > 0.05).map(|label| {
                div().pt(px(20.)).layer_opacity(p).child(
                    Text::new(label)
                        .role(Role::LabelLarge)
                        .color(white().opacity(0.92))
                        .align(TextAlign::Center)
                        .lines(1),
                )
            }))
            .child(
                div()
                    .w(px(meta_w))
                    .max_w_full()
                    .pt(px(if p > 0.05 {
                        (anim.meta_gap * 0.55).max(16.)
                    } else {
                        anim.meta_gap
                    }))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        Text::new(title)
                            .role(Role::HeadlineSmall)
                            .size(anim.title_size)
                            .bold()
                            .color(white())
                            .lines(1),
                    )
                    .child(
                        Text::new(artist)
                            .role(Role::BodyMedium)
                            .size(anim.artist_size)
                            .color(white().opacity(0.75))
                            .lines(1),
                    ),
            )
    }
}

impl RenderOnce for StageLayout {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let rtl = LayoutDirection::global(cx).is_rtl();
        let make_tab = |id: &'static str, label: SharedString, which: StageTab| {
            let active = self.tab == which;
            let on_tab = self.on_tab.clone();
            div()
                .id(id)
                .cursor_pointer()
                .px(px(12.))
                .py(px(6.))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(6.))
                .on_click(move |_, window, cx| on_tab(which, window, cx))
                .child(
                    Text::new(label)
                        .role(Role::LabelMedium)
                        .color(white().opacity(if active { 1. } else { 0.5 }))
                        .lines(1),
                )
                .child(
                    div()
                        .w(px(28.))
                        .h(px(2.))
                        .rounded_full()
                        .bg(white().opacity(if active { 1. } else { 0. })),
                )
        };

        div()
            .size_full()
            .relative()
            .bg(black())
            .child(div().absolute().inset_0().child(self.backdrop))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .pt(px(TOP))
                    // Room for the main screen controls bar floating at the bottom.
                    .pb(px(96.))
                    .flex()
                    .when(rtl, |row| row.flex_row_reverse())
                    .child(
                        div()
                            .w(relative(0.46))
                            .h_full()
                            .flex_shrink_0()
                            .child(self.song),
                    )
                    .child(
                        pad_inline(div(), 12., 36., rtl)
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(20.))
                                    .pb(px(8.))
                                    .border_b_1()
                                    .border_color(white().opacity(0.14))
                                    .child(make_tab(
                                        "stage-tab-queue",
                                        self.queue_tab_label,
                                        StageTab::Queue,
                                    ))
                                    .child(make_tab(
                                        "stage-tab-lyrics",
                                        self.lyrics_tab_label,
                                        StageTab::Lyrics,
                                    )),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .pt(px(8.))
                                    .child(self.right_content),
                            ),
                    ),
            )
            .child(window_bar::drag_area("lyrics-window-bar", window, cx))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .child(self.chrome),
            )
    }
}
