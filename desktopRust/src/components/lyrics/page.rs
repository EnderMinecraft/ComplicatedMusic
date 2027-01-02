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
    api,
    icons::{Icon, icon},
    sing_along::SingAlongConfig,
    ui::{pages::settings::store, session},
    theme::{metrics::ARTWORK_RADIUS, typography::Role},
};
use gpui_kit::{
    base::{LayoutDirection, TestSupportExt as _},
    prelude::FluentBuilder as _,
    *,
};
use std::rc::Rc;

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

/// Runtime-only toggle for previewing the Stage crossfade animation from Settings.
#[derive(Clone, Copy, Default)]
pub struct StageAnimPreview(pub bool);
impl Global for StageAnimPreview {}

/// Live-tunable parameters and QoL toggles for [`StageLayout`].
/// Persisted locally in `stage_anim.json` so tweaks survive restarts without server changes.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct StageAnimConfig {
    // Animation & typography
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

    // Persisted Stage view state
    pub remember_stage: bool,
    pub saved_stage_mode: bool,
    pub saved_stage_tab: String,

    // QoL toggles (Tier 1, Tier 2 & Smooth scrolling)
    pub auto_hide_chrome: bool,
    pub responsive_layout: bool,
    pub queue_meta: bool,
    pub queue_search: bool,
    pub autoplay_toggle: bool,
    pub cover_double_click: bool,
    pub copy_title_artist: bool,
    pub up_next_peek: bool,
    pub cover_hover_actions: bool,
    pub keyboard_shortcuts: bool,
    pub color_particles: bool,
    pub ken_burns: bool,
    pub smooth_scroll: bool,
    pub live_slider_preview: bool,
    pub cursor_highlight: bool,
    pub lyrics_hover_pause: bool,
    pub lyrics_smooth_scroll: bool,
    pub css_theme: String,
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

            remember_stage: true,
            saved_stage_mode: false,
            saved_stage_tab: "lyrics".into(),

            auto_hide_chrome: true,
            responsive_layout: true,
            queue_meta: true,
            queue_search: true,
            autoplay_toggle: true,
            cover_double_click: true,
            copy_title_artist: true,
            up_next_peek: true,
            cover_hover_actions: true,
            keyboard_shortcuts: true,
            color_particles: true,
            ken_burns: true,
            smooth_scroll: true,
            live_slider_preview: true,
            cursor_highlight: true,
            lyrics_hover_pause: true,
            lyrics_smooth_scroll: true,
            css_theme: String::new(),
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

    /// Updates in-memory state only (no disk write). Used during live slider drags.
    pub fn update_memory(cx: &mut App, f: impl FnOnce(&mut Self)) {
        Self::ensure(cx);
        let mut next = Self::current(cx);
        f(&mut next);
        cx.set_global(next);
    }

    /// Updates state and persists to `stage_anim.json`.
    pub fn update(cx: &mut App, f: impl FnOnce(&mut Self)) {
        Self::ensure(cx);
        let mut next = Self::current(cx);
        f(&mut next);
        next.save();
        cx.set_global(next);
    }

    pub fn reset(cx: &mut App) {
        let prev = Self::current(cx);
        let mut next = Self::default();
        // Keep the user's saved view state when resetting animation sliders.
        next.saved_stage_mode = prev.saved_stage_mode;
        next.saved_stage_tab = prev.saved_stage_tab;
        next.save();
        cx.set_global(next);
    }

    pub fn apply_preset(cx: &mut App, preset: &str) {
        Self::update(cx, |c| match preset {
            "subtle" => {
                c.duration_ms = 500;
                c.in_dx = 32.;
                c.in_dy = 12.;
                c.in_scale = 0.94;
                c.in_blur = 8.;
                c.out_blur = 4.;
                c.dot_count = 10;
                c.dot_speed = 0.45;
                c.blink_speed = 1.8;
                c.dot_radius_scale = 0.85;
            }
            "dramatic" => {
                c.duration_ms = 900;
                c.in_dx = 96.;
                c.in_dy = 64.;
                c.in_scale = 0.72;
                c.in_blur = 28.;
                c.out_blur = 14.;
                c.dot_count = 23;
                c.dot_speed = 1.05;
                c.blink_speed = 3.2;
                c.dot_radius_scale = 1.25;
            }
            "minimal" => {
                c.duration_ms = 350;
                c.in_dx = 16.;
                c.in_dy = 0.;
                c.in_scale = 0.97;
                c.in_blur = 0.;
                c.out_blur = 0.;
                c.dot_count = 0;
                c.dot_speed = 0.5;
                c.blink_speed = 2.0;
                c.dot_radius_scale = 1.0;
            }
            _ => {}
        });
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

/// Alternate fullscreen layout:
/// - Left: song cover (or dual crossfade covers with streaming bokeh particles),
///   song title & artist, and optional "Up next" peek pill.
/// - Right: 2 tabs — Queue and Lyrics.
/// - Leaves bottom clearance for the main screen controls bar (`PlayerBar`), drawn on top by `shell.rs`.
#[derive(IntoElement)]
pub struct StageLayout {
    pub backdrop: AnyElement,
    pub chrome: AnyElement,
    pub chrome_opacity: f32,
    pub song: AnyElement,
    pub queue_tab_label: SharedString,
    pub lyrics_tab_label: SharedString,
    pub tab: StageTab,
    pub on_tab: Rc<dyn Fn(StageTab, &mut Window, &mut App)>,
    pub right_content: AnyElement,
    pub on_mouse_move: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    pub on_key_down: Option<Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>>,
    pub focus_handle: Option<FocusHandle>,
}

/// Next-track preview shown underneath artist metadata when not crossfading.
pub struct UpNextPeek {
    pub cover: Picture,
    pub title: SharedString,
    pub on_click: Rc<dyn Fn(&mut Window, &mut App)>,
}

/// Inputs for [`StageLayout::song`].
pub struct StageSongProps<'a> {
    pub window: Size<Pixels>,
    pub cover: Picture,
    pub crossfading: bool,
    pub crossfade_progress: f32,
    pub time_s: f32,
    pub crossfade_covers: [Picture; 2],
    pub crossfade_label: Option<SharedString>,
    pub title: SharedString,
    pub artist: SharedString,
    pub anim: &'a StageAnimConfig,
    pub particle_tint: Option<Hsla>,
    pub is_playing: bool,
    pub is_liked: bool,
    pub cover_hovered: bool,
    pub on_cover_hover: Rc<dyn Fn(bool, &mut Window, &mut App)>,
    pub on_toggle_play: Rc<dyn Fn(&mut Window, &mut App)>,
    pub on_toggle_like: Rc<dyn Fn(&mut Window, &mut App)>,
    pub on_copy_meta: Rc<dyn Fn(SharedString, &mut Window, &mut App)>,
    pub up_next: Option<UpNextPeek>,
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

fn mix_hsla(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0., 1.);
    Hsla {
        h: a.h + (b.h - a.h) * t,
        s: a.s + (b.s - a.s) * t,
        l: a.l + (b.l - a.l) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

impl StageLayout {
    pub fn song(props: StageSongProps<'_>) -> impl IntoElement {
        let anim = props.anim;
        let p = props.crossfade_progress.clamp(0., 1.);
        let avail_w = (f32::from(props.window.width) * 0.46 - 88.).max(140.);
        let avail_h = (f32::from(props.window.height) - TOP - 108.).max(160.);

        let (single_side, dual_side, bridge_w_full, meta_gap_base) = if anim.responsive_layout {
            let h_scale = (avail_h / 560.).clamp(0.55, 1.0);
            (
                anim.single_side.min(avail_w * 0.9).min(avail_h * 0.66).max(120.),
                anim.dual_side.min(avail_w * 0.44).min(avail_h * 0.56).max(96.),
                anim.bridge_width.min(avail_w * 0.28).max(24.),
                (anim.meta_gap * h_scale).max(16.),
            )
        } else {
            (
                anim.single_side,
                anim.dual_side,
                anim.bridge_width,
                anim.meta_gap,
            )
        };

        let on_hover = props.on_cover_hover;
        let on_play = props.on_toggle_play;
        let on_like = props.on_toggle_like;
        let show_hover = anim.cover_hover_actions && props.cover_hovered && p <= 0.05;

        let art = if p > 0.005 {
            let [raw_out, raw_in] = props.crossfade_covers;
            let outgoing = if matches!(raw_out, Picture::None) {
                props.cover.clone()
            } else {
                raw_out
            };
            let incoming = if matches!(raw_in, Picture::None) {
                props.cover.clone()
            } else {
                raw_in
            };
            let current_side = single_side + (dual_side - single_side) * p;
            let bridge_w = bridge_w_full * p;
            let bridge_h = dual_side * 0.92;
            let sway = (props.time_s * 1.15).sin();
            let pulse = 1.0 + 0.025 * (props.time_s * 1.8).sin() * p;
            let out_scale = (0.94 + 0.06 * pulse).min(1.04);
            let in_scale = if props.crossfading {
                anim.in_scale + (1.0 - anim.in_scale) * p * pulse
            } else {
                1.0
            };
            let out_dx = -16. * (1. - p);
            let in_dx = if props.crossfading {
                anim.in_dx * (1. - p)
            } else {
                0.
            };
            let in_dy = if props.crossfading {
                anim.in_dy * (1. - p)
            } else {
                0.
            } - sway * 5. * p;
            let out_dy = if props.crossfading {
                0.
            } else {
                10. * (1. - p)
            } + sway * 5. * p;
            let out_blur = anim.out_blur * (1. - p);
            let in_blur = if props.crossfading {
                anim.in_blur * (1. - p)
            } else {
                0.
            };
            let in_opacity = if props.crossfading {
                (p * 1.15).clamp(0., 1.)
            } else {
                1.0
            };
            let base_dot = white();
            let tint = if anim.color_particles {
                props.particle_tint.unwrap_or(base_dot)
            } else {
                base_dot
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
                            let travel = (xf + props.time_s * spd * anim.dot_speed).rem_euclid(1.0);
                            let cx = travel * bridge_w;
                            let cy =
                                (yf + (props.time_s * spd * 0.9 + ph * 1.3).sin() * dy) * bridge_h;
                            let edge = (travel * (1.0 - travel) * 4.0).clamp(0., 1.);
                            let twinkle = 0.3
                                + 0.7
                                    * (0.5
                                        + 0.5
                                            * (props.time_s * anim.blink_speed * bmult + ph * 2.0)
                                                .sin());
                            let rr = r * anim.dot_radius_scale * (0.7 + 0.4 * twinkle);
                            let alpha = (a * twinkle * edge * p).clamp(0., 1.);
                            let dot_color = mix_hsla(base_dot, tint, travel);
                            div()
                                .absolute()
                                .left(px(cx - rr))
                                .top(px(cy - rr))
                                .size(px(rr * 2.))
                                .rounded_full()
                                .bg(dot_color.opacity(alpha * 0.48))
                                .child(
                                    div()
                                        .absolute()
                                        .left(px(rr * 0.55))
                                        .top(px(rr * 0.55))
                                        .size(px(rr * 0.9))
                                        .rounded_full()
                                        .bg(dot_color.opacity(alpha)),
                                )
                        }),
                );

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
                        .when(out_blur > 0.05, |el| el.blur(px(out_blur)))
                        .child(outgoing.paint("stage-crossfade-out", ARTWORK_RADIUS)),
                );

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
                .when(in_blur > 0.05, |el| el.blur(px(in_blur)))
                .child(incoming.paint("stage-cover", ARTWORK_RADIUS));

            div()
                .flex()
                .items_center()
                .justify_center()
                .child(out_card)
                .child(particles)
                .child(in_card)
                .into_any_element()
        } else {
            let kb_scale = if anim.ken_burns && props.is_playing {
                1.03 + 0.025 * (props.time_s * 0.22).sin()
            } else {
                1.0
            };
            let kb_dx = if anim.ken_burns && props.is_playing {
                5.0 * (props.time_s * 0.14).cos()
            } else {
                0.
            };
            let kb_dy = if anim.ken_burns && props.is_playing {
                4.0 * (props.time_s * 0.18).sin()
            } else {
                0.
            };
            let play_double = on_play.clone();
            let play_btn = on_play.clone();
            let like_btn = on_like.clone();

            div()
                .id("stage-cover-wrap")
                .size(px(single_side))
                .relative()
                .rounded(px(ARTWORK_RADIUS))
                .overflow_hidden()
                .border_1()
                .border_color(white().opacity(0.12))
                .on_hover(move |hovered, window, cx| on_hover(*hovered, window, cx))
                .when(anim.cover_double_click, |el| {
                    el.on_click(move |event, window, cx| {
                        if event.click_count() == 2 {
                            play_double(window, cx);
                        }
                    })
                })
                .child(
                    div()
                        .size_full()
                        .when(anim.ken_burns && props.is_playing, |el| {
                            el.layer_scale(kb_scale)
                                .layer_translate(point(px(kb_dx), px(kb_dy)))
                        })
                        .child(props.cover.paint("stage-cover", ARTWORK_RADIUS)),
                )
                .when(show_hover, |el| {
                    el.child(
                        div()
                            .absolute()
                            .bottom(px(12.))
                            .left_0()
                            .right_0()
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .px(px(10.))
                                    .py(px(6.))
                                    .rounded_full()
                                    .bg(black().opacity(0.55))
                                    .border_1()
                                    .border_color(white().opacity(0.18))
                                    .child(
                                        div()
                                            .id("stage-cover-like")
                                            .cursor_pointer()
                                            .p(px(6.))
                                            .rounded_full()
                                            .hover(|s| s.bg(white().opacity(0.16)))
                                            .on_click(move |_, window, cx| {
                                                cx.stop_propagation();
                                                like_btn(window, cx);
                                            })
                                            .child(icon(
                                                if props.is_liked {
                                                    Icon::Favorite
                                                } else {
                                                    Icon::FavoriteBorder
                                                },
                                                18.,
                                                white(),
                                            )),
                                    )
                                    .child(
                                        div()
                                            .id("stage-cover-play")
                                            .cursor_pointer()
                                            .p(px(6.))
                                            .rounded_full()
                                            .hover(|s| s.bg(white().opacity(0.16)))
                                            .on_click(move |_, window, cx| {
                                                cx.stop_propagation();
                                                play_btn(window, cx);
                                            })
                                            .child(icon(
                                                if props.is_playing {
                                                    Icon::Pause
                                                } else {
                                                    Icon::PlayArrow
                                                },
                                                18.,
                                                white(),
                                            )),
                                    ),
                            ),
                    )
                })
                .into_any_element()
        };

        let meta_w = if p > 0.005 {
            dual_side * p + bridge_w_full * p + (single_side + (dual_side - single_side) * p)
        } else {
            single_side
        };

        let title_copy = props.title.clone();
        let artist_copy = props.artist.clone();
        let on_copy_title = props.on_copy_meta.clone();
        let on_copy_artist = props.on_copy_meta;

        let peek = props
            .up_next
            .filter(|_| anim.up_next_peek && !props.crossfading && p <= 0.05)
            .map(|peek| {
                let on_click = peek.on_click;
                div()
                    .id("stage-up-next-peek")
                    .cursor_pointer()
                    .mt(px(14.))
                    .max_w(px(single_side))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(6.))
                    .rounded_full()
                    .bg(white().opacity(0.08))
                    .border_1()
                    .border_color(white().opacity(0.12))
                    .hover(|s| s.bg(white().opacity(0.14)))
                    .on_click(move |_, window, cx| on_click(window, cx))
                    .child(
                        div()
                            .size(px(22.))
                            .rounded(px(5.))
                            .overflow_hidden()
                            .flex_shrink_0()
                            .child(peek.cover.paint("stage-peek-cover", 5.)),
                    )
                    .child(
                        Text::new(format!("Up next · {}", peek.title))
                            .role(Role::LabelSmall)
                            .color(white().opacity(0.85))
                            .lines(1),
                    )
            });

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
            .children(props.crossfade_label.filter(|_| p > 0.05).map(|label| {
                div().pt(px(20.)).layer_opacity(p).child(
                    Text::new(label)
                        .role(Role::LabelLarge)
                        .color(white().opacity(0.92))
                        .align(TextAlign::Center)
                        .lines(1),
                )
            }))
            .child({
                // Smooth blur + fade when song title/artist switch during crossfading.
                let meta_dip = (p * (1. - p) * 4.0).clamp(0., 1.);
                let meta_opacity = if props.crossfading {
                    (0.35 + 0.65 * p).clamp(0., 1.)
                } else {
                    (1.0 - 0.55 * meta_dip).clamp(0., 1.)
                };
                let meta_blur = if props.crossfading {
                    10. * (1. - p)
                } else {
                    6. * meta_dip
                };
                div()
                    .w(px(meta_w))
                    .max_w_full()
                    .pt(px(if p > 0.05 {
                        (meta_gap_base * 0.55).max(16.)
                    } else {
                        meta_gap_base
                    }))
                    .when(meta_opacity < 0.995, |el| el.layer_opacity(meta_opacity))
                    .when(meta_blur > 0.05, |el| el.blur(px(meta_blur)))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .id("stage-meta-title")
                            .when(anim.copy_title_artist, |el| {
                                el.cursor_pointer().on_click(move |_, window, cx| {
                                    on_copy_title(title_copy.clone(), window, cx);
                                })
                            })
                            .child(
                                Text::new(props.title)
                                    .role(Role::HeadlineSmall)
                                    .size(anim.title_size)
                                    .bold()
                                    .color(white())
                                    .lines(1),
                            ),
                    )
                    .child(
                        div()
                            .id("stage-meta-artist")
                            .when(anim.copy_title_artist, |el| {
                                el.cursor_pointer().on_click(move |_, window, cx| {
                                    on_copy_artist(artist_copy.clone(), window, cx);
                                })
                            })
                            .child(
                                Text::new(props.artist)
                                    .role(Role::BodyMedium)
                                    .size(anim.artist_size)
                                    .color(white().opacity(0.75))
                                    .lines(1),
                            ),
                    )
            })
            .children(peek)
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

        let on_move = self.on_mouse_move;
        let on_key = self.on_key_down;

        div()
            .id("stage-layout-root")
            .size_full()
            .relative()
            .bg(black())
            .when_some(self.focus_handle, |el, fh| el.track_focus(&fh))
            .when_some(on_move, |el, cb| {
                el.on_mouse_move(move |_, window, cx| cb(window, cx))
            })
            .when_some(on_key, |el, cb| {
                el.on_key_down(move |event, window, cx| cb(event, window, cx))
            })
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
                                    ))
                                    .child({
                                        let sing = SingAlongConfig::current(cx);
                                        let label = if sing.enabled {
                                            format!("Vocal -{:.0}%", sing.attenuation * 100.)
                                        } else {
                                            "Sing-along".to_owned()
                                        };
                                        let bg = if sing.enabled {
                                            white().opacity(0.28)
                                        } else {
                                            white().opacity(0.10)
                                        };
                                        div()
                                            .id("stage-sing-along-toggle")
                                            .cursor_pointer()
                                            .px(px(10.))
                                            .py(px(4.))
                                            .rounded_full()
                                            .bg(bg)
                                            .hover(|s| s.opacity(0.85))
                                            .on_click(|_, _, cx| {
                                                let mut next = SingAlongConfig::current(cx);
                                                next.enabled = !next.enabled;
                                                SingAlongConfig::set(next, cx);
                                                store::run(
                                                    move |client| {
                                                        api::settings::set_sing_along(
                                                            client,
                                                            next.enabled,
                                                            next.attenuation,
                                                            next.vocal_band_only,
                                                            next.model.id(),
                                                        )
                                                    },
                                                    cx,
                                                    |_, _| {},
                                                );
                                                session::toast(
                                                    if next.enabled {
                                                        format!("Sing-along: -{:.0}% vocals", next.attenuation * 100.)
                                                    } else {
                                                        "Sing-along: Off".to_owned()
                                                    },
                                                    cx,
                                                );
                                            })
                                            .child(Text::new(label).role(Role::LabelSmall).color(white()))
                                    }),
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
                    .when(self.chrome_opacity < 0.99, |el| {
                        el.layer_opacity(self.chrome_opacity)
                    })
                    .child(self.chrome),
            )
    }
}
