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

//! Quality-of-life toggles for the Stage fullscreen layout and animation tuning.
//! All values are stored locally in `stage_anim.json` without backend changes.

use super::{rows::Rows, store};
use crate::{
    components::{
        lyrics::page::StageAnimConfig,
        effect_controls::EffectSlider,
        setting::{SettingGroup, SettingItem},
        text::Text as UiText,
    },
    api,
    effects::LiquidGlassConfig,
    sing_along::{SingAlongConfig, SingAlongModel},
    theme::{Theme, css, typography::Role},
    ui::session,
};
use gpui_kit::{prelude::*, *};

fn toggle(
    rows: &Rows,
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    value: bool,
    apply: fn(&mut StageAnimConfig, bool),
) -> SettingItem {
    let page = rows.page.clone();
    SettingItem::new(id, title, subtitle)
        .small_subtitle()
        .switch(value, move |on, _, cx| {
            StageAnimConfig::update(cx, |c| apply(c, on));
            let _ = page.update(cx, |_, cx| cx.notify());
        })
}

pub fn qol(rows: &Rows, cx: &App) -> SettingGroup {
    let cfg = StageAnimConfig::current(cx);
    rows.group("QoL")
        .row(toggle(
            rows,
            "qol-remember-stage",
            "Remember Stage mode & tab",
            "Restore your last Stage layout mode and Queue/Lyrics tab across restarts",
            cfg.remember_stage,
            |c, v| c.remember_stage = v,
        ))
        .row(toggle(
            rows,
            "qol-auto-hide-chrome",
            "Auto-hide top chrome",
            "Fade out the top-left fullscreen pill after 3 seconds of mouse inactivity",
            cfg.auto_hide_chrome,
            |c, v| c.auto_hide_chrome = v,
        ))
        .row(toggle(
            rows,
            "qol-responsive-layout",
            "Responsive Stage sizing",
            "Scale covers and title gap down on narrow or short windows to clear the bottom bar",
            cfg.responsive_layout,
            |c, v| c.responsive_layout = v,
        ))
        .row(toggle(
            rows,
            "qol-queue-meta",
            "Queue count & track durations",
            "Show remaining track count header and right-aligned durations in Stage Queue",
            cfg.queue_meta,
            |c, v| c.queue_meta = v,
        ))
        .row(toggle(
            rows,
            "qol-queue-search",
            "Queue search & jump to playing",
            "Show the search filter bar and Jump to playing button in Stage Queue",
            cfg.queue_search,
            |c, v| c.queue_search = v,
        ))
        .row(toggle(
            rows,
            "qol-autoplay-toggle",
            "Autoplay toggle in Queue",
            "Show the Infinity autoplay toggle at the bottom of Stage Queue",
            cfg.autoplay_toggle,
            |c, v| c.autoplay_toggle = v,
        ))
        .row(toggle(
            rows,
            "qol-cover-double-click",
            "Double-click cover to play/pause",
            "Toggle playback when double-clicking the main cover in Stage mode",
            cfg.cover_double_click,
            |c, v| c.cover_double_click = v,
        ))
        .row(toggle(
            rows,
            "qol-copy-meta",
            "Click title or artist to copy",
            "Copy the song title or artist name to the clipboard on click",
            cfg.copy_title_artist,
            |c, v| c.copy_title_artist = v,
        ))
        .row(toggle(
            rows,
            "qol-up-next-peek",
            "Up next mini peek pill",
            "Show the next queued track below the artist name when not crossfading",
            cfg.up_next_peek,
            |c, v| c.up_next_peek = v,
        ))
        .row(toggle(
            rows,
            "qol-cover-hover-actions",
            "Hover quick actions on cover",
            "Reveal frosted Like and Play/Pause buttons when hovering the Stage cover",
            cfg.cover_hover_actions,
            |c, v| c.cover_hover_actions = v,
        ))
        .row(toggle(
            rows,
            "qol-keyboard-shortcuts",
            "Stage keyboard shortcuts",
            "Press Q/L for Queue or Lyrics tabs and S to toggle Stage mode",
            cfg.keyboard_shortcuts,
            |c, v| c.keyboard_shortcuts = v,
        ))
        .row(toggle(
            rows,
            "qol-color-particles",
            "Color-matched crossfade particles",
            "Tint bokeh particles toward the active album palette as they stream right",
            cfg.color_particles,
            |c, v| c.color_particles = v,
        ))
        .row(toggle(
            rows,
            "qol-ken-burns",
            "Subtle Ken Burns cover motion",
            "Gently zoom and drift the idle Stage cover while playing",
            cfg.ken_burns,
            |c, v| c.ken_burns = v,
        ))
        .row(toggle(
            rows,
            "qol-smooth-scroll",
            "Smooth scrolling",
            "Use eased momentum scrolling in the Stage Queue list",
            cfg.smooth_scroll,
            |c, v| c.smooth_scroll = v,
        ))
        .row(toggle(
            rows,
            "qol-live-slider-preview",
            "Live slider drag preview",
            "Update Stage animation settings in memory while dragging and save on release",
            cfg.live_slider_preview,
            |c, v| c.live_slider_preview = v,
        ))
        .row(toggle(
            rows,
            "qol-cursor-highlight",
            "Subtle cursor highlighting",
            "Show a soft cursor-following glow and smooth hover fade on interactive controls",
            cfg.cursor_highlight,
            |c, v| c.cursor_highlight = v,
        ))
        .row(toggle(
            rows,
            "qol-lyrics-hover-pause",
            "Hover-to-pause lyrics scroll",
            "Pause automatic lyrics scrolling while hovering or scrolling, with a Back to current line button",
            cfg.lyrics_hover_pause,
            |c, v| c.lyrics_hover_pause = v,
        ))
        .row(toggle(
            rows,
            "qol-lyrics-smooth-scroll",
            "Smooth scrolling in Lyrics",
            "Use eased momentum scrolling on mouse wheel inside the Lyrics view",
            cfg.lyrics_smooth_scroll,
            |c, v| c.lyrics_smooth_scroll = v,
        ))
        .row({
            let current_name = cfg.css_theme.clone();
            let active = if current_name.is_empty() {
                "Default (none)".to_owned()
            } else {
                current_name.clone()
            };
            let page_pick = rows.page.clone();
            let page_reload = rows.page.clone();
            let scheme = &Theme::current(cx).scheme;
            let btn_bg = scheme.surface_container_highest;
            let btn_ink = scheme.on_surface;
            SettingItem::new(
                "qol-css-theme",
                "CSS variable theme",
                format!(r"Active: {active} (themes folder: %APPDATA%\SimpMusic\themes)"),
            )
            .small_subtitle()
            .on_click(rows.asks(move |_| {
                let mut opts: Vec<(SharedString, SharedString)> =
                    vec![("".into(), "Default (none)".into())];
                for name in css::list_themes() {
                    opts.push((name.clone().into(), name.into()));
                }
                let current_ref = current_name.as_str();
                let selected = opts.iter().position(|(v, _)| v.as_ref() == current_ref);
                let values: Vec<_> = opts.iter().map(|(v, _)| v.clone()).collect();
                let labels: Vec<_> = opts.iter().map(|(_, l)| l.clone()).collect();
                let p = page_pick.clone();
                super::alert::Alert::one("CSS variable theme", labels, selected, move |idx, window, cx| {
                    let chosen = values[idx].to_string();
                    StageAnimConfig::update(cx, |c| c.css_theme = chosen.clone());
                    Theme::apply_css(&chosen, window.appearance(), cx);
                    let _ = p.update(cx, |_, cx| cx.notify());
                })
            }))
            .trailing(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .id("qol-css-reload")
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(8.))
                            .bg(btn_bg)
                            .hover(|s| s.opacity(0.85))
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                let name = StageAnimConfig::current(cx).css_theme;
                                Theme::apply_css(&name, window.appearance(), cx);
                                session::toast("CSS theme reloaded", cx);
                                let _ = page_reload.update(cx, |_, cx| cx.notify());
                            })
                            .child(UiText::new("Reload").role(Role::LabelSmall).color(btn_ink)),
                    )
                    .child(
                        div()
                            .id("qol-css-export")
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(8.))
                            .bg(btn_bg)
                            .hover(|s| s.opacity(0.85))
                            .on_click(|_, _, cx| {
                                cx.stop_propagation();
                                match css::export_template() {
                                    Some(_) => session::toast("Exported template.css", cx),
                                    None => session::toast("Could not export template.css", cx),
                                }
                            })
                            .child(UiText::new("Export").role(Role::LabelSmall).color(btn_ink)),
                    ),
            )
        })
        .row({
            let scheme = &Theme::current(cx).scheme;
            let btn_bg = scheme.surface_container_highest;
            let btn_ink = scheme.on_surface;
            let active_cfg = LiquidGlassConfig::current(cx);
            let preset_btn = |id: &'static str, label: &'static str, preset: LiquidGlassConfig| {
                let page_p = rows.page.clone();
                let selected = active_cfg == preset;
                let bg = if selected {
                    scheme.primary_container
                } else {
                    btn_bg
                };
                let ink = if selected {
                    scheme.on_primary_container
                } else {
                    btn_ink
                };
                div()
                    .id(id)
                    .cursor_pointer()
                    .px(px(9.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .bg(bg)
                    .hover(|s| s.opacity(0.85))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        LiquidGlassConfig::set(preset, cx);
                        session::toast(format!("Liquid Glass: {label}"), cx);
                        let _ = page_p.update(cx, |_, cx| cx.notify());
                    })
                    .child(UiText::new(label).role(Role::LabelSmall).color(ink))
            };
            let copy_json = div()
                .id("qol-glass-copy")
                .cursor_pointer()
                .px(px(9.))
                .py(px(5.))
                .rounded(px(8.))
                .bg(btn_bg)
                .hover(|s| s.opacity(0.85))
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                    let json = LiquidGlassConfig::current(cx).to_json();
                    cx.write_to_clipboard(ClipboardItem::new_string(json));
                    session::toast("Copied Liquid Glass JSON", cx);
                })
                .child(UiText::new("Copy JSON").role(Role::LabelSmall).color(btn_ink));
            SettingItem::new(
                "qol-glass-presets",
                "Liquid Glass presets",
                format!(
                    "IOR {:.2} · Bevel {:.2}/{:.2} · Dispersion {:.2}",
                    active_cfg.ior,
                    active_cfg.bevel_width,
                    active_cfg.bevel_depth,
                    active_cfg.dispersion,
                ),
            )
            .small_subtitle()
            .trailing(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(preset_btn("qol-glass-default", "Default", LiquidGlassConfig::preset_default()))
                    .child(preset_btn("qol-glass-clear", "Clear", LiquidGlassConfig::preset_clear()))
                    .child(preset_btn("qol-glass-frost", "Frost", LiquidGlassConfig::preset_frost()))
                    .child(preset_btn("qol-glass-prism", "Prism", LiquidGlassConfig::preset_prism()))
                    .child(copy_json),
            )
        })
        .row({
            let scheme = &Theme::current(cx).scheme;
            let sing = SingAlongConfig::current(cx);
            let page_s = rows.page.clone();
            let page_v = rows.page.clone();
            let step_btn = |id: &'static str, label: &'static str, value: f32| {
                let active = sing.enabled && (sing.attenuation - value).abs() < 0.05;
                let bg = if active {
                    scheme.primary
                } else {
                    scheme.on_surface.opacity(0.08)
                };
                let ink = if active {
                    scheme.on_primary
                } else {
                    scheme.on_surface
                };
                let page_b = rows.page.clone();
                div()
                    .id(id)
                    .cursor_pointer()
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .bg(bg)
                    .hover(|s| s.opacity(0.85))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        let mut next = SingAlongConfig::current(cx);
                        next.enabled = value > 0.0;
                        next.attenuation = value;
                        SingAlongConfig::set(next, cx);
                        store::run(
                            move |client| api::settings::set_sing_along(client, next.enabled, next.attenuation, next.vocal_band_only, next.model.id()),
                            cx,
                            |_, _| {},
                        );
                        session::toast(format!("Sing-along: {label}"), cx);
                        let _ = page_b.update(cx, |_, cx| cx.notify());
                    })
                    .child(UiText::new(label).role(Role::LabelSmall).color(ink))
            };
            let band_bg = if sing.vocal_band_only {
                scheme.primary.opacity(0.18)
            } else {
                scheme.on_surface.opacity(0.08)
            };
            let band_ink = if sing.vocal_band_only {
                scheme.primary
            } else {
                scheme.on_surface
            };
            let band_btn = div()
                .id("qol-singalong-band")
                .cursor_pointer()
                .px(px(8.))
                .py(px(5.))
                .rounded(px(8.))
                .bg(band_bg)
                .hover(|s| s.opacity(0.85))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let mut next = SingAlongConfig::current(cx);
                    next.vocal_band_only = !next.vocal_band_only;
                    SingAlongConfig::set(next, cx);
                    store::run(
                        move |client| api::settings::set_sing_along(client, next.enabled, next.attenuation, next.vocal_band_only, next.model.id()),
                        cx,
                        |_, _| {},
                    );
                    let _ = page_v.update(cx, |_, cx| cx.notify());
                })
                .child(UiText::new("Vocal band").role(Role::LabelSmall).color(band_ink));
            let state_label = if sing.enabled {
                format!(
                    "{:.0}% center attenuation{}",
                    sing.attenuation * 100.,
                    if sing.vocal_band_only {
                        " · 220 Hz–4.2 kHz"
                    } else {
                        " · full band"
                    }
                )
            } else {
                "Off (live mpv mid-side vocal filter)".to_string()
            };
            let toggle_btn = div()
                .id("qol-singalong-toggle")
                .cursor_pointer()
                .px(px(8.))
                .py(px(5.))
                .rounded(px(8.))
                .bg(if sing.enabled {
                    scheme.primary
                } else {
                    scheme.on_surface.opacity(0.08)
                })
                .hover(|s| s.opacity(0.85))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let mut next = SingAlongConfig::current(cx);
                    next.enabled = !next.enabled;
                    SingAlongConfig::set(next, cx);
                    store::run(
                        move |client| api::settings::set_sing_along(client, next.enabled, next.attenuation, next.vocal_band_only, next.model.id()),
                        cx,
                        |_, _| {},
                    );
                    let _ = page_s.update(cx, |_, cx| cx.notify());
                })
                .child(
                    UiText::new(if sing.enabled { "On" } else { "Off" })
                        .role(Role::LabelSmall)
                        .color(if sing.enabled {
                            scheme.on_primary
                        } else {
                            scheme.on_surface
                        }),
                );
            SettingItem::new("qol-singalong", "Sing-along vocal dial", state_label)
                .small_subtitle()
                .trailing(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(toggle_btn)
                        .child(step_btn("qol-sing-35", "35%", 0.35))
                        .child(step_btn("qol-sing-65", "65%", 0.65))
                        .child(step_btn("qol-sing-100", "100%", 1.0))
                        .child(band_btn),
                )
        })
        .row({
            let sing = SingAlongConfig::current(cx);
            let page_sl = rows.page.clone();
            let page_live = rows.page.clone();
            let slider = EffectSlider::new("qol-singalong-pct", sing.attenuation, (0., 1.), 220., move |v, _, cx| {
                let mut next = SingAlongConfig::current(cx);
                next.attenuation = v.clamp(0., 1.);
                next.enabled = next.attenuation > 0.005;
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
                let _ = page_sl.update(cx, |_, cx| cx.notify());
            })
            .label("Vocal attenuation")
            .readout(|v| format!("{:.0}%", v * 100.))
            .left_to_right()
            .on_change(move |v, _, cx| {
                let mut next = SingAlongConfig::current(cx);
                next.attenuation = v.clamp(0., 1.);
                next.enabled = next.attenuation > 0.005;
                SingAlongConfig::set(next, cx);
                let _ = page_live.update(cx, |_, cx| cx.notify());
            });
            SettingItem::new(
                "qol-singalong-pct-row",
                "Vocal attenuation",
                format!("{:.0}% center attenuation", sing.attenuation * 100.),
            )
            .small_subtitle()
            .trailing(slider)
        })
        .row({
            let scheme = &Theme::current(cx).scheme;
            let sing = SingAlongConfig::current(cx);
            let model_btn = |id: &'static str, model: SingAlongModel| {
                let active = sing.model == model;
                let bg = if active {
                    scheme.primary
                } else {
                    scheme.on_surface.opacity(0.08)
                };
                let ink = if active {
                    scheme.on_primary
                } else {
                    scheme.on_surface
                };
                let page_m = rows.page.clone();
                div()
                    .id(id)
                    .cursor_pointer()
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .bg(bg)
                    .hover(|s| s.opacity(0.85))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        let mut next = SingAlongConfig::current(cx);
                        next.model = model;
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
                        let msg = if model.is_ready() {
                            format!("Separation model: {}", model.label())
                        } else {
                            format!("{} not installed yet — using Legacy crossover", model.label())
                        };
                        session::toast(msg, cx);
                        let _ = page_m.update(cx, |_, cx| cx.notify());
                    })
                    .child(UiText::new(model.label()).role(Role::LabelSmall).color(ink))
            };
            let subtitle = if sing.model.is_ready() {
                format!("{} ({})", sing.model.label(), sing.model.size_label())
            } else {
                format!(
                    "{} ({}) — model pack not installed, falling back to Legacy",
                    sing.model.label(),
                    sing.model.size_label()
                )
            };
            SettingItem::new("qol-singalong-model", "Separation model", subtitle)
                .small_subtitle()
                .trailing(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(model_btn("qol-sing-model-legacy", SingAlongModel::Legacy))
                        .child(model_btn("qol-sing-model-openunmix", SingAlongModel::OpenUnmix))
                        .child(model_btn("qol-sing-model-mdx", SingAlongModel::MdxNet))
                        .child(model_btn("qol-sing-model-demucs", SingAlongModel::HtDemucs)),
                )
        })
        .row({
            let scheme = &Theme::current(cx).scheme;
            let sing = SingAlongConfig::current(cx);
            let btn_bg = scheme.surface_container_highest;
            let btn_ink = scheme.on_surface;
            let target_model = match sing.model {
                SingAlongModel::Legacy => SingAlongModel::MdxNet,
                other => other,
            };
            let dl_label = format!("Download {}", target_model.label());
            let dl_btn = div()
                .id("qol-sing-download-model")
                .cursor_pointer()
                .px(px(10.))
                .py(px(5.))
                .rounded(px(8.))
                .bg(scheme.primary_container)
                .hover(|s| s.opacity(0.85))
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let Some(client) = session::client(cx) else {
                        return;
                    };
                    let answer = api::settings::download_sing_along_model(
                        &client.patient(),
                        target_model.id(),
                    );
                    cx.spawn(async move |cx| {
                        let answer = answer.await;
                        let _ = cx.update(|cx| {
                            let msg = match answer {
                                Ok(status) => {
                                    if let Some(err) = status.error {
                                        format!("{} error: {err}", target_model.label())
                                    } else if status.installed {
                                        format!("{} ready ({} MB)", status.model_file, status.model_size_mb)
                                    } else if status.downloading {
                                        format!("Downloading {} ({}%)…", status.model_file, status.progress)
                                    } else {
                                        format!("{} download requested", target_model.label())
                                    }
                                }
                                Err(err) => format!("{} download failed: {err}", target_model.label()),
                            };
                            session::toast(msg, cx);
                        });
                    })
                    .detach();
                })
                .child(UiText::new(dl_label).role(Role::LabelSmall).color(scheme.on_primary_container));
            let status_btn = div()
                .id("qol-sing-check-status")
                .cursor_pointer()
                .px(px(10.))
                .py(px(5.))
                .rounded(px(8.))
                .bg(btn_bg)
                .hover(|s| s.opacity(0.85))
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                    let Some(client) = session::client(cx) else {
                        return;
                    };
                    let answer = api::settings::sing_along_status(&client.patient());
                    cx.spawn(async move |cx| {
                        let answer = answer.await;
                        let _ = cx.update(|cx| {
                            let msg = match answer {
                                Ok(status) => {
                                    let ep = status.active_provider.as_deref().unwrap_or("cpu");
                                    let ff = if status.ffmpeg_installing {
                                        format!("ffmpeg installing {}%", status.ffmpeg_install_progress)
                                    } else if status.ffmpeg_available {
                                        format!("ffmpeg ok ({})", status.ffmpeg_source.as_deref().unwrap_or("ready"))
                                    } else {
                                        "ffmpeg missing".to_string()
                                    };
                                    if let Some(err) = status.error {
                                        format!("MDX-Net: {err} ({ff})")
                                    } else if status.separating {
                                        format!("Separating stem ({}%) [{ep}] · {ff}", status.separation_progress)
                                    } else if status.downloading {
                                        format!("Downloading {} ({}%) · {ff}", status.model_file, status.progress)
                                    } else if status.installed {
                                        format!("{} installed (ep: {ep}, packs: {}) · {ff}", status.model_file, if status.installed_models.is_empty() { "none".to_string() } else { status.installed_models.join(", ") })
                                    } else {
                                        format!("{} not installed (~{} MB) · {ff}", status.model_file, status.model_size_mb)
                                    }
                                }
                                Err(err) => format!("Could not read MDX-Net status: {err}"),
                            };
                            session::toast(msg, cx);
                        });
                    })
                    .detach();
                })
                .child(UiText::new("Status").role(Role::LabelSmall).color(btn_ink));
            let ffmpeg_btn = div()
                .id("qol-sing-install-ffmpeg")
                .cursor_pointer()
                .px(px(10.))
                .py(px(5.))
                .rounded(px(8.))
                .bg(btn_bg)
                .hover(|s| s.opacity(0.85))
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                    let Some(client) = session::client(cx) else {
                        return;
                    };
                    let answer = api::settings::install_ffmpeg(&client.patient());
                    cx.spawn(async move |cx| {
                        let answer = answer.await;
                        let _ = cx.update(|cx| {
                            let msg = match answer {
                                Ok(status) => {
                                    if let Some(err) = status.error {
                                        format!("ffmpeg: {err}")
                                    } else if status.ffmpeg_available {
                                        let src = status.ffmpeg_source.as_deref().unwrap_or("ready");
                                        format!("ffmpeg already available ({src})")
                                    } else if status.ffmpeg_installing {
                                        format!("Installing ffmpeg ({}%)…", status.ffmpeg_install_progress)
                                    } else {
                                        "ffmpeg install requested".to_string()
                                    }
                                }
                                Err(err) => format!("ffmpeg install failed: {err}"),
                            };
                            session::toast(msg, cx);
                        });
                    })
                    .detach();
                })
                .child(UiText::new("Install ffmpeg").role(Role::LabelSmall).color(btn_ink));
            let sep_btn = div()
                .id("qol-sing-separate-current")
                .cursor_pointer()
                .px(px(10.))
                .py(px(5.))
                .rounded(px(8.))
                .bg(scheme.primary)
                .hover(|s| s.opacity(0.85))
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                    let Some(client) = session::client(cx) else {
                        return;
                    };
                    let answer = api::settings::separate_current_track(&client.patient());
                    cx.spawn(async move |cx| {
                        let answer = answer.await;
                        let _ = cx.update(|cx| {
                            let msg = match answer {
                                Ok(status) => {
                                    if let Some(err) = status.error {
                                        format!("Stem error: {err}")
                                    } else if status.separating {
                                        format!("Separating current track ({}%)…", status.separation_progress)
                                    } else if status.active_stem_path.is_some() {
                                        "Cached MDX-Net stem swapped into mpv".to_string()
                                    } else {
                                        "MDX-Net separation started".to_string()
                                    }
                                }
                                Err(err) => format!("Could not separate track: {err}"),
                            };
                            session::toast(msg, cx);
                        });
                    })
                    .detach();
                })
                .child(UiText::new("Separate track").role(Role::LabelSmall).color(scheme.on_primary));
            SettingItem::new(
                "qol-singalong-onnx",
                "Desktop AI runtime (ONNX)",
                "Select Open-Unmix (36 MB), MDX-Net (64 MB), or HTDemucs (166 MB) above, download it, then click Separate track",
            )
            .small_subtitle()
            .trailing(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(dl_btn)
                    .child(ffmpeg_btn)
                    .child(sep_btn)
                    .child(status_btn),
            )
        })
}
