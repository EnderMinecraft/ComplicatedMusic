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

//! Lightweight `:root { --var: value; }` CSS variable theme loader.
//! Reads `*.css` files from `%APPDATA%\SimpMusic\themes\` (or `$XDG_CONFIG_HOME/SimpMusic/themes/`)
//! and overrides matching `Scheme` color tokens without requiring a full CSS engine.

use super::color::{Scheme, parse_hex};
use gpui_kit::{App, Global, Hsla};
use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
};

pub const TEMPLATE_FILENAME: &str = "template.css";

pub const STARTER_TEMPLATE: &str = r#"/* SimpMusic desktopRust CSS Variables Theme
 * Drop .css files into this folder, then pick them under Settings -> QoL.
 * Unknown variables or invalid colors are safely ignored.
 */

:root {
  --primary: #8ecae6;
  --on-primary: #003547;
  --primary-container: #004d66;
  --on-primary-container: #c0e8ff;
  --secondary: #b4cad6;
  --on-secondary: #1f333d;
  --surface: #0f1417;
  --on-surface: #dee3e7;
  --surface-variant: #40484d;
  --on-surface-variant: #c0c8cd;
  --surface-container: #1b2023;
  --surface-container-high: #262b2e;
  --surface-container-highest: #303639;
  --surface-container-low: #171c1f;
  --surface-container-lowest: #0a0f12;
  --background: #0f1417;
  --on-background: #dee3e7;
  --outline: #8a9297;
  --outline-variant: #40484d;
  --error: #ffb4ab;
  --on-error: #690005;
}
"#;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CssTheme {
    pub name: String,
    pub vars: HashMap<String, String>,
}

impl Global for CssTheme {}

pub fn themes_dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("SimpMusic").join("themes"))
}

/// Lists all `*.css` filenames in the themes folder (sorted).
pub fn list_themes() -> Vec<String> {
    let Some(dir) = themes_dir() else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("css") {
                p.file_name().and_then(|s| s.to_str()).map(str::to_owned)
            } else {
                None
            }
        })
        .collect();
    names.sort();
    names
}

/// Writes `template.css` into the themes directory and returns its path.
pub fn export_template() -> Option<PathBuf> {
    let dir = themes_dir()?;
    fs::create_dir_all(&dir).ok()?;
    let path = dir.join(TEMPLATE_FILENAME);
    fs::write(&path, STARTER_TEMPLATE).ok()?;
    Some(path)
}

/// Extracts `--name: value;` pairs from `:root { ... }` blocks (ignoring `/* ... */` comments).
pub fn parse_root_vars(input: &str) -> HashMap<String, String> {
    let cleaned = strip_comments(input);
    let mut vars = HashMap::new();
    let mut rest = cleaned.as_str();
    while let Some(root_idx) = rest.find(":root") {
        let after_root = &rest[root_idx + 5..];
        let Some(open) = after_root.find('{') else {
            break;
        };
        let inside = &after_root[open + 1..];
        let Some(close) = inside.find('}') else {
            break;
        };
        for decl in inside[..close].split(';') {
            let Some((raw_k, raw_v)) = decl.split_once(':') else {
                continue;
            };
            let k = raw_k.trim();
            let v = raw_v.trim();
            if k.starts_with("--") && !v.is_empty() {
                vars.insert(k.to_ascii_lowercase(), v.to_owned());
            }
        }
        rest = &inside[close + 1..];
    }
    vars
}

fn strip_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start + 2..].find("*/") {
            rest = &rest[start + 2 + end + 2..];
        } else {
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

pub fn load(filename: &str) -> Option<CssTheme> {
    if filename.is_empty() {
        return None;
    }
    let path = themes_dir()?.join(filename);
    let raw = fs::read_to_string(path).ok()?;
    let vars = parse_root_vars(&raw);
    Some(CssTheme {
        name: filename.to_owned(),
        vars,
    })
}

pub fn current(cx: &App) -> Option<CssTheme> {
    cx.try_global::<CssTheme>().cloned()
}

pub fn apply_to_scheme(mut scheme: Scheme, vars: &HashMap<String, String>) -> Scheme {
    let color = |key: &str| vars.get(key).and_then(|v| parse_hex(v)).map(Hsla::from);
    macro_rules! set_color {
        ($key:expr, $field:ident) => {
            if let Some(c) = color($key) {
                scheme.$field = c;
            }
        };
    }
    set_color!("--primary", primary);
    set_color!("--on-primary", on_primary);
    set_color!("--primary-container", primary_container);
    set_color!("--on-primary-container", on_primary_container);
    set_color!("--secondary", secondary);
    set_color!("--on-secondary", on_secondary);
    set_color!("--secondary-container", secondary_container);
    set_color!("--on-secondary-container", on_secondary_container);
    set_color!("--tertiary", tertiary);
    set_color!("--on-tertiary", on_tertiary);
    set_color!("--background", background);
    set_color!("--on-background", on_background);
    set_color!("--surface", surface);
    set_color!("--on-surface", on_surface);
    set_color!("--surface-variant", surface_variant);
    set_color!("--on-surface-variant", on_surface_variant);
    set_color!("--surface-container", surface_container);
    set_color!("--surface-container-high", surface_container_high);
    set_color!("--surface-container-highest", surface_container_highest);
    set_color!("--surface-container-low", surface_container_low);
    set_color!("--surface-container-lowest", surface_container_lowest);
    set_color!("--outline", outline);
    set_color!("--outline-variant", outline_variant);
    set_color!("--error", error);
    set_color!("--on-error", on_error);
    scheme
}
