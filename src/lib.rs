//! Shared Slint theme bridge for LMTT Material You tokens.
mod tokens;

pub use tokens::{
    embedded_fallback, kit_color_bindings, load_tokens, load_tokens_preferring, load_tokens_system,
    parse_hex, TokenSet,
};

use std::path::PathBuf;

#[cfg(feature = "watch")]
use std::sync::Arc;
#[cfg(feature = "watch")]
use std::time::{Duration, Instant};

#[cfg(feature = "watch")]
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
#[cfg(feature = "watch")]
use parking_lot::Mutex;
#[cfg(feature = "watch")]
use slint::{ComponentHandle, Weak};

/// Absolute path to this crate's `ui/` directory (for `slint_build` import paths).
pub fn ui_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ui")
}

/// Paint a generated `Theme` global from a [`TokenSet`].
///
/// The app must `export { Theme }` from its root `.slint` after importing
/// `theme.slint` from this crate's `ui/` import path.
#[macro_export]
macro_rules! apply_theme {
    ($theme:expr, $tokens:expr) => {{
        let theme = &$theme;
        let t = &$tokens;
        theme.set_mode(slint::SharedString::from(t.mode.as_str()));

        let primary = t.get("primary");
        let on_primary = t.get("on_primary");
        let primary_container = t.get("primary_container");
        let on_primary_container = t.get("on_primary_container");
        let secondary = t.get("secondary");
        let on_secondary = t.get("on_secondary");
        let tertiary = t.get("tertiary");
        let on_tertiary = t.get("on_tertiary");
        let surface = t.get_or("surface", "background");
        let on_surface = t.get_or("on_surface", "on_background");
        let surface_variant = t.get("surface_variant");
        let on_surface_variant = t.get("on_surface_variant");
        let surface_container = t.get_or("surface_container", "surface");
        let surface_container_high = t.get_or("surface_container_high", "surface_container");
        let surface_container_highest =
            t.get_or("surface_container_highest", "surface_container_high");
        let outline = t.get("outline");
        let outline_variant = t.get_or("outline_variant", "outline");
        let background = t.get_or("background", "surface");
        let on_background = t.get_or("on_background", "on_surface");
        let error = t.get("error");
        let on_error = t.get("on_error");

        theme.set_primary(primary);
        theme.set_on_primary(on_primary);
        theme.set_primary_container(primary_container);
        theme.set_on_primary_container(on_primary_container);
        theme.set_secondary(secondary);
        theme.set_on_secondary(on_secondary);
        theme.set_tertiary(tertiary);
        theme.set_on_tertiary(on_tertiary);
        theme.set_surface(surface);
        theme.set_on_surface(on_surface);
        theme.set_surface_variant(surface_variant);
        theme.set_on_surface_variant(on_surface_variant);
        theme.set_surface_container(surface_container);
        theme.set_surface_container_high(surface_container_high);
        theme.set_surface_container_highest(surface_container_highest);
        theme.set_outline(outline);
        theme.set_outline_variant(outline_variant);
        theme.set_background(background);
        theme.set_on_background(on_background);
        theme.set_error(error);
        theme.set_on_error(on_error);

        theme.set_page_bg(background);
        theme.set_panel_bg(surface_container);
        theme.set_panel_bg_high(surface_container_high);
        theme.set_fg(on_surface);
        theme.set_fg_muted(on_surface_variant);
        theme.set_border(outline_variant);
        theme.set_accent(primary);
        theme.set_on_accent(on_primary);
        theme.set_danger(error);
        theme.set_on_danger(on_error);
        theme.set_selection_bg(primary_container);
        theme.set_canvas_bg(background);
        theme.set_tile_bg(surface_container_high);
        theme.set_tile_selected(primary_container);
        theme.set_warning_fg(secondary);
    }};
}

/// Keep the watcher alive for the process lifetime.
#[cfg(feature = "watch")]
pub struct ThemeBridge {
    _watcher: RecommendedWatcher,
    _portal_thread: Option<std::thread::JoinHandle<()>>,
}

#[cfg(feature = "watch")]
impl ThemeBridge {
    /// Load tokens once, invoke `apply`, then watch LMTT's token file.
    pub fn attach<C, F>(weak: Weak<C>, apply: F) -> Result<Self, String>
    where
        C: ComponentHandle + 'static,
        F: Fn(&C, &TokenSet) + Send + Sync + 'static,
    {
        let apply = Arc::new(apply);
        {
            let tokens = load_tokens();
            if let Some(ui) = weak.upgrade() {
                apply(&ui, &tokens);
            }
        }

        let last = Arc::new(Mutex::new(Instant::now() - Duration::from_secs(1)));
        let weak_watch = weak.clone();
        let apply_watch = apply.clone();

        let mut watcher = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            let Ok(event) = res else {
                return;
            };
            if !is_token_file_event(&event) {
                return;
            }
            if !debounce_ready(&mut last.lock(), Instant::now()) {
                return;
            }
            let weak = weak_watch.clone();
            let apply = apply_watch.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let tokens = load_tokens();
                if let Some(ui) = weak.upgrade() {
                    apply(&ui, &tokens);
                }
            });
        })
        .map_err(|e| e.to_string())?;

        if let Ok(path) = lmtt_core::tokens::user_tokens_path() {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
                watcher
                    .watch(dir, RecursiveMode::NonRecursive)
                    .map_err(|e| e.to_string())?;
            }
        }

        let portal_thread = spawn_portal_wake(weak, apply);

        Ok(Self {
            _watcher: watcher,
            _portal_thread: portal_thread,
        })
    }
}

#[cfg(feature = "watch")]
fn spawn_portal_wake<C, F>(weak: Weak<C>, apply: Arc<F>) -> Option<std::thread::JoinHandle<()>>
where
    C: ComponentHandle + 'static,
    F: Fn(&C, &TokenSet) + Send + Sync + 'static,
{
    std::thread::Builder::new()
        .name("lmtt-portal-wake".into())
        .spawn(move || {
            let Ok(conn) = zbus::blocking::Connection::session() else {
                return;
            };
            let Ok(proxy) = zbus::blocking::Proxy::new(
                &conn,
                "org.freedesktop.portal.Desktop",
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.Settings",
            ) else {
                return;
            };
            let Ok(signals) = proxy
                .receive_signal_with_args("SettingChanged", &[(0, "org.freedesktop.appearance")])
            else {
                return;
            };
            for msg in signals {
                let Ok((_ns, key, _value)): Result<
                    (String, String, zbus::zvariant::OwnedValue),
                    _,
                > = msg.body().deserialize() else {
                    continue;
                };
                if !is_appearance_key(&key) {
                    continue;
                }
                let weak = weak.clone();
                let apply = apply.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    let tokens = load_tokens();
                    if let Some(ui) = weak.upgrade() {
                        apply(&ui, &tokens);
                    }
                });
            }
        })
        .ok()
}

#[cfg(feature = "watch")]
const RELOAD_DEBOUNCE: Duration = Duration::from_millis(50);

#[cfg(feature = "watch")]
fn is_token_file_event(event: &Event) -> bool {
    (event.kind.is_modify() || event.kind.is_create())
        && event.paths.iter().any(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n == "tokens.json")
        })
}

#[cfg(feature = "watch")]
fn debounce_ready(last: &mut Instant, now: Instant) -> bool {
    if now.saturating_duration_since(*last) < RELOAD_DEBOUNCE {
        return false;
    }
    *last = now;
    true
}

#[cfg(feature = "watch")]
fn is_appearance_key(key: &str) -> bool {
    key == "color-scheme" || key == "accent-color"
}

#[cfg(all(test, feature = "watch"))]
mod watch_tests {
    use super::*;
    use notify::event::{AccessKind, CreateKind, DataChange, EventKind, ModifyKind, RemoveKind};

    fn event(kind: EventKind, path: &str) -> Event {
        Event::new(kind).add_path(PathBuf::from(path))
    }

    #[test]
    fn token_file_modify_and_create_trigger_reload() {
        let modify = EventKind::Modify(ModifyKind::Data(DataChange::Content));
        let create = EventKind::Create(CreateKind::File);
        assert!(is_token_file_event(&event(modify, "/x/lmtt/tokens.json")));
        assert!(is_token_file_event(&event(create, "/x/lmtt/tokens.json")));
    }

    #[test]
    fn other_files_and_event_kinds_are_ignored() {
        let modify = EventKind::Modify(ModifyKind::Data(DataChange::Content));
        assert!(!is_token_file_event(&event(
            modify,
            "/x/lmtt/tokens.json.tmp"
        )));
        assert!(!is_token_file_event(&event(modify, "/x/lmtt/config.toml")));
        assert!(!is_token_file_event(&event(
            EventKind::Remove(RemoveKind::File),
            "/x/lmtt/tokens.json"
        )));
        assert!(!is_token_file_event(&event(
            EventKind::Access(AccessKind::Any),
            "/x/lmtt/tokens.json"
        )));
        assert!(!is_token_file_event(&Event::new(modify)));
    }

    #[test]
    fn any_matching_path_in_a_multi_path_event_triggers_reload() {
        let rename = EventKind::Modify(ModifyKind::Name(notify::event::RenameMode::Both));
        let ev = Event::new(rename)
            .add_path(PathBuf::from("/x/lmtt/.tokens.json.partial"))
            .add_path(PathBuf::from("/x/lmtt/tokens.json"));
        assert!(is_token_file_event(&ev));
    }

    #[test]
    fn debounce_drops_bursts_and_accepts_after_the_window() {
        let start = Instant::now();
        let mut last = start;
        assert!(!debounce_ready(
            &mut last,
            start + Duration::from_millis(10)
        ));
        assert_eq!(last, start);
        assert!(debounce_ready(&mut last, start + RELOAD_DEBOUNCE));
        assert_eq!(last, start + RELOAD_DEBOUNCE);
        assert!(!debounce_ready(
            &mut last,
            start + RELOAD_DEBOUNCE + Duration::from_millis(1)
        ));
    }

    #[test]
    fn debounce_tolerates_a_clock_reading_earlier_than_last() {
        let start = Instant::now() + Duration::from_secs(1);
        let mut last = start;
        assert!(!debounce_ready(&mut last, start - Duration::from_millis(5)));
        assert_eq!(last, start);
    }

    #[test]
    fn only_color_scheme_and_accent_color_wake_the_reload() {
        assert!(is_appearance_key("color-scheme"));
        assert!(is_appearance_key("accent-color"));
        assert!(!is_appearance_key("contrast"));
        assert!(!is_appearance_key("Color-Scheme"));
        assert!(!is_appearance_key(""));
    }
}
