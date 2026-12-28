use crate::i18n::{self, Language};
use adw::prelude::*;
use gtk::gdk;
use gtk::prelude::*;
use libadwaita as adw;
use omen_types::hotkey::{HotkeyModifiers, HotkeySpec};
use std::cell::RefCell;
use std::rc::Rc;

/* ─────────────────────────────────────────────────────────────
settings.rs — Clean application & daemon configuration
(All diagnostics, triage, and hardware testing live in Debug Center)
───────────────────────────────────────────────────────────── */

pub(crate) type SettingsTabSwitcher = Rc<dyn Fn(&str)>;

fn format_managed_by_subtitle(template: &str, manager: &str) -> String {
    template.replace("{manager}", manager)
}

pub(crate) fn build_page(
    window: &gtk::ApplicationWindow,
    on_lang_changed: Option<Rc<dyn Fn()>>,
    initial_tab: &str,
    on_update_state_changed: Option<Rc<dyn Fn(Option<crate::updater::RemoteUpdateCheck>)>>,
) -> (gtk::Box, SettingsTabSwitcher) {
    let root = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .build();

    // ── Header + Segmented Pill Tabs ─────────────────────────
    let hdr_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(12)
        .margin_bottom(4)
        .build();

    let hdr_txt = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .hexpand(true)
        .build();
    hdr_txt.append(
        &gtk::Label::builder()
            .label(i18n::t("title_settings"))
            .css_classes(["page-title"])
            .halign(gtk::Align::Start)
            .xalign(0.0)
            .wrap(true)
            .build(),
    );
    hdr_txt.append(
        &gtk::Label::builder()
            .label(i18n::t("settings_desc"))
            .css_classes(["os-section-desc"])
            .halign(gtk::Align::Start)
            .xalign(0.0)
            .wrap(true)
            .build(),
    );
    hdr_row.append(&hdr_txt);

    let pill = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(0)
        .css_classes(["curve-pill"])
        .valign(gtk::Align::Center)
        .build();

    let btn_general = gtk::ToggleButton::builder()
        .label(i18n::t("settings_tab_general"))
        .css_classes(["curve-pill-btn"])
        .build();
    let btn_updates = gtk::ToggleButton::builder()
        .label(i18n::t("settings_tab_updates"))
        .css_classes(["curve-pill-btn"])
        .group(&btn_general)
        .build();
    let btn_debug = gtk::ToggleButton::builder()
        .label(i18n::t("settings_tab_debug"))
        .css_classes(["curve-pill-btn"])
        .group(&btn_general)
        .build();

    pill.append(&btn_general);
    pill.append(&btn_updates);
    pill.append(&btn_debug);
    hdr_row.append(&pill);
    root.append(&hdr_row);

    let sub_stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .hhomogeneous(false)
        .vhomogeneous(false)
        .build();

    let general_page = build_general_page(window, on_lang_changed);
    let updates_container = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    let debug_container = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();

    sub_stack.add_named(&general_page, Some("general"));
    sub_stack.add_named(&updates_container, Some("updates"));
    sub_stack.add_named(&debug_container, Some("debug"));
    root.append(&sub_stack);

    let updates_built = Rc::new(std::cell::Cell::new(false));
    let debug_built = Rc::new(std::cell::Cell::new(false));

    {
        let st = sub_stack.downgrade();
        btn_general.connect_toggled(move |b| {
            if b.is_active() {
                if let Some(st) = st.upgrade() {
                    st.set_visible_child_name("general");
                }
            }
        });
    }
    {
        let st = sub_stack.downgrade();
        let cont = updates_container.downgrade();
        let built = updates_built.clone();
        let win_u = window.downgrade();
        let on_upd = on_update_state_changed.clone();
        btn_updates.connect_toggled(move |b| {
            if b.is_active() {
                if !built.get() {
                    if let (Some(cont), Some(win_u)) = (cont.upgrade(), win_u.upgrade()) {
                        cont.append(&crate::updater::build_embedded(&win_u, on_upd.clone()));
                        built.set(true);
                    }
                }
                if let Some(st) = st.upgrade() {
                    st.set_visible_child_name("updates");
                }
            }
        });
    }
    {
        let st = sub_stack.downgrade();
        let cont = debug_container.downgrade();
        let built = debug_built.clone();
        let win_d = window.downgrade();
        btn_debug.connect_toggled(move |b| {
            if b.is_active() {
                if !built.get() {
                    if let (Some(cont), Some(win_d)) = (cont.upgrade(), win_d.upgrade()) {
                        cont.append(&crate::debug_center::build_embedded(&win_d));
                        built.set(true);
                    }
                }
                if let Some(st) = st.upgrade() {
                    st.set_visible_child_name("debug");
                }
            }
        });
    }

    let switch_tab: SettingsTabSwitcher = {
        let btn_general = btn_general.downgrade();
        let btn_updates = btn_updates.downgrade();
        let btn_debug = btn_debug.downgrade();
        let st = sub_stack.downgrade();
        Rc::new(move |tab: &str| match tab {
            "updates" => {
                if let Some(btn) = btn_updates.upgrade() {
                    btn.set_active(true);
                }
            }
            "debug" => {
                if let Some(btn) = btn_debug.upgrade() {
                    btn.set_active(true);
                }
            }
            _ => {
                if let Some(btn) = btn_general.upgrade() {
                    btn.set_active(true);
                }
                if let Some(st) = st.upgrade() {
                    st.set_visible_child_name("general");
                }
            }
        })
    };

    switch_tab(initial_tab);

    (root, switch_tab)
}

fn build_general_page(
    window: &gtk::ApplicationWindow,
    on_lang_changed: Option<Rc<dyn Fn()>>,
) -> gtk::Box {
    let mut init_hb = 30.0;
    let mut init_auto = true;
    let mut init_startup_profile = 0u32;
    let mut init_thermal_alerts = true;
    let mut init_thermal_prot = true;
    let mut init_zone_override = 0u32;
    let mut init_appearance_mode = 0u32;
    let mut init_hotkey = HotkeySpec::default();

    let specs = crate::daemon_client::get_hardware_specs_sync();

    if let Ok(home) = std::env::var("HOME") {
        let path = format!("{}/.config/omenspace/settings.json", home);
        if let Ok(json_str) = std::fs::read_to_string(&path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&json_str) {
                if let Some(hb) = json.get("heartbeat_interval").and_then(|v| v.as_f64()) {
                    init_hb = hb;
                }
                if let Some(auto) = json.get("autostart").and_then(|v| v.as_bool()) {
                    init_auto = auto;
                }
                if let Some(sp) = json.get("startup_profile").and_then(|v| v.as_u64()) {
                    init_startup_profile = sp as u32;
                }
                if let Some(ta) = json.get("thermal_alerts").and_then(|v| v.as_bool()) {
                    init_thermal_alerts = ta;
                }
                if let Some(tp) = json.get("thermal_protection").and_then(|v| v.as_bool()) {
                    init_thermal_prot = tp;
                }
                if let Some(zo) = json.get("zone_override").and_then(|v| v.as_u64()) {
                    init_zone_override = zo as u32;
                }
                if let Some(am) = json.get("appearance_mode").and_then(|v| v.as_u64()) {
                    init_appearance_mode = am as u32;
                }
                init_hotkey = HotkeySpec::from_settings(&json);
            }
        }
    }

    let page = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .build();

    let make_row_icon = |icon_name: &str| -> gtk::Image {
        gtk::Image::builder()
            .icon_name(icon_name)
            .pixel_size(18)
            .css_classes(["os-settings-row-icon"])
            .valign(gtk::Align::Center)
            .build()
    };

    // ── 1. Appearance & Language ──────────────────────────────
    let app_lang_group = adw::PreferencesGroup::builder()
        .title(i18n::t("appearance_and_lang"))
        .build();

    let appearance_row = adw::ActionRow::builder()
        .title(i18n::t("appearance_mode"))
        .subtitle(i18n::t("appearance_mode_sub"))
        .build();
    appearance_row.add_prefix(&make_row_icon("os-moon-symbolic"));

    let theme_pill = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(2)
        .css_classes(["curve-pill"])
        .valign(gtk::Align::Center)
        .build();
    let btn_theme_auto = gtk::ToggleButton::builder()
        .label(i18n::t("theme_auto"))
        .css_classes(["curve-pill-btn"])
        .active(init_appearance_mode == 0)
        .build();
    let btn_theme_light = gtk::ToggleButton::builder()
        .label(i18n::t("theme_light"))
        .css_classes(["curve-pill-btn"])
        .group(&btn_theme_auto)
        .active(init_appearance_mode == 1)
        .build();
    let btn_theme_dark = gtk::ToggleButton::builder()
        .label(i18n::t("theme_dark"))
        .css_classes(["curve-pill-btn"])
        .group(&btn_theme_auto)
        .active(init_appearance_mode == 2)
        .build();
    theme_pill.append(&btn_theme_auto);
    theme_pill.append(&btn_theme_light);
    theme_pill.append(&btn_theme_dark);

    let wire_theme = |btn: &gtk::ToggleButton, idx: u32, scheme: adw::ColorScheme| {
        btn.connect_toggled(move |b| {
            if !b.is_active() {
                return;
            }
            adw::StyleManager::default().set_color_scheme(scheme);
            if let Ok(home) = std::env::var("HOME") {
                let dir = format!("{}/.config/omenspace", home);
                let _ = std::fs::create_dir_all(&dir);
                let path = format!("{}/settings.json", dir);
                let mut json = serde_json::json!({});
                if let Ok(js) = std::fs::read_to_string(&path) {
                    if let Ok(j) = serde_json::from_str::<serde_json::Value>(&js) {
                        json = j;
                    }
                }
                json["appearance_mode"] = serde_json::json!(idx);
                let _ = std::fs::write(
                    &path,
                    serde_json::to_string_pretty(&json).unwrap_or_default(),
                );
            }
        });
    };
    wire_theme(&btn_theme_auto, 0, adw::ColorScheme::Default);
    wire_theme(&btn_theme_light, 1, adw::ColorScheme::ForceLight);
    wire_theme(&btn_theme_dark, 2, adw::ColorScheme::ForceDark);

    appearance_row.add_suffix(&theme_pill);
    app_lang_group.add(&appearance_row);

    let scale_row = adw::ActionRow::builder()
        .title(i18n::t("ui_scale"))
        .subtitle(i18n::t("ui_scale_sub"))
        .build();
    scale_row.add_prefix(&make_row_icon("os-zoom-symbolic"));
    let scale_suffix = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(6)
        .valign(gtk::Align::Center)
        .build();
    let scale_spin = gtk::SpinButton::with_range(
        crate::ui_scale::MIN_SCALE * 100.0,
        crate::ui_scale::MAX_SCALE * 100.0,
        crate::ui_scale::SCALE_STEP * 100.0,
    );
    scale_spin.set_valign(gtk::Align::Center);
    crate::ui_scale::bind_spin(&scale_spin);
    scale_spin.connect_value_changed(|spin| {
        if crate::ui_scale::is_syncing_spin() {
            return;
        }
        crate::ui_scale::apply(spin.value() / 100.0);
    });
    scale_suffix.append(&scale_spin);
    scale_suffix.append(
        &gtk::Label::builder()
            .label("%")
            .css_classes(["os-section-desc"])
            .valign(gtk::Align::Center)
            .build(),
    );
    scale_row.add_suffix(&scale_suffix);
    app_lang_group.add(&scale_row);

    let lang_row = adw::ComboRow::builder()
        .title(i18n::t("language_row_title"))
        .subtitle(i18n::t("language_row_sub"))
        .build();
    lang_row.add_prefix(&make_row_icon("os-languages-symbolic"));
    let lang_model = gtk::StringList::new(&[
        Language::Auto.display_name(),
        Language::Tr.display_name(),
        Language::En.display_name(),
        Language::Es.display_name(),
        Language::Zh.display_name(),
        Language::It.display_name(),
    ]);
    lang_row.set_model(Some(&lang_model));
    lang_row.set_selected(i18n::get_selected_language().to_index());

    let on_lang_changed_clone = on_lang_changed.clone();
    let on_lang_changed_clone_zone = on_lang_changed.clone();
    lang_row.connect_selected_notify(move |row| {
        let idx = row.selected();
        let selected_lang = Language::from_index(idx);
        if selected_lang != i18n::get_selected_language() {
            i18n::set_language(selected_lang);
            if let Some(cb) = &on_lang_changed_clone {
                cb();
            }
        }
    });
    app_lang_group.add(&lang_row);
    page.append(&app_lang_group);

    // ── 2. Performance, Startup & Thermal Behavior ────────────
    let perf_group = adw::PreferencesGroup::builder()
        .title(i18n::t("perf_behavior"))
        .build();

    let autostart_row = adw::SwitchRow::builder()
        .title(i18n::t("autostart"))
        .subtitle(i18n::t("autostart_sub"))
        .build();
    autostart_row.add_prefix(&make_row_icon("os-play-symbolic"));
    autostart_row.set_active(init_auto);
    perf_group.add(&autostart_row);

    let startup_mode_row = adw::ComboRow::builder()
        .title(i18n::t("startup_profile"))
        .subtitle(i18n::t("startup_profile_sub"))
        .build();
    startup_mode_row.add_prefix(&make_row_icon("os-performance-symbolic"));
    let mode_model = gtk::StringList::new(&[
        i18n::t("last_used"),
        i18n::t("mode_eco"),
        i18n::t("mode_balanced"),
        i18n::t("mode_performance"),
    ]);
    startup_mode_row.set_model(Some(&mode_model));
    startup_mode_row.set_selected(init_startup_profile);
    perf_group.add(&startup_mode_row);

    let sys_sync_row = adw::SwitchRow::builder()
        .title(i18n::t("perf_sys_sync_title"))
        .subtitle(i18n::t("perf_sys_sync_sub"))
        .active(true)
        .build();
    sys_sync_row.add_prefix(&make_row_icon("os-refresh-symbolic"));
    perf_group.add(&sys_sync_row);

    let bat_sync_row = adw::SwitchRow::builder()
        .title(i18n::t("perf_bat_sync_title"))
        .subtitle(i18n::t("perf_bat_sync_sub"))
        .active(false)
        .visible(!specs.battery_spec.is_empty())
        .build();
    bat_sync_row.add_prefix(&make_row_icon("os-battery-symbolic"));
    perf_group.add(&bat_sync_row);

    let syncing_power_sync = Rc::new(std::cell::Cell::new(false));
    {
        let st = syncing_power_sync.clone();
        sys_sync_row.connect_active_notify(move |row| {
            if !st.get() {
                crate::daemon_client::set_system_power_sync_sync(row.is_active());
            }
        });
    }
    {
        let st = syncing_power_sync.clone();
        bat_sync_row.connect_active_notify(move |row| {
            if !st.get() {
                crate::daemon_client::set_ac_auto_switch_sync(row.is_active());
            }
        });
    }
    let refresh_power_sync = {
        let sys_row = sys_sync_row.clone();
        let bat_row = bat_sync_row.clone();
        let st = syncing_power_sync.clone();
        Rc::new(move || {
            let sys_row = sys_row.clone();
            let bat_row = bat_row.clone();
            let st = st.clone();
            glib::spawn_future_local(async move {
                if let Ok(raw) = crate::daemon_client::get_power_profile_raw_async().await {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
                        let sys_sync = val
                            .get("system_power_sync")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(true);
                        let bat_sync = val
                            .get("ac_auto_switch")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        let ext_mgr = val
                            .get("external_power_manager")
                            .and_then(|v| v.as_str())
                            .filter(|m| !m.trim().is_empty());

                        st.set(true);
                        match ext_mgr {
                            Some(mgr) => {
                                if sys_row.is_active() {
                                    sys_row.set_active(false);
                                }
                                sys_row.set_sensitive(false);
                                sys_row.set_subtitle(&format_managed_by_subtitle(
                                    i18n::t("perf_sys_managed_by"),
                                    mgr,
                                ));
                            }
                            None => {
                                sys_row.set_sensitive(true);
                                sys_row.set_subtitle(i18n::t("perf_sys_sync_sub"));
                                if sys_row.is_active() != sys_sync {
                                    sys_row.set_active(sys_sync);
                                }
                            }
                        }
                        if bat_row.is_active() != bat_sync {
                            bat_row.set_active(bat_sync);
                        }
                        st.set(false);
                    }
                }
            });
        })
    };
    refresh_power_sync();
    {
        let refresh = refresh_power_sync.clone();
        page.connect_map(move |_| {
            refresh();
        });
    }

    let thermal_row = adw::SwitchRow::builder()
        .title(i18n::t("thermal_alerts"))
        .subtitle(i18n::t("thermal_alerts_sub"))
        .build();
    thermal_row.add_prefix(&make_row_icon("os-warning-symbolic"));
    thermal_row.set_active(init_thermal_alerts);
    perf_group.add(&thermal_row);

    let thermal_prot_row = adw::SwitchRow::builder()
        .title(i18n::t("thermal_prot_title"))
        .subtitle(i18n::t("thermal_prot_sub"))
        .build();
    thermal_prot_row.add_prefix(&make_row_icon("os-security-symbolic"));
    thermal_prot_row.set_active(init_thermal_prot);
    perf_group.add(&thermal_prot_row);

    page.append(&perf_group);

    // ── 3. Controls & Hardware ────────────────────────────────
    let hotkey_spec = Rc::new(RefCell::new(init_hotkey));

    let hw_group = adw::PreferencesGroup::builder()
        .title(i18n::t("hw_config_group"))
        .build();

    let hotkey_row = adw::ActionRow::builder()
        .title(i18n::t("overlay_hotkey_title"))
        .subtitle(i18n::t("overlay_hotkey_sub"))
        .build();
    hotkey_row.add_prefix(&make_row_icon("os-keyboard-symbolic"));
    let hotkey_suffix = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(6)
        .valign(gtk::Align::Center)
        .build();
    let hotkey_value = gtk::Label::builder()
        .label(hotkey_spec.borrow().display())
        .css_classes(["os-keycap-badge", "os-mono"])
        .valign(gtk::Align::Center)
        .build();
    let record_btn = gtk::Button::builder()
        .label(i18n::t("overlay_hotkey_record_btn"))
        .valign(gtk::Align::Center)
        .build();
    let reset_btn = gtk::Button::builder()
        .icon_name("os-undo-symbolic")
        .css_classes(["flat"])
        .tooltip_text(i18n::t("overlay_hotkey_reset"))
        .valign(gtk::Align::Center)
        .build();
    hotkey_suffix.append(&hotkey_value);
    hotkey_suffix.append(&record_btn);
    hotkey_suffix.append(&reset_btn);
    hotkey_row.add_suffix(&hotkey_suffix);
    hw_group.add(&hotkey_row);

    let zone_override_model = gtk::StringList::new(&[
        i18n::t("auto_detect_recommended"),
        i18n::t("zone_4zone"),
        i18n::t("zone_single"),
        i18n::t("zone_perkey"),
        i18n::t("zone_desktop"),
    ]);
    let zone_override_row = adw::ComboRow::builder()
        .title(i18n::t("zone_override"))
        .subtitle(i18n::t("zone_override_sub"))
        .model(&zone_override_model)
        .selected(init_zone_override)
        .build();
    zone_override_row.add_prefix(&make_row_icon("os-lighting-symbolic"));
    hw_group.add(&zone_override_row);

    // ── Macro keys hardware toggle (runtime experimental opt-in) ──
    let macro_hw_row = adw::SwitchRow::builder()
        .title(i18n::t("macro_hw_toggle_title"))
        .subtitle(i18n::t("macro_hw_toggle_sub"))
        .build();
    macro_hw_row.add_prefix(&make_row_icon("os-keyboard-symbolic"));
    macro_hw_row.set_sensitive(false);
    hw_group.add(&macro_hw_row);

    let macro_remap_row = adw::SwitchRow::builder()
        .title(i18n::t("macro_remap_toggle_title"))
        .subtitle(i18n::t("macro_remap_toggle_sub"))
        .build();
    macro_remap_row.add_prefix(&make_row_icon("os-keyboard-symbolic"));
    macro_remap_row.set_sensitive(false);
    macro_remap_row.set_visible(false);
    hw_group.add(&macro_remap_row);

    {
        let hw_row = macro_hw_row.clone();
        let remap_row = macro_remap_row.clone();
        let win_w = window.downgrade();
        let syncing = Rc::new(std::cell::Cell::new(false));
        let syncing_init = syncing.clone();
        glib::spawn_future_local(async move {
            let toggle_avail = crate::daemon_client::get_macro_toggle_available().await;
            let supported = crate::daemon_client::get_macro_supported().await;
            let source = crate::daemon_client::get_macro_source().await;
            let board = std::fs::read_to_string("/sys/class/dmi/id/board_name")
                .map(|v| v.trim().to_string())
                .unwrap_or_default();
            let remap_present = !board.is_empty()
                && std::fs::read_to_string("/etc/udev/hwdb.d/90-hp-keyboard-fixes.hwdb")
                    .map(|c| c.contains(&format!(":rn{board}:")))
                    .unwrap_or(false);

            syncing_init.set(true);
            let is_on = source != "off";
            let verified = source == "verified";
            if !toggle_avail {
                hw_row.set_active(is_on);
                hw_row.set_sensitive(false);
                if !supported {
                    hw_row.set_subtitle(i18n::t("macro_hw_toggle_need_driver"));
                } else {
                    hw_row.set_subtitle(i18n::t("macro_hw_toggle_sub"));
                }
            } else {
                hw_row.set_sensitive(true);
                hw_row.set_subtitle(i18n::t("macro_hw_toggle_sub"));
                hw_row.set_active(is_on);
            }
            remap_row.set_active(remap_present);
            let remap_usable = !verified && is_on;
            remap_row.set_visible(remap_usable);
            remap_row.set_sensitive(remap_usable);
            syncing_init.set(false);
        });

        let syncing_click = syncing.clone();
        let win_click = win_w.clone();
        let remap_for_hw = macro_remap_row.clone();
        macro_hw_row.connect_active_notify(move |row| {
            if syncing_click.get() {
                return;
            }
            let want = row.is_active();
            let remap = remap_for_hw.is_active();
            let row_c = row.clone();
            let remap_c = remap_for_hw.clone();
            let win_c = win_click.clone();
            let syncing_done = syncing_click.clone();
            glib::spawn_future_local(async move {
                let res = crate::settings_backup_ui::on_runtime(async move {
                    crate::daemon_client::set_macro_enabled(want, want && remap).await?;
                    Ok::<String, String>(crate::daemon_client::get_macro_source().await)
                })
                .await;
                match res {
                    Ok(source) => {
                        let key = if want {
                            "macro_hw_toggle_enabled_toast"
                        } else {
                            "macro_hw_toggle_disabled_toast"
                        };
                        if let Some(win) = win_c.upgrade() {
                            crate::toast::show(&win, i18n::t(key));
                        }
                        let remap_usable = want && source != "verified";
                        remap_c.set_visible(remap_usable);
                        remap_c.set_sensitive(remap_usable);
                        if !want && remap_c.is_active() {
                            syncing_done.set(true);
                            remap_c.set_active(false);
                            syncing_done.set(false);
                        }
                    }
                    Err(_) => {
                        syncing_done.set(true);
                        row_c.set_active(!want);
                        syncing_done.set(false);
                        if let Some(win) = win_c.upgrade() {
                            crate::toast::show(&win, i18n::t("macro_hw_toggle_failed"));
                        }
                    }
                }
            });
        });

        let syncing_remap = syncing.clone();
        let win_remap = win_w.clone();
        let hw_for_remap = macro_hw_row.clone();
        macro_remap_row.connect_active_notify(move |row| {
            if syncing_remap.get() {
                return;
            }
            let want = row.is_active();
            let enabled = hw_for_remap.is_active();
            let row_c = row.clone();
            let win_c = win_remap.clone();
            let syncing_done = syncing_remap.clone();
            glib::spawn_future_local(async move {
                let res = crate::settings_backup_ui::on_runtime(async move {
                    crate::daemon_client::set_macro_enabled(enabled, enabled && want).await
                })
                .await;
                match res {
                    Ok(()) => {
                        if let Some(win) = win_c.upgrade() {
                            crate::toast::show(&win, i18n::t("macro_remap_updated_toast"));
                        }
                    }
                    Err(_) => {
                        syncing_done.set(true);
                        row_c.set_active(!want);
                        syncing_done.set(false);
                        if let Some(win) = win_c.upgrade() {
                            crate::toast::show(&win, i18n::t("macro_hw_toggle_failed"));
                        }
                    }
                }
            });
        });
    }

    page.append(&hw_group);

    // ── 4. Daemon & Service ───────────────────────────────────
    let daemon_alive = crate::daemon_client::ping_daemon_sync();

    let daemon_group = adw::PreferencesGroup::builder()
        .title(i18n::t("daemon_group"))
        .build();

    let daemon_row = adw::ActionRow::builder()
        .title(i18n::t("daemon_status"))
        .subtitle(i18n::t("daemon_status_sub"))
        .build();
    daemon_row.add_prefix(&make_row_icon("os-server-symbolic"));
    let status_badge = gtk::Label::builder()
        .label(if daemon_alive {
            i18n::t("connected")
        } else {
            i18n::t("disconnected")
        })
        .css_classes(if daemon_alive {
            ["badge-ok"]
        } else {
            ["badge-warn"]
        })
        .valign(gtk::Align::Center)
        .build();
    daemon_row.add_suffix(&status_badge);
    daemon_group.add(&daemon_row);

    let heartbeat_row = adw::ActionRow::builder()
        .title(i18n::t("heartbeat_interval"))
        .subtitle(i18n::t("heartbeat_sub"))
        .build();
    heartbeat_row.add_prefix(&make_row_icon("os-clock-symbolic"));
    let hb_suffix = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(6)
        .valign(gtk::Align::Center)
        .build();
    let hb_spin = gtk::SpinButton::with_range(5.0, 120.0, 5.0);
    hb_spin.set_value(init_hb);
    hb_spin.set_valign(gtk::Align::Center);
    hb_suffix.append(&hb_spin);
    hb_suffix.append(
        &gtk::Label::builder()
            .label("s")
            .css_classes(["os-section-desc"])
            .valign(gtk::Align::Center)
            .build(),
    );
    heartbeat_row.add_suffix(&hb_suffix);
    daemon_group.add(&heartbeat_row);

    {
        let badge_sub = status_badge.clone();
        crate::daemon_client::subscribe_daemon_status(move |status| {
            use crate::daemon_client::DaemonStatus;
            let alive = status == DaemonStatus::Online;
            badge_sub.set_label(if alive {
                i18n::t("connected")
            } else {
                i18n::t("disconnected")
            });
            badge_sub.set_css_classes(if alive {
                &["badge-ok"]
            } else {
                &["badge-warn"]
            });
        });

        let badge_hb = status_badge.clone();
        let hb_spin_poll = hb_spin.clone();
        glib::spawn_future_local(async move {
            loop {
                let secs = hb_spin_poll.value().clamp(5.0, 120.0) as u64;
                glib::timeout_future_seconds(secs as u32).await;
                let (tx, rx) = tokio::sync::oneshot::channel();
                crate::daemon_client::get_runtime().spawn(async move {
                    let alive = crate::daemon_client::ping_daemon_async().await;
                    let _ = tx.send(alive);
                });
                if let Ok(alive) = rx.await {
                    badge_hb.set_label(if alive {
                        i18n::t("connected")
                    } else {
                        i18n::t("disconnected")
                    });
                    badge_hb.set_css_classes(if alive {
                        &["badge-ok"]
                    } else {
                        &["badge-warn"]
                    });
                }
            }
        });
    }

    page.append(&daemon_group);

    // ── Settings Persistence Wiring ───────────────────────────
    let hb_spin_clone = hb_spin.clone();
    let as_row_clone = autostart_row.clone();
    let sm_row_clone = startup_mode_row.clone();
    let thm_row_clone = thermal_row.clone();
    let thm_prot_clone = thermal_prot_row.clone();
    let zone_row_clone = zone_override_row.clone();
    let hk_spec_clone = hotkey_spec.clone();

    let save_settings = move || {
        let hb = hb_spin_clone.value();
        let auto = as_row_clone.is_active();
        let sp = sm_row_clone.selected();
        let ta = thm_row_clone.is_active();
        let tp = thm_prot_clone.is_active();
        let zo = zone_row_clone.selected();
        if let Ok(home) = std::env::var("HOME") {
            let dir = format!("{}/.config/omenspace", home);
            let _ = std::fs::create_dir_all(&dir);
            let path = format!("{}/settings.json", dir);
            let mut json = serde_json::json!({});
            if let Ok(js) = std::fs::read_to_string(&path) {
                if let Ok(j) = serde_json::from_str::<serde_json::Value>(&js) {
                    json = j;
                }
            }
            json["heartbeat_interval"] = serde_json::json!(hb);
            json["autostart"] = serde_json::json!(auto);
            json["startup_profile"] = serde_json::json!(sp);
            json["thermal_alerts"] = serde_json::json!(ta);
            json["thermal_protection"] = serde_json::json!(tp);
            json["zone_override"] = serde_json::json!(zo);
            hk_spec_clone.borrow().write_settings(&mut json);
            let _ = std::fs::write(
                path,
                serde_json::to_string_pretty(&json).unwrap_or_default(),
            );
        }
    };

    let save_settings_rc = Rc::new(save_settings);

    // Hotkey recording / reset. The daemon picks the new value up from
    // settings.json within about a second (no restart needed).
    {
        let spec = hotkey_spec.clone();
        let value_label = hotkey_value.clone();
        let save = save_settings_rc.clone();
        let parent = window.clone();
        record_btn.connect_clicked(move |_| {
            let current = spec.borrow().display();
            let spec_cb = spec.clone();
            let value_cb = value_label.clone();
            let save_cb = save.clone();
            open_hotkey_dialog(
                &parent,
                &current,
                Rc::new(move |new_spec| {
                    *spec_cb.borrow_mut() = new_spec;
                    value_cb.set_label(&spec_cb.borrow().display());
                    save_cb();
                }),
            );
        });
    }
    {
        let spec = hotkey_spec.clone();
        let value_label = hotkey_value.clone();
        let save = save_settings_rc.clone();
        reset_btn.connect_clicked(move |_| {
            *spec.borrow_mut() = HotkeySpec::default();
            value_label.set_label(&spec.borrow().display());
            save();
        });
    }

    let s1 = save_settings_rc.clone();
    hb_spin.connect_value_changed(move |_| s1());
    let s2 = save_settings_rc.clone();
    autostart_row.connect_active_notify(move |_| s2());
    let s3 = save_settings_rc.clone();
    startup_mode_row.connect_selected_notify(move |_| s3());

    let s5 = save_settings_rc.clone();
    thermal_row.connect_active_notify(move |_| {
        s5();
    });

    let syncing_thermal_prot = Rc::new(std::cell::Cell::new(false));
    let s5_prot = save_settings_rc.clone();
    let syncing_tp_notify = syncing_thermal_prot.clone();
    thermal_prot_row.connect_active_notify(move |r| {
        s5_prot();
        if !syncing_tp_notify.get() {
            crate::daemon_client::set_thermal_protection_sync(r.is_active());
        }
    });

    let tp_row_sync = thermal_prot_row.clone();
    let syncing_tp_load = syncing_thermal_prot.clone();
    glib::spawn_future_local(async move {
        if let Ok(fan_json) = crate::daemon_client::get_fan_info_async().await {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&fan_json) {
                if let Some(enabled) = val
                    .get("thermal_protection_enabled")
                    .and_then(|v| v.as_bool())
                {
                    if tp_row_sync.is_active() != enabled {
                        syncing_tp_load.set(true);
                        tp_row_sync.set_active(enabled);
                        syncing_tp_load.set(false);
                    }
                }
            }
        }
    });

    let s6 = save_settings_rc.clone();
    zone_override_row.connect_selected_notify(move |_| {
        s6();
        if let Some(cb) = &on_lang_changed_clone_zone {
            cb();
        }
    });

    page.append(&crate::settings_backup_ui::build_group(window));

    // ── 5. Compact About Card ─────────────────────────────────
    let about_card = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .css_classes(["os-panel"])
        .build();

    let about_top = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(10)
        .valign(gtk::Align::Center)
        .build();
    about_top.append(
        &gtk::Image::builder()
            .icon_name("omenspace")
            .pixel_size(26)
            .valign(gtk::Align::Center)
            .build(),
    );
    about_top.append(
        &gtk::Label::builder()
            .label("OMEN Space")
            .css_classes(["os-panel-title"])
            .valign(gtk::Align::Center)
            .build(),
    );
    about_top.append(
        &gtk::Label::builder()
            .label(format!("v{}", env!("CARGO_PKG_VERSION")))
            .css_classes(["badge-accent"])
            .valign(gtk::Align::Center)
            .build(),
    );
    let about_spacer = gtk::Box::builder().hexpand(true).build();
    about_top.append(&about_spacer);
    let dev_name = specs.product_name.trim();
    if !dev_name.is_empty() && dev_name != "HP Device" {
        let dev_pill = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(6)
            .css_classes(["os-device-pill"])
            .valign(gtk::Align::Center)
            .build();
        dev_pill.append(
            &gtk::Image::builder()
                .icon_name("os-computer-symbolic")
                .pixel_size(13)
                .css_classes(["os-device-pill-icon"])
                .build(),
        );
        dev_pill.append(
            &gtk::Label::builder()
                .label(dev_name)
                .css_classes(["os-device-pill-text"])
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build(),
        );
        about_top.append(&dev_pill);
    }
    about_card.append(&about_top);
    about_card.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

    let kernel_str = format!("Linux {}", specs.kernel_version);
    let meta_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(18)
        .build();
    for (k, v) in [
        (i18n::t("kernel"), kernel_str.as_str()),
        (i18n::t("daemon_socket"), "D-Bus: org.hp.omen (System Bus)"),
    ] {
        let item = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(6)
            .build();
        item.append(
            &gtk::Label::builder()
                .label(k)
                .css_classes(["os-hw-meta-key"])
                .build(),
        );
        item.append(
            &gtk::Label::builder()
                .label(v)
                .css_classes(["os-hw-meta-val", "os-mono"])
                .ellipsize(gtk::pango::EllipsizeMode::End)
                .build(),
        );
        meta_row.append(&item);
    }
    about_card.append(&meta_row);
    page.append(&about_card);

    page
}

/// Modal recorder: the next non-modifier key press becomes the new hotkey.
fn open_hotkey_dialog(
    parent: &gtk::ApplicationWindow,
    current: &str,
    on_save: Rc<dyn Fn(HotkeySpec)>,
) {
    let dialog = gtk::Window::builder()
        .title(i18n::t("overlay_hotkey_record_btn"))
        .transient_for(parent)
        .modal(true)
        .default_width(420)
        .build();

    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(24)
        .margin_bottom(24)
        .margin_start(24)
        .margin_end(24)
        .build();

    content.append(
        &gtk::Label::builder()
            .label(i18n::t("overlay_hotkey_recording"))
            .css_classes(["title-3"])
            .build(),
    );

    let combo = gtk::Label::builder()
        .label(current)
        .css_classes(["title-1"])
        .build();
    content.append(&combo);

    let unsupported = gtk::Label::builder()
        .label(i18n::t("overlay_hotkey_unsupported"))
        .css_classes(["error"])
        .wrap(true)
        .visible(false)
        .build();
    content.append(&unsupported);

    let buttons = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .halign(gtk::Align::Center)
        .build();
    let reset_btn = gtk::Button::with_label(i18n::t("overlay_hotkey_reset"));
    let cancel_btn = gtk::Button::with_label(i18n::t("cancel"));
    buttons.append(&reset_btn);
    buttons.append(&cancel_btn);
    content.append(&buttons);

    dialog.set_child(Some(&content));
    content.set_focusable(true);

    let controller = gtk::EventControllerKey::new();
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let dialog_c = dialog.clone();
        let combo_c = combo.clone();
        let unsupported_c = unsupported.clone();
        let on_save_c = on_save.clone();
        controller.connect_key_pressed(move |_, keyval, keycode, state| {
            if keyval == gdk::Key::Escape {
                dialog_c.close();
                return glib::Propagation::Stop;
            }

            unsupported_c.set_visible(false);

            // Ignore bare modifier presses but show what is being held.
            if is_modifier_key(keyval) {
                combo_c.set_label(&modifier_preview(state, keyval));
                return glib::Propagation::Stop;
            }

            // GDK reports X11/xkb key codes; evdev codes are offset by 8.
            let Some(code) = keycode.checked_sub(8).and_then(|c| u16::try_from(c).ok()) else {
                unsupported_c.set_label(i18n::t("overlay_hotkey_unsupported"));
                unsupported_c.set_visible(true);
                return glib::Propagation::Stop;
            };
            if code == 0 || omen_types::hotkey::is_modifier_code(code) {
                unsupported_c.set_label(i18n::t("overlay_hotkey_unsupported"));
                unsupported_c.set_visible(true);
                return glib::Propagation::Stop;
            }

            let modifiers = HotkeyModifiers {
                ctrl: state.contains(gdk::ModifierType::CONTROL_MASK),
                alt: state.contains(gdk::ModifierType::ALT_MASK),
                shift: state.contains(gdk::ModifierType::SHIFT_MASK),
                // Not META_MASK: GTK often reports it alongside ALT_MASK for
                // plain Alt, which would record Alt+X as Alt+Super+X.
                meta: state.contains(gdk::ModifierType::SUPER_MASK),
            };
            // Prefer the unshifted physical key name ("1", not "exclam").
            let label = omen_types::hotkey::evdev_key_name(code)
                .map(str::to_string)
                .unwrap_or_else(|| prettify_key_label(keyval));
            if modifiers.to_bits() == 0 && !omen_types::hotkey::allows_no_modifier(code) {
                unsupported_c.set_label(i18n::t("overlay_hotkey_needs_modifier"));
                unsupported_c.set_visible(true);
                return glib::Propagation::Stop;
            }
            on_save_c(HotkeySpec::with_label(code, modifiers, label));
            dialog_c.close();
            glib::Propagation::Stop
        });
    }
    dialog.add_controller(controller);

    {
        let dialog_c = dialog.clone();
        let on_save_c = on_save.clone();
        reset_btn.connect_clicked(move |_| {
            on_save_c(HotkeySpec::default());
            dialog_c.close();
        });
    }
    {
        let dialog_c = dialog.clone();
        cancel_btn.connect_clicked(move |_| dialog_c.close());
    }

    dialog.present();
    content.grab_focus();
}

fn is_modifier_key(key: gdk::Key) -> bool {
    matches!(
        key,
        gdk::Key::Shift_L
            | gdk::Key::Shift_R
            | gdk::Key::Control_L
            | gdk::Key::Control_R
            | gdk::Key::Alt_L
            | gdk::Key::Alt_R
            | gdk::Key::Super_L
            | gdk::Key::Super_R
            | gdk::Key::Meta_L
            | gdk::Key::Meta_R
            | gdk::Key::Hyper_L
            | gdk::Key::Hyper_R
            | gdk::Key::Caps_Lock
            | gdk::Key::Num_Lock
            | gdk::Key::ISO_Level3_Shift
            | gdk::Key::ISO_Level5_Shift
            | gdk::Key::Mode_switch
    )
}

fn modifier_preview(state: gdk::ModifierType, pressed: gdk::Key) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK)
        || matches!(pressed, gdk::Key::Control_L | gdk::Key::Control_R);
    let alt = state.contains(gdk::ModifierType::ALT_MASK)
        || matches!(pressed, gdk::Key::Alt_L | gdk::Key::Alt_R);
    let shift = state.contains(gdk::ModifierType::SHIFT_MASK)
        || matches!(pressed, gdk::Key::Shift_L | gdk::Key::Shift_R);
    let super_key = state.contains(gdk::ModifierType::SUPER_MASK)
        || matches!(pressed, gdk::Key::Super_L | gdk::Key::Super_R);

    if ctrl {
        parts.push("Ctrl");
    }
    if alt {
        parts.push("Alt");
    }
    if shift {
        parts.push("Shift");
    }
    if super_key {
        parts.push("Super");
    }
    if parts.is_empty() {
        "...".to_string()
    } else {
        format!("{}+...", parts.join("+"))
    }
}

/// Turn a GTK keysym into the label shown in the overlay/settings.
fn prettify_key_label(keyval: gdk::Key) -> String {
    let name = keyval.name().map(|s| s.to_string()).unwrap_or_default();
    match name.as_str() {
        "space" => "Space".to_string(),
        "Return" | "KP_Enter" => "Enter".to_string(),
        "BackSpace" => "Backspace".to_string(),
        "Escape" => "Esc".to_string(),
        "Page_Up" => "PageUp".to_string(),
        "Page_Down" => "PageDown".to_string(),
        "Caps_Lock" => "CapsLock".to_string(),
        "Num_Lock" => "NumLock".to_string(),
        "Scroll_Lock" => "ScrollLock".to_string(),
        "Print" => "PrintScreen".to_string(),
        "XF86AudioMute" => "Mute".to_string(),
        "XF86AudioLowerVolume" => "VolumeDown".to_string(),
        "XF86AudioRaiseVolume" => "VolumeUp".to_string(),
        "XF86MonBrightnessDown" => "BrightnessDown".to_string(),
        "XF86MonBrightnessUp" => "BrightnessUp".to_string(),
        _ if name.len() == 1 => name.to_uppercase(),
        _ if name.starts_with("XF86") => name.trim_start_matches("XF86").to_string(),
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_by_subtitle_substitutes_active_power_manager() {
        assert_eq!(
            format_managed_by_subtitle(
                "System power management is controlled by {manager}.",
                "TLP"
            ),
            "System power management is controlled by TLP."
        );
        assert_eq!(
            format_managed_by_subtitle(
                "Sistem güç yönetimi {manager} tarafından yönetilmektedir.",
                "auto-cpufreq"
            ),
            "Sistem güç yönetimi auto-cpufreq tarafından yönetilmektedir."
        );
    }
}
