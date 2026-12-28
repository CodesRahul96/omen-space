use gtk::prelude::*;
use libadwaita as adw;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

mod alerts_ui;
mod appprofiles;
mod asset_resolver;
mod daemon_client;
mod daemon_status_ui;
mod debug_center;
mod desktop_rgb_gui;
mod fan_curve_editor;
mod fan_presets;
mod i18n;
mod keyboardrgb;
mod macro_keys;
mod monitoring;
mod mux;
mod performance_control;
mod privacy_ui;
mod security;
mod settings;
mod settings_backup_ui;
mod toast;
mod ui_scale;
mod undervolt;
mod undervolt_trial;
mod updater;
const APP_ID: &str = "org.hp.OmenSpace";
static ICONS_GRESOURCE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/omen-icons.gresource"));

fn ensure_tray_running() {
    omen_types::repair_graphical_session_env();

    let is_running = std::process::Command::new("pgrep")
        .arg("-x")
        .arg("omen-tray")
        .output()
        .map(|o| o.status.success() && !o.stdout.is_empty())
        .unwrap_or(false);

    if !is_running {
        let spawned = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|dir| dir.join("omen-tray")))
            .and_then(|tray_path| {
                if tray_path.exists() {
                    std::process::Command::new(tray_path)
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                        .ok()
                } else {
                    None
                }
            });

        let spawned = spawned.or_else(|| {
            std::process::Command::new("omen-tray")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .or_else(|_| {
                    std::process::Command::new("/usr/bin/omen-tray")
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn()
                })
                .ok()
        });

        // Reap the child once it exits so it never lingers as a zombie (a zombie
        // still matches `pgrep -x omen-tray` and would block the next launch).
        if let Some(mut child) = spawned {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}

fn main() {
    omen_types::repair_graphical_session_env();
    if let Some(bus) = std::env::var_os("OMEN_MOCK_BUS") {
        if bus.is_empty()
            || std::env::var_os("DBUS_SESSION_BUS_ADDRESS").as_ref() != Some(&bus)
            || std::env::var_os("DBUS_SYSTEM_BUS_ADDRESS").as_ref() != Some(&bus)
        {
            eprintln!("Use tools/mock.py to start the monitor preview on a private bus");
            return;
        }
    }
    omen_types::configure_dgpu_safe_renderer();

    let rt = daemon_client::get_runtime();
    let _guard = rt.enter();

    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| {
        // The quick HUD overlay (Shift+F2) is deliberately NOT started here: it is
        // launched on demand by omen-tray. It used to be spawned as
        // `omen-overlay --daemon`, a flag the overlay does not implement, so the
        // child exited immediately and was never reaped, leaving a zombie that made
        // the tray believe an overlay was already running.
        if std::env::var_os("OMEN_MOCK_BUS").is_none() {
            ensure_tray_running();
        }
        if let Err(e) = adw::init() {
            eprintln!("[omen-gui] Failed to initialize libadwaita: {e}");
            return;
        }
        i18n::init();

        let Some(display) = gtk::gdk::Display::default() else {
            eprintln!("[omen-gui] No GDK display available");
            return;
        };
        if let Ok(res) = gtk::gio::Resource::from_data(&glib::Bytes::from_static(ICONS_GRESOURCE)) {
            gtk::gio::resources_register(&res);
        }
        let icon_theme = gtk::IconTheme::for_display(&display);
        icon_theme.add_resource_path("/org/hp/omen/icons");
        icon_theme.add_search_path("assets");
        icon_theme.add_search_path("/usr/share/omen-space/assets");

        let provider = gtk::CssProvider::new();
        provider.load_from_string(include_str!("style.css"));
        let custom_provider = gtk::CssProvider::new();
        custom_provider.load_from_string(
            "navigation-split-view separator, flap separator { min-width: 0px; background: transparent; }"
        );
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        gtk::style_context_add_provider_for_display(
            &display,
            &custom_provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });
    if std::env::var_os("OMEN_MOCK_BUS").is_some() {
        // Keep this preview separate from the normal startup profile, tray,
        // system settings and update actions.
        app.connect_activate(|app| {
            let scroll = gtk::ScrolledWindow::builder()
                .child(&monitoring::build_monitor_page())
                .build();
            let window = gtk::ApplicationWindow::builder()
                .application(app)
                .title("OMEN Space · Simulated hardware")
                .default_width(1150)
                .default_height(820)
                .child(&scroll)
                .build();
            window.present();
        });
    } else {
        app.connect_activate(build_ui);
    }
    app.run();
}

fn apply_startup_profile() {
    if let Ok(home) = std::env::var("HOME") {
        let path = format!("{}/.config/omenspace/settings.json", home);
        if let Ok(json_str) = std::fs::read_to_string(&path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&json_str) {
                if let Some(sp) = json.get("startup_profile").and_then(|v| v.as_u64()) {
                    let profile_name = match sp {
                        1 => "Quiet",
                        2 => "Default",
                        3 => "Performance",
                        _ => return, // 0 = Last used, do nothing
                    };
                    crate::daemon_client::set_power_profile_sync(profile_name.to_string());
                }
            }
        }
    }
}

fn apply_appearance_mode() {
    if let Ok(home) = std::env::var("HOME") {
        let path = format!("{}/.config/omenspace/settings.json", home);
        if let Ok(json_str) = std::fs::read_to_string(&path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&json_str) {
                if let Some(am) = json.get("appearance_mode").and_then(|v| v.as_u64()) {
                    let scheme = match am {
                        1 => adw::ColorScheme::ForceLight,
                        2 => adw::ColorScheme::ForceDark,
                        _ => adw::ColorScheme::Default,
                    };
                    adw::StyleManager::default().set_color_scheme(scheme);
                }
            }
        }
    }
}

fn build_ui(app: &adw::Application) {
    apply_startup_profile();
    apply_appearance_mode();
    ensure_tray_running();

    if let Some(window) = app
        .active_window()
        .or_else(|| app.windows().first().cloned())
    {
        window.set_visible(false);
        window.set_visible(true);
        window.present();
        return;
    }

    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title(i18n::t("app_title"))
        .default_width(1150)
        .default_height(820)
        .build();
    daemon_status_ui::bind(&window);

    // Interface zoom (Ctrl+Shift+Plus / Ctrl+Shift+Minus, Ctrl+Shift+0 to reset).
    // Registered before the first present() so a saved factor is applied to the
    // initial window size instead of resizing it in front of the user.
    ui_scale::init(&window);
    ui_scale::install_shortcuts(app);

    // Close button ensures the tray stays active, then closes the GUI window cleanly
    // so reopening from the tray or OMEN key creates a fresh, KWin-focused Wayland surface
    // and avoids burning CPU in background polling timers while closed.
    let app_for_close = app.clone();
    window.connect_close_request(move |_win| {
        ensure_tray_running();
        app_for_close.quit();
        gtk::glib::Propagation::Proceed
    });

    let initial_page = std::env::var("OMEN_INITIAL_PAGE").unwrap_or_else(|_| "performance".into());
    render_ui(&window, &initial_page);

    // ── Unverified Board Banner ────────────────────────────────────────────
    // Check once whether the current board is in the community-verified list.
    // We read board_name directly (same source as the daemon) so the check is
    // instant and requires no D-Bus round-trip at startup.
    {
        let board_id = std::fs::read_to_string("/sys/class/dmi/id/board_name").unwrap_or_default();
        let board_id = board_id.trim().to_uppercase();

        // Persist the "user dismissed" state in a flag file.
        let dismissed_flag = format!(
            "{}/.cache/omenspace/board_verified_dismissed_{}",
            std::env::var("HOME").unwrap_or_default(),
            board_id
        );

        let is_verified = crate::daemon_client::is_board_verified_sync(&board_id);
        let already_dismissed = std::path::Path::new(&dismissed_flag).exists();

        if !is_verified && !already_dismissed && !board_id.is_empty() {
            let banner_msg = crate::i18n::t("unverified_board_banner").replace("{}", &board_id);
            let banner = adw::Banner::builder()
                .title(&banner_msg)
                .button_label(crate::i18n::t("debug_dump_btn"))
                .revealed(true)
                .build();

            // Generate the unified Full System Dump before opening GitHub so verification
            // issues always include full hardware diagnostics instead of empty bodies (#370, #371).
            let dismissed_flag_clone = dismissed_flag.clone();
            let board_id_clone = board_id.clone();
            let banner_clone = banner.clone();
            let win_for_banner = window.clone();
            banner.connect_button_clicked(move |_| {
                let title = format!("Verify my laptop (Board {})", board_id_clone);
                debug_center::open_full_dump_dialog(&win_for_banner, &title);
                if let Some(parent) = std::path::Path::new(&dismissed_flag_clone).parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&dismissed_flag_clone, "1");
                banner_clone.set_revealed(false);
            });

            // Insert banner above the main content
            if let Some(toolbar_view) = toast::toolbar_view(&window) {
                toolbar_view.add_top_bar(&banner);
            }
        }
    }

    window.present();
}

fn render_ui(window: &gtk::ApplicationWindow, initial_page: &str) {
    window.set_title(Some(i18n::t("app_title")));

    let stack = gtk::Stack::builder()
        .vexpand(true)
        .hexpand(true)
        .hhomogeneous(false)
        .vhomogeneous(false)
        .transition_type(gtk::StackTransitionType::Crossfade)
        .build();

    // Sidebar list
    let sidebar_list = gtk::ListBox::builder()
        .css_classes(["navigation-sidebar"])
        .selection_mode(gtk::SelectionMode::Single)
        .build();

    let m = 24;
    let wrap_scrollable = |child: &gtk::Box| -> gtk::ScrolledWindow {
        let clamp = adw::Clamp::builder()
            .maximum_size(1040)
            .tightening_threshold(760)
            .child(child)
            .build();
        gtk::ScrolledWindow::builder()
            .vexpand(true)
            .hexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&clamp)
            .build()
    };

    // Performance landing page: scrollable controls on top + boxless telemetry dock pinned to bottom
    let page_perf = performance_control::build_page();
    page_perf.set_margin_top(m);
    page_perf.set_margin_start(m);
    page_perf.set_margin_end(m);
    page_perf.set_margin_bottom(m);

    let perf_scroll = wrap_scrollable(&page_perf);
    let telemetry_dock = monitoring::build_telemetry_dock();

    let perf_root = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .vexpand(true)
        .hexpand(true)
        .spacing(0)
        .build();
    perf_root.append(&perf_scroll);
    perf_root.append(&telemetry_dock);

    let page_undervolt = undervolt::build_battery_page();
    page_undervolt.set_margin_top(m);
    page_undervolt.set_margin_start(m);
    page_undervolt.set_margin_end(m);
    page_undervolt.set_margin_bottom(m);
    let scroll_undervolt = wrap_scrollable(&page_undervolt);

    let page_mux = mux::build_page();
    page_mux.set_margin_top(m);
    page_mux.set_margin_start(m);
    page_mux.set_margin_end(m);
    page_mux.set_margin_bottom(m);
    let scroll_mux = wrap_scrollable(&page_mux);

    let mon_content = monitoring::build_monitor_page();
    mon_content.set_margin_top(m);
    mon_content.set_margin_start(m);
    mon_content.set_margin_end(m);
    mon_content.set_margin_bottom(m);
    let scroll_mon = wrap_scrollable(&mon_content);

    let net_content = monitoring::build_network_page();
    net_content.set_margin_top(m);
    net_content.set_margin_start(m);
    net_content.set_margin_end(m);
    net_content.set_margin_bottom(m);
    let scroll_net = wrap_scrollable(&net_content);

    let rgb_hdr = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .build();
    rgb_hdr.append(
        &gtk::Label::builder()
            .label(i18n::t("title_lighting"))
            .css_classes(["page-title"])
            .halign(gtk::Align::Start)
            .xalign(0.0)
            .wrap(true)
            .build(),
    );
    rgb_hdr.append(
        &gtk::Label::builder()
            .label(i18n::t("lighting_desc"))
            .css_classes(["os-section-desc"])
            .halign(gtk::Align::Start)
            .xalign(0.0)
            .wrap(true)
            .build(),
    );

    let page_rgb_content = keyboardrgb::build_page();
    let page_rgb = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .build();
    page_rgb.append(&rgb_hdr);
    page_rgb.append(&page_rgb_content);
    page_rgb.set_margin_top(m);
    page_rgb.set_margin_start(m);
    page_rgb.set_margin_end(m);
    page_rgb.set_margin_bottom(m);
    let scroll_rgb = wrap_scrollable(&page_rgb);

    let page_macro = macro_keys::build_page();
    page_macro.set_margin_top(m);
    page_macro.set_margin_start(m);
    page_macro.set_margin_end(m);
    page_macro.set_margin_bottom(m);
    let scroll_macro = wrap_scrollable(&page_macro);

    // Setup dynamic on_lang_changed callback that re-renders the UI instantly
    let win_weak = window.downgrade();
    let on_lang_changed = Rc::new(move || {
        if let Some(win) = win_weak.upgrade() {
            render_ui(&win, "settings");
        }
    });

    // Normalize legacy updater/debug target routes into Settings hub sub-tabs
    let (target_page, initial_settings_tab): (&str, &'static str) = match initial_page {
        "updater" => ("settings", "updates"),
        "debug" => ("settings", "debug"),
        other => (other, "general"),
    };

    // Sidebar update notification (hidden until a check reports an available update)
    let update_icon = gtk::Image::builder()
        .icon_name("os-download-symbolic")
        .pixel_size(18)
        .valign(gtk::Align::Center)
        .css_classes(["os-sidebar-update-icon"])
        .build();
    let update_title = gtk::Label::builder()
        .label(i18n::t("sidebar_update_available"))
        .halign(gtk::Align::Start)
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .css_classes(["os-sidebar-update-title"])
        .build();
    let update_ver_label = gtk::Label::builder()
        .halign(gtk::Align::Start)
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .css_classes(["os-sidebar-update-ver", "os-mono"])
        .build();
    let update_text_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .margin_start(12)
        .valign(gtk::Align::Center)
        .build();
    update_text_box.append(&update_title);
    update_text_box.append(&update_ver_label);

    let update_text_revealer = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideRight)
        .reveal_child(true)
        .transition_duration(250)
        .child(&update_text_box)
        .build();

    let update_btn_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(0)
        .valign(gtk::Align::Center)
        .build();
    update_btn_box.append(&update_icon);
    update_btn_box.append(&update_text_revealer);

    let update_btn = gtk::Button::builder()
        .has_frame(false)
        .css_classes(["os-sidebar-update-btn"])
        .child(&update_btn_box)
        .build();

    let update_revealer = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideUp)
        .reveal_child(false)
        .transition_duration(200)
        .child(&update_btn)
        .build();

    let apply_sidebar_update: Rc<dyn Fn(Option<updater::RemoteUpdateCheck>)> = {
        let revealer_w = update_revealer.downgrade();
        let btn_w = update_btn.downgrade();
        let ver_w = update_ver_label.downgrade();
        Rc::new(move |check_opt: Option<updater::RemoteUpdateCheck>| {
            let Some(revealer) = revealer_w.upgrade() else {
                return;
            };
            let Some(btn) = btn_w.upgrade() else {
                return;
            };
            let Some(ver_lbl) = ver_w.upgrade() else {
                return;
            };
            if let Some(check) = check_opt.filter(|c| c.error.is_none() && c.update_available) {
                let badge = updater::format_update_badge(&check);
                let tip = format!("{} ({})", i18n::t("sidebar_update_available"), badge);
                ver_lbl.set_label(&badge);
                btn.set_tooltip_text(Some(&tip));
                revealer.set_reveal_child(true);
            } else {
                btn.set_tooltip_text(None);
                revealer.set_reveal_child(false);
            }
        })
    };

    let settings_tab_switcher: Rc<RefCell<Option<settings::SettingsTabSwitcher>>> =
        Rc::new(RefCell::new(None));

    // Secondary pages are built lazily on first selection to cut GUI startup latency (#384).
    let make_lazy_container = || {
        gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .margin_top(m)
            .margin_start(m)
            .margin_end(m)
            .margin_bottom(m)
            .build()
    };
    let page_app_profiles = make_lazy_container();
    let page_settings = make_lazy_container();
    let scroll_app_profiles = wrap_scrollable(&page_app_profiles);
    let page_security = make_lazy_container();
    let scroll_security = wrap_scrollable(&page_security);
    let scroll_settings = wrap_scrollable(&page_settings);

    type LazyPageEntry = (gtk::Box, Box<dyn FnOnce() -> gtk::Widget>);
    let lazy_pages: Rc<RefCell<HashMap<&'static str, LazyPageEntry>>> =
        Rc::new(RefCell::new(HashMap::new()));
    {
        let mut map = lazy_pages.borrow_mut();
        let win_s = window.downgrade();
        let on_update_state_changed = apply_sidebar_update.clone();
        let tab_switcher_c = settings_tab_switcher.clone();
        map.insert(
            "settings",
            (
                page_settings.clone(),
                Box::new(move || {
                    let Some(win_s) = win_s.upgrade() else {
                        return gtk::Box::new(gtk::Orientation::Vertical, 0).upcast();
                    };
                    let (widget, switch_tab) = settings::build_page(
                        &win_s,
                        Some(on_lang_changed),
                        initial_settings_tab,
                        Some(on_update_state_changed),
                    );
                    *tab_switcher_c.borrow_mut() = Some(switch_tab);
                    widget.upcast()
                }),
            ),
        );
        let win_a = window.downgrade();
        map.insert(
            "appprof",
            (
                page_app_profiles.clone(),
                Box::new(move || {
                    let Some(win_a) = win_a.upgrade() else {
                        return gtk::Box::new(gtk::Orientation::Vertical, 0).upcast();
                    };
                    appprofiles::build_page(&win_a).upcast()
                }),
            ),
        );
        map.insert(
            "security",
            (
                page_security.clone(),
                Box::new(|| security::build_page().upcast()),
            ),
        );
    }

    stack.add_named(&perf_root, Some("performance"));
    stack.add_named(&scroll_undervolt, Some("undervolt"));
    stack.add_named(&scroll_rgb, Some("rgb"));
    stack.add_named(&scroll_macro, Some("macro_keys"));
    stack.add_named(&scroll_mux, Some("mux"));
    stack.add_named(&scroll_mon, Some("monitoring"));
    stack.add_named(&scroll_net, Some("network"));
    stack.add_named(&scroll_app_profiles, Some("appprof"));
    stack.add_named(&scroll_security, Some("security"));
    stack.add_named(&scroll_settings, Some("settings"));

    let ensure_page: Rc<dyn Fn(&str)> = {
        let stack_w = stack.downgrade();
        let lazy_c = lazy_pages.clone();
        Rc::new(move |page_name: &str| {
            let entry = lazy_c.borrow_mut().remove(page_name);
            if let Some((container, builder)) = entry {
                let widget = builder();
                container.append(&widget);
            }
            if let Some(st) = stack_w.upgrade() {
                st.set_visible_child_name(page_name);
            }
        })
    };

    ensure_page(target_page);

    let toggle_sidebar_btn = gtk::ToggleButton::builder()
        .icon_name("os-sidebar-symbolic")
        .css_classes(["flat", "os-sidebar-toggle"])
        .valign(gtk::Align::Center)
        .active(true)
        .build();

    let content_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .vexpand(true)
        .hexpand(true)
        .build();
    content_box.append(&stack);

    let mut sidebar_labels: Vec<glib::WeakRef<gtk::Revealer>> = Vec::new();
    let mut section_widgets: Vec<glib::WeakRef<gtk::Widget>> = Vec::new();
    let mut nav_row_boxes: Vec<glib::WeakRef<gtk::Box>> = Vec::new();

    let append_section_header =
        |title: &str, with_divider: bool, sections: &mut Vec<glib::WeakRef<gtk::Widget>>| {
            let row = gtk::ListBoxRow::builder()
                .selectable(false)
                .activatable(false)
                .focusable(false)
                .css_classes(["os-sidebar-section-row"])
                .build();
            let box_ = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(0)
                .build();
            if with_divider {
                box_.append(
                    &gtk::Separator::builder()
                        .orientation(gtk::Orientation::Horizontal)
                        .css_classes(["os-sidebar-sep"])
                        .build(),
                );
            }
            let lbl = gtk::Label::builder()
                .label(title)
                .halign(gtk::Align::Start)
                .css_classes(["os-sidebar-section-label"])
                .build();
            let revealer = gtk::Revealer::builder()
                .transition_type(gtk::RevealerTransitionType::SlideDown)
                .reveal_child(true)
                .transition_duration(200)
                .child(&lbl)
                .build();
            if with_divider {
                // Hide only the label revealer so the horizontal divider remains
                // visible in icon-only mode while contributing 0px width.
                sections.push(revealer.upcast_ref::<gtk::Widget>().downgrade());
            } else {
                // Hide the entire top section row so collapsed mode has no blank top gap.
                sections.push(row.upcast_ref::<gtk::Widget>().downgrade());
            }
            box_.append(&revealer);
            row.set_child(Some(&box_));
            sidebar_list.append(&row);
        };

    struct NavBadge<'a> {
        icon_name: &'a str,
        label: &'a str,
        tooltip: &'a str,
    }

    let append_nav_row = |target_list: &gtk::ListBox,
                          icon_name: &str,
                          tab_name: &str,
                          page_name: &str,
                          badge: Option<NavBadge<'_>>,
                          labels: &mut Vec<glib::WeakRef<gtk::Revealer>>,
                          row_boxes: &mut Vec<glib::WeakRef<gtk::Box>>|
     -> gtk::ListBoxRow {
        let row = gtk::ListBoxRow::builder()
            .css_classes(["os-nav-row"])
            .tooltip_text(tab_name)
            .build();
        let box_ = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(0)
            .halign(gtk::Align::Start)
            .css_classes(["os-nav-row-box"])
            .build();
        let indicator = gtk::Box::builder()
            .css_classes(["os-nav-indicator"])
            .valign(gtk::Align::Center)
            .halign(gtk::Align::Start)
            .build();
        box_.append(&indicator);
        box_.append(
            &gtk::Image::builder()
                .icon_name(icon_name)
                .pixel_size(18)
                .css_classes(["os-nav-icon"])
                .build(),
        );
        let label = gtk::Label::builder()
            .label(tab_name)
            .margin_start(11)
            .halign(gtk::Align::Start)
            .valign(gtk::Align::Center)
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .css_classes(["os-nav-label"])
            .build();
        let child_widget: gtk::Widget = if let Some(badge) = badge {
            let lbl_box = gtk::Box::builder()
                .orientation(gtk::Orientation::Horizontal)
                .spacing(6)
                .build();
            lbl_box.append(&label);
            let badge_box = gtk::Box::builder()
                .orientation(gtk::Orientation::Horizontal)
                .spacing(4)
                .css_classes(["badge-warn"])
                .valign(gtk::Align::Center)
                .margin_end(4)
                .tooltip_text(badge.tooltip)
                .build();
            badge_box.append(
                &gtk::Image::builder()
                    .icon_name(badge.icon_name)
                    .pixel_size(12)
                    .build(),
            );
            badge_box.append(&gtk::Label::builder().label(badge.label).build());
            lbl_box.append(&badge_box);
            lbl_box.upcast()
        } else {
            label.upcast()
        };
        let revealer = gtk::Revealer::builder()
            .transition_type(gtk::RevealerTransitionType::SlideRight)
            .reveal_child(true)
            .transition_duration(250)
            .child(&child_widget)
            .build();
        labels.push(revealer.downgrade());
        row_boxes.push(box_.downgrade());
        box_.append(&revealer);
        row.set_child(Some(&box_));
        row.set_widget_name(page_name);
        target_list.append(&row);
        row
    };

    // Categorized navigation groups. Keep Macro Keys visible by default so
    // unlisted boards can reach the experimental hardware detection panel.
    append_section_header(i18n::t("nav_section_control"), false, &mut section_widgets);
    let control_tabs: [(&str, &str, &str, Option<NavBadge<'_>>); 5] = [
        (
            "os-performance-symbolic",
            i18n::t("nav_performance"),
            "performance",
            None,
        ),
        (
            "os-battery-symbolic",
            i18n::t("nav_undervolt"),
            "undervolt",
            None,
        ),
        ("os-lighting-symbolic", i18n::t("nav_lighting"), "rgb", None),
        (
            "os-keyboard-symbolic",
            i18n::t("nav_macro_keys"),
            "macro_keys",
            Some(NavBadge {
                icon_name: "os-flask-symbolic",
                label: "BETA",
                tooltip: i18n::t("macro_experimental_badge"),
            }),
        ),
        ("os-gpu-symbolic", i18n::t("nav_mux"), "mux", None),
    ];
    for (icon_name, tab_name, page_name, badge) in control_tabs {
        append_nav_row(
            &sidebar_list,
            icon_name,
            tab_name,
            page_name,
            badge,
            &mut sidebar_labels,
            &mut nav_row_boxes,
        );
    }

    append_section_header(i18n::t("nav_section_monitor"), true, &mut section_widgets);
    let monitor_tabs: [(&str, &str, &str, Option<NavBadge<'_>>); 2] = [
        (
            "os-monitor-symbolic",
            i18n::t("nav_monitoring"),
            "monitoring",
            None,
        ),
        (
            "os-network-symbolic",
            i18n::t("nav_network"),
            "network",
            None,
        ),
    ];
    for (icon_name, tab_name, page_name, badge) in monitor_tabs {
        append_nav_row(
            &sidebar_list,
            icon_name,
            tab_name,
            page_name,
            badge,
            &mut sidebar_labels,
            &mut nav_row_boxes,
        );
    }

    append_section_header(i18n::t("nav_section_system"), true, &mut section_widgets);
    let system_tabs: [(&str, &str, &str, Option<NavBadge<'_>>); 2] = [
        (
            "os-profiles-symbolic",
            i18n::t("nav_app_profiles"),
            "appprof",
            None,
        ),
        (
            "os-security-symbolic",
            i18n::t("nav_security"),
            "security",
            None,
        ),
    ];
    for (icon_name, tab_name, page_name, badge) in system_tabs {
        append_nav_row(
            &sidebar_list,
            icon_name,
            tab_name,
            page_name,
            badge,
            &mut sidebar_labels,
            &mut nav_row_boxes,
        );
    }

    sidebar_labels.push(update_text_revealer.downgrade());

    let bottom_list = gtk::ListBox::builder()
        .css_classes(["navigation-sidebar"])
        .selection_mode(gtk::SelectionMode::Single)
        .margin_bottom(8)
        .build();
    let settings_row = append_nav_row(
        &bottom_list,
        "os-settings-symbolic",
        i18n::t("nav_settings"),
        "settings",
        None,
        &mut sidebar_labels,
        &mut nav_row_boxes,
    );

    if target_page == "settings" {
        sidebar_list.unselect_all();
        bottom_list.select_row(Some(&settings_row));
    } else {
        let mut selected = false;
        let mut first_selectable: Option<gtk::ListBoxRow> = None;
        let mut idx = 0;
        while let Some(row) = sidebar_list.row_at_index(idx) {
            if row.is_selectable() {
                if first_selectable.is_none() {
                    first_selectable = Some(row.clone());
                }
                if row.widget_name().as_str() == target_page {
                    sidebar_list.select_row(Some(&row));
                    selected = true;
                    break;
                }
            }
            idx += 1;
        }
        if !selected {
            if let Some(first_row) = first_selectable {
                sidebar_list.select_row(Some(&first_row));
            }
        }
    }

    let ensure_side = ensure_page.clone();
    let bottom_list_w = bottom_list.downgrade();
    sidebar_list.connect_row_selected(move |_list, row_opt| {
        if let Some(row) = row_opt {
            if !row.is_selectable() {
                return;
            }
            if let Some(bl) = bottom_list_w.upgrade() {
                bl.unselect_all(); // Mutual exclusion
            }
            let page_name = row.widget_name().to_string();
            ensure_side(&page_name);
        }
    });

    let ensure_bottom = ensure_page.clone();
    let sidebar_list_w = sidebar_list.downgrade();
    bottom_list.connect_row_selected(move |_list, row_opt| {
        if let Some(row) = row_opt {
            if let Some(sl) = sidebar_list_w.upgrade() {
                sl.unselect_all(); // Mutual exclusion
            }
            let page_name = row.widget_name().to_string();
            ensure_bottom(&page_name);
        }
    });

    {
        let ensure_upd = ensure_page.clone();
        let sidebar_list_w = sidebar_list.downgrade();
        let bottom_list_w = bottom_list.downgrade();
        let settings_row_w = settings_row.downgrade();
        let tab_switcher_c = settings_tab_switcher.clone();
        update_btn.connect_clicked(move |_| {
            ensure_upd("settings");
            if let Some(sl) = sidebar_list_w.upgrade() {
                sl.unselect_all();
            }
            if let (Some(bl), Some(sr)) = (bottom_list_w.upgrade(), settings_row_w.upgrade()) {
                bl.select_row(Some(&sr));
            }
            let switcher = tab_switcher_c.borrow().clone();
            if let Some(switch_tab) = switcher {
                switch_tab("updates");
            }
        });
    }

    window.set_icon_name(Some("omenspace"));

    let brand_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .valign(gtk::Align::Center)
        .halign(gtk::Align::Start)
        .build();
    brand_box.append(
        &gtk::Image::builder()
            .icon_name("omenspace")
            .pixel_size(20)
            .build(),
    );
    brand_box.append(
        &gtk::Label::builder()
            .label("OMEN SPACE")
            .css_classes(["os-sidebar-brand"])
            .build(),
    );
    let brand_revealer = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideRight)
        .reveal_child(true)
        .transition_duration(200)
        .hexpand(true)
        .child(&brand_box)
        .build();

    let sidebar_header = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(6)
        .css_classes(["os-sidebar-header"])
        .build();
    sidebar_header.append(&brand_revealer);
    sidebar_header.append(&toggle_sidebar_btn);

    let sidebar_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .hexpand(false)
        .vexpand(true)
        .propagate_natural_width(true)
        .css_classes(["os-sidebar-scroll"])
        .child(&sidebar_list)
        .build();

    let sidebar_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .hexpand(false)
        .css_classes(["os-sidebar-box"])
        .build();
    sidebar_box.append(&sidebar_header);
    sidebar_box.append(
        &gtk::Separator::builder()
            .orientation(gtk::Orientation::Horizontal)
            .css_classes(["os-sidebar-top-sep"])
            .build(),
    );
    sidebar_box.append(&sidebar_scroll);
    sidebar_box.append(&update_revealer);
    sidebar_box.append(
        &gtk::Separator::builder()
            .orientation(gtk::Orientation::Horizontal)
            .css_classes(["os-sidebar-bottom-sep"])
            .build(),
    );
    sidebar_box.append(&bottom_list);

    let main_hbox = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .build();
    main_hbox.append(&sidebar_box);
    main_hbox.append(&gtk::Separator::new(gtk::Orientation::Vertical));

    content_box.set_hexpand(true);
    main_hbox.append(&content_box);

    let toolbar_view = adw::ToolbarView::builder().content(&main_hbox).build();

    let sidebar_box_w = sidebar_box.downgrade();
    let brand_rev_w = brand_revealer.downgrade();
    let sidebar_hdr_w = sidebar_header.downgrade();
    toggle_sidebar_btn.connect_toggled(move |btn| {
        let is_active = btn.is_active();
        if let Some(sb) = sidebar_box_w.upgrade() {
            if is_active {
                sb.remove_css_class("os-sidebar-collapsed");
            } else {
                sb.add_css_class("os-sidebar-collapsed");
            }
        }
        if let Some(br) = brand_rev_w.upgrade() {
            br.set_reveal_child(is_active);
            br.set_visible(is_active);
        }
        if let Some(sh) = sidebar_hdr_w.upgrade() {
            sh.set_halign(if is_active {
                gtk::Align::Fill
            } else {
                gtk::Align::Center
            });
        }
        for revealer in &sidebar_labels {
            if let Some(r) = revealer.upgrade() {
                r.set_reveal_child(is_active);
            }
        }
        for widget in &section_widgets {
            if let Some(w) = widget.upgrade() {
                if let Some(r) = w.downcast_ref::<gtk::Revealer>() {
                    r.set_reveal_child(is_active);
                }
                w.set_visible(is_active);
            }
        }
        for row_box in &nav_row_boxes {
            if let Some(b) = row_box.upgrade() {
                b.set_halign(if is_active {
                    gtk::Align::Start
                } else {
                    gtk::Align::Center
                });
            }
        }
    });

    toast::set_window_content(window, &toolbar_view);
    if target_page == "settings" {
        gtk::prelude::GtkWindowExt::set_focus(window, Some(&settings_row));
    }

    if let Some(cached) = updater::get_cached_update_check() {
        apply_sidebar_update(Some(cached));
    } else {
        let apply_c = apply_sidebar_update;
        glib::spawn_future_local(async move {
            let (tx, rx) = tokio::sync::oneshot::channel();
            crate::daemon_client::get_runtime().spawn(async move {
                let check = updater::check_github_updates_cached_async().await;
                let _ = tx.send(check);
            });
            if let Ok(check) = rx.await {
                apply_c(Some(check));
            }
        });
    }
}

#[cfg(test)]
mod icon_tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    collect_rs_files(&p, out);
                } else if p.extension().is_some_and(|e| e == "rs") {
                    out.push(p);
                }
            }
        }
    }

    #[test]
    fn bundled_icons_cover_all_symbolic_literals() {
        let gui_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let overlay_src = gui_dir.join("../omen-overlay/src");
        let svg_dir = gui_dir.join("assets/icons/scalable/actions");
        let xml = std::fs::read_to_string(gui_dir.join("assets/icons.gresource.xml"))
            .expect("icons.gresource.xml");

        let mut files = Vec::new();
        collect_rs_files(&gui_dir.join("src"), &mut files);
        collect_rs_files(&overlay_src, &mut files);

        let mut used = BTreeSet::new();
        let mut non_os = Vec::new();
        for f in files {
            let txt = std::fs::read_to_string(&f).unwrap_or_default();
            let mut rest = txt.as_str();
            while let Some(start) = rest.find('"') {
                rest = &rest[start + 1..];
                let Some(end) = rest.find('"') else {
                    break;
                };
                let lit = &rest[..end];
                rest = &rest[end + 1..];
                if lit.ends_with("-symbolic")
                    && lit != "-symbolic"
                    && !lit.contains(' ')
                    && lit
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                {
                    if lit.starts_with("os-") {
                        used.insert(lit.to_string());
                    } else {
                        non_os.push((f.display().to_string(), lit.to_string()));
                    }
                }
            }
        }

        assert!(
            non_os.is_empty(),
            "Found non-bundled symbolic icon literals: {non_os:?}"
        );
        for name in used {
            let svg = svg_dir.join(format!("{name}.svg"));
            assert!(svg.exists(), "Missing SVG asset: {}", svg.display());
            let content = std::fs::read_to_string(&svg).expect("read svg");
            assert!(
                !content.contains("stroke=") && !content.contains("fill=\"none\""),
                "Symbolic icon must use pure filled paths (no stroke/fill=none): {}",
                svg.display()
            );
            assert!(
                xml.contains(&format!("scalable/actions/{name}.svg")),
                "Missing gresource XML entry for {name}"
            );
        }
    }
}
