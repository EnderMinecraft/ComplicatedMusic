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
/// - Left: song cover (or dual side-by-side covers with glowing bokeh particles when crossfading),
///   with song title and artist placed directly underneath.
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

/// Positions and radii of the glowing bokeh particles between the two crossfading covers.
const BOKEH_DOTS: &[(f32, f32, f32, f32)] = &[
    (0.18, 0.14, 5., 0.85),
    (0.58, 0.10, 4., 0.70),
    (0.76, 0.24, 6., 0.90),
    (0.32, 0.30, 7., 0.80),
    (0.50, 0.42, 4., 0.95),
    (0.84, 0.48, 5., 0.72),
    (0.20, 0.56, 6., 0.82),
    (0.46, 0.64, 7., 0.88),
    (0.72, 0.72, 4., 0.68),
    (0.30, 0.80, 5., 0.76),
    (0.60, 0.86, 4., 0.74),
    (0.14, 0.36, 4., 0.66),
    (0.86, 0.30, 4., 0.62),
    (0.42, 0.22, 3.5, 0.78),
    (0.64, 0.56, 4.5, 0.84),
];

impl StageLayout {
    /// Renders either the single cover or the dual crossfade covers with glowing bokeh particles between them,
    /// followed by the optional crossfading label, song title, and artist underneath.
    pub fn song(
        window: Size<Pixels>,
        cover: Picture,
        crossfading: bool,
        crossfade_covers: [Picture; 2],
        crossfade_label: Option<SharedString>,
        title: SharedString,
        artist: SharedString,
    ) -> impl IntoElement {
        let avail_w = f32::from(window.width) * 0.46 - 88.;
        let avail_h = (f32::from(window.height) - TOP - 108.).max(160.);
        let single_side = (avail_w * 0.72).min(avail_h * 0.58).clamp(160., 360.);
        let dual_side = (avail_w * 0.42).min(avail_h * 0.48).clamp(112., 220.);
        let bridge_w = (avail_w * 0.14).clamp(48., 96.);
        let bridge_h = dual_side * 0.92;

        let art = if crossfading {
            let [outgoing, incoming] = crossfade_covers;
            let particles = div()
                .w(px(bridge_w))
                .h(px(bridge_h))
                .relative()
                .flex_shrink_0()
                .children(BOKEH_DOTS.iter().map(|&(xf, yf, r, a)| {
                    div()
                        .absolute()
                        .left(px(xf * bridge_w - r))
                        .top(px(yf * bridge_h - r))
                        .size(px(r * 2.))
                        .rounded_full()
                        .bg(white().opacity(a * 0.45))
                        .child(
                            div()
                                .absolute()
                                .left(px(r * 0.55))
                                .top(px(r * 0.55))
                                .size(px(r * 0.9))
                                .rounded_full()
                                .bg(white().opacity(a)),
                        )
                }));
            div()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .size(px(dual_side))
                        .rounded(px(ARTWORK_RADIUS))
                        .overflow_hidden()
                        .border_1()
                        .border_color(white().opacity(0.14))
                        .child(outgoing.paint("stage-crossfade-out", ARTWORK_RADIUS)),
                )
                .child(particles)
                .child(
                    div()
                        .size(px(dual_side))
                        .rounded(px(ARTWORK_RADIUS))
                        .overflow_hidden()
                        .border_1()
                        .border_color(white().opacity(0.14))
                        .child(incoming.paint("stage-crossfade-in", ARTWORK_RADIUS)),
                )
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

        let meta_w = if crossfading {
            dual_side * 2. + bridge_w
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
            .children(crossfade_label.filter(|_| crossfading).map(|label| {
                div().pt(px(18.)).child(
                    Text::new(label)
                        .role(Role::LabelLarge)
                        .color(white().opacity(0.9))
                        .align(TextAlign::Center)
                        .lines(1),
                )
            }))
            .child(
                div()
                    .w(px(meta_w))
                    .max_w_full()
                    .pt(px(if crossfading { 12. } else { 22. }))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        Text::new(title)
                            .role(Role::HeadlineSmall)
                            .color(white())
                            .lines(1),
                    )
                    .child(
                        Text::new(artist)
                            .role(Role::BodyMedium)
                            .color(white().opacity(0.72))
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
