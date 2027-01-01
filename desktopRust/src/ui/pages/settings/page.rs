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

//! The page itself (SettingScreen.kt): a two-pane category sidebar on desktop (or horizontal pill strip on narrow windows),
//! with cross-category search and dialogs rendered over it.

use super::{
    content, dialogs,
    dialogs::Panel,
    equalizer,
    frame::{Frame, Page, end_of_page},
    interface, lyrics, playback, qol,
    rows::Rows,
    services,
    sheets::Sheets,
    store,
};
use crate::{
    api,
    artwork::Artwork,
    components::{
        dialog::LoadingDialog,
        glow::theme_glow,
        page_bar::PageBar,
        scrollbar::Scrollbar,
        text::Text,
        text_field::SearchField,
    },
    icons::{Icon, icon},
    models::settings::Settings,
    t,
    theme::{Theme, metrics::MINI_PLAYER_CLEARANCE, typography::Role},
    ui::{nav, session},
};
use gpui_kit::{base::TestSupportExt as _, prelude::*, *};

/// Kept for `Frame::new` compatibility; the two-pane view renders directly via `pane_scroll`.
const ITEMS: usize = 1;
/// Viewport width below which the left category rail collapses into a top pill strip.
const WIDE_BREAKPOINT: f32 = 720.;
/// Left rail width in wide two-pane mode.
const RAIL_WIDTH: f32 = 212.;
/// Inner padding for the right settings pane.
const PANE_PAD: f32 = 20.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Category {
    Appearance,
    Playback,
    Lyrics,
    Content,
    Integrations,
    System,
}

impl Category {
    const ALL: [Self; 6] = [
        Self::Appearance,
        Self::Playback,
        Self::Lyrics,
        Self::Content,
        Self::Integrations,
        Self::System,
    ];

    fn id(self) -> &'static str {
        match self {
            Self::Appearance => "settings-cat-appearance",
            Self::Playback => "settings-cat-playback",
            Self::Lyrics => "settings-cat-lyrics",
            Self::Content => "settings-cat-content",
            Self::Integrations => "settings-cat-integrations",
            Self::System => "settings-cat-system",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance & QoL",
            Self::Playback => "Playback",
            Self::Lyrics => "Lyrics & Stage",
            Self::Content => "Content & Audio",
            Self::Integrations => "Integrations",
            Self::System => "System",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Appearance => Icon::Settings,
            Self::Playback => Icon::PlayCircle,
            Self::Lyrics => Icon::Lyrics,
            Self::Content => Icon::GraphicEq,
            Self::Integrations => Icon::MusicCast,
            Self::System => Icon::Info,
        }
    }
}

pub struct SettingsPage {
    pub(super) frame: Frame,
    pub(super) equalizer: equalizer::Menus,
    pub(super) sheets: Sheets,
    /// The last thing opened, and whether it still is.
    pub(super) panel: Option<(Panel, bool)>,
    pub(super) checking: bool,
    clearing: bool,
    query: SharedString,
    category: Category,
    pane_scroll: ScrollHandle,
}

impl Page for SettingsPage {
    fn frame(&mut self) -> &mut Frame {
        &mut self.frame
    }
}

impl SettingsPage {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            frame: Frame::new("settings", || t!(settings), ITEMS, cx),
            equalizer: equalizer::Menus::new(cx),
            sheets: Sheets::default(),
            panel: None,
            checking: false,
            clearing: false,
            query: SharedString::default(),
            category: Category::Appearance,
            pane_scroll: ScrollHandle::default(),
        }
    }

    pub(super) fn open(&mut self, panel: impl FnOnce(&Settings) -> Panel, cx: &mut Context<Self>) {
        let mut panel = panel(&self.frame.settings);
        if let Panel::Sheet(_) = panel {
            self.sheets.start();
        }
        dialogs::opened(&mut panel, cx);
        self.panel = Some((panel, true));
        cx.notify();
    }

    pub(super) fn close(&mut self, cx: &mut Context<Self>) {
        if let Some((_, open)) = &mut self.panel {
            *open = false;
        }
        cx.notify();
    }

    pub(super) fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.clearing = true;
        cx.notify();
        let page = cx.weak_entity();
        store::ask(api::settings::clear_history, cx, move |answer, cx| {
            let _ = page.update(cx, |page, cx| {
                page.clearing = false;
                cx.notify();
            });
            let said = match answer {
                Ok(cleared) => t!(clear_listening_history_done, cleared.count),
                Err(_) => t!(error).into(),
            };
            session::toast(said, cx);
        });
    }

    fn search(&mut self, query: SharedString, cx: &mut Context<Self>) {
        self.query = query;
        self.pane_scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn select_category(&mut self, category: Category, cx: &mut Context<Self>) {
        if self.category != category {
            self.category = category;
            self.pane_scroll.set_offset(point(px(0.), px(0.)));
            cx.notify();
        }
    }

    fn search_field(&self, cx: &mut Context<Self>) -> SearchField {
        let page = cx.weak_entity();
        SearchField::new("settings-search", self.query.clone(), t!(search_settings))
            .in_groups()
            .on_change(move |query, _, cx| {
                let _ = page.update(cx, |page, cx| page.search(query, cx));
            })
    }

    fn category_sections(&self, category: Category, rows: &Rows, cx: &mut Context<Self>) -> Div {
        let now = jiff::Timestamp::now().as_millisecond();
        let mut col = div().w_full().flex().flex_col().gap(px(4.));
        match category {
            Category::Appearance => {
                col = col
                    .child(interface::help(rows))
                    .child(interface::devices(rows, now))
                    .child(interface::interface(rows, cx))
                    .child(qol::qol(rows, cx));
            }
            Category::Playback => {
                col = col
                    .child(playback::playback(rows, self, cx))
                    .child(playback::history(rows))
                    .child(services::sponsor_block(rows, cx));
            }
            Category::Lyrics => {
                col = col
                    .child(lyrics::lyrics(rows, cx))
                    .child(lyrics::ai(rows, cx));
            }
            Category::Content => {
                col = col.child(content::content(rows));
            }
            Category::Integrations => {
                col = col
                    .child(services::spotify(rows))
                    .child(services::discord(rows))
                    .child(services::scrobbling(rows));
            }
            Category::System => {
                col = col
                    .child(services::backup(rows, cx))
                    .child(services::about(rows, self.checking))
                    .child(services::developer(rows));
            }
        }
        col
    }

    fn all_sections(&self, rows: &Rows, cx: &mut Context<Self>) -> Div {
        let mut col = div().w_full().flex().flex_col().gap(px(4.));
        for cat in Category::ALL {
            col = col.child(self.category_sections(cat, rows, cx));
        }
        col
    }

    fn sidebar_item(&self, cat: Category, searching: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(cx);
        let active = !searching && self.category == cat;
        let bg = if active {
            theme.scheme.primary_container
        } else {
            transparent_black()
        };
        let fg = if active {
            theme.scheme.on_primary_container
        } else {
            theme.scheme.on_surface_variant
        };
        let hover_bg = if active {
            theme.scheme.primary_container
        } else {
            theme.scheme.surface_variant.opacity(0.45)
        };
        let page = cx.weak_entity();
        div()
            .id(cat.id())
            .w_full()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .py(px(9.))
            .rounded(px(10.))
            .cursor_pointer()
            .bg(bg)
            .hover(move |s| s.bg(hover_bg))
            .on_click(move |_, _, cx| {
                let _ = page.update(cx, |page, cx| page.select_category(cat, cx));
            })
            .child(icon(cat.icon(), 18., fg))
            .child(
                Text::new(cat.label())
                    .role(if active {
                        Role::LabelMedium
                    } else {
                        Role::BodyMedium
                    })
                    .color(fg)
                    .lines(1),
            )
    }

    fn pill_item(&self, cat: Category, searching: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(cx);
        let active = !searching && self.category == cat;
        let bg = if active {
            theme.scheme.primary_container
        } else {
            theme.scheme.surface_variant.opacity(0.45)
        };
        let fg = if active {
            theme.scheme.on_primary_container
        } else {
            theme.scheme.on_surface_variant
        };
        let page = cx.weak_entity();
        div()
            .id(SharedString::from(format!("{}-pill", cat.id())))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(12.))
            .py(px(6.))
            .rounded_full()
            .cursor_pointer()
            .bg(bg)
            .on_click(move |_, _, cx| {
                let _ = page.update(cx, |page, cx| page.select_category(cat, cx));
            })
            .child(icon(cat.icon(), 15., fg))
            .child(
                Text::new(cat.label())
                    .role(Role::LabelMedium)
                    .color(fg)
                    .lines(1),
            )
    }
}

impl Render for SettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Artwork::begin(&session::artwork(cx), window, cx);
        let theme = Theme::current(cx);
        let known = self.frame.store.read(cx).settings.is_some();
        let searching = !self.query.trim().is_empty();
        let viewport_w = f32::from(window.viewport_size().width);
        let wide = viewport_w >= WIDE_BREAKPOINT;

        let mut rows = self
            .frame
            .rows(cx.weak_entity(), self.query.clone(), window);
        if wide {
            rows.width = (rows.width - RAIL_WIDTH - 2. * PANE_PAD).max(320.);
        }

        let pane_content = if known {
            let body = if searching {
                self.all_sections(&rows, cx)
            } else {
                self.category_sections(self.category, &rows, cx)
            };
            let title = if searching {
                "Search results"
            } else {
                self.category.label()
            };
            Some(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .px(px(PANE_PAD))
                    .pt(px(if wide { 16. } else { 8. }))
                    .pb(px(MINI_PLAYER_CLEARANCE + 24.))
                    .when(wide, |el| {
                        el.child(
                            div()
                                .w_full()
                                .pb(px(12.))
                                .child(
                                    Text::new(title)
                                        .role(Role::TitleLarge)
                                        .size(22.)
                                        .color(theme.scheme.on_background),
                                ),
                        )
                    })
                    .child(body)
                    .child(div().pt(px(12.)).child(end_of_page())),
            )
        } else {
            None
        };

        let right_pane = div()
            .flex_1()
            .h_full()
            .relative()
            .overflow_hidden()
            .child(
                div()
                    .id("settings-pane-scroll")
                    .test_support()
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.pane_scroll)
                    .children(pane_content),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom(px(MINI_PLAYER_CLEARANCE))
                    .right_0()
                    .w(px(4.))
                    .child(Scrollbar::vertical(
                        "settings-pane-scrollbar",
                        self.pane_scroll.clone(),
                    )),
            );

        let search = self.search_field(cx);
        let divider = theme.scheme.surface_variant.opacity(0.6);

        let layout = if wide {
            let mut nav_col = div().w_full().flex().flex_col().gap(px(4.)).px(px(10.));
            for cat in Category::ALL {
                nav_col = nav_col.child(self.sidebar_item(cat, searching, cx));
            }
            let rail = div()
                .w(px(RAIL_WIDTH))
                .flex_shrink_0()
                .h_full()
                .border_r_1()
                .border_color(divider)
                .flex()
                .flex_col()
                .child(PageBar::new("settings", t!(settings), |_, cx| nav::back(cx)))
                .child(div().w_full().px(px(10.)).pt(px(4.)).pb(px(12.)).child(search))
                .child(
                    div()
                        .id("settings-rail-scroll")
                        .flex_1()
                        .overflow_y_scroll()
                        .pb(px(MINI_PLAYER_CLEARANCE))
                        .child(nav_col),
                );
            div().size_full().flex().flex_row().child(rail).child(right_pane)
        } else {
            let mut pills = div()
                .id("settings-pills")
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.))
                .px(px(12.))
                .py(px(8.))
                .overflow_x_scroll();
            for cat in Category::ALL {
                pills = pills.child(self.pill_item(cat, searching, cx));
            }
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(PageBar::new("settings", t!(settings), |_, cx| nav::back(cx)))
                .child(div().w_full().px(px(12.)).pt(px(4.)).child(search))
                .child(
                    div()
                        .w_full()
                        .border_b_1()
                        .border_color(divider)
                        .child(pills),
                )
                .child(right_pane)
        };

        let mut over = Vec::new();
        if let Some((panel, open)) = &self.panel {
            over.push(dialogs::show(self, panel, *open, window, cx));
        }
        let importing = dialogs::import(self.frame.settings.importing.as_ref());
        over.push(importing.into_any_element());
        let clearing = t!(clear_listening_history);
        over.push(
            LoadingDialog::new("clearing-history", self.clearing, clearing).into_any_element(),
        );

        let offset_y = f32::from(-self.pane_scroll.offset().y).max(0.);
        let glow = theme_glow(px(offset_y), cx);
        div()
            .id("settings-viewport")
            .test_support()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(theme.panel_bg())
            .child(glow)
            .child(layout)
            .child(self.frame.alerts.clone())
            .children(over)
    }
}