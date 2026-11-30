//! Token loading through `lmtt-core`. Suite apps do not open theme files.
use std::collections::HashMap;

use lmtt_core::tokens::{load_preferring, load_system};
use lmtt_core::{ColorScheme, ThemeMode, SCHEMA_VERSION};
use slint::Color;

#[derive(Debug, Clone)]
pub struct TokenSet {
    pub mode: String,
    pub colors: HashMap<String, Color>,
}

impl TokenSet {
    pub fn is_dark(&self) -> bool {
        !self.mode.eq_ignore_ascii_case("light")
    }

    pub fn get(&self, key: &str) -> Color {
        self.colors
            .get(key)
            .copied()
            .unwrap_or_else(|| Color::from_rgb_u8(0x12, 0x13, 0x1a))
    }

    pub fn get_or(&self, key: &str, fallback_key: &str) -> Color {
        self.colors
            .get(key)
            .or_else(|| self.colors.get(fallback_key))
            .copied()
            .unwrap_or_else(|| Color::from_rgb_u8(0x12, 0x13, 0x1a))
    }
}

fn theme_mode(mode: &str) -> ThemeMode {
    if mode.eq_ignore_ascii_case("light") {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    }
}

fn token_set_from_scheme(scheme: ColorScheme) -> TokenSet {
    let mut colors = HashMap::new();
    for (k, v) in scheme.colors {
        if let Some(c) = parse_hex(&v) {
            colors.insert(k, c);
        }
    }
    TokenSet {
        mode: scheme.mode.to_string(),
        colors,
    }
}

/// Load tokens via lmtt-core (user data, then system/packaged/embedded).
pub fn load_tokens() -> TokenSet {
    load_tokens_preferring("dark")
}

pub fn load_tokens_preferring(mode: &str) -> TokenSet {
    token_set_from_scheme(load_preferring(theme_mode(mode)))
}

/// System/packaged/embedded only. Does not read the user tree.
pub fn load_tokens_system(mode: &str) -> TokenSet {
    token_set_from_scheme(load_system(theme_mode(mode)))
}

/// Slint `Theme` color properties (kebab-case) painted from a [`TokenSet`].
/// Same mapping as `apply_theme!`.
pub fn kit_color_bindings(tokens: &TokenSet) -> Vec<(&'static str, Color)> {
    let primary = tokens.get("primary");
    let on_primary = tokens.get("on_primary");
    let primary_container = tokens.get("primary_container");
    let on_primary_container = tokens.get("on_primary_container");
    let secondary = tokens.get("secondary");
    let on_secondary = tokens.get("on_secondary");
    let tertiary = tokens.get("tertiary");
    let on_tertiary = tokens.get("on_tertiary");
    let surface = tokens.get_or("surface", "background");
    let on_surface = tokens.get_or("on_surface", "on_background");
    let surface_variant = tokens.get("surface_variant");
    let on_surface_variant = tokens.get("on_surface_variant");
    let surface_container = tokens.get_or("surface_container", "surface");
    let surface_container_high = tokens.get_or("surface_container_high", "surface_container");
    let surface_container_highest =
        tokens.get_or("surface_container_highest", "surface_container_high");
    let outline = tokens.get("outline");
    let outline_variant = tokens.get_or("outline_variant", "outline");
    let background = tokens.get_or("background", "surface");
    let on_background = tokens.get_or("on_background", "on_surface");
    let error = tokens.get("error");
    let on_error = tokens.get("on_error");
    vec![
        ("primary", primary),
        ("on-primary", on_primary),
        ("primary-container", primary_container),
        ("on-primary-container", on_primary_container),
        ("secondary", secondary),
        ("on-secondary", on_secondary),
        ("tertiary", tertiary),
        ("on-tertiary", on_tertiary),
        ("surface", surface),
        ("on-surface", on_surface),
        ("surface-variant", surface_variant),
        ("on-surface-variant", on_surface_variant),
        ("surface-container", surface_container),
        ("surface-container-high", surface_container_high),
        ("surface-container-highest", surface_container_highest),
        ("outline", outline),
        ("outline-variant", outline_variant),
        ("background", background),
        ("on-background", on_background),
        ("error", error),
        ("on-error", on_error),
        ("page-bg", background),
        ("panel-bg", surface_container),
        ("panel-bg-high", surface_container_high),
        ("fg", on_surface),
        ("fg-muted", on_surface_variant),
        ("border", outline_variant),
        ("accent", primary),
        ("on-accent", on_primary),
        ("danger", error),
        ("on-danger", on_error),
        ("selection-bg", primary_container),
        ("canvas-bg", background),
        ("tile-bg", surface_container_high),
        ("tile-selected", primary_container),
        ("warning-fg", secondary),
    ]
}

pub fn parse_hex(s: &str) -> Option<Color> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(Color::from_rgb_u8(r, g, b))
}

pub fn embedded_fallback(mode: &str) -> TokenSet {
    let mode = theme_mode(mode);
    token_set_from_scheme(ColorScheme {
        version: SCHEMA_VERSION,
        mode,
        colors: lmtt_core::fallback::fallback_colors(mode),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MISSING: Color = Color::from_argb_u8(0xff, 0x12, 0x13, 0x1a);

    const BOUND_ROLES: &[&str] = &[
        "primary",
        "on_primary",
        "primary_container",
        "on_primary_container",
        "secondary",
        "on_secondary",
        "tertiary",
        "on_tertiary",
        "surface",
        "on_surface",
        "surface_variant",
        "on_surface_variant",
        "surface_container",
        "surface_container_high",
        "surface_container_highest",
        "outline",
        "outline_variant",
        "background",
        "on_background",
        "error",
        "on_error",
    ];

    fn tokens(mode: &str, pairs: &[(&str, (u8, u8, u8))]) -> TokenSet {
        TokenSet {
            mode: mode.to_string(),
            colors: pairs
                .iter()
                .map(|(k, (r, g, b))| (k.to_string(), Color::from_rgb_u8(*r, *g, *b)))
                .collect(),
        }
    }

    fn binding(bindings: &[(&'static str, Color)], name: &str) -> Color {
        bindings
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, c)| *c)
            .unwrap_or_else(|| panic!("no binding named {name}"))
    }

    #[test]
    fn parse_hex_accepts_six_digits_with_or_without_hash() {
        assert_eq!(
            parse_hex("#ff8000"),
            Some(Color::from_rgb_u8(0xff, 0x80, 0x00))
        );
        assert_eq!(
            parse_hex("ff8000"),
            Some(Color::from_rgb_u8(0xff, 0x80, 0x00))
        );
        assert_eq!(
            parse_hex("  #A1b2C3\n"),
            Some(Color::from_rgb_u8(0xa1, 0xb2, 0xc3))
        );
    }

    #[test]
    fn parse_hex_rejects_malformed_input() {
        for bad in [
            "",
            "#",
            "#fff",
            "#ff80001",
            "#ff800080",
            "#gg0000",
            "#ff 000",
            "#ÿÿÿ",
        ] {
            assert_eq!(parse_hex(bad), None, "{bad:?} should not parse");
        }
    }

    #[test]
    fn parse_hex_rejects_multibyte_input_without_panicking() {
        for bad in ["aÿÿb", "#aÿÿb", "ÿÿÿ", "a\u{20ac}bc", "+1+2+3"] {
            assert_eq!(parse_hex(bad), None, "{bad:?} should not parse");
        }
    }

    #[test]
    fn theme_mode_is_light_only_for_light() {
        assert_eq!(theme_mode("light"), ThemeMode::Light);
        assert_eq!(theme_mode("LIGHT"), ThemeMode::Light);
        assert_eq!(theme_mode("dark"), ThemeMode::Dark);
        assert_eq!(theme_mode(""), ThemeMode::Dark);
        assert_eq!(theme_mode("sepia"), ThemeMode::Dark);
    }

    #[test]
    fn is_dark_treats_anything_but_light_as_dark() {
        assert!(!tokens("light", &[]).is_dark());
        assert!(!tokens("Light", &[]).is_dark());
        assert!(tokens("dark", &[]).is_dark());
        assert!(tokens("", &[]).is_dark());
    }

    #[test]
    fn get_returns_the_missing_color_for_unknown_keys() {
        let t = tokens("dark", &[("primary", (1, 2, 3))]);
        assert_eq!(t.get("primary"), Color::from_rgb_u8(1, 2, 3));
        assert_eq!(t.get("nope"), MISSING);
    }

    #[test]
    fn get_or_prefers_key_then_fallback_then_missing() {
        let t = tokens("dark", &[("surface", (1, 1, 1)), ("background", (2, 2, 2))]);
        assert_eq!(
            t.get_or("surface", "background"),
            Color::from_rgb_u8(1, 1, 1)
        );
        assert_eq!(
            t.get_or("surface_container", "surface"),
            Color::from_rgb_u8(1, 1, 1)
        );
        assert_eq!(t.get_or("nope", "also_nope"), MISSING);
    }

    #[test]
    fn scheme_conversion_keeps_valid_colors_and_drops_invalid_ones() {
        let scheme = ColorScheme {
            version: SCHEMA_VERSION,
            mode: ThemeMode::Light,
            colors: HashMap::from([
                ("primary".to_string(), "#102030".to_string()),
                ("error".to_string(), "not a color".to_string()),
                ("outline".to_string(), "#abc".to_string()),
            ]),
        };
        let t = token_set_from_scheme(scheme);
        assert_eq!(t.mode, "light");
        assert_eq!(t.colors.len(), 1);
        assert_eq!(t.get("primary"), Color::from_rgb_u8(0x10, 0x20, 0x30));
        assert_eq!(t.get("error"), MISSING);
    }

    #[test]
    fn embedded_fallback_is_complete_for_both_modes() {
        for (mode, expect) in [("dark", "dark"), ("light", "light"), ("other", "dark")] {
            let t = embedded_fallback(mode);
            assert_eq!(t.mode, expect);
            let raw = lmtt_core::fallback::fallback_colors(theme_mode(mode));
            assert_eq!(t.colors.len(), raw.len(), "every fallback color parses");
            for key in BOUND_ROLES {
                assert!(t.colors.contains_key(*key), "{mode}: fallback lacks {key}");
            }
        }
    }

    #[test]
    fn embedded_fallback_modes_differ() {
        assert_ne!(
            embedded_fallback("dark").get("background"),
            embedded_fallback("light").get("background")
        );
    }

    #[test]
    fn bindings_cover_every_theme_property_once() {
        let b = kit_color_bindings(&tokens("dark", &[]));
        assert_eq!(b.len(), 36);
        let mut names: Vec<_> = b.iter().map(|(n, _)| *n).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), b.len());
    }

    #[test]
    fn bindings_follow_fallback_chains_for_sparse_schemes() {
        let t = tokens(
            "dark",
            &[
                ("background", (1, 1, 1)),
                ("on_background", (2, 2, 2)),
                ("outline", (3, 3, 3)),
                ("primary", (4, 4, 4)),
            ],
        );
        let b = kit_color_bindings(&t);
        let c = |r| Color::from_rgb_u8(r, r, r);
        assert_eq!(binding(&b, "surface"), c(1));
        assert_eq!(binding(&b, "on-surface"), c(2));
        assert_eq!(binding(&b, "fg"), c(2));
        assert_eq!(binding(&b, "outline-variant"), c(3));
        assert_eq!(binding(&b, "border"), c(3));
        assert_eq!(binding(&b, "accent"), c(4));
        assert_eq!(binding(&b, "page-bg"), c(1));
        assert_eq!(binding(&b, "canvas-bg"), c(1));
        assert_eq!(binding(&b, "surface-container"), MISSING);
        assert_eq!(binding(&b, "error"), MISSING);
    }

    #[test]
    fn bindings_alias_semantic_names_to_material_roles() {
        let t = embedded_fallback("dark");
        let b = kit_color_bindings(&t);
        for (alias, role) in [
            ("page-bg", "background"),
            ("panel-bg", "surface-container"),
            ("panel-bg-high", "surface-container-high"),
            ("fg", "on-surface"),
            ("fg-muted", "on-surface-variant"),
            ("border", "outline-variant"),
            ("accent", "primary"),
            ("on-accent", "on-primary"),
            ("danger", "error"),
            ("on-danger", "on-error"),
            ("selection-bg", "primary-container"),
            ("canvas-bg", "background"),
            ("tile-bg", "surface-container-high"),
            ("tile-selected", "primary-container"),
            ("warning-fg", "secondary"),
        ] {
            assert_eq!(binding(&b, alias), binding(&b, role), "{alias} vs {role}");
        }
    }
}
