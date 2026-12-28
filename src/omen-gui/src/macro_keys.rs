//! Macro key editor: P1-P6 bindings per layer with a live GTK4 recorder.
//!
//! D-Bus calls (get/set/reset macro config) run on the shared tokio runtime
//! while GTK updates stay on the main loop. Every GTK signal closure only
//! keeps weak references so the page and recorder dialog can be destroyed
//! while D-Bus requests are still in flight.

use crate::i18n;
use adw::prelude::*;
use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;
use libadwaita as adw;
use omen_types::hotkey_actions::{HotkeyAction, HotkeyActionsConfig};
use omen_types::macro_keys::{
    default_macro_key_name, evdev_code_to_macro_key, format_sequence_steps, format_shortcut_keys,
    is_supported_macro_key, MacroBinding, MacroConfig, MacroStep, MACRO_KEYS_PER_LAYER,
    MACRO_LAYERS,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct SharedState {
    config: RefCell<MacroConfig>,
    actions: RefCell<HotkeyActionsConfig>,
    macro_source: RefCell<String>,
    remap_enabled: Cell<bool>,
    layer: Cell<usize>,
    rows: RefCell<Vec<glib::WeakRef<adw::ActionRow>>>,
    keycaps: RefCell<Vec<glib::WeakRef<gtk::Label>>>,
    action_btns: RefCell<Vec<glib::WeakRef<gtk::Button>>>,
    clear_btns: RefCell<Vec<glib::WeakRef<gtk::Button>>>,
    omen_row: RefCell<Option<glib::WeakRef<adw::ActionRow>>>,
    calc_row: RefCell<Option<glib::WeakRef<adw::ActionRow>>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActionKeyKind {
    Omen,
    Calc,
    PKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CalcDesktopKind {
    MinimalCompositor,
    FullDesktop,
    Other,
}

fn classify_desktop_for_calc(xdg_current_desktop: &str) -> CalcDesktopKind {
    for token in xdg_current_desktop
        .split(':')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
    {
        if matches!(
            token.as_str(),
            "niri" | "sway" | "hyprland" | "river" | "labwc" | "qtile" | "i3" | "bspwm"
        ) {
            return CalcDesktopKind::MinimalCompositor;
        }
        if matches!(
            token.as_str(),
            "gnome" | "ubuntu" | "kde" | "plasma" | "xfce" | "cinnamon" | "mate" | "budgie"
        ) {
            return CalcDesktopKind::FullDesktop;
        }
    }
    CalcDesktopKind::Other
}

fn desktop_calc_hint(xdg_current_desktop: &str, detected_app: Option<&str>) -> String {
    match classify_desktop_for_calc(xdg_current_desktop) {
        CalcDesktopKind::MinimalCompositor => match detected_app {
            Some(app) => i18n::t("macro_action_calc_hint_minimal").replace("{app}", app),
            None => i18n::t("macro_action_calc_hint_minimal_missing").to_string(),
        },
        CalcDesktopKind::FullDesktop => i18n::t("macro_action_calc_hint_de").to_string(),
        CalcDesktopKind::Other => i18n::t("macro_action_calc_hint_other").to_string(),
    }
}

fn hwdb_has_board_remap(board_name: &str) -> bool {
    let board = board_name.trim();
    if board.is_empty() {
        return false;
    }
    let marker = format!(":rn{board}:");
    std::fs::read_to_string("/etc/udev/hwdb.d/90-hp-keyboard-fixes.hwdb")
        .is_ok_and(|content| content.contains(&marker))
}

fn action_label(action: &HotkeyAction, kind: ActionKeyKind) -> String {
    match action {
        HotkeyAction::Default => match kind {
            ActionKeyKind::Omen => i18n::t("macro_action_default_omen").to_string(),
            ActionKeyKind::Calc => i18n::t("macro_action_default_calc").to_string(),
            ActionKeyKind::PKey => i18n::t("macro_action_default_pkey").to_string(),
        },
        HotkeyAction::OpenGui => i18n::t("macro_action_open_gui").to_string(),
        HotkeyAction::ToggleOverlay => i18n::t("macro_action_toggle_overlay").to_string(),
        HotkeyAction::CyclePowerProfile => i18n::t("macro_action_cycle_power").to_string(),
        HotkeyAction::OpenCalculator => i18n::t("macro_action_open_calculator").to_string(),
        HotkeyAction::RunCommand { command } => {
            i18n::t("macro_action_cmd_prefix").replace("{cmd}", command.trim())
        }
        HotkeyAction::Disabled => i18n::t("macro_action_disabled").to_string(),
    }
}

fn slot_title(
    layer: usize,
    key_idx: usize,
    binding: Option<&MacroBinding>,
    actions: &HotkeyActionsConfig,
) -> (String, bool) {
    if layer == 0 {
        if let Some(action) = actions.action_for_p_index(key_idx) {
            if action.is_custom_software_action() {
                return (action_label(action, ActionKeyKind::PKey), true);
            }
        }
    }
    let is_custom = binding.is_some_and(|b| !matches!(b, MacroBinding::Default));
    let label = binding
        .map(|b| binding_label(b, key_idx))
        .unwrap_or_default();
    (label, is_custom)
}

fn row_icon(icon_name: &str) -> gtk::Image {
    gtk::Image::builder()
        .icon_name(icon_name)
        .pixel_size(18)
        .css_classes(["os-settings-row-icon"])
        .valign(gtk::Align::Center)
        .build()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RecorderMode {
    Shortcut,
    Sequence,
}

struct RecorderState {
    mode: Cell<RecorderMode>,
    recording: Cell<bool>,
    shortcut_keys: RefCell<Vec<String>>,
    sequence_steps: RefCell<Vec<MacroStep>>,
    manual_modifiers: Cell<ManualModifiers>,
    captured_modifiers: Cell<gdk::ModifierType>,
    captured_key: RefCell<Option<String>>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct ManualModifiers {
    ctrl: bool,
    shift: bool,
    alt: bool,
    super_key: bool,
}

impl ManualModifiers {
    fn set(&mut self, index: usize, active: bool) {
        match index {
            0 => self.ctrl = active,
            1 => self.shift = active,
            2 => self.alt = active,
            3 => self.super_key = active,
            _ => {}
        }
    }

    fn is_empty(self) -> bool {
        !self.ctrl && !self.shift && !self.alt && !self.super_key
    }
}

fn dialog_toplevel(dialog: &gtk::Window) -> Option<gdk::Toplevel> {
    if !dialog.is_realized() {
        return None;
    }
    dialog.surface().downcast::<gdk::Toplevel>().ok()
}

fn inhibit_system_shortcuts(dialog: &gtk::Window) {
    if let Some(toplevel) = dialog_toplevel(dialog) {
        let event: Option<&gdk::Event> = None;
        toplevel.inhibit_system_shortcuts(event);
    }
}

fn restore_system_shortcuts(dialog: &gtk::Window) {
    if let Some(toplevel) = dialog_toplevel(dialog) {
        toplevel.restore_system_shortcuts();
    }
}

fn toast(widget: &impl IsA<gtk::Widget>, msg: &str) {
    crate::undervolt_trial::toast(widget.root().as_ref(), msg);
}

const MACRO_OPTIN_CMD: &str = "sudo modprobe -r hp_omen_extra hp_wmi && sudo modprobe hp_wmi force_macro_keys=1 && sudo modprobe hp_omen_extra";

const GUIDE_STEP_COUNT: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HardwareMatchTier {
    Verified,
    OmenSeries,
    VictusOrOther,
}

fn classify_hardware(board_name: &str, product_name: &str) -> HardwareMatchTier {
    let board = board_name.trim().to_ascii_uppercase();
    let product = product_name.trim().to_ascii_lowercase();

    if matches!(board.as_str(), "88F7" | "8BB0") {
        return HardwareMatchTier::Verified;
    }
    if product.contains("victus") {
        return HardwareMatchTier::VictusOrOther;
    }
    if product.contains("omen") {
        return HardwareMatchTier::OmenSeries;
    }
    HardwareMatchTier::VictusOrOther
}

fn guide_settings_path() -> Option<std::path::PathBuf> {
    std::env::var("HOME")
        .ok()
        .map(|home| std::path::PathBuf::from(home).join(".config/omenspace/settings.json"))
}

fn read_guide_dismissed_from_path(path: &std::path::Path) -> bool {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|json| json.get("macro_guide_dismissed").and_then(|v| v.as_bool()))
        .unwrap_or(false)
}

fn write_guide_dismissed_to_path(path: &std::path::Path, dismissed: bool) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut json = if path.exists() {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return;
        };
        let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw) else {
            return;
        };
        if !parsed.is_object() {
            return;
        }
        parsed
    } else {
        serde_json::json!({})
    };
    json["macro_guide_dismissed"] = serde_json::json!(dismissed);
    let Ok(pretty) = serde_json::to_string_pretty(&json) else {
        return;
    };
    let tmp_path = path.with_extension(format!("json.tmp.{}", std::process::id()));
    if std::fs::write(&tmp_path, pretty).is_ok() {
        if std::fs::rename(&tmp_path, path).is_err() {
            let _ = std::fs::remove_file(&tmp_path);
        }
    } else {
        let _ = std::fs::remove_file(&tmp_path);
    }
}

fn is_guide_dismissed() -> bool {
    guide_settings_path()
        .map(|path| read_guide_dismissed_from_path(&path))
        .unwrap_or(false)
}

fn set_guide_dismissed(dismissed: bool) {
    if let Some(path) = guide_settings_path() {
        write_guide_dismissed_to_path(&path, dismissed);
    }
}

fn match_tier_badge(tier: HardwareMatchTier) -> (&'static str, &'static str) {
    match tier {
        HardwareMatchTier::Verified => (i18n::t("macro_tier_verified_badge"), "badge-ok"),
        HardwareMatchTier::OmenSeries => (i18n::t("macro_tier_omen_badge"), "badge-warn"),
        HardwareMatchTier::VictusOrOther => (i18n::t("macro_tier_victus_badge"), "badge-neutral"),
    }
}

fn match_tier_hint(snap: &HardwareSnapshot, tier: HardwareMatchTier) -> String {
    match tier {
        HardwareMatchTier::Verified => i18n::t("macro_models_verified_sub").to_string(),
        HardwareMatchTier::OmenSeries => {
            i18n::t("macro_match_omen_hint").replace("{product}", &snap.product_name)
        }
        HardwareMatchTier::VictusOrOther => {
            i18n::t("macro_match_victus_hint").replace("{product}", &snap.product_name)
        }
    }
}

fn build_models_group(expanded_by_default: bool) -> (adw::PreferencesGroup, adw::ExpanderRow) {
    let group = adw::PreferencesGroup::builder()
        .title(i18n::t("macro_models_group"))
        .build();

    let expander = adw::ExpanderRow::builder()
        .title(i18n::t("macro_models_expander_title"))
        .subtitle(i18n::t("macro_models_expander_sub"))
        .expanded(expanded_by_default)
        .build();
    expander.add_prefix(&row_icon("os-computer-symbolic"));

    struct ModelRowSpec {
        icon: &'static str,
        title_key: &'static str,
        sub_key: &'static str,
        badge: Option<(&'static str, &'static str)>,
    }
    let rows = [
        ModelRowSpec {
            icon: "os-check-circle-symbolic",
            title_key: "macro_models_verified_title",
            sub_key: "macro_models_verified_sub",
            badge: Some(("macro_tier_verified_badge", "badge-ok")),
        },
        ModelRowSpec {
            icon: "os-star-symbolic",
            title_key: "macro_models_omen_title",
            sub_key: "macro_models_omen_sub",
            badge: Some(("macro_tier_omen_badge", "badge-warn")),
        },
        ModelRowSpec {
            icon: "os-ban-symbolic",
            title_key: "macro_models_victus_title",
            sub_key: "macro_models_victus_sub",
            badge: Some(("macro_tier_victus_badge", "badge-neutral")),
        },
        ModelRowSpec {
            icon: "os-warning-symbolic",
            title_key: "macro_models_numpad_title",
            sub_key: "macro_models_numpad_sub",
            badge: None,
        },
    ];

    for spec in rows {
        let row = adw::ActionRow::builder()
            .title(i18n::t(spec.title_key))
            .subtitle(i18n::t(spec.sub_key))
            .build();
        row.add_prefix(&row_icon(spec.icon));
        if let Some((badge_key, badge_css)) = spec.badge {
            let badge = gtk::Label::builder()
                .label(i18n::t(badge_key))
                .css_classes([badge_css])
                .valign(gtk::Align::Center)
                .build();
            row.add_suffix(&badge);
        }
        expander.add_row(&row);
    }

    group.add(&expander);
    (group, expander)
}

fn open_guide_dialog(
    anchor: &impl IsA<gtk::Widget>,
    initial_step: usize,
    banner_w: Option<glib::WeakRef<gtk::Box>>,
) {
    let dialog = gtk::Window::builder()
        .title(i18n::t("macro_guide_dialog_title"))
        .modal(true)
        .default_width(640)
        .default_height(500)
        .resizable(false)
        .build();
    if let Some(parent) = anchor
        .root()
        .and_then(|root| root.downcast::<gtk::Window>().ok())
    {
        dialog.set_transient_for(Some(&parent));
    }

    let root = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .vexpand(true)
        .margin_top(20)
        .margin_bottom(20)
        .margin_start(22)
        .margin_end(22)
        .build();

    let top_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .build();
    let step_badge = gtk::Label::builder()
        .css_classes(["badge-warn"])
        .valign(gtk::Align::Center)
        .build();
    let top_spacer = gtk::Box::builder().hexpand(true).build();
    let dots_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(6)
        .valign(gtk::Align::Center)
        .build();
    let mut dot_labels: Vec<gtk::Label> = Vec::with_capacity(GUIDE_STEP_COUNT);
    for _ in 0..GUIDE_STEP_COUNT {
        let dot = gtk::Label::builder()
            .label("●")
            .css_classes(["dim-label"])
            .build();
        dots_box.append(&dot);
        dot_labels.push(dot);
    }
    top_row.append(&step_badge);
    top_row.append(&top_spacer);
    top_row.append(&dots_box);
    root.append(&top_row);

    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::SlideLeftRight)
        .transition_duration(180)
        .hhomogeneous(true)
        .vhomogeneous(true)
        .vexpand(true)
        .build();

    let steps: [(&str, &str, &str); GUIDE_STEP_COUNT] = [
        (
            "os-keyboard-symbolic",
            "macro_guide_s1_title",
            "macro_guide_s1_body",
        ),
        (
            "os-record-symbolic",
            "macro_guide_s2_title",
            "macro_guide_s2_body",
        ),
        (
            "os-save-symbolic",
            "macro_guide_s3_title",
            "macro_guide_s3_body",
        ),
        (
            "os-computer-symbolic",
            "macro_guide_s4_title",
            "macro_guide_s4_body",
        ),
    ];

    for (idx, (icon_name, title_key, body_key)) in steps.iter().enumerate() {
        let card = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(12)
            .vexpand(true)
            .valign(gtk::Align::Fill)
            .css_classes(["os-panel"])
            .build();
        let card_hdr = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(10)
            .build();
        card_hdr.append(
            &gtk::Image::builder()
                .icon_name(*icon_name)
                .pixel_size(22)
                .valign(gtk::Align::Center)
                .build(),
        );
        card_hdr.append(
            &gtk::Label::builder()
                .label(i18n::t(title_key))
                .css_classes(["title-3"])
                .halign(gtk::Align::Start)
                .wrap(true)
                .hexpand(true)
                .build(),
        );
        card.append(&card_hdr);
        let body_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vscrollbar_policy(gtk::PolicyType::Automatic)
            .vexpand(true)
            .build();
        body_scroll.set_child(Some(
            &gtk::Label::builder()
                .label(i18n::t(body_key))
                .halign(gtk::Align::Start)
                .valign(gtk::Align::Start)
                .xalign(0.0)
                .yalign(0.0)
                .wrap(true)
                .build(),
        ));
        card.append(&body_scroll);
        stack.add_named(&card, Some(&format!("step-{idx}")));
    }
    root.append(&stack);

    let footer_hint = gtk::Label::builder()
        .label(i18n::t("macro_guide_reopen_hint"))
        .css_classes(["os-section-desc"])
        .halign(gtk::Align::Start)
        .wrap(true)
        .build();
    root.append(&footer_hint);

    let nav_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .margin_top(4)
        .build();
    let skip_btn = gtk::Button::builder()
        .label(i18n::t("macro_guide_skip_tutorial"))
        .css_classes(["flat"])
        .width_request(96)
        .build();
    let nav_spacer = gtk::Box::builder().hexpand(true).build();
    let prev_btn = gtk::Button::builder()
        .label(i18n::t("macro_guide_prev"))
        .width_request(92)
        .build();
    let next_btn = gtk::Button::builder()
        .label(i18n::t("macro_guide_next"))
        .css_classes(["suggested-action"])
        .width_request(92)
        .build();
    nav_row.append(&skip_btn);
    nav_row.append(&nav_spacer);
    nav_row.append(&prev_btn);
    nav_row.append(&next_btn);
    root.append(&nav_row);

    dialog.set_child(Some(&root));

    let current_step = Rc::new(Cell::new(initial_step.min(GUIDE_STEP_COUNT - 1)));
    let dot_weaks: Vec<glib::WeakRef<gtk::Label>> =
        dot_labels.iter().map(|d| d.downgrade()).collect();

    let sync_step: Rc<dyn Fn()> = {
        let current_step = current_step.clone();
        let stack_w = stack.downgrade();
        let badge_w = step_badge.downgrade();
        let prev_w = prev_btn.downgrade();
        let next_w = next_btn.downgrade();
        Rc::new(move || {
            let idx = current_step.get();
            if let Some(stack) = stack_w.upgrade() {
                stack.set_visible_child_name(&format!("step-{idx}"));
            }
            if let Some(badge) = badge_w.upgrade() {
                let text = i18n::t("macro_guide_step_counter")
                    .replace("{current}", &(idx + 1).to_string())
                    .replace("{total}", &GUIDE_STEP_COUNT.to_string());
                badge.set_label(&text);
            }
            for (i, dot_w) in dot_weaks.iter().enumerate() {
                if let Some(dot) = dot_w.upgrade() {
                    if i == idx {
                        dot.set_css_classes(&["accent"]);
                    } else {
                        dot.set_css_classes(&["dim-label"]);
                    }
                }
            }
            if let Some(prev) = prev_w.upgrade() {
                prev.set_sensitive(idx > 0);
            }
            if let Some(next) = next_w.upgrade() {
                if idx + 1 >= GUIDE_STEP_COUNT {
                    next.set_label(i18n::t("macro_guide_finish"));
                } else {
                    next.set_label(i18n::t("macro_guide_next"));
                }
            }
        })
    };

    sync_step();

    {
        let current_step = current_step.clone();
        let sync_c = sync_step.clone();
        prev_btn.connect_clicked(move |_| {
            let idx = current_step.get();
            if idx > 0 {
                current_step.set(idx - 1);
                sync_c();
            }
        });
    }

    {
        let current_step = current_step.clone();
        let sync_c = sync_step.clone();
        let dialog_w = dialog.downgrade();
        let banner_w = banner_w.clone();
        next_btn.connect_clicked(move |_| {
            let idx = current_step.get();
            if idx + 1 < GUIDE_STEP_COUNT {
                current_step.set(idx + 1);
                sync_c();
            } else {
                set_guide_dismissed(true);
                if let Some(banner) = banner_w.as_ref().and_then(|w| w.upgrade()) {
                    banner.set_visible(false);
                }
                if let Some(dlg) = dialog_w.upgrade() {
                    dlg.close();
                }
            }
        });
    }

    {
        let dialog_w = dialog.downgrade();
        let banner_w = banner_w.clone();
        skip_btn.connect_clicked(move |_| {
            set_guide_dismissed(true);
            if let Some(banner) = banner_w.as_ref().and_then(|w| w.upgrade()) {
                banner.set_visible(false);
            }
            if let Some(dlg) = dialog_w.upgrade() {
                dlg.close();
            }
        });
    }

    dialog.present();
}

struct HardwareSnapshot {
    board_name: String,
    product_name: String,
    bios_version: String,
    macro_table: bool,
    hwdb: bool,
}

fn read_dmi_field(path: &str) -> String {
    std::fs::read_to_string(path)
        .map(|value| value.trim().to_string())
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| i18n::t("macro_detect_unknown").to_string())
}

fn verified_header_badge_text(board_name: &str) -> (String, String) {
    let board = board_name.trim();
    if !board.is_empty() && board != i18n::t("macro_detect_unknown") {
        (
            i18n::t("macro_source_verified_board_badge").replace("{board}", board),
            i18n::t("macro_source_verified_tooltip").replace("{board}", board),
        )
    } else {
        (
            i18n::t("macro_source_verified_badge").to_string(),
            i18n::t("macro_source_verified_tooltip_generic").to_string(),
        )
    }
}

fn hardware_snapshot() -> HardwareSnapshot {
    HardwareSnapshot {
        board_name: read_dmi_field("/sys/class/dmi/id/board_name"),
        product_name: read_dmi_field("/sys/class/dmi/id/product_name"),
        bios_version: read_dmi_field("/sys/class/dmi/id/bios_version"),
        macro_table: std::path::Path::new("/sys/devices/platform/hp-wmi/macro_table").exists(),
        hwdb: std::path::Path::new("/etc/udev/hwdb.d/90-hp-keyboard-fixes.hwdb").exists(),
    }
}

fn detect_subtitle(snap: &HardwareSnapshot) -> String {
    let present = i18n::t("macro_detect_present");
    let missing = i18n::t("macro_detect_missing");
    let table_label = if snap.macro_table { present } else { missing };
    let hwdb_label = if snap.hwdb { present } else { missing };
    i18n::t("macro_detect_sub")
        .replace("{board}", &snap.board_name)
        .replace("{product}", &snap.product_name)
        .replace("{bios}", &snap.bios_version)
        .replace("{table}", table_label)
        .replace("{hwdb}", hwdb_label)
}

fn start_live_listener(badge_w: glib::WeakRef<gtk::Label>) {
    glib::spawn_future_local(async move {
        use futures::StreamExt;
        use omen_types::PlatformProxy;
        let Ok(conn) = crate::daemon_client::get_conn().await else {
            return;
        };
        let Ok(proxy) = PlatformProxy::new(&conn).await else {
            return;
        };
        let Ok(mut stream) = proxy.receive_macro_key_pressed().await else {
            return;
        };
        while let Some(signal) = stream.next().await {
            if let Ok(args) = signal.args() {
                let Some(badge) = badge_w.upgrade() else {
                    break;
                };
                let msg = i18n::t("macro_live_event").replace("{key}", args.key_name);
                badge.set_label(&msg);
                badge.set_css_classes(&["badge-ok", "os-mono"]);
            }
        }
    });
}

fn markup_button(text: &str) -> gtk::Button {
    let label = gtk::Label::new(None);
    label.set_markup(text);
    gtk::Button::builder().child(&label).build()
}

/// Map a GDK key event to a canonical key name accepted by `key_name_to_at_set1`.
fn gdk_key_to_macro_key(key: gdk::Key) -> Option<String> {
    let raw_name = key.name()?;
    let lower = raw_name.to_ascii_lowercase();
    let mapped: Option<&str> = match lower.as_str() {
        "return" | "kp_enter" => Some("enter"),
        "escape" => Some("esc"),
        "space" => Some("space"),
        "backspace" => Some("backspace"),
        "tab" | "iso_left_tab" => Some("tab"),
        "caps_lock" => Some("capslock"),
        "minus" => Some("minus"),
        "equal" => Some("equal"),
        "bracketleft" => Some("leftbrace"),
        "bracketright" => Some("rightbrace"),
        "backslash" => Some("backslash"),
        "semicolon" => Some("semicolon"),
        "apostrophe" => Some("apostrophe"),
        "grave" => Some("grave"),
        "comma" => Some("comma"),
        "period" | "kp_decimal" | "kp_separator" => Some("dot"),
        "slash" => Some("slash"),
        "kp_divide" => Some("slash"),
        "kp_subtract" => Some("minus"),
        "control_l" => Some("lctrl"),
        "control_r" => Some("rctrl"),
        "shift_l" => Some("lshift"),
        "shift_r" => Some("rshift"),
        "alt_l" => Some("lalt"),
        "iso_level3_shift" => Some("ralt"),
        "alt_r" => Some("ralt"),
        "super_l" | "meta_l" => Some("lsuper"),
        "super_r" | "meta_r" => Some("super"),
        "up" | "kp_up" => Some("up"),
        "down" | "kp_down" => Some("down"),
        "left" | "kp_left" => Some("left"),
        "right" | "kp_right" => Some("right"),
        "insert" | "kp_insert" => Some("insert"),
        "delete" | "kp_delete" => Some("delete"),
        "home" | "kp_home" => Some("home"),
        "end" | "kp_end" => Some("end"),
        "page_up" | "kp_page_up" | "prior" => Some("pageup"),
        "page_down" | "kp_page_down" | "next" => Some("pagedown"),
        "kp_0" => Some("kp0"),
        "kp_1" => Some("kp1"),
        "kp_2" => Some("kp2"),
        "kp_3" => Some("kp3"),
        "kp_4" => Some("kp4"),
        "kp_5" => Some("kp5"),
        "kp_6" => Some("kp6"),
        "kp_7" => Some("kp7"),
        "kp_8" => Some("kp8"),
        "kp_9" => Some("kp9"),
        "f1" => Some("f1"),
        "f2" => Some("f2"),
        "f3" => Some("f3"),
        "f4" => Some("f4"),
        "f5" => Some("f5"),
        "f6" => Some("f6"),
        "f7" => Some("f7"),
        "f8" => Some("f8"),
        "f9" => Some("f9"),
        "f10" => Some("f10"),
        "f11" => Some("f11"),
        "f12" => Some("f12"),
        // Shifted punctuation falls back to the physical unshifted key.
        "exclam" => Some("1"),
        "at" => Some("2"),
        "numbersign" => Some("3"),
        "dollar" => Some("4"),
        "percent" => Some("5"),
        "asciicircum" => Some("6"),
        "ampersand" => Some("7"),
        "asterisk" => Some("8"),
        "parenleft" => Some("9"),
        "parenright" => Some("0"),
        "underscore" => Some("minus"),
        "plus" => Some("equal"),
        "braceleft" => Some("leftbrace"),
        "braceright" => Some("rightbrace"),
        "bar" | "brokenbar" => Some("backslash"),
        "colon" => Some("semicolon"),
        "quotedbl" => Some("apostrophe"),
        "asciitilde" => Some("grave"),
        "less" => Some("comma"),
        "greater" => Some("dot"),
        "question" => Some("slash"),
        "pause" | "break" => Some("pause"),
        "print" | "sys_req" => Some("printscreen"),
        "scroll_lock" => Some("scrolllock"),
        "num_lock" => Some("numlock"),
        "menu" => Some("menu"),
        "xf86audioplay" | "xf86audiopause" | "audioplay" | "audiopause" => Some("playpause"),
        "xf86audiostop" | "audiostop" => Some("stop"),
        "xf86audioprev" | "audioprev" => Some("prevtrack"),
        "xf86audionext" | "audionext" => Some("nexttrack"),
        "xf86audiomute" | "audiomute" => Some("mute"),
        "xf86audiolowervolume" | "audiolowervolume" => Some("volumedown"),
        "xf86audioraisevolume" | "audioraisevolume" => Some("volumeup"),
        _ => None,
    };
    let candidate = match mapped {
        Some(name) => name.to_string(),
        None if lower.len() == 1 && lower.as_bytes()[0].is_ascii_alphanumeric() => lower,
        None => return None,
    };
    if !is_supported_macro_key(&candidate) {
        return None;
    }
    Some(candidate)
}

/// Resolve a recorded key event to a canonical macro key name.
///
/// Physical evdev keycodes are layout- and IME-independent, so they are tried
/// first. The translated GDK keyval is only used as a fallback.
fn resolve_recorded_key(keyval: gdk::Key, keycode: u32) -> Option<String> {
    if let Some(key) = u16::try_from(keycode.saturating_sub(8))
        .ok()
        .and_then(evdev_code_to_macro_key)
        .filter(|key| is_supported_macro_key(key))
    {
        return Some(key.to_string());
    }
    gdk_key_to_macro_key(keyval)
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

fn merged_modifier_flags(
    state: gdk::ModifierType,
    manual: ManualModifiers,
    pressed: Option<gdk::Key>,
) -> [bool; 4] {
    [
        manual.ctrl
            || state.contains(gdk::ModifierType::CONTROL_MASK)
            || matches!(
                pressed,
                Some(gdk::Key::Control_L) | Some(gdk::Key::Control_R)
            ),
        manual.shift
            || state.contains(gdk::ModifierType::SHIFT_MASK)
            || matches!(pressed, Some(gdk::Key::Shift_L) | Some(gdk::Key::Shift_R)),
        manual.alt
            || state.contains(gdk::ModifierType::ALT_MASK)
            || matches!(pressed, Some(gdk::Key::Alt_L) | Some(gdk::Key::Alt_R)),
        manual.super_key
            || state.contains(gdk::ModifierType::SUPER_MASK)
            || matches!(
                pressed,
                Some(gdk::Key::Super_L)
                    | Some(gdk::Key::Super_R)
                    | Some(gdk::Key::Meta_L)
                    | Some(gdk::Key::Meta_R)
            ),
    ]
}

fn modifier_preview(
    state: gdk::ModifierType,
    manual: ManualModifiers,
    pressed: Option<gdk::Key>,
) -> String {
    const LABELS: [&str; 4] = ["Ctrl", "Shift", "Alt", "Super"];
    let flags = merged_modifier_flags(state, manual, pressed);
    let mut parts: Vec<&str> = Vec::new();
    for (active, label) in flags.iter().zip(LABELS) {
        if *active {
            parts.push(label);
        }
    }
    if parts.is_empty() {
        i18n::t("macro_recording_placeholder").to_string()
    } else {
        format!("{} + ...", parts.join(" + "))
    }
}

fn shortcut_keys_from_flags(flags: [bool; 4], key: String) -> Vec<String> {
    const MODIFIERS: [&str; 4] = ["ctrl", "shift", "alt", "super"];
    let mut keys = Vec::with_capacity(5);
    for (active, modifier) in flags.iter().zip(MODIFIERS) {
        if *active {
            keys.push(modifier.to_string());
        }
    }
    keys.push(key);
    keys
}

/// Canonical key names for the recorder's quick special-key dropdown.
fn quick_special_key(index: u32) -> Option<&'static str> {
    match index {
        1 => Some("pause"),
        2 => Some("printscreen"),
        3 => Some("playpause"),
        4 => Some("mute"),
        5 => Some("volumeup"),
        6 => Some("volumedown"),
        7 => Some("prevtrack"),
        8 => Some("nexttrack"),
        9 => Some("up"),
        10 => Some("down"),
        11 => Some("left"),
        12 => Some("right"),
        _ => None,
    }
}

/// 88F7 EC trigger mapping: tab position -> `MacroConfig::layers` index.
/// All layers stay active at once; the EC selects them by held modifier + P1-P6.
const LAYER_TAB_ORDER: [usize; MACRO_LAYERS] = [0, 3, 2, 4, 1];

fn layer_tab_label(tab_idx: usize) -> String {
    match tab_idx {
        0 => i18n::t("macro_layer_direct").to_string(),
        1 => "Ctrl + P".to_string(),
        2 => "Shift + P".to_string(),
        3 => "Alt + P".to_string(),
        4 => i18n::t("macro_layer_extra").to_string(),
        _ => i18n::t("macro_layer").to_string(),
    }
}

fn binding_label_with_templates(
    binding: &MacroBinding,
    key_idx: usize,
    default_fmt: &str,
    sequence_prefix: &str,
    empty_shortcut: &str,
    empty_sequence: &str,
) -> String {
    match binding {
        MacroBinding::Default => default_fmt.replace("{key}", &default_macro_key_name(key_idx)),
        MacroBinding::Shortcut { keys } => {
            if keys.is_empty() {
                empty_shortcut.to_string()
            } else {
                format_shortcut_keys(keys)
            }
        }
        MacroBinding::Sequence { steps } => {
            if steps.is_empty() {
                empty_sequence.to_string()
            } else {
                format!("{sequence_prefix}{}", format_sequence_steps(steps))
            }
        }
    }
}

fn binding_label(binding: &MacroBinding, key_idx: usize) -> String {
    binding_label_with_templates(
        binding,
        key_idx,
        i18n::t("macro_key_default_fmt"),
        i18n::t("macro_key_sequence_prefix"),
        i18n::t("macro_key_empty_shortcut"),
        i18n::t("macro_key_empty_sequence"),
    )
}

fn sequence_preview(steps: &[MacroStep]) -> String {
    if steps.is_empty() {
        return String::new();
    }
    let parts: Vec<String> = steps
        .iter()
        .map(|step| {
            if step.pressed {
                step.key.clone()
            } else {
                format!("-{}", step.key)
            }
        })
        .collect();
    parts.join(" ")
}

pub fn build_page() -> gtk::Box {
    let page = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .build();

    let header = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .margin_bottom(6)
        .build();
    let title_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .hexpand(true)
        .build();
    title_row.append(
        &gtk::Label::builder()
            .label(i18n::t("title_macro_keys"))
            .css_classes(["page-title"])
            .halign(gtk::Align::Start)
            .build(),
    );
    let exp_header_badge = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(5)
        .tooltip_text(i18n::t("macro_experimental_tooltip"))
        .css_classes(["badge-warn", "macro-exp-badge"])
        .valign(gtk::Align::Center)
        .build();
    exp_header_badge.append(
        &gtk::Image::builder()
            .icon_name("os-flask-symbolic")
            .pixel_size(13)
            .build(),
    );
    let exp_header_badge_label = gtk::Label::builder()
        .label(i18n::t("macro_experimental_badge"))
        .build();
    exp_header_badge.append(&exp_header_badge_label);
    title_row.append(&exp_header_badge);
    let header_badge = gtk::Label::builder()
        .css_classes(["badge-ok"])
        .valign(gtk::Align::Center)
        .visible(false)
        .build();
    title_row.append(&header_badge);
    let title_spacer = gtk::Box::builder().hexpand(true).build();
    let guide_btn_content = adw::ButtonContent::builder()
        .icon_name("os-help-symbolic")
        .label(i18n::t("macro_guide_btn"))
        .build();
    let guide_btn = gtk::Button::builder()
        .child(&guide_btn_content)
        .valign(gtk::Align::Center)
        .build();
    title_row.append(&title_spacer);
    title_row.append(&guide_btn);
    header.append(&title_row);
    header.append(
        &gtk::Label::builder()
            .label(i18n::t("macro_keys_desc"))
            .css_classes(["os-section-desc"])
            .halign(gtk::Align::Start)
            .wrap(true)
            .build(),
    );
    page.append(&header);

    // Inline welcome banner shown on first visit until dismissed or completed.
    let guide_banner = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(12)
        .css_classes(["os-panel"])
        .build();
    let banner_icon = gtk::Image::builder()
        .icon_name("os-info-symbolic")
        .pixel_size(22)
        .css_classes(["accent"])
        .valign(gtk::Align::Center)
        .build();
    let banner_text = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .hexpand(true)
        .build();
    banner_text.append(
        &gtk::Label::builder()
            .label(i18n::t("macro_guide_banner_title"))
            .css_classes(["os-panel-title"])
            .halign(gtk::Align::Start)
            .wrap(true)
            .build(),
    );
    banner_text.append(
        &gtk::Label::builder()
            .label(i18n::t("macro_guide_banner_sub"))
            .css_classes(["os-section-desc"])
            .halign(gtk::Align::Start)
            .wrap(true)
            .build(),
    );
    let banner_actions = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(6)
        .valign(gtk::Align::Center)
        .build();
    let banner_start_btn = gtk::Button::builder()
        .label(i18n::t("macro_guide_start"))
        .css_classes(["suggested-action"])
        .build();
    let banner_skip_btn = gtk::Button::builder()
        .label(i18n::t("macro_guide_skip"))
        .css_classes(["flat"])
        .build();
    banner_actions.append(&banner_start_btn);
    banner_actions.append(&banner_skip_btn);
    guide_banner.append(&banner_icon);
    guide_banner.append(&banner_text);
    guide_banner.append(&banner_actions);
    guide_banner.set_visible(!is_guide_dismissed());
    page.append(&guide_banner);

    {
        let banner_w = guide_banner.downgrade();
        banner_start_btn.connect_clicked(move |btn| {
            open_guide_dialog(btn, 0, Some(banner_w.clone()));
        });
    }
    {
        let banner_w = guide_banner.downgrade();
        banner_skip_btn.connect_clicked(move |_| {
            set_guide_dismissed(true);
            if let Some(banner) = banner_w.upgrade() {
                banner.set_visible(false);
            }
        });
    }

    let state = Rc::new(SharedState {
        config: RefCell::new(MacroConfig::default()),
        actions: RefCell::new(HotkeyActionsConfig::load_from_user_settings()),
        macro_source: RefCell::new("off".to_string()),
        remap_enabled: Cell::new(false),
        layer: Cell::new(0),
        rows: RefCell::new(Vec::with_capacity(MACRO_KEYS_PER_LAYER)),
        keycaps: RefCell::new(Vec::with_capacity(MACRO_KEYS_PER_LAYER)),
        action_btns: RefCell::new(Vec::with_capacity(MACRO_KEYS_PER_LAYER)),
        clear_btns: RefCell::new(Vec::with_capacity(MACRO_KEYS_PER_LAYER)),
        omen_row: RefCell::new(None),
        calc_row: RefCell::new(None),
    });

    let refresh_rows: Rc<dyn Fn()> = {
        let state = state.clone();
        Rc::new(move || {
            let layer = state.layer.get();
            let config = state.config.borrow();
            let actions = state.actions.borrow();

            if let Some(omen_row) = state
                .omen_row
                .borrow()
                .as_ref()
                .and_then(glib::WeakRef::upgrade)
            {
                omen_row.set_subtitle(&action_label(&actions.omen, ActionKeyKind::Omen));
            }
            if let Some(calc_row) = state
                .calc_row
                .borrow()
                .as_ref()
                .and_then(glib::WeakRef::upgrade)
            {
                calc_row.set_subtitle(&action_label(&actions.calc, ActionKeyKind::Calc));
            }

            let rows = state.rows.borrow();
            let keycaps = state.keycaps.borrow();
            let action_btns = state.action_btns.borrow();
            let clear_btns = state.clear_btns.borrow();
            for (idx, row_w) in rows.iter().enumerate() {
                let binding = config
                    .layers
                    .get(layer)
                    .and_then(|layer_bindings| layer_bindings.get(idx));
                let (label, is_custom) = slot_title(layer, idx, binding, &actions);
                if let Some(row) = row_w.upgrade() {
                    row.set_title(&label);
                }
                if let Some(cap) = keycaps.get(idx).and_then(|w| w.upgrade()) {
                    if is_custom {
                        cap.set_css_classes(&["os-macro-keycap", "os-macro-keycap-active"]);
                    } else {
                        cap.set_css_classes(&["os-macro-keycap"]);
                    }
                }
                if let Some(btn) = action_btns.get(idx).and_then(|w| w.upgrade()) {
                    btn.set_visible(layer == 0);
                }
                if let Some(btn) = clear_btns.get(idx).and_then(|w| w.upgrade()) {
                    btn.set_sensitive(is_custom);
                }
            }
        })
    };

    // OMEN Key custom action group — available on all HP OMEN laptops regardless of P1-P6 support.
    let omen_group = adw::PreferencesGroup::builder()
        .title(i18n::t("macro_omen_key_group"))
        .build();
    let omen_row = adw::ActionRow::builder()
        .title(i18n::t("macro_omen_key_title"))
        .subtitle(action_label(
            &state.actions.borrow().omen,
            ActionKeyKind::Omen,
        ))
        .use_markup(false)
        .build();
    omen_row.add_prefix(&row_icon("os-key-symbolic"));
    let omen_action_btn = gtk::Button::builder()
        .label(i18n::t("macro_configure_action"))
        .valign(gtk::Align::Center)
        .build();
    omen_row.add_suffix(&omen_action_btn);
    omen_group.add(&omen_row);
    *state.omen_row.borrow_mut() = Some(omen_row.downgrade());

    let calc_row = adw::ActionRow::builder()
        .title(i18n::t("macro_calc_key_title"))
        .subtitle(action_label(
            &state.actions.borrow().calc,
            ActionKeyKind::Calc,
        ))
        .use_markup(false)
        .build();
    calc_row.add_prefix(&row_icon("os-keyboard-symbolic"));
    let calc_action_btn = gtk::Button::builder()
        .label(i18n::t("macro_configure_action"))
        .valign(gtk::Align::Center)
        .build();
    calc_row.add_suffix(&calc_action_btn);
    omen_group.add(&calc_row);
    *state.calc_row.borrow_mut() = Some(calc_row.downgrade());
    page.append(&omen_group);

    {
        let btn_w = omen_action_btn.downgrade();
        let state_c = state.clone();
        let refresh_c = refresh_rows.clone();
        omen_action_btn.connect_clicked(move |_| {
            let Some(btn) = btn_w.upgrade() else {
                return;
            };
            open_action_dialog(&btn, ActionTarget::Omen, &state_c, &refresh_c);
        });
    }
    {
        let btn_w = calc_action_btn.downgrade();
        let state_c = state.clone();
        let refresh_c = refresh_rows.clone();
        calc_action_btn.connect_clicked(move |_| {
            let Some(btn) = btn_w.upgrade() else {
                return;
            };
            open_action_dialog(&btn, ActionTarget::Calc, &state_c, &refresh_c);
        });
    }

    let editor_container = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .build();
    editor_container.set_visible(false);

    // Lightweight banner shown only when macro keys are enabled temporarily on an unverified board.
    let exp_bar = adw::PreferencesGroup::new();
    let exp_row = adw::ActionRow::builder()
        .title(i18n::t("macro_source_experimental_badge"))
        .subtitle(i18n::t("macro_experimental_bar_sub"))
        .build();
    exp_row.add_prefix(&row_icon("os-warning-symbolic"));
    let exp_submit_content = adw::ButtonContent::builder()
        .icon_name("os-send-symbolic")
        .label(i18n::t("macro_optin_submit"))
        .build();
    let exp_submit_btn = gtk::Button::builder()
        .child(&exp_submit_content)
        .css_classes(["suggested-action"])
        .valign(gtk::Align::Center)
        .build();
    exp_row.add_suffix(&exp_submit_btn);
    exp_bar.add(&exp_row);
    exp_bar.set_visible(false);
    editor_container.append(&exp_bar);

    let layer_bar = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .build();
    let layer_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(0)
        .halign(gtk::Align::Start)
        .css_classes(["curve-pill"])
        .build();
    let mut layer_buttons: Vec<gtk::ToggleButton> = Vec::with_capacity(MACRO_LAYERS);
    for idx in 0..MACRO_LAYERS {
        let label = layer_tab_label(idx);
        let btn = gtk::ToggleButton::builder()
            .label(&label)
            .css_classes(["curve-pill-btn"])
            .active(idx == 0)
            .build();
        if let Some(first) = layer_buttons.first() {
            btn.set_group(Some(first));
        }
        layer_box.append(&btn);
        layer_buttons.push(btn);
    }
    for (idx, btn) in layer_buttons.iter().enumerate() {
        let state_c = state.clone();
        let refresh_c = refresh_rows.clone();
        btn.connect_toggled(move |button| {
            if !button.is_active() {
                return;
            }
            state_c
                .layer
                .set(LAYER_TAB_ORDER[idx.min(MACRO_LAYERS - 1)]);
            refresh_c();
        });
    }
    layer_bar.append(&layer_box);
    editor_container.append(&layer_bar);

    let reset_content = adw::ButtonContent::builder()
        .icon_name("os-undo-symbolic")
        .label(i18n::t("macro_reset_all"))
        .build();
    let reset_btn = gtk::Button::builder()
        .child(&reset_content)
        .css_classes(["flat", "destructive-action"])
        .tooltip_text(i18n::t("macro_reset_all_sub"))
        .valign(gtk::Align::Center)
        .build();

    {
        let reset_w = reset_btn.downgrade();
        let state_c = state.clone();
        let refresh_c = refresh_rows.clone();
        reset_btn.connect_clicked(move |_| {
            let Some(btn) = reset_w.upgrade() else {
                return;
            };
            btn.set_sensitive(false);
            let btn_w = btn.downgrade();
            let state_c = state_c.clone();
            let refresh_c = refresh_c.clone();
            glib::spawn_future_local(async move {
                let res = crate::settings_backup_ui::on_runtime(async {
                    crate::daemon_client::reset_macro_config().await
                })
                .await;
                let msg = match &res {
                    Ok(()) => i18n::t("macro_reset_ok").to_string(),
                    Err(e) => format!("{}: {}", i18n::t("macro_reset_failed"), e),
                };
                if let Some(btn) = btn_w.upgrade() {
                    btn.set_sensitive(true);
                    toast(&btn, &msg);
                }
                if res.is_ok() {
                    let reloaded = crate::settings_backup_ui::on_runtime(async {
                        crate::daemon_client::get_macro_config().await
                    })
                    .await;
                    if let Ok(config) = reloaded {
                        *state_c.config.borrow_mut() = config;
                        refresh_c();
                    }
                }
            });
        });
    }

    let macro_group = adw::PreferencesGroup::builder()
        .title(i18n::t("macro_keys_group"))
        .description(i18n::t("macro_layer_sub"))
        .build();
    macro_group.set_header_suffix(Some(&reset_btn));
    for key_idx in 0..MACRO_KEYS_PER_LAYER {
        let initial_binding = state
            .config
            .borrow()
            .layers
            .first()
            .and_then(|layer_bindings| layer_bindings.get(key_idx))
            .cloned();
        let is_custom = initial_binding
            .as_ref()
            .is_some_and(|b| !matches!(b, MacroBinding::Default));
        let initial_label = initial_binding
            .as_ref()
            .map(|binding| binding_label(binding, key_idx))
            .unwrap_or_default();
        let keycap = gtk::Label::builder()
            .label(format!("P{}", key_idx + 1))
            .css_classes(if is_custom {
                vec!["os-macro-keycap", "os-macro-keycap-active"]
            } else {
                vec!["os-macro-keycap"]
            })
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .build();
        let row = adw::ActionRow::builder()
            .title(&initial_label)
            .use_markup(false)
            .build();
        row.add_prefix(&keycap);
        let record_content = adw::ButtonContent::builder()
            .icon_name("os-record-symbolic")
            .label(i18n::t("macro_record"))
            .build();
        let record_btn = gtk::Button::builder()
            .child(&record_content)
            .valign(gtk::Align::Center)
            .build();
        let action_btn = gtk::Button::builder()
            .label(i18n::t("macro_configure_action"))
            .css_classes(["flat"])
            .valign(gtk::Align::Center)
            .build();
        let clear_btn = gtk::Button::builder()
            .icon_name("os-clear-symbolic")
            .css_classes(["flat"])
            .tooltip_text(i18n::t("macro_clear"))
            .sensitive(is_custom)
            .valign(gtk::Align::Center)
            .build();
        let suffix = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(6)
            .valign(gtk::Align::Center)
            .build();
        suffix.append(&record_btn);
        suffix.append(&action_btn);
        suffix.append(&clear_btn);
        row.add_suffix(&suffix);
        state.rows.borrow_mut().push(row.downgrade());
        state.keycaps.borrow_mut().push(keycap.downgrade());
        state.action_btns.borrow_mut().push(action_btn.downgrade());
        state.clear_btns.borrow_mut().push(clear_btn.downgrade());
        macro_group.add(&row);

        {
            let action_w = action_btn.downgrade();
            let state_c = state.clone();
            let refresh_c = refresh_rows.clone();
            action_btn.connect_clicked(move |_| {
                let Some(btn) = action_w.upgrade() else {
                    return;
                };
                open_action_dialog(&btn, ActionTarget::P(key_idx), &state_c, &refresh_c);
            });
        }

        {
            let record_w = record_btn.downgrade();
            let state_c = state.clone();
            let refresh_c = refresh_rows.clone();
            record_btn.connect_clicked(move |_| {
                let Some(btn) = record_w.upgrade() else {
                    return;
                };
                open_recorder(&btn, key_idx, &state_c, &refresh_c);
            });
        }

        {
            let clear_w = clear_btn.downgrade();
            let state_c = state.clone();
            let refresh_c = refresh_rows.clone();
            clear_btn.connect_clicked(move |_| {
                let Some(btn) = clear_w.upgrade() else {
                    return;
                };
                let layer = state_c.layer.get();
                if layer == 0 {
                    let maybe_next = {
                        let actions = state_c.actions.borrow();
                        if actions
                            .action_for_p_index(key_idx)
                            .is_some_and(HotkeyAction::is_custom_software_action)
                        {
                            let mut next = actions.clone();
                            next.set_action_for_p_index(key_idx, HotkeyAction::Default);
                            Some(next)
                        } else {
                            None
                        }
                    };
                    if let Some(next) = maybe_next {
                        if let Err(e) = next.save_to_user_settings() {
                            let msg = format!("{}: {}", i18n::t("macro_save_failed"), e);
                            toast(&btn, &msg);
                            return;
                        }
                        *state_c.actions.borrow_mut() = next;
                    }
                }
                let candidate = {
                    let mut config = state_c.config.borrow_mut();
                    let Some(slot) = config
                        .layers
                        .get_mut(layer)
                        .and_then(|layer_bindings| layer_bindings.get_mut(key_idx))
                    else {
                        return;
                    };
                    *slot = MacroBinding::Default;
                    config.clone()
                };
                refresh_c();
                let btn_w = btn.downgrade();
                let state_c = state_c.clone();
                let refresh_c = refresh_c.clone();
                glib::spawn_future_local(async move {
                    let res = crate::settings_backup_ui::on_runtime(async move {
                        crate::daemon_client::set_macro_config(&candidate).await
                    })
                    .await;
                    match res {
                        Ok(()) => {
                            if let Some(btn) = btn_w.upgrade() {
                                let msg = i18n::t("macro_cleared")
                                    .replace("{key}", &format!("P{}", key_idx + 1));
                                toast(&btn, &msg);
                            }
                        }
                        Err(e) => {
                            if let Some(btn) = btn_w.upgrade() {
                                let msg = format!("{}: {}", i18n::t("macro_save_failed"), e);
                                toast(&btn, &msg);
                            }
                            let reloaded = crate::settings_backup_ui::on_runtime(async {
                                crate::daemon_client::get_macro_config().await
                            })
                            .await;
                            if let Ok(config) = reloaded {
                                *state_c.config.borrow_mut() = config;
                                refresh_c();
                            }
                        }
                    }
                });
            });
        }
    }
    editor_container.append(&macro_group);
    page.append(&editor_container);

    let unsupported_container = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .build();
    unsupported_container.set_visible(false);

    let detect_group = adw::PreferencesGroup::builder()
        .title(i18n::t("macro_detect_group"))
        .build();

    let detect_row = adw::ActionRow::builder()
        .title(i18n::t("macro_detect_title"))
        .subtitle(i18n::t("macro_detect_loading"))
        .build();
    detect_row.add_prefix(&row_icon("os-computer-symbolic"));
    let recheck_content = adw::ButtonContent::builder()
        .icon_name("os-refresh-symbolic")
        .label(i18n::t("macro_detect_recheck"))
        .build();
    let recheck_btn = gtk::Button::builder()
        .child(&recheck_content)
        .valign(gtk::Align::Center)
        .build();
    detect_row.add_suffix(&recheck_btn);
    detect_group.add(&detect_row);

    let match_row = adw::ActionRow::builder()
        .title(i18n::t("macro_models_group"))
        .subtitle(i18n::t("macro_detect_loading"))
        .build();
    match_row.add_prefix(&row_icon("os-star-symbolic"));
    let match_badge = gtk::Label::builder()
        .label(i18n::t("macro_tier_unknown_badge"))
        .css_classes(["badge-neutral"])
        .valign(gtk::Align::Center)
        .build();
    match_row.add_suffix(&match_badge);
    detect_group.add(&match_row);

    let live_row = adw::ActionRow::builder()
        .title(i18n::t("macro_live_title"))
        .subtitle(i18n::t("macro_live_sub"))
        .build();
    live_row.add_prefix(&row_icon("os-keyboard-symbolic"));
    let live_badge = gtk::Label::builder()
        .label(i18n::t("macro_live_waiting"))
        .css_classes(["badge-neutral"])
        .valign(gtk::Align::Center)
        .build();
    live_row.add_suffix(&live_badge);
    detect_group.add(&live_row);

    unsupported_container.append(&detect_group);

    let optin_group = adw::PreferencesGroup::builder()
        .title(i18n::t("macro_optin_title"))
        .description(i18n::t("macro_optin_sub"))
        .build();

    let macro_hw_row = adw::SwitchRow::builder()
        .title(i18n::t("macro_hw_toggle_title"))
        .subtitle(i18n::t("macro_hw_toggle_sub"))
        .visible(false)
        .build();
    macro_hw_row.add_prefix(&row_icon("os-keyboard-symbolic"));
    optin_group.add(&macro_hw_row);

    let macro_remap_row = adw::SwitchRow::builder()
        .title(i18n::t("macro_remap_toggle_title"))
        .subtitle(i18n::t("macro_remap_toggle_sub"))
        .visible(false)
        .build();
    macro_remap_row.add_prefix(&row_icon("os-warning-symbolic"));
    optin_group.add(&macro_remap_row);

    let optin_row = adw::ActionRow::builder()
        .title(i18n::t("macro_optin_title"))
        .build();
    optin_row.add_prefix(&row_icon("os-terminal-symbolic"));
    let optin_actions = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(6)
        .valign(gtk::Align::Center)
        .build();
    let copy_content = adw::ButtonContent::builder()
        .icon_name("os-copy-symbolic")
        .label(i18n::t("macro_optin_copy"))
        .build();
    let copy_btn = gtk::Button::builder()
        .child(&copy_content)
        .valign(gtk::Align::Center)
        .build();
    let submit_content = adw::ButtonContent::builder()
        .icon_name("os-send-symbolic")
        .label(i18n::t("macro_optin_submit"))
        .build();
    let submit_btn = gtk::Button::builder()
        .child(&submit_content)
        .css_classes(["suggested-action"])
        .valign(gtk::Align::Center)
        .build();
    optin_actions.append(&copy_btn);
    optin_actions.append(&submit_btn);
    optin_row.add_suffix(&optin_actions);
    optin_group.add(&optin_row);

    let cmd_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .css_classes(["os-macro-cmd-box"])
        .margin_top(8)
        .build();
    let cmd_label = gtk::Label::builder()
        .label(MACRO_OPTIN_CMD)
        .css_classes(["os-mono", "dim-label"])
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .selectable(true)
        .xalign(0.0)
        .halign(gtk::Align::Start)
        .hexpand(true)
        .build();
    cmd_box.append(&cmd_label);

    let legacy_expander = adw::ExpanderRow::builder()
        .title(i18n::t("macro_optin_legacy_title"))
        .expanded(false)
        .visible(false)
        .build();
    legacy_expander.add_prefix(&row_icon("os-terminal-symbolic"));
    let legacy_row = adw::ActionRow::builder()
        .title(MACRO_OPTIN_CMD)
        .use_markup(false)
        .css_classes(["os-mono"])
        .build();
    let legacy_copy_btn = gtk::Button::builder()
        .icon_name("os-copy-symbolic")
        .tooltip_text(i18n::t("macro_optin_copy"))
        .valign(gtk::Align::Center)
        .build();
    legacy_row.add_suffix(&legacy_copy_btn);
    legacy_expander.add_row(&legacy_row);
    optin_group.add(&legacy_expander);

    legacy_copy_btn.connect_clicked(move |button| {
        if let Some(display) = gdk::Display::default() {
            display.clipboard().set_text(MACRO_OPTIN_CMD);
            toast(button, i18n::t("macro_optin_copied"));
        }
    });

    unsupported_container.append(&optin_group);
    unsupported_container.append(&cmd_box);
    page.append(&unsupported_container);

    let (models_group, models_expander) = build_models_group(false);
    page.append(&models_group);

    copy_btn.connect_clicked(move |button| {
        if let Some(display) = gdk::Display::default() {
            display.clipboard().set_text(MACRO_OPTIN_CMD);
            toast(button, i18n::t("macro_optin_copied"));
        }
    });

    let support_state = Rc::new(Cell::new(false));
    let live_started = Rc::new(Cell::new(false));

    {
        let support_c = support_state.clone();
        let banner_w = guide_banner.downgrade();
        guide_btn.connect_clicked(move |btn| {
            let initial_step = if support_c.get() { 0 } else { 3 };
            open_guide_dialog(btn, initial_step, Some(banner_w.clone()));
        });
    }

    let update_detect_rows: Rc<dyn Fn(&HardwareSnapshot)> = {
        let detect_row_w = detect_row.downgrade();
        let match_row_w = match_row.downgrade();
        let match_badge_w = match_badge.downgrade();
        Rc::new(move |snap: &HardwareSnapshot| {
            if let Some(row) = detect_row_w.upgrade() {
                row.set_subtitle(&glib::markup_escape_text(&detect_subtitle(snap)));
            }
            let tier = classify_hardware(&snap.board_name, &snap.product_name);
            let (badge_text, badge_css) = match_tier_badge(tier);
            if let Some(row) = match_row_w.upgrade() {
                row.set_subtitle(&glib::markup_escape_text(&match_tier_hint(snap, tier)));
            }
            if let Some(badge) = match_badge_w.upgrade() {
                badge.set_label(badge_text);
                badge.set_css_classes(&[badge_css]);
            }
        })
    };

    let load_config: Rc<dyn Fn()> = {
        let page_w = page.downgrade();
        let state_c = state.clone();
        let refresh_c = refresh_rows.clone();
        Rc::new(move || {
            let page_w = page_w.clone();
            let state_c = state_c.clone();
            let refresh_c = refresh_c.clone();
            glib::spawn_future_local(async move {
                let loaded = crate::settings_backup_ui::on_runtime(async {
                    crate::daemon_client::get_macro_config().await
                })
                .await;
                match loaded {
                    Ok(config) => {
                        *state_c.config.borrow_mut() = config;
                        refresh_c();
                    }
                    Err(e) => {
                        if let Some(page) = page_w.upgrade() {
                            let msg = format!("{}: {}", i18n::t("macro_load_failed"), e);
                            toast(&page, &msg);
                        }
                    }
                }
            });
        })
    };

    let apply_source_ui = {
        let exp_badge_w = exp_header_badge.downgrade();
        let exp_badge_label_w = exp_header_badge_label.downgrade();
        let header_badge_w = header_badge.downgrade();
        let exp_bar_w = exp_bar.downgrade();
        let state_c = state.clone();
        Rc::new(move |source: &str, remap: bool, board_name: &str| {
            *state_c.macro_source.borrow_mut() = source.to_string();
            state_c.remap_enabled.set(remap);
            let (label_key, tooltip_key) = match source {
                "experimental" => (
                    "macro_source_experimental_badge",
                    "macro_source_experimental_tooltip",
                ),
                _ => ("macro_experimental_badge", "macro_experimental_tooltip"),
            };
            if let Some(exp_label) = exp_badge_label_w.upgrade() {
                exp_label.set_label(i18n::t(label_key));
            }
            if let Some(exp_badge) = exp_badge_w.upgrade() {
                exp_badge.set_tooltip_text(Some(i18n::t(tooltip_key)));
                exp_badge.set_css_classes(&["badge-warn", "macro-exp-badge"]);
            }
            if let Some(badge) = header_badge_w.upgrade() {
                if source == "verified" {
                    let (label, tooltip) = verified_header_badge_text(board_name);
                    badge.set_label(&label);
                    badge.set_tooltip_text(Some(&tooltip));
                    badge.set_css_classes(&["badge-ok"]);
                    badge.set_visible(true);
                } else {
                    badge.set_visible(false);
                }
            }
            if let Some(bar) = exp_bar_w.upgrade() {
                bar.set_visible(source == "experimental");
            }
        })
    };

    let open_report: Rc<dyn Fn(&gtk::Button)> = {
        let support_c = support_state.clone();
        let state_c = state.clone();
        Rc::new(move |btn: &gtk::Button| {
            let snap = hardware_snapshot();
            let present = i18n::t("macro_detect_present");
            let missing = i18n::t("macro_detect_missing");
            let table_label = if snap.macro_table { present } else { missing };
            let hwdb_label = if snap.hwdb { present } else { missing };
            let binding_count = state_c
                .config
                .borrow()
                .layers
                .iter()
                .flatten()
                .filter(|binding| !matches!(binding, MacroBinding::Default))
                .count();
            let source = state_c.macro_source.borrow().clone();
            let remap = state_c.remap_enabled.get() || hwdb_has_board_remap(&snap.board_name);
            let (title, body) = crate::debug_center::build_macro_hardware_report(
                &snap.board_name,
                &snap.product_name,
                &snap.bios_version,
                support_c.get(),
                table_label,
                hwdb_label,
                binding_count,
                &source,
                remap,
            );
            if crate::debug_center::launch_github_issue(&title, &body) {
                toast(btn, i18n::t("macro_optin_report_opened"));
            }
        })
    };

    {
        let submit_w = submit_btn.downgrade();
        let report_c = open_report.clone();
        submit_btn.connect_clicked(move |_| {
            if let Some(btn) = submit_w.upgrade() {
                report_c(&btn);
            }
        });
    }

    {
        let exp_submit_w = exp_submit_btn.downgrade();
        let report_c = open_report.clone();
        exp_submit_btn.connect_clicked(move |_| {
            if let Some(btn) = exp_submit_w.upgrade() {
                report_c(&btn);
            }
        });
    }

    let suppress_hw_toggle = Rc::new(Cell::new(true));
    {
        let suppress_cb = suppress_hw_toggle.clone();
        let remap_w = macro_remap_row.downgrade();
        let editor_w = editor_container.downgrade();
        let unsupported_w = unsupported_container.downgrade();
        let models_exp_w = models_expander.downgrade();
        let support_c = support_state.clone();
        let apply_src_c = apply_source_ui.clone();
        let load_c = load_config.clone();
        macro_hw_row.connect_active_notify(move |row| {
            if suppress_cb.get() || !row.is_active() {
                return;
            }
            let remap = remap_w.upgrade().is_some_and(|r| r.is_active());
            row.set_sensitive(false);
            let row_w = row.downgrade();
            let suppress_done = suppress_cb.clone();
            let editor_w2 = editor_w.clone();
            let unsupported_w2 = unsupported_w.clone();
            let models_exp_w2 = models_exp_w.clone();
            let support_c2 = support_c.clone();
            let apply_src_c2 = apply_src_c.clone();
            let load_c2 = load_c.clone();
            glib::spawn_future_local(async move {
                let res = crate::settings_backup_ui::on_runtime(async move {
                    crate::daemon_client::set_macro_enabled(true, remap).await
                })
                .await;
                match res {
                    Ok(()) => {
                        let (source, board_name) = crate::settings_backup_ui::on_runtime(async {
                            Ok::<(String, String), String>((
                                crate::daemon_client::get_macro_source().await,
                                read_dmi_field("/sys/class/dmi/id/board_name"),
                            ))
                        })
                        .await
                        .unwrap_or_else(|_| ("experimental".to_string(), String::new()));
                        support_c2.set(true);
                        apply_src_c2(&source, remap, &board_name);
                        if let Some(exp) = models_exp_w2.upgrade() {
                            exp.set_expanded(false);
                        }
                        if let Some(editor) = editor_w2.upgrade() {
                            editor.set_visible(true);
                        }
                        if let Some(unsupported) = unsupported_w2.upgrade() {
                            unsupported.set_visible(false);
                        }
                        load_c2();
                        if let Some(row) = row_w.upgrade() {
                            row.set_sensitive(true);
                            toast(&row, i18n::t("macro_hw_toggle_enabled_toast"));
                        }
                    }
                    Err(e) => {
                        if let Some(row) = row_w.upgrade() {
                            suppress_done.set(true);
                            row.set_active(false);
                            suppress_done.set(false);
                            row.set_sensitive(true);
                            let msg = format!("{}: {}", i18n::t("macro_hw_toggle_failed"), e);
                            toast(&row, &msg);
                        }
                    }
                }
            });
        });
    }

    let refresh_support: Rc<dyn Fn(bool)> = {
        let recheck_w = recheck_btn.downgrade();
        let editor_w = editor_container.downgrade();
        let unsupported_w = unsupported_container.downgrade();
        let models_exp_w = models_expander.downgrade();
        let hw_row_w = macro_hw_row.downgrade();
        let remap_row_w = macro_remap_row.downgrade();
        let copy_btn_w = copy_btn.downgrade();
        let cmd_box_w = cmd_box.downgrade();
        let legacy_exp_w = legacy_expander.downgrade();
        let suppress_c = suppress_hw_toggle.clone();
        let update_detect_c = update_detect_rows.clone();
        let apply_src_c = apply_source_ui.clone();
        let live_badge_w = live_badge.downgrade();
        let support_c = support_state.clone();
        let live_started_c = live_started.clone();
        let load_c = load_config.clone();
        Rc::new(move |from_recheck: bool| {
            let recheck_w = recheck_w.clone();
            let editor_w = editor_w.clone();
            let unsupported_w = unsupported_w.clone();
            let models_exp_w = models_exp_w.clone();
            let hw_row_w = hw_row_w.clone();
            let remap_row_w = remap_row_w.clone();
            let copy_btn_w = copy_btn_w.clone();
            let cmd_box_w = cmd_box_w.clone();
            let legacy_exp_w = legacy_exp_w.clone();
            let suppress_c = suppress_c.clone();
            let update_detect_c = update_detect_c.clone();
            let apply_src_c = apply_src_c.clone();
            let live_badge_w = live_badge_w.clone();
            let support_c = support_c.clone();
            let live_started_c = live_started_c.clone();
            let load_c = load_c.clone();
            glib::spawn_future_local(async move {
                let (supported, toggle_avail, source) =
                    crate::settings_backup_ui::on_runtime(async {
                        let sup = crate::daemon_client::get_macro_supported().await;
                        let avail = crate::daemon_client::get_macro_toggle_available().await;
                        let src = crate::daemon_client::get_macro_source().await;
                        Ok::<(bool, bool, String), String>((sup, avail, src))
                    })
                    .await
                    .unwrap_or((false, false, "off".to_string()));
                let snap = hardware_snapshot();
                let remap = hwdb_has_board_remap(&snap.board_name);
                support_c.set(supported);
                apply_src_c(&source, remap, &snap.board_name);
                update_detect_c(&snap);

                if let Some(hw_row) = hw_row_w.upgrade() {
                    suppress_c.set(true);
                    hw_row.set_active(supported);
                    hw_row.set_visible(toggle_avail && !supported);
                    suppress_c.set(false);
                }
                if let Some(remap_row) = remap_row_w.upgrade() {
                    remap_row.set_visible(toggle_avail && !supported);
                    remap_row.set_active(remap);
                }
                if let Some(copy) = copy_btn_w.upgrade() {
                    copy.set_visible(!toggle_avail);
                }
                if let Some(box_w) = cmd_box_w.upgrade() {
                    box_w.set_visible(!toggle_avail);
                }
                if let Some(legacy) = legacy_exp_w.upgrade() {
                    legacy.set_visible(toggle_avail);
                }
                if let Some(exp) = models_exp_w.upgrade() {
                    exp.set_expanded(!supported);
                }

                if supported {
                    if let Some(editor) = editor_w.upgrade() {
                        editor.set_visible(true);
                    }
                    if let Some(unsupported) = unsupported_w.upgrade() {
                        unsupported.set_visible(false);
                    }
                    load_c();
                    if from_recheck {
                        if let Some(btn) = recheck_w.upgrade() {
                            btn.set_sensitive(true);
                            toast(&btn, i18n::t("macro_detect_ok_toast"));
                        }
                    }
                } else {
                    if let Some(editor) = editor_w.upgrade() {
                        editor.set_visible(false);
                    }
                    if let Some(unsupported) = unsupported_w.upgrade() {
                        unsupported.set_visible(true);
                    }
                    if !live_started_c.replace(true) {
                        start_live_listener(live_badge_w.clone());
                    }
                    if from_recheck {
                        if let Some(btn) = recheck_w.upgrade() {
                            btn.set_sensitive(true);
                            toast(&btn, i18n::t("macro_detect_still_unsupported"));
                        }
                    }
                }
            });
        })
    };

    {
        let refresh_c = refresh_support.clone();
        recheck_btn.connect_clicked(move |button| {
            button.set_sensitive(false);
            refresh_c(true);
        });
    }

    refresh_support(false);

    page
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActionTarget {
    Omen,
    Calc,
    P(usize),
}

impl ActionTarget {
    fn label(self) -> String {
        match self {
            Self::Omen => i18n::t("macro_omen_key_title").to_string(),
            Self::Calc => i18n::t("macro_calc_key_title").to_string(),
            Self::P(idx) => format!("P{}", idx + 1),
        }
    }

    fn kind(self) -> ActionKeyKind {
        match self {
            Self::Omen => ActionKeyKind::Omen,
            Self::Calc => ActionKeyKind::Calc,
            Self::P(_) => ActionKeyKind::PKey,
        }
    }
}

fn open_action_dialog(
    anchor: &impl IsA<gtk::Widget>,
    target: ActionTarget,
    state: &Rc<SharedState>,
    refresh: &Rc<dyn Fn()>,
) {
    let parent = anchor.root().and_then(|r| r.downcast::<gtk::Window>().ok());
    let title = match target {
        ActionTarget::Calc => i18n::t("macro_calc_dialog_title").to_string(),
        _ => i18n::t("macro_action_dialog_title").replace("{key}", &target.label()),
    };

    let dialog = gtk::Window::builder()
        .title(&title)
        .modal(true)
        .default_width(480)
        .resizable(false)
        .build();
    if let Some(parent_win) = parent.as_ref() {
        dialog.set_transient_for(Some(parent_win));
    }

    let current = {
        let actions = state.actions.borrow();
        match target {
            ActionTarget::Omen => actions.omen.clone(),
            ActionTarget::Calc => actions.calc.clone(),
            ActionTarget::P(idx) => actions.action_for_p_index(idx).cloned().unwrap_or_default(),
        }
    };

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());

    let body = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .build();

    let group = adw::PreferencesGroup::new();
    let default_option = match target.kind() {
        ActionKeyKind::Omen => i18n::t("macro_action_default_omen"),
        ActionKeyKind::Calc => i18n::t("macro_action_default_calc"),
        ActionKeyKind::PKey => i18n::t("macro_action_default_pkey"),
    };
    let options = gtk::StringList::new(&[
        default_option,
        i18n::t("macro_action_open_gui"),
        i18n::t("macro_action_toggle_overlay"),
        i18n::t("macro_action_cycle_power"),
        i18n::t("macro_action_open_calculator"),
        i18n::t("macro_action_run_command"),
        i18n::t("macro_action_disabled"),
    ]);
    let initial_selected: u32 = match &current {
        HotkeyAction::Default => 0,
        HotkeyAction::OpenGui => 1,
        HotkeyAction::ToggleOverlay => 2,
        HotkeyAction::CyclePowerProfile => 3,
        HotkeyAction::OpenCalculator => 4,
        HotkeyAction::RunCommand { .. } => 5,
        HotkeyAction::Disabled => 6,
    };

    let type_row = adw::ComboRow::builder()
        .title(i18n::t("macro_action_type_title"))
        .model(&options)
        .selected(initial_selected)
        .build();
    group.add(&type_row);

    let cmd_row = adw::EntryRow::builder()
        .title(i18n::t("macro_action_cmd_title"))
        .visible(initial_selected == 5)
        .build();
    if let HotkeyAction::RunCommand { command } = &current {
        cmd_row.set_text(command);
    }
    group.add(&cmd_row);
    body.append(&group);

    let hint_text = match target {
        ActionTarget::Omen => i18n::t("macro_action_cmd_hint").to_string(),
        ActionTarget::Calc => {
            let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
            let detected = omen_types::hotkey_actions::detect_installed_calculator();
            format!(
                "{}\n{}",
                desktop_calc_hint(&desktop, detected),
                i18n::t("macro_action_cmd_hint")
            )
        }
        ActionTarget::P(_) => format!(
            "{}\n{}",
            i18n::t("macro_action_cmd_hint"),
            i18n::t("macro_action_pkey_hint")
        ),
    };
    let hint_lbl = gtk::Label::builder()
        .label(&hint_text)
        .wrap(true)
        .xalign(0.0)
        .css_classes(["dim-label", "caption"])
        .build();
    body.append(&hint_lbl);

    let err_lbl = gtk::Label::builder()
        .wrap(true)
        .xalign(0.0)
        .visible(false)
        .css_classes(["error"])
        .build();
    body.append(&err_lbl);

    let btn_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .halign(gtk::Align::End)
        .margin_top(4)
        .build();
    let cancel_btn = gtk::Button::builder()
        .label(i18n::t("macro_cancel"))
        .build();
    let save_btn = gtk::Button::builder()
        .label(i18n::t("macro_save"))
        .css_classes(["suggested-action"])
        .build();
    btn_box.append(&cancel_btn);
    btn_box.append(&save_btn);
    body.append(&btn_box);
    toolbar.set_content(Some(&body));
    dialog.set_child(Some(&toolbar));

    {
        let cmd_w = cmd_row.downgrade();
        let err_w = err_lbl.downgrade();
        type_row.connect_selected_notify(move |combo| {
            if let Some(cmd) = cmd_w.upgrade() {
                cmd.set_visible(combo.selected() == 5);
            }
            if let Some(err) = err_w.upgrade() {
                err.set_visible(false);
            }
        });
    }

    {
        let dialog_w = dialog.downgrade();
        cancel_btn.connect_clicked(move |_| {
            if let Some(d) = dialog_w.upgrade() {
                d.close();
            }
        });
    }

    {
        let dialog_w = dialog.downgrade();
        let type_w = type_row.downgrade();
        let cmd_w = cmd_row.downgrade();
        let err_w = err_lbl.downgrade();
        let anchor_w = anchor.downgrade();
        let state_c = state.clone();
        let refresh_c = refresh.clone();
        save_btn.connect_clicked(move |_| {
            let Some(combo) = type_w.upgrade() else {
                return;
            };
            let new_action = match combo.selected() {
                0 => HotkeyAction::Default,
                1 => HotkeyAction::OpenGui,
                2 => HotkeyAction::ToggleOverlay,
                3 => HotkeyAction::CyclePowerProfile,
                4 => HotkeyAction::OpenCalculator,
                5 => {
                    let cmd = cmd_w
                        .upgrade()
                        .map(|e| e.text().to_string())
                        .unwrap_or_default();
                    HotkeyAction::RunCommand {
                        command: cmd.trim().to_string(),
                    }
                }
                _ => HotkeyAction::Disabled,
            };

            if let Err(e) = new_action.validate() {
                if let Some(err) = err_w.upgrade() {
                    err.set_label(&e);
                    err.set_visible(true);
                }
                return;
            }

            {
                let candidate = {
                    let actions = state_c.actions.borrow();
                    let mut candidate = actions.clone();
                    match target {
                        ActionTarget::Omen => candidate.omen = new_action.clone(),
                        ActionTarget::Calc => candidate.calc = new_action.clone(),
                        ActionTarget::P(idx) => {
                            candidate.set_action_for_p_index(idx, new_action.clone());
                        }
                    }
                    candidate
                };
                if let Err(e) = candidate.save_to_user_settings() {
                    if let Some(err) = err_w.upgrade() {
                        err.set_label(&format!("{}: {}", i18n::t("macro_action_save_failed"), e));
                        err.set_visible(true);
                    }
                    return;
                }
                *state_c.actions.borrow_mut() = candidate;
            }

            let maybe_reset_hw = match target {
                ActionTarget::P(idx) if new_action.is_custom_software_action() => {
                    let mut cfg = state_c.config.borrow_mut();
                    let needs_reset = cfg
                        .layers
                        .first()
                        .and_then(|l| l.get(idx))
                        .is_some_and(|b| !matches!(b, MacroBinding::Default));
                    if needs_reset {
                        if let Some(slot) = cfg.layers.first_mut().and_then(|l| l.get_mut(idx)) {
                            *slot = MacroBinding::Default;
                        }
                        Some(cfg.clone())
                    } else {
                        None
                    }
                }
                _ => None,
            };

            refresh_c();

            if let Some(candidate) = maybe_reset_hw {
                let anchor_w2 = anchor_w.clone();
                let dialog_w2 = dialog_w.clone();
                glib::spawn_future_local(async move {
                    let _ = crate::settings_backup_ui::on_runtime(async move {
                        crate::daemon_client::set_macro_config(&candidate).await
                    })
                    .await;
                    if let Some(anchor) = anchor_w2.upgrade() {
                        let msg = i18n::t("macro_action_saved").replace("{key}", &target.label());
                        toast(&anchor, &msg);
                    }
                    if let Some(d) = dialog_w2.upgrade() {
                        d.close();
                    }
                });
            } else {
                if let Some(anchor) = anchor_w.upgrade() {
                    let msg = i18n::t("macro_action_saved").replace("{key}", &target.label());
                    toast(&anchor, &msg);
                }
                if let Some(d) = dialog_w.upgrade() {
                    d.close();
                }
            }
        });
    }

    dialog.present();
}

fn open_recorder(
    anchor: &impl IsA<gtk::Widget>,
    key_idx: usize,
    state: &Rc<SharedState>,
    refresh: &Rc<dyn Fn()>,
) {
    let layer = state.layer.get();
    let current = state
        .config
        .borrow()
        .layers
        .get(layer)
        .and_then(|layer_bindings| layer_bindings.get(key_idx))
        .map(|binding| binding_label(binding, key_idx))
        .unwrap_or_default();

    let dialog = gtk::Window::builder()
        .title(i18n::t("macro_recorder_title"))
        .modal(true)
        .default_width(460)
        .build();
    let parent = anchor
        .root()
        .and_then(|root| root.downcast::<gtk::Window>().ok());
    if let Some(parent) = parent.as_ref() {
        dialog.set_transient_for(Some(parent));
    }

    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(20)
        .margin_bottom(20)
        .margin_start(20)
        .margin_end(20)
        .hexpand(true)
        .build();
    content.append(
        &gtk::Label::builder()
            .label(format!(
                "P{} · {}",
                key_idx + 1,
                i18n::t("macro_recorder_title")
            ))
            .css_classes(["title-3"])
            .halign(gtk::Align::Start)
            .wrap(true)
            .max_width_chars(50)
            .build(),
    );

    let mode_box = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(0)
        .halign(gtk::Align::Center)
        .hexpand(true)
        .css_classes(["linked"])
        .build();
    let shortcut_btn = gtk::ToggleButton::builder()
        .label(i18n::t("macro_mode_shortcut"))
        .active(true)
        .build();
    let sequence_btn = gtk::ToggleButton::builder()
        .label(i18n::t("macro_mode_sequence"))
        .build();
    sequence_btn.set_group(Some(&shortcut_btn));
    mode_box.append(&shortcut_btn);
    mode_box.append(&sequence_btn);
    content.append(&mode_box);

    let modifier_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(6)
        .halign(gtk::Align::Center)
        .hexpand(true)
        .margin_top(4)
        .build();
    let modifier_buttons = ["Ctrl", "Shift", "Alt", "Super"];
    let mut modifier_toggles: Vec<gtk::ToggleButton> = Vec::with_capacity(modifier_buttons.len());
    for label in modifier_buttons {
        let toggle = gtk::ToggleButton::builder().label(label).build();
        modifier_row.append(&toggle);
        modifier_toggles.push(toggle);
    }
    content.append(&modifier_row);

    let quick_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .halign(gtk::Align::Center)
        .hexpand(true)
        .margin_top(4)
        .build();
    let quick_label = gtk::Label::builder()
        .label(i18n::t("macro_quick_special_label"))
        .css_classes(["dim-label"])
        .build();
    let special_options = [
        i18n::t("macro_quick_special_placeholder"),
        "Pause",
        "PrintScreen",
        "Play/Pause",
        "Mute",
        "Vol Up",
        "Vol Down",
        "Prev",
        "Next",
        "Up",
        "Down",
        "Left",
        "Right",
    ];
    let special_model = gtk::StringList::new(&special_options);
    let special_dropdown = gtk::DropDown::builder()
        .model(&special_model)
        .valign(gtk::Align::Center)
        .hexpand(true)
        .build();
    special_dropdown.set_selected(0);
    quick_row.append(&quick_label);
    quick_row.append(&special_dropdown);
    content.append(&quick_row);

    let preview_label = gtk::Label::builder()
        .label(&current)
        .css_classes(["title-2"])
        .wrap(true)
        .max_width_chars(50)
        .hexpand(true)
        .build();
    content.append(&preview_label);

    content.append(
        &gtk::Label::builder()
            .label(i18n::t("macro_recorder_hint"))
            .css_classes(["caption", "dim-label"])
            .wrap(true)
            .max_width_chars(50)
            .hexpand(true)
            .build(),
    );

    let error_label = gtk::Label::builder()
        .label("")
        .css_classes(["error"])
        .wrap(true)
        .max_width_chars(50)
        .hexpand(true)
        .visible(false)
        .halign(gtk::Align::Start)
        .build();
    content.append(&error_label);

    let buttons = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(8)
        .halign(gtk::Align::Center)
        .hexpand(true)
        .margin_top(6)
        .build();
    let start_btn = gtk::Button::builder()
        .label(i18n::t("macro_start_recording"))
        .build();
    let save_btn = markup_button(i18n::t("macro_save_apply"));
    let cancel_btn = gtk::Button::builder().label(i18n::t("cancel")).build();
    buttons.append(&start_btn);
    buttons.append(&save_btn);
    buttons.append(&cancel_btn);
    content.append(&buttons);

    dialog.set_child(Some(&content));
    content.set_focusable(true);

    let rec = Rc::new(RecorderState {
        mode: Cell::new(RecorderMode::Shortcut),
        recording: Cell::new(false),
        shortcut_keys: RefCell::new(Vec::new()),
        sequence_steps: RefCell::new(Vec::new()),
        manual_modifiers: Cell::new(ManualModifiers::default()),
        captured_modifiers: Cell::new(gdk::ModifierType::empty()),
        captured_key: RefCell::new(None),
    });

    for (mode, btn) in [
        (RecorderMode::Shortcut, &shortcut_btn),
        (RecorderMode::Sequence, &sequence_btn),
    ] {
        let rec_c = rec.clone();
        let preview_w = preview_label.downgrade();
        let start_w = start_btn.downgrade();
        let error_w = error_label.downgrade();
        let modifier_row_w = modifier_row.downgrade();
        let quick_row_w = quick_row.downgrade();
        let special_dd_w = special_dropdown.downgrade();
        let dialog_w = dialog.downgrade();
        let current = current.clone();
        btn.connect_toggled(move |button| {
            if !button.is_active() {
                return;
            }
            rec_c.mode.set(mode);
            rec_c.recording.set(false);
            rec_c.shortcut_keys.borrow_mut().clear();
            rec_c.sequence_steps.borrow_mut().clear();
            rec_c.captured_key.borrow_mut().take();
            rec_c.captured_modifiers.set(gdk::ModifierType::empty());
            if let Some(dialog) = dialog_w.upgrade() {
                restore_system_shortcuts(&dialog);
            }
            if let Some(row) = modifier_row_w.upgrade() {
                row.set_visible(mode == RecorderMode::Shortcut);
            }
            if let Some(row) = quick_row_w.upgrade() {
                row.set_visible(mode == RecorderMode::Shortcut);
            }
            if let Some(dropdown) = special_dd_w.upgrade() {
                dropdown.set_selected(0);
            }
            if let Some(preview) = preview_w.upgrade() {
                preview.set_text(&current);
            }
            if let Some(start) = start_w.upgrade() {
                start.set_label(i18n::t("macro_start_recording"));
            }
            if let Some(error) = error_w.upgrade() {
                error.set_visible(false);
            }
        });
    }

    for (idx, toggle) in modifier_toggles.iter().enumerate() {
        let rec_c = rec.clone();
        let preview_w = preview_label.downgrade();
        let current = current.clone();
        toggle.connect_toggled(move |button| {
            let mut manual = rec_c.manual_modifiers.get();
            manual.set(idx, button.is_active());
            rec_c.manual_modifiers.set(manual);
            let Some(preview) = preview_w.upgrade() else {
                return;
            };
            let captured = rec_c.captured_key.borrow().clone();
            if let Some(key) = captured {
                let flags = merged_modifier_flags(rec_c.captured_modifiers.get(), manual, None);
                let keys = shortcut_keys_from_flags(flags, key);
                preview.set_text(&format_shortcut_keys(&keys));
                *rec_c.shortcut_keys.borrow_mut() = keys;
            } else if manual.is_empty() && !rec_c.recording.get() {
                preview.set_text(&current);
            } else {
                preview.set_text(&modifier_preview(gdk::ModifierType::empty(), manual, None));
            }
        });
    }

    {
        let rec_c = rec.clone();
        let preview_w = preview_label.downgrade();
        let error_w = error_label.downgrade();
        let start_w = start_btn.downgrade();
        let dialog_w = dialog.downgrade();
        special_dropdown.connect_selected_notify(move |dropdown| {
            let Some(key) = quick_special_key(dropdown.selected()) else {
                return;
            };
            let Some(preview) = preview_w.upgrade() else {
                return;
            };
            let key = key.to_string();
            let flags = merged_modifier_flags(
                gdk::ModifierType::empty(),
                rec_c.manual_modifiers.get(),
                None,
            );
            let keys = shortcut_keys_from_flags(flags, key.clone());
            preview.set_text(&format_shortcut_keys(&keys));
            *rec_c.shortcut_keys.borrow_mut() = keys;
            rec_c.captured_modifiers.set(gdk::ModifierType::empty());
            *rec_c.captured_key.borrow_mut() = Some(key);
            rec_c.recording.set(false);
            if let Some(error) = error_w.upgrade() {
                error.set_visible(false);
            }
            if let Some(start) = start_w.upgrade() {
                start.set_label(i18n::t("macro_start_recording"));
            }
            if let Some(dialog) = dialog_w.upgrade() {
                restore_system_shortcuts(&dialog);
            }
        });
    }

    {
        let rec_c = rec.clone();
        let start_w = start_btn.downgrade();
        let preview_w = preview_label.downgrade();
        let error_w = error_label.downgrade();
        let content_w = content.downgrade();
        let dialog_w = dialog.downgrade();
        let special_dd_w = special_dropdown.downgrade();
        start_btn.connect_clicked(move |_| {
            let Some(btn) = start_w.upgrade() else {
                return;
            };
            let Some(preview) = preview_w.upgrade() else {
                return;
            };
            let Some(error) = error_w.upgrade() else {
                return;
            };
            if rec_c.recording.get() {
                rec_c.recording.set(false);
                btn.set_label(i18n::t("macro_start_recording"));
                if let Some(dialog) = dialog_w.upgrade() {
                    restore_system_shortcuts(&dialog);
                }
                return;
            }
            rec_c.recording.set(true);
            rec_c.shortcut_keys.borrow_mut().clear();
            rec_c.sequence_steps.borrow_mut().clear();
            rec_c.captured_key.borrow_mut().take();
            rec_c.captured_modifiers.set(gdk::ModifierType::empty());
            if let Some(dropdown) = special_dd_w.upgrade() {
                dropdown.set_selected(0);
            }
            preview.set_text(&modifier_preview(
                gdk::ModifierType::empty(),
                rec_c.manual_modifiers.get(),
                None,
            ));
            error.set_visible(false);
            btn.set_label(i18n::t("macro_stop_recording"));
            if let Some(dialog) = dialog_w.upgrade() {
                inhibit_system_shortcuts(&dialog);
            }
            if let Some(content) = content_w.upgrade() {
                let _ = content.grab_focus();
            }
        });
    }

    let controller = gtk::EventControllerKey::new();
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let dialog_w = dialog.downgrade();
        let preview_w = preview_label.downgrade();
        let error_w = error_label.downgrade();
        let start_w = start_btn.downgrade();
        let rec_c = rec.clone();
        controller.connect_key_pressed(move |_, keyval, keycode, modifiers| {
            if !rec_c.recording.get() {
                if keyval == gdk::Key::Escape {
                    if let Some(dialog) = dialog_w.upgrade() {
                        dialog.close();
                    }
                    return glib::Propagation::Stop;
                }
                return glib::Propagation::Proceed;
            }
            let Some(preview) = preview_w.upgrade() else {
                return glib::Propagation::Stop;
            };
            let Some(error) = error_w.upgrade() else {
                return glib::Propagation::Stop;
            };
            error.set_visible(false);

            match rec_c.mode.get() {
                RecorderMode::Shortcut => {
                    if is_modifier_key(keyval) {
                        preview.set_text(&modifier_preview(
                            modifiers,
                            rec_c.manual_modifiers.get(),
                            Some(keyval),
                        ));
                        return glib::Propagation::Stop;
                    }
                    let Some(key) = resolve_recorded_key(keyval, keycode) else {
                        error.set_label(i18n::t("macro_unsupported_key"));
                        error.set_visible(true);
                        return glib::Propagation::Stop;
                    };
                    let flags =
                        merged_modifier_flags(modifiers, rec_c.manual_modifiers.get(), None);
                    let keys = shortcut_keys_from_flags(flags, key.clone());
                    preview.set_text(&format_shortcut_keys(&keys));
                    *rec_c.shortcut_keys.borrow_mut() = keys;
                    rec_c.captured_modifiers.set(modifiers);
                    *rec_c.captured_key.borrow_mut() = Some(key);
                    rec_c.recording.set(false);
                    if let Some(btn) = start_w.upgrade() {
                        btn.set_label(i18n::t("macro_start_recording"));
                    }
                    if let Some(dialog) = dialog_w.upgrade() {
                        restore_system_shortcuts(&dialog);
                    }
                    glib::Propagation::Stop
                }
                RecorderMode::Sequence => {
                    let Some(key) = resolve_recorded_key(keyval, keycode) else {
                        error.set_label(i18n::t("macro_unsupported_key"));
                        error.set_visible(true);
                        return glib::Propagation::Stop;
                    };
                    let mut steps = rec_c.sequence_steps.borrow_mut();
                    steps.push(MacroStep { key, pressed: true });
                    preview.set_text(&sequence_preview(&steps));
                    glib::Propagation::Stop
                }
            }
        });
    }
    {
        let rec_c = rec.clone();
        let preview_w = preview_label.downgrade();
        controller.connect_key_released(move |_, keyval, keycode, _modifiers| {
            if !rec_c.recording.get() || rec_c.mode.get() != RecorderMode::Sequence {
                return;
            }
            let Some(preview) = preview_w.upgrade() else {
                return;
            };
            let Some(key) = resolve_recorded_key(keyval, keycode) else {
                return;
            };
            let mut steps = rec_c.sequence_steps.borrow_mut();
            steps.push(MacroStep {
                key,
                pressed: false,
            });
            preview.set_text(&sequence_preview(&steps));
        });
    }
    dialog.add_controller(controller);

    {
        let state_c = state.clone();
        let refresh_c = refresh.clone();
        let rec_c = rec.clone();
        let anchor_w = anchor.downgrade();
        let dialog_w = dialog.downgrade();
        let error_w = error_label.downgrade();
        let start_w = start_btn.downgrade();
        save_btn.connect_clicked(move |_| {
            let Some(error) = error_w.upgrade() else {
                return;
            };
            error.set_visible(false);
            let binding = match rec_c.mode.get() {
                RecorderMode::Shortcut => {
                    let keys = rec_c.shortcut_keys.borrow().clone();
                    if keys.is_empty() {
                        error.set_label(i18n::t("macro_err_no_shortcut"));
                        error.set_visible(true);
                        return;
                    }
                    MacroBinding::Shortcut { keys }
                }
                RecorderMode::Sequence => {
                    let steps = rec_c.sequence_steps.borrow().clone();
                    if steps.is_empty() {
                        error.set_label(i18n::t("macro_err_no_sequence"));
                        error.set_visible(true);
                        return;
                    }
                    MacroBinding::Sequence { steps }
                }
            };
            rec_c.recording.set(false);
            if let Some(dialog) = dialog_w.upgrade() {
                restore_system_shortcuts(&dialog);
            }
            if let Some(btn) = start_w.upgrade() {
                btn.set_label(i18n::t("macro_start_recording"));
            }

            let (previous, candidate) = {
                let mut config = state_c.config.borrow_mut();
                let Some(slot) = config
                    .layers
                    .get_mut(layer)
                    .and_then(|layer_bindings| layer_bindings.get_mut(key_idx))
                else {
                    error.set_label(i18n::t("macro_save_failed"));
                    error.set_visible(true);
                    return;
                };
                let previous = slot.clone();
                *slot = binding;
                (previous, config.clone())
            };
            if let Err(e) = omen_types::macro_keys::encode_macro_table(&candidate) {
                if let Some(slot) = state_c
                    .config
                    .borrow_mut()
                    .layers
                    .get_mut(layer)
                    .and_then(|layer_bindings| layer_bindings.get_mut(key_idx))
                {
                    *slot = previous;
                }
                let msg = format!("{}: {}", i18n::t("macro_save_failed"), e);
                error.set_label(&msg);
                error.set_visible(true);
                return;
            }
            refresh_c();

            let dialog_w2 = dialog_w.clone();
            let error_w2 = error_w.clone();
            let anchor_w2 = anchor_w.clone();
            let state_c2 = state_c.clone();
            let refresh_c2 = refresh_c.clone();
            glib::spawn_future_local(async move {
                let res = crate::settings_backup_ui::on_runtime(async move {
                    crate::daemon_client::set_macro_config(&candidate).await
                })
                .await;
                match res {
                    Ok(()) => {
                        if layer == 0 {
                            let mut actions = state_c2.actions.borrow_mut();
                            if actions
                                .action_for_p_index(key_idx)
                                .is_some_and(HotkeyAction::is_custom_software_action)
                            {
                                actions.set_action_for_p_index(key_idx, HotkeyAction::Default);
                                let _ = actions.save_to_user_settings();
                            }
                            drop(actions);
                            refresh_c2();
                        }
                        if let Some(anchor) = anchor_w2.upgrade() {
                            let msg = i18n::t("macro_saved")
                                .replace("{key}", &format!("P{}", key_idx + 1));
                            toast(&anchor, &msg);
                        }
                        if let Some(dialog) = dialog_w2.upgrade() {
                            dialog.close();
                        }
                    }
                    Err(e) => {
                        if let Some(slot) = state_c2
                            .config
                            .borrow_mut()
                            .layers
                            .get_mut(layer)
                            .and_then(|layer_bindings| layer_bindings.get_mut(key_idx))
                        {
                            *slot = previous;
                        }
                        refresh_c2();
                        let msg = format!("{}: {}", i18n::t("macro_save_failed"), e);
                        if let Some(error) = error_w2.upgrade() {
                            error.set_label(&msg);
                            error.set_visible(true);
                        }
                        if let Some(anchor) = anchor_w2.upgrade() {
                            toast(&anchor, &msg);
                        }
                    }
                }
            });
        });
    }

    {
        let dialog_w = dialog.downgrade();
        cancel_btn.connect_clicked(move |_| {
            if let Some(dialog) = dialog_w.upgrade() {
                restore_system_shortcuts(&dialog);
                dialog.close();
            }
        });
    }

    dialog.connect_close_request(move |window| {
        restore_system_shortcuts(window);
        glib::Propagation::Proceed
    });

    dialog.present();
    let _ = content.grab_focus();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gdk_key_mapping_produces_encoder_accepted_names() {
        let cases: &[(&str, Option<&str>)] = &[
            ("a", Some("a")),
            ("A", Some("a")),
            ("z", Some("z")),
            ("0", Some("0")),
            ("9", Some("9")),
            ("Return", Some("enter")),
            ("KP_Enter", Some("enter")),
            ("Escape", Some("esc")),
            ("Tab", Some("tab")),
            ("BackSpace", Some("backspace")),
            ("space", Some("space")),
            ("Caps_Lock", Some("capslock")),
            ("minus", Some("minus")),
            ("equal", Some("equal")),
            ("bracketleft", Some("leftbrace")),
            ("bracketright", Some("rightbrace")),
            ("backslash", Some("backslash")),
            ("semicolon", Some("semicolon")),
            ("apostrophe", Some("apostrophe")),
            ("grave", Some("grave")),
            ("comma", Some("comma")),
            ("period", Some("dot")),
            ("slash", Some("slash")),
            ("Control_L", Some("lctrl")),
            ("Control_R", Some("rctrl")),
            ("Shift_L", Some("lshift")),
            ("Shift_R", Some("rshift")),
            ("Alt_L", Some("lalt")),
            ("Alt_R", Some("ralt")),
            ("Super_L", Some("lsuper")),
            ("F1", Some("f1")),
            ("F12", Some("f12")),
            ("Up", Some("up")),
            ("Down", Some("down")),
            ("Left", Some("left")),
            ("Right", Some("right")),
            ("Insert", Some("insert")),
            ("Delete", Some("delete")),
            ("Home", Some("home")),
            ("End", Some("end")),
            ("Page_Up", Some("pageup")),
            ("Page_Down", Some("pagedown")),
            ("KP_5", Some("kp5")),
            ("exclam", Some("1")),
            ("at", Some("2")),
            ("question", Some("slash")),
            ("F13", None),
            ("Pause", Some("pause")),
            ("Break", Some("pause")),
            ("Print", Some("printscreen")),
            ("Sys_Req", Some("printscreen")),
            ("Scroll_Lock", Some("scrolllock")),
            ("Num_Lock", Some("numlock")),
            ("Menu", Some("menu")),
            ("XF86AudioPlay", Some("playpause")),
            ("XF86AudioPause", Some("playpause")),
            ("XF86AudioStop", Some("stop")),
            ("XF86AudioPrev", Some("prevtrack")),
            ("XF86AudioNext", Some("nexttrack")),
            ("XF86AudioMute", Some("mute")),
            ("XF86AudioLowerVolume", Some("volumedown")),
            ("XF86AudioRaiseVolume", Some("volumeup")),
        ];
        for &(name, expected) in cases {
            let gdk_key = gdk::Key::from_name(name);
            assert!(gdk_key.is_some(), "GDK key name not found: {name}");
            if let Some(gdk_key) = gdk_key {
                let mapped = gdk_key_to_macro_key(gdk_key);
                assert_eq!(mapped.as_deref(), expected, "mapping for GDK key {name}");
                if let Some(mapped_name) = mapped {
                    assert!(
                        is_supported_macro_key(&mapped_name),
                        "encoder rejected mapped key {mapped_name} for GDK key {name}"
                    );
                }
            }
        }
    }

    #[test]
    fn resolve_recorded_key_prefers_evdev_then_falls_back_to_gdk() {
        let cases = [
            (gdk::Key::Pause, 119 + 8, "pause"),
            (gdk::Key::Up, 103 + 8, "up"),
            (gdk::Key::Down, 108 + 8, "down"),
            (gdk::Key::Left, 105 + 8, "left"),
            (gdk::Key::Right, 106 + 8, "right"),
            (gdk::Key::Print, 99 + 8, "printscreen"),
            (gdk::Key::AudioPlay, 164 + 8, "playpause"),
            (gdk::Key::AudioMute, 113 + 8, "mute"),
        ];
        for (keyval, keycode, expected) in cases {
            assert_eq!(
                resolve_recorded_key(keyval, keycode).as_deref(),
                Some(expected),
                "keycode {keycode}"
            );
        }
        // The physical keycode wins over a layout/IME-translated keyval.
        assert_eq!(
            resolve_recorded_key(gdk::Key::Pause, 30 + 8).as_deref(),
            Some("a")
        );
        // Invalid physical keycodes fall back to the GDK keyval.
        assert_eq!(
            resolve_recorded_key(gdk::Key::Pause, 0).as_deref(),
            Some("pause")
        );
    }

    #[test]
    fn shortcut_and_sequence_helpers_build_valid_bindings() {
        let flags = merged_modifier_flags(
            gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK,
            ManualModifiers::default(),
            None,
        );
        let keys = shortcut_keys_from_flags(flags, "s".to_string());
        assert_eq!(
            keys,
            vec!["ctrl".to_string(), "shift".to_string(), "s".to_string()]
        );
        let binding = MacroBinding::Shortcut { keys };
        assert_eq!(binding.display_label(0), "Ctrl + Shift + S");
        assert_eq!(
            format_shortcut_keys(&binding_label_keys(&binding)),
            "Ctrl + Shift + S"
        );

        let steps = vec![
            MacroStep {
                key: "a".to_string(),
                pressed: true,
            },
            MacroStep {
                key: "a".to_string(),
                pressed: false,
            },
        ];
        assert_eq!(sequence_preview(&steps), "a -a");
        let binding = MacroBinding::Sequence { steps };
        assert_eq!(binding.display_label(1), "Sequence: A -A");
    }

    fn binding_label_keys(binding: &MacroBinding) -> Vec<String> {
        match binding {
            MacroBinding::Shortcut { keys } => keys.clone(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn layer_tabs_follow_hardware_trigger_order() {
        assert_eq!(LAYER_TAB_ORDER, [0, 3, 2, 4, 1]);
    }

    #[test]
    fn localized_binding_labels_format_default_and_shortcut() {
        assert_eq!(
            binding_label_with_templates(
                &MacroBinding::Default,
                0,
                "Default ({key})",
                "Sequence: ",
                "Empty shortcut",
                "Empty sequence",
            ),
            "Default (F13)"
        );
        assert_eq!(
            binding_label_with_templates(
                &MacroBinding::Default,
                5,
                "默认 ({key})",
                "序列：",
                "空快捷键",
                "空序列",
            ),
            "默认 (F18)"
        );
        let shortcut = MacroBinding::Shortcut {
            keys: vec!["alt".into(), "super".into(), "v".into()],
        };
        assert_eq!(
            binding_label_with_templates(
                &shortcut,
                0,
                "Default ({key})",
                "Sequence: ",
                "Empty shortcut",
                "Empty sequence",
            ),
            "Alt + Super + V"
        );
        let sequence = MacroBinding::Sequence {
            steps: vec![
                MacroStep {
                    key: "a".into(),
                    pressed: true,
                },
                MacroStep {
                    key: "b".into(),
                    pressed: false,
                },
            ],
        };
        assert_eq!(
            binding_label_with_templates(
                &sequence,
                1,
                "Default ({key})",
                "序列：",
                "空快捷键",
                "空序列",
            ),
            "序列：A -B"
        );
    }

    #[test]
    fn modifier_preview_lists_held_modifiers_in_canonical_order() {
        let state = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
        assert_eq!(
            modifier_preview(state, ManualModifiers::default(), Some(gdk::Key::Control_L)),
            "Ctrl + Shift + ..."
        );
    }

    #[test]
    fn manual_modifiers_merge_with_held_modifiers_without_duplicates() {
        let manual = ManualModifiers {
            ctrl: false,
            shift: true,
            alt: true,
            super_key: true,
        };
        let state = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK;
        let flags = merged_modifier_flags(state, manual, None);
        let keys = shortcut_keys_from_flags(flags, "v".to_string());
        assert_eq!(
            keys,
            vec![
                "ctrl".to_string(),
                "shift".to_string(),
                "alt".to_string(),
                "super".to_string(),
                "v".to_string(),
            ]
        );
        assert_eq!(
            modifier_preview(gdk::ModifierType::empty(), manual, None),
            "Shift + Alt + Super + ..."
        );
        assert_eq!(
            modifier_preview(
                gdk::ModifierType::empty(),
                ManualModifiers {
                    alt: true,
                    super_key: true,
                    ..ManualModifiers::default()
                },
                None
            ),
            "Alt + Super + ..."
        );
    }

    #[test]
    fn classify_hardware_matches_verified_omen_and_victus_models() {
        assert_eq!(
            classify_hardware("88F7", "OMEN by HP Laptop 17-ck0xxx"),
            HardwareMatchTier::Verified
        );
        assert_eq!(
            classify_hardware("8BB0", "OMEN by HP Laptop 17-cm2xxx"),
            HardwareMatchTier::Verified
        );
        assert_eq!(
            classify_hardware("8A17", "OMEN by HP Laptop 17-ck1xxx"),
            HardwareMatchTier::OmenSeries
        );
        assert_eq!(
            classify_hardware("8BB1", "OMEN by HP Laptop 17-cm2010nr"),
            HardwareMatchTier::OmenSeries
        );
        assert_eq!(
            classify_hardware("8603", "OMEN by HP Laptop 17-cb0020nr"),
            HardwareMatchTier::OmenSeries
        );
        assert_eq!(
            classify_hardware("8990", "OMEN by HP Gaming Laptop 16-k0xxx"),
            HardwareMatchTier::OmenSeries
        );
        assert_eq!(
            classify_hardware("8A25", "Victus by HP Gaming Laptop 16-d1xxx"),
            HardwareMatchTier::VictusOrOther
        );
        assert_eq!(
            classify_hardware("9999", "Unknown Laptop"),
            HardwareMatchTier::VictusOrOther
        );
    }

    #[test]
    fn classify_desktop_for_calc_detects_minimal_and_full_desktops() {
        assert_eq!(
            classify_desktop_for_calc("niri"),
            CalcDesktopKind::MinimalCompositor
        );
        assert_eq!(
            classify_desktop_for_calc("wlroots:sway"),
            CalcDesktopKind::MinimalCompositor
        );
        assert_eq!(
            classify_desktop_for_calc("Hyprland"),
            CalcDesktopKind::MinimalCompositor
        );
        assert_eq!(
            classify_desktop_for_calc("ubuntu:GNOME"),
            CalcDesktopKind::FullDesktop
        );
        assert_eq!(
            classify_desktop_for_calc("KDE"),
            CalcDesktopKind::FullDesktop
        );
        assert_eq!(classify_desktop_for_calc(""), CalcDesktopKind::Other);
    }

    #[test]
    fn guide_dismissed_state_preserves_existing_settings_json() {
        let dir =
            std::env::temp_dir().join(format!("omen-macro-guide-test-{}", std::process::id()));
        let path = dir.join("settings.json");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(&path, r#"{"ui_scale": 1.2, "language": "zh"}"#).ok();

        assert!(!read_guide_dismissed_from_path(&path));
        write_guide_dismissed_to_path(&path, true);
        assert!(read_guide_dismissed_from_path(&path));

        let raw = std::fs::read_to_string(&path).unwrap_or_default();
        let parsed: serde_json::Value =
            serde_json::from_str(&raw).unwrap_or_else(|_| serde_json::json!({}));
        assert_eq!(parsed["ui_scale"], serde_json::json!(1.2));
        assert_eq!(parsed["language"], serde_json::json!("zh"));
        assert_eq!(parsed["macro_guide_dismissed"], serde_json::json!(true));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verified_header_badge_text_formats_board_and_falls_back() {
        let (label, tooltip) = verified_header_badge_text(" 88F7 ");
        assert!(label.contains("88F7"));
        assert!(tooltip.contains("88F7"));

        let (empty_label, empty_tooltip) = verified_header_badge_text("");
        assert_eq!(empty_label, i18n::t("macro_source_verified_badge"));
        assert_eq!(
            empty_tooltip,
            i18n::t("macro_source_verified_tooltip_generic")
        );

        let unknown = i18n::t("macro_detect_unknown");
        let (unk_label, unk_tooltip) = verified_header_badge_text(unknown);
        assert_eq!(unk_label, i18n::t("macro_source_verified_badge"));
        assert_eq!(
            unk_tooltip,
            i18n::t("macro_source_verified_tooltip_generic")
        );
    }
}
