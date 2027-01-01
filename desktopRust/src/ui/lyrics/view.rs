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

//! The lyrics with the whole window to themselves (FullscreenLyricsContent.kt, landscape), the same as a tab of the
//! Apple Music style, and the one line under a cover.

use super::{behind::Behind, lines::Lines, state::PlayerLyrics, timing::Playhead};
use crate::{
    artwork::{Artwork, Picture},
    components::{
        crossfade::{crossfade, layered},
        lyrics::{
            chrome::{OffsetControl, PageChrome, PromoLine},
            inline::InlineLyric,
            page::{
                LyricsMessage, LyricsPageFrame, SongColumn, StageAnimConfig, StageAnimPreview,
                StageLayout, StageSongProps, StageTab, UpNextPeek,
            },
        },
        text_field::SearchField,
        tip::TipLayer,
    },
    icons::{Icon, icon},
    t,
    theme::{
        self, Theme,
        motion::{fast_out_slow_in, tween},
    },
    ui::{
        mini_window,
        player::{self, NowPlaying, state::Tick},
        session,
    },
};
use gpui_kit::{
    base::{LayoutDirection, TestSupportExt as _, motion::transition},
    prelude::*,
    *,
};
use std::{rc::Rc, time::{Duration, Instant}};

pub struct Fullscreen {
    player: Entity<NowPlaying>,
    lyrics: Entity<PlayerLyrics>,
    lines: Entity<Lines>,
    song: Entity<SongSide>,
    behind: Entity<Behind>,
    /// A tab of the panel, which brings its own page.
    embedded: bool,
    tab_visible: bool,
    /// Whether it has come up all the way, and nothing of the window shows around or through it.
    is_up: bool,
    /// Whether what floats over the lines of a tab is there, and how high its timing control stands.
    controls: (bool, f32),
    shown: bool,
    offset_open: bool,
    stage_mode: bool,
    stage_tab: StageTab,
    stage_clock: Instant,
    last_move: Instant,
    cover_hovered: bool,
    queue_query: SharedString,
    queue_scroll: ScrollHandle,
    queue_scroll_target: Option<f32>,
    stage_focus: FocusHandle,
    /// The volume to come back to from silence.
    level: f32,
    _changes: [Subscription; 2],
}

/// The timing of the lyrics was adjusted on them.
pub struct Touched;
impl EventEmitter<Touched> for Fullscreen {}

impl Fullscreen {
    pub fn new(
        player: Entity<NowPlaying>,
        lyrics: Entity<PlayerLyrics>,
        cx: &mut Context<Self>,
    ) -> Self {
        StageAnimConfig::ensure(cx);
        let cfg = StageAnimConfig::current(cx);
        let (init_mode, init_tab) = if cfg.remember_stage {
            let tab = if cfg.saved_stage_tab == "queue" {
                StageTab::Queue
            } else {
                StageTab::Lyrics
            };
            (cfg.saved_stage_mode, tab)
        } else {
            (false, StageTab::Lyrics)
        };
        let now = Instant::now();
        Self {
            _changes: [
                cx.observe(&player, |view: &mut Self, _, cx| view.changed(cx)),
                cx.observe(&lyrics, |view: &mut Self, _, cx| view.changed(cx)),
            ],
            lines: cx.new(|cx| Lines::new(player.clone(), lyrics.clone(), cx)),
            song: cx.new(|cx| SongSide::new(player.clone(), cx)),
            behind: cx.new(|cx| Behind::new(player.clone(), false, cx)),
            player,
            lyrics,
            embedded: false,
            tab_visible: false,
            is_up: false,
            controls: (true, 0.),
            shown: false,
            offset_open: false,
            stage_mode: init_mode,
            stage_tab: init_tab,
            stage_clock: now,
            last_move: now,
            cover_hovered: false,
            queue_query: SharedString::default(),
            queue_scroll: ScrollHandle::new(),
            queue_scroll_target: None,
            stage_focus: cx.focus_handle(),
            level: 1.,
        }
    }

    pub fn for_tab(mut self) -> Self {
        self.embedded = true;
        self
    }

    /// The lines of a tab tell where they are from, and stand clear of its edges.
    fn dress_tab(&mut self, cx: &mut Context<Self>) {
        self.lines.update(cx, |lines, _| lines.dress(20., true));
    }

    pub fn show_tab(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.tab_visible != visible {
            self.tab_visible = visible;
            if visible {
                self.dress_tab(cx);
            }
            self.changed(cx);
        }
    }

    /// Shows what floats over the lines of a tab, or leaves the reader alone with them. The timing control stands this
    /// high, over the tab's own buttons.
    pub fn show_controls(&mut self, shown: bool, lift: f32, cx: &mut Context<Self>) {
        if self.controls != (shown, lift) {
            self.controls = (shown, lift);
            cx.notify();
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        let shown = if self.embedded {
            self.tab_visible
        } else {
            self.lyrics.read(cx).full_window
        };
        if self.shown != shown {
            self.shown = shown;
            self.lines.update(cx, |lines, cx| lines.show(shown, cx));
            self.song
                .update(cx, |song, cx| song.show(shown && !self.embedded, cx));
            if shown {
                self.lyrics.update(cx, PlayerLyrics::load_promo);
            } else {
                self.offset_open = false;
            }
            cx.notify();
        }
        let now = self.player.read(cx);
        if now.player.volume > 0. {
            self.level = now.player.volume;
        }
        // A tab stands on its panel's own page.
        let alone = shown && !self.embedded;
        self.behind.update(cx, |behind, cx| behind.show(alone, cx));
        if shown {
            cx.notify();
        }
    }

    fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let glass = !self.embedded;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let lyrics = self.lyrics.read(cx);
        let document = lyrics.document();
        let (has_lyrics, timed) = (
            document.is_some(),
            document.is_some_and(|document| document.is_timed()),
        );
        let promo = lyrics.promo().filter(|_| has_lyrics).cloned();
        let offset_ms = lyrics.offset_ms;
        let lines = self.lines.clone();
        let whole = div().size_full().style().clone();
        let layers = crossfade("lyrics-there", has_lyrics, 300, window, cx);
        let sheet = layered(layers, |has_lyrics| {
            if has_lyrics {
                lines.clone().cached(whole.clone()).into_any_element()
            } else if glass {
                LyricsMessage(t!(unavailable).into()).into_any_element()
            } else {
                div().into_any_element()
            }
        });
        let promo = promo.map(|promo| {
            let (opening, closing) = (self.lyrics.clone(), self.lyrics.clone());
            PromoLine {
                text: promo.text.into(),
                glass,
                open: Rc::new(move |_, cx| {
                    opening.update(cx, |lyrics, cx| lyrics.put_promo_away("opened", cx));
                    cx.open_url(&promo.link);
                }),
                close: Rc::new(move |_, cx| {
                    closing.update(cx, |lyrics, cx| lyrics.put_promo_away("closed", cx));
                }),
            }
        });
        let offset = timed.then(|| {
            let (view, lyrics) = (cx.weak_entity(), self.lyrics.clone());
            let touched = view.clone();
            OffsetControl {
                offset_ms,
                open: self.offset_open,
                glass,
                toggle: Rc::new(move |_, cx| {
                    let _ = view.update(cx, |view, cx| {
                        cx.emit(Touched);
                        view.offset_open = !view.offset_open;
                        cx.notify();
                    });
                }),
                step: Rc::new(move |step, _, cx| {
                    let _ = touched.update(cx, |_, cx| cx.emit(Touched));
                    lyrics.update(cx, |lyrics, cx| lyrics.adjust_offset(step, cx));
                }),
            }
        });
        let controls = transition(
            "lyrics-controls",
            f32::from(self.controls.0),
            tween(300, fast_out_slow_in),
            window,
            cx,
        );
        LyricsPageFrame {
            sheet: sheet.into_any_element(),
            promo: promo.map(IntoElement::into_any_element),
            offset: offset.map(IntoElement::into_any_element),
            glass,
            controls,
            lift: self.controls.1,
            rtl,
        }
    }

    fn chrome(&self, cx: &mut Context<Self>) -> PageChrome {
        let volume = self.player.read(cx).player.volume;
        let level = self.level;
        let lyrics = self.lyrics.clone();
        let this = cx.weak_entity();
        let set = |volume: f32, cx: &App| {
            if let Some(client) = session::client(cx) {
                client.volume(volume);
            }
        };
        PageChrome {
            volume,
            stage_mode: self.stage_mode,
            switch_layout: (!self.embedded).then(|| {
                Rc::new(move |_: &mut Window, cx: &mut App| {
                    let _ = this.update(cx, |view, cx| {
                        view.stage_mode = !view.stage_mode;
                        let mode = view.stage_mode;
                        if StageAnimConfig::current(cx).remember_stage {
                            StageAnimConfig::update(cx, |c| c.saved_stage_mode = mode);
                        }
                        cx.notify();
                    });
                }) as crate::components::Act
            }),
            close: Rc::new(move |_, cx| {
                lyrics.update(cx, |lyrics, cx| lyrics.set_full_window(false, cx));
            }),
            mini_player: Rc::new(|_, cx| mini_window::toggle(cx)),
            mute: Rc::new(move |_, cx| {
                set(
                    if volume > 0. {
                        0.
                    } else {
                        level.clamp(0.1, 1.)
                    },
                    cx,
                );
            }),
            set_volume: Rc::new(move |volume, _, cx| set(volume, cx)),
        }
    }
}

impl Fullscreen {
    pub(crate) fn stands(&self) -> bool {
        self.shown
    }

    /// Nothing under it can be seen.
    pub(crate) fn covers(&self) -> bool {
        self.shown && self.is_up
    }

    /// Whether the alternate stage layout is active (shell draws the main PlayerBar over it).
    pub(crate) fn stage_mode(&self) -> bool {
        self.stage_mode
    }
}

impl Render for Fullscreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.embedded {
            return if self.tab_visible {
                self.body(window, cx).into_any_element()
            } else {
                div().into_any_element()
            };
        }
        let time = if self.shown { 300 } else { 220 };
        let open = transition(
            "fullscreen-lyrics",
            f32::from(self.shown),
            tween(time, fast_out_slow_in),
            window,
            cx,
        );
        if self.is_up != (open >= 1.) {
            self.is_up = open >= 1.;
            // The shell has drawn what is under it already.
            window.request_animation_frame();
        }
        if open <= 0. {
            return div().into_any_element();
        }
        let whole = || div().size_full().style().clone();
        let chrome = self.chrome(cx);
        let body = self.body(window, cx);
        let backdrop = (self.behind.read(cx).backdrop())
            .cached(whole())
            .into_any_element();
        let page = if self.stage_mode {
            let anim = StageAnimConfig::current(cx);
            let previewing = cx.try_global::<StageAnimPreview>().is_some_and(|p| p.0);
            let real_crossfading = self.player.read(cx).player.is_crossfading;
            let crossfading = real_crossfading || previewing;
            let crossfade_progress = transition(
                "stage-crossfade",
                f32::from(crossfading),
                tween(anim.duration_ms as u64, fast_out_slow_in),
                window,
                cx,
            );
            let time_s = self.stage_clock.elapsed().as_secs_f32();
            let idle_s = self.last_move.elapsed().as_secs_f32();
            let chrome_target = if anim.auto_hide_chrome && idle_s > 3.0 && !self.cover_hovered {
                0.
            } else {
                1.
            };
            let chrome_opacity = transition(
                "stage-chrome-alpha",
                chrome_target,
                tween(280, fast_out_slow_in),
                window,
                cx,
            );
            let is_playing = self.player.read(cx).player.is_playing;
            if crossfading
                || crossfade_progress > 0.005
                || (anim.ken_burns && is_playing)
                || (anim.auto_hide_chrome && idle_s <= 3.5 && chrome_opacity < 0.99)
                || (anim.auto_hide_chrome && idle_s > 3.0 && chrome_opacity > 0.01)
            {
                window.request_animation_frame();
            }

            // Smooth scrolling step for Stage Queue list.
            if anim.smooth_scroll {
                if let Some(target_y) = self.queue_scroll_target {
                    let cur_y = f32::from(self.queue_scroll.offset().y);
                    let diff = target_y - cur_y;
                    if diff.abs() < 0.5 {
                        self.queue_scroll.set_offset(point(px(0.), px(target_y)));
                        self.queue_scroll_target = None;
                    } else {
                        let next_y = cur_y + diff * 0.22;
                        self.queue_scroll.set_offset(point(px(0.), px(next_y)));
                        window.request_animation_frame();
                    }
                }
            } else {
                self.queue_scroll_target = None;
            }

            let artwork = session::artwork(cx);
            Artwork::begin(&artwork, window, cx);
            player::read_palette(&self.player, window, cx);
            let this_tab = cx.weak_entity();
            let this_hover = cx.weak_entity();
            let this_move = cx.weak_entity();
            let this_key = cx.weak_entity();
            let this_search = cx.weak_entity();
            let this_jump = cx.weak_entity();
            let this_wheel = cx.weak_entity();
            let player_play = self.player.clone();
            let player_like = self.player.clone();
            let player_endless = self.player.clone();
            let now = self.player.read(cx);
            let cover = now
                .player
                .artwork_url
                .clone()
                .map_or(Picture::None, |url| Picture::Remote(artwork.clone(), url.into()));
            let crossfade_covers = now.crossfade_covers(&artwork);
            let particle_tint = now.palette.map(|_| now.crossfade_light());
            let is_liked = now.player.is_liked;
            let is_endless = now.queue.is_endless;
            let current = now.queue.index.max(0) as usize;

            let up_next = now.tracks.get(current + 1).map(|next| {
                let next_cover = next
                    .thumbnails
                    .as_ref()
                    .and_then(|list| list.iter().max_by_key(|t| t.width * t.height))
                    .map_or(Picture::None, |t| {
                        Picture::Remote(artwork.clone(), t.url.clone().into())
                    });
                let next_row_id = next.row_id;
                UpNextPeek {
                    cover: next_cover,
                    title: next.title.clone().into(),
                    on_click: Rc::new(move |_, cx| {
                        if let Some(client) = session::client(cx) {
                            crate::api::player::play_row(&client, next_row_id);
                        }
                    }),
                }
            });

            let song = StageLayout::song(StageSongProps {
                window: window.viewport_size(),
                cover,
                crossfading,
                crossfade_progress,
                time_s,
                crossfade_covers,
                crossfade_label: Some(t!(crossfading).into()),
                title: now.player.title.clone().into(),
                artist: now.player.artists.join(", ").into(),
                anim: &anim,
                particle_tint,
                is_playing,
                is_liked,
                cover_hovered: self.cover_hovered,
                on_cover_hover: Rc::new(move |hovered, _, cx| {
                    let _ = this_hover.update(cx, |view, cx| {
                        if view.cover_hovered != hovered {
                            view.cover_hovered = hovered;
                            cx.notify();
                        }
                    });
                }),
                on_toggle_play: Rc::new(move |_, cx| {
                    player_play.read(cx).send("play-pause", cx);
                }),
                on_toggle_like: Rc::new(move |_, cx| {
                    player_like.read(cx).send("like", cx);
                }),
                on_copy_meta: Rc::new(|text: SharedString, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
                    session::toast(t!(copied_to_clipboard), cx);
                }),
                up_next,
            });

            let right_content = match self.stage_tab {
                StageTab::Lyrics => body.into_any_element(),
                StageTab::Queue => {
                    let upcoming = if current + 1 < now.tracks.len() {
                        &now.tracks[current + 1..]
                    } else {
                        &[][..]
                    };
                    let total_upcoming = upcoming.len();
                    let query = self.queue_query.trim().to_lowercase();
                    let filtered: Vec<_> = upcoming
                        .iter()
                        .enumerate()
                        .filter(|(_, track)| {
                            if query.is_empty() {
                                return true;
                            }
                            if track.title.to_lowercase().contains(&query) {
                                return true;
                            }
                            track.artists.as_ref().is_some_and(|list| {
                                list.iter().any(|a| a.name.to_lowercase().contains(&query))
                            })
                        })
                        .collect();

                    let format_dur = |secs: i32| {
                        let s = secs.max(0);
                        format!("{}:{:02}", s / 60, s % 60)
                    };

                    let header = (anim.queue_meta || anim.queue_search).then(|| {
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .pb(px(8.))
                            .when(anim.queue_meta, |el| {
                                el.child(
                                    div()
                                        .w_full()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .px(px(6.))
                                        .child(
                                            crate::components::text::Text::new(format!(
                                                "Up next · {total_upcoming} tracks"
                                            ))
                                            .role(theme::typography::Role::LabelMedium)
                                            .color(white().opacity(0.7)),
                                        )
                                        .when(anim.queue_search, |row| {
                                            row.child(
                                                div()
                                                    .id("stage-queue-jump")
                                                    .cursor_pointer()
                                                    .px(px(10.))
                                                    .py(px(4.))
                                                    .rounded_full()
                                                    .bg(white().opacity(0.1))
                                                    .hover(|s| s.bg(white().opacity(0.18)))
                                                    .on_click(move |_, _, cx| {
                                                        let _ = this_jump.update(cx, |view, cx| {
                                                            if StageAnimConfig::current(cx)
                                                                .smooth_scroll
                                                            {
                                                                view.queue_scroll_target = Some(0.);
                                                            } else {
                                                                view.queue_scroll
                                                                    .set_offset(point(px(0.), px(0.)));
                                                            }
                                                            cx.notify();
                                                        });
                                                    })
                                                    .child(
                                                        crate::components::text::Text::new(
                                                            "Jump to top",
                                                        )
                                                        .role(theme::typography::Role::LabelSmall)
                                                        .color(white().opacity(0.9)),
                                                    ),
                                            )
                                        }),
                                )
                            })
                            .when(anim.queue_search, |el| {
                                el.child(
                                    SearchField::new(
                                        "stage-queue-search",
                                        self.queue_query.clone(),
                                        "Search queue...",
                                    )
                                    .on_change(move |q, _, cx| {
                                        let _ = this_search.update(cx, |view, cx| {
                                            view.queue_query = q;
                                            cx.notify();
                                        });
                                    }),
                                )
                            })
                    });

                    let list_body = if filtered.is_empty() {
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(LyricsMessage(t!(unavailable).into()))
                            .into_any_element()
                    } else {
                        let rows: Vec<_> = filtered
                            .into_iter()
                            .map(|(i, track)| {
                                let thumb = track
                                    .thumbnails
                                    .as_ref()
                                    .and_then(|list| list.iter().max_by_key(|t| t.width * t.height))
                                    .map_or(Picture::None, |t| {
                                        Picture::Remote(artwork.clone(), t.url.clone().into())
                                    });
                                let artists = track
                                    .artists
                                    .as_ref()
                                    .map(|list| {
                                        list.iter()
                                            .map(|a| a.name.as_str())
                                            .collect::<Vec<_>>()
                                            .join(", ")
                                    })
                                    .unwrap_or_default();
                                let dur = track
                                    .duration
                                    .clone()
                                    .or_else(|| track.duration_seconds.map(format_dur));
                                let row_id = track.row_id;
                                div()
                                    .id(("stage-queue-row", i))
                                    .w_full()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .px(px(10.))
                                    .py(px(8.))
                                    .rounded(px(10.))
                                    .cursor_pointer()
                                    .hover(|s| s.bg(white().opacity(0.08)))
                                    .on_click(move |_, _, cx| {
                                        if let Some(client) = session::client(cx) {
                                            crate::api::player::play_row(&client, row_id);
                                        }
                                    })
                                    .child(
                                        div()
                                            .size(px(44.))
                                            .rounded(px(8.))
                                            .overflow_hidden()
                                            .flex_shrink_0()
                                            .child(thumb.paint(("stage-queue-art", i), 8.)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                crate::components::text::Text::new(track.title.clone())
                                                    .role(theme::typography::Role::BodyMedium)
                                                    .color(white())
                                                    .lines(1),
                                            )
                                            .child(
                                                crate::components::text::Text::new(artists)
                                                    .role(theme::typography::Role::BodySmall)
                                                    .color(white().opacity(0.65))
                                                    .lines(1),
                                            ),
                                    )
                                    .when(anim.queue_meta, |row| {
                                        row.children(dur.map(|d| {
                                            div().flex_shrink_0().child(
                                                crate::components::text::Text::new(d)
                                                    .role(theme::typography::Role::BodySmall)
                                                    .color(white().opacity(0.55)),
                                            )
                                        }))
                                    })
                            })
                            .collect();
                        let smooth = anim.smooth_scroll;
                        div()
                            .id("stage-queue-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.queue_scroll)
                            .when(smooth, |el| {
                                el.on_scroll_wheel(move |event, _, cx| {
                                    let dy = match event.delta {
                                        ScrollDelta::Pixels(by) => f32::from(by.y),
                                        ScrollDelta::Lines(by) => by.y * 42.,
                                    };
                                    if dy != 0. {
                                        let _ = this_wheel.update(cx, |view, cx| {
                                            let cur = view
                                                .queue_scroll_target
                                                .unwrap_or_else(|| {
                                                    f32::from(view.queue_scroll.offset().y)
                                                });
                                            view.queue_scroll_target = Some((cur + dy).min(0.));
                                            cx.notify();
                                        });
                                    }
                                })
                            })
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .children(rows)
                            .into_any_element()
                    };

                    let footer = anim.autoplay_toggle.then(|| {
                        div()
                            .w_full()
                            .pt(px(8.))
                            .border_t_1()
                            .border_color(white().opacity(0.1))
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(6.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(icon(
                                        Icon::AllInclusive,
                                        18.,
                                        white().opacity(if is_endless { 1. } else { 0.55 }),
                                    ))
                                    .child(
                                        crate::components::text::Text::new("Autoplay")
                                            .role(theme::typography::Role::LabelMedium)
                                            .color(white().opacity(if is_endless {
                                                1.
                                            } else {
                                                0.65
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .id("stage-autoplay-toggle")
                                    .cursor_pointer()
                                    .px(px(12.))
                                    .py(px(5.))
                                    .rounded_full()
                                    .bg(white().opacity(if is_endless { 0.24 } else { 0.08 }))
                                    .hover(|s| s.bg(white().opacity(0.28)))
                                    .on_click(move |_, _, cx| {
                                        player_endless.update(cx, |np, cx| np.toggle_endless(cx));
                                    })
                                    .child(
                                        crate::components::text::Text::new(if is_endless {
                                            "On"
                                        } else {
                                            "Off"
                                        })
                                        .role(theme::typography::Role::LabelSmall)
                                        .color(white()),
                                    ),
                            )
                    });

                    div()
                        .size_full()
                        .flex()
                        .flex_col()
                        .children(header)
                        .child(list_body)
                        .children(footer)
                        .into_any_element()
                }
            };

            let on_mouse_move = anim.auto_hide_chrome.then(|| {
                Rc::new(move |_: &mut Window, cx: &mut App| {
                    let _ = this_move.update(cx, |view, cx| {
                        let was_hidden = view.last_move.elapsed().as_secs_f32() > 3.0;
                        view.last_move = Instant::now();
                        if was_hidden {
                            cx.notify();
                        }
                    });
                }) as Rc<dyn Fn(&mut Window, &mut App)>
            });

            let on_key_down = anim.keyboard_shortcuts.then(|| {
                Rc::new(move |event: &KeyDownEvent, _: &mut Window, cx: &mut App| {
                    if event.keystroke.modifiers.control
                        || event.keystroke.modifiers.alt
                        || event.keystroke.modifiers.platform
                    {
                        return;
                    }
                    match event.keystroke.key.as_str() {
                        "q" | "Q" => {
                            let _ = this_key.update(cx, |view, cx| {
                                view.stage_tab = StageTab::Queue;
                                if StageAnimConfig::current(cx).remember_stage {
                                    StageAnimConfig::update(cx, |c| {
                                        c.saved_stage_tab = "queue".into()
                                    });
                                }
                                cx.notify();
                            });
                        }
                        "l" | "L" => {
                            let _ = this_key.update(cx, |view, cx| {
                                view.stage_tab = StageTab::Lyrics;
                                if StageAnimConfig::current(cx).remember_stage {
                                    StageAnimConfig::update(cx, |c| {
                                        c.saved_stage_tab = "lyrics".into()
                                    });
                                }
                                cx.notify();
                            });
                        }
                        "s" | "S" => {
                            let _ = this_key.update(cx, |view, cx| {
                                view.stage_mode = !view.stage_mode;
                                let mode = view.stage_mode;
                                if StageAnimConfig::current(cx).remember_stage {
                                    StageAnimConfig::update(cx, |c| c.saved_stage_mode = mode);
                                }
                                cx.notify();
                            });
                        }
                        _ => {}
                    }
                }) as Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>
            });

            StageLayout {
                backdrop,
                chrome: chrome.into_any_element(),
                chrome_opacity,
                song: song.into_any_element(),
                queue_tab_label: t!(queue).to_uppercase().into(),
                lyrics_tab_label: t!(lyrics).to_uppercase().into(),
                tab: self.stage_tab,
                on_tab: Rc::new(move |tab, _, cx| {
                    let _ = this_tab.update(cx, |view, cx| {
                        view.stage_tab = tab;
                        if StageAnimConfig::current(cx).remember_stage {
                            let name = match tab {
                                StageTab::Queue => "queue",
                                StageTab::Lyrics => "lyrics",
                            };
                            StageAnimConfig::update(cx, |c| c.saved_stage_tab = name.into());
                        }
                        cx.notify();
                    });
                }),
                right_content,
                on_mouse_move,
                on_key_down,
                focus_handle: Some(self.stage_focus.clone()),
            }
            .into_any_element()
        } else {
            SongColumn {
                backdrop,
                chrome: chrome.into_any_element(),
                song: self.song.clone().cached(whole()).into_any_element(),
                lyrics: body.into_any_element(),
            }
            .into_any_element()
        };
        let layer = div()
            .id("fullscreen-lyrics-page")
            .test_support()
            .absolute()
            .inset_0()
            .occlude()
            .when(open < 1., |page| {
                page.layer_opacity(open).layer_scale(0.96 + 0.04 * open)
            })
            .child(page);
        // It covers the player, whose tips wait.
        let layer = TipLayer::new("lyrics-tips", true, layer);
        theme::scoped(Theme::current(cx).force_dark(), layer).into_any_element()
    }
}

/// The song beside its lyrics: its cover over the row and the transport of the style in use.
struct SongSide {
    player: Entity<NowPlaying>,
    ticks: Option<Subscription>,
    _changes: Subscription,
}

impl SongSide {
    fn new(player: Entity<NowPlaying>, cx: &mut Context<Self>) -> Self {
        Self {
            _changes: cx.observe(&player, |_, _, cx| cx.notify()),
            player,
            ticks: None,
        }
    }

    fn show(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.ticks = shown.then(|| player::follow_time(&self.player, cx));
    }
}

impl Render for SongSide {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let artwork = session::artwork(cx);
        Artwork::begin(&artwork, window, cx);
        player::read_palette(&self.player, window, cx);
        let now = self.player.read(cx);
        let style = now.session.style;
        let cover = now
            .player
            .artwork_url
            .clone()
            .map_or(Picture::None, |url| Picture::Remote(artwork, url.into()));
        let side = SongColumn::cover_side(window.viewport_size());
        let width = side + 2. * SongColumn::GUTTER;
        SongColumn::song(
            cover,
            side,
            player::track_row(style, &self.player, cx),
            player::playback(style, &self.player, width, cx),
        )
    }
}

/// The line being sung, alone.
pub struct Inline {
    player: Entity<NowPlaying>,
    lyrics: Entity<PlayerLyrics>,
    head: Playhead,
    line: Option<(usize, SharedString)>,
    wake: Option<Task<()>>,
    _changes: [Subscription; 3],
}

impl Inline {
    pub fn new(
        player: Entity<NowPlaying>,
        lyrics: Entity<PlayerLyrics>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            _changes: [
                cx.observe(&player, |line: &mut Self, _, cx| line.report(cx)),
                cx.observe(&lyrics, |line: &mut Self, _, cx| line.report(cx)),
                cx.subscribe(&player, |line: &mut Self, _, _: &Tick, cx| line.report(cx)),
            ],
            player,
            lyrics,
            head: Playhead::new(0, cx.background_executor().now()),
            line: None,
            wake: None,
        }
    }

    /// The player says where it is.
    fn report(&mut self, cx: &mut Context<Self>) {
        let now = self.player.read(cx);
        if !now.is_open() {
            self.wake = None;
            return;
        }
        let running = now.player.is_playing && !now.timeline.loading;
        let clock = cx.background_executor().now();
        self.head.report(now.timeline.position_ms, running, clock);
        self.follow(cx);
    }

    /// Takes the line of this moment, and waits for the next.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let position = self.head.advance(cx.background_executor().now());
        let lyrics = self.lyrics.read(cx);
        let document = lyrics.document();
        let line = document.and_then(|document| {
            let line = document.sung(position, lyrics.offset_ms)?;
            Some((line, document.said(line)?.clone()))
        });
        let heard = position - lyrics.offset_ms;
        let next = document.and_then(|document| document.next_said(heard));
        self.wake = next.filter(|_| self.head.is_running()).map(|next| {
            let wait = Duration::from_millis((next - heard).max(1) as u64);
            let timer = cx.background_executor().timer(wait);
            cx.spawn(async move |line, cx| {
                timer.await;
                let _ = line.update(cx, Self::follow);
            })
        });
        if self.line != line {
            self.line = line;
            cx.notify();
        }
    }
}

impl Render for Inline {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        InlineLyric {
            line: self.line.clone(),
        }
    }
}
