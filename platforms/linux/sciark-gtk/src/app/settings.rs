//! 设置窗口：M4.1 新增「AI」页签，M5.1 新增「更新」页签。
//!
//! AI 设置走 core 的 `ai.settings` / `ai.saveSettings`；密钥完全留在本机，写入
//! 数据目录下的 `ai-key`（0600 文件），不进入 core，也不进入任何 RPC。
//! 「测试连接」在后台线程用 soup3 发一次真实请求，60 秒超时，主线程只负责渲染。
//!
//! 更新页走 `app.updateSettings` / `app.saveUpdateSettings` / `app.checkUpdate`：
//! 只用清单读版本与 Linux 资产信息，不下载、不安装，检查和网络都在后台线程。

use std::rc::Rc;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

use gtk::prelude::*;
use gtk::glib;

use super::AppState;
use crate::backend::ai::{self, AiError, AiSettings};
use crate::backend::{CoreError, UpdateCheck, UPDATE_MANIFEST_URL_MAX};

/// provider → (baseUrl, model) 的界面默认值；custom 不覆盖用户输入。
const PROVIDER_DEFAULTS: [(&str, &str, &str); 3] = [
    ("deepseek", "https://api.deepseek.com/v1", "deepseek-chat"),
    ("openai", "https://api.openai.com/v1", "gpt-4o-mini"),
    ("custom", "", ""),
];

/// UI 上必须出现的一句说明：密钥是普通本机文件，不是钥匙串。
const KEY_NOTE: &str = "密钥只写入本机数据目录的 ai-key 文件（权限 0600，仅本机 0600 文件，不是系统钥匙串）；界面不回显，清除即删除文件。";

pub fn open(state: &Rc<AppState>, parent: &gtk::ApplicationWindow) -> gtk::ApplicationWindow {
    let window = gtk::ApplicationWindow::builder()
        .transient_for(parent)
        .title("设置 — 智研方舟 SciArk")
        .default_width(900)
        .default_height(800)
        .build();
    window.add_css_class("sciark-window");

    let header = gtk::HeaderBar::new();
    header.set_show_title_buttons(false);
    let title = gtk::Label::new(Some("设置"));
    title.add_css_class("card-title");
    header.set_title_widget(Some(&title));
    header.pack_end(&super::window_controls(window.upcast_ref()));
    window.set_titlebar(Some(&header));

    let notebook = gtk::Notebook::new();
    notebook.set_widget_name("settings-notebook");
    notebook.set_hexpand(true);
    notebook.set_vexpand(true);

    let general = build_general_page(state);
    notebook.append_page(&general, Some(&gtk::Label::new(Some("通用"))));

    let ai_state = build_ai_page(state);
    notebook.append_page(&ai_state.page, Some(&gtk::Label::new(Some("AI"))));

    let update_state = build_update_page(state);
    notebook.append_page(&update_state.page, Some(&gtk::Label::new(Some("更新"))));

    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(16);
    root.set_margin_end(16);
    root.append(&notebook);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let close = gtk::Button::with_label("关闭");
    close.set_widget_name("settings-close");
    close.connect_clicked({
        let window = window.clone();
        move |_| window.close()
    });
    footer.append(&close);
    root.append(&footer);

    window.set_child(Some(&root));

    // 载入存放在各页的构建函数里完成（窗口已存在时也能复用）。
    ai_state.load();
    update_state.load();
    window.present();
    window
}

// ---------------------------------------------------------------------------
// 通用页
// ---------------------------------------------------------------------------

fn build_general_page(state: &Rc<AppState>) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.set_margin_top(16);
    page.set_margin_bottom(16);
    page.set_margin_start(16);
    page.set_margin_end(16);

    let heading = gtk::Label::new(Some("界面与数据目录"));
    heading.add_css_class("card-title");
    heading.set_halign(gtk::Align::Start);
    page.append(&heading);

    let note = gtk::Label::new(Some(
        "M4.1 只新增 AI 设置；主题 / 语言仍以 core 的 settings.get 为准，M5 再做可编辑项。",
    ));
    note.add_css_class("muted");
    note.set_wrap(true);
    note.set_xalign(0.0);
    page.append(&note);

    let panel = gtk::Box::new(gtk::Orientation::Vertical, 8);
    panel.add_css_class("panel");
    panel.set_margin_top(6);
    panel.append(&detail_row("界面语言", &state.settings.locale));
    panel.append(&detail_row("主题", &state.settings.theme));
    panel.append(&detail_row("数据目录", &state.data_dir));
    panel.append(&detail_row("密钥文件", &ai::key_path(&state.data_dir).display().to_string()));
    panel.append(&detail_row(
        "后端",
        &format!("{} · 契约 v{}", state.backend_label(), state.contract_version),
    ));
    page.append(&panel);

    let backend_note = gtk::Label::new(Some(&format!(
        "{}。密钥文件不会随设置一起发给 core；换成别的后端时仍只在本机数据目录里。",
        state.backend_detail()
    )));
    backend_note.add_css_class("faint");
    backend_note.set_wrap(true);
    backend_note.set_xalign(0.0);
    page.append(&backend_note);

    page
}

fn detail_row(key: &str, value: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let label = gtk::Label::new(Some(key));
    label.add_css_class("detail-key");
    label.set_size_request(110, -1);
    label.set_xalign(0.0);
    let content = gtk::Label::new(Some(value));
    content.add_css_class("detail-value");
    content.set_selectable(true);
    content.set_wrap(true);
    content.set_xalign(0.0);
    row.append(&label);
    row.append(&content);
    row
}

// ---------------------------------------------------------------------------
// AI 页
// ---------------------------------------------------------------------------

/// AI 页保留控件句柄，供载入 / 保存 / 测试回调复用。
struct AiPage {
    page: gtk::Box,
    provider: gtk::DropDown,
    base_url: gtk::Entry,
    model: gtk::Entry,
    temperature: gtk::SpinButton,
    max_tokens: gtk::SpinButton,
    enabled: gtk::Switch,
    key_entry: gtk::Entry,
    key_status: gtk::Label,
    save_status: gtk::Label,
    test_status: gtk::Label,
    test_detail: gtk::Label,
    save_button: gtk::Button,
    save_key_button: gtk::Button,
    clear_key_button: gtk::Button,
    test_button: gtk::Button,
    state: Rc<AppState>,
    data_dir: String,
    key_path: String,
}

impl AiPage {
    fn load(&self) {
        match self.settings_source() {
            Ok(settings) => {
                self.fill(&settings);
                self.set_save_status("已从 core 读取 AI 设置（ai.settings）。", false);
            }
            Err(error) => {
                self.fill(&AiSettings::default());
                let message = core_hint(&error, "sciark-core 0.12.0+");
                if matches!(error.code(), Some("method_not_found") | Some("unknown_method")) {
                    self.set_save_status(
                        &format!("{message}；下面显示本机默认值，保存需要 native core 0.12.0+。"),
                        false,
                    );
                } else {
                    self.set_save_status(&format!("读取 AI 设置失败：{message}"), true);
                }
            }
        }
        self.refresh_key_status(None);
    }

    fn settings_source(&self) -> Result<AiSettings, CoreError> {
        // 设置窗口只读 core；后端选择在启动时已经固定。
        self.state.client.ai_settings()
    }

    fn fill(&self, settings: &AiSettings) {
        let index = ai::AI_PROVIDERS
            .iter()
            .position(|provider| *provider == settings.provider.as_str())
            .unwrap_or(2) as u32;
        self.provider.set_selected(index);
        self.base_url.set_text(&settings.base_url);
        self.model.set_text(&settings.model);
        self.temperature.set_value(settings.temperature.clamp(0.0, 2.0));
        self.max_tokens
            .set_value(settings.max_tokens.clamp(1, 32_768) as f64);
        self.enabled.set_active(settings.enabled);
    }

    fn collect(&self) -> AiSettings {
        let provider = ai::AI_PROVIDERS
            .get(self.provider.selected() as usize)
            .copied()
            .unwrap_or("custom")
            .to_string();
        AiSettings {
            provider,
            base_url: self.base_url.text().trim().to_string(),
            model: self.model.text().trim().to_string(),
            temperature: self.temperature.value(),
            max_tokens: self.max_tokens.value().round().clamp(1.0, 32_768.0) as u32,
            enabled: self.enabled.is_active(),
        }
    }

    fn set_save_status(&self, text: &str, is_error: bool) {
        set_status(&self.save_status, text, is_error);
    }

    fn set_test_status(&self, text: &str, is_error: bool) {
        set_status(&self.test_status, text, is_error);
    }

    fn refresh_key_status(&self, hint: Option<&str>) {
        match ai::read_ai_key(&self.data_dir) {
            Ok(Some(_)) => {
                self.key_status
                    .set_text("密钥：已配置（只显示状态，不回显内容）");
                set_status(&self.key_status, self.key_status.text().as_str(), false);
            }
            Ok(None) => {
                self.key_status.set_text("密钥：未配置");
                set_status(&self.key_status, self.key_status.text().as_str(), false);
            }
            Err(error) => {
                set_status(&self.key_status, &format!("读取密钥失败：{error}"), true);
            }
        }
        if let Some(hint) = hint {
            let current = self.key_status.text().to_string();
            self.key_status.set_text(&format!("{current} · {hint}"));
        }
    }
}

fn build_ai_page(state: &Rc<AppState>) -> AiPage {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.set_margin_top(16);
    page.set_margin_bottom(16);
    page.set_margin_start(16);
    page.set_margin_end(16);

    let heading = gtk::Label::new(Some("AI 设置（M4.1）"));
    heading.add_css_class("card-title");
    heading.set_halign(gtk::Align::Start);
    page.append(&heading);

    let intro = gtk::Label::new(Some(
        "AI 只用本机保存的密钥调用 OpenAI 兼容的 /chat/completions；设置保存到 core 的 settings.json，密钥不进入 core。",
    ));
    intro.add_css_class("muted");
    intro.set_wrap(true);
    intro.set_xalign(0.0);
    page.append(&intro);

    let row1 = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let provider = gtk::DropDown::from_strings(&ai::AI_PROVIDERS);
    provider.set_widget_name("ai-provider");
    provider.set_hexpand(true);
    row1.append(&field_row("Provider", provider.clone().upcast_ref()));

    let enabled = gtk::Switch::new();
    enabled.set_widget_name("ai-enabled");
    enabled.set_active(false);
    enabled.set_valign(gtk::Align::Center);
    row1.append(&field_row("启用 AI", enabled.clone().upcast_ref()));
    page.append(&row1);

    let base_url = gtk::Entry::builder()
        .placeholder_text("https://api.deepseek.com/v1")
        .hexpand(true)
        .build();
    base_url.set_widget_name("ai-base-url");
    page.append(&entry_row("Base URL", &base_url));

    let model = gtk::Entry::builder()
        .placeholder_text("deepseek-chat")
        .hexpand(true)
        .build();
    model.set_widget_name("ai-model");
    page.append(&entry_row("模型", &model));

    let row2 = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    let temperature = gtk::SpinButton::with_range(0.0, 2.0, 0.1);
    temperature.set_digits(2);
    temperature.set_value(0.7);
    temperature.set_widget_name("ai-temperature");
    temperature.set_hexpand(true);
    row2.append(&field_row("Temperature（0–2）", temperature.clone().upcast_ref()));

    let max_tokens = gtk::SpinButton::with_range(1.0, 32_768.0, 1.0);
    max_tokens.set_digits(0);
    max_tokens.set_value(2048.0);
    max_tokens.set_widget_name("ai-max-tokens");
    max_tokens.set_hexpand(true);
    row2.append(&field_row("Max tokens（1–32768）", max_tokens.clone().upcast_ref()));
    page.append(&row2);

    let save_button = gtk::Button::with_label("保存设置");
    save_button.set_widget_name("ai-save-settings");
    save_button.add_css_class("primary");
    save_button.set_halign(gtk::Align::Start);

    let save_status = gtk::Label::new(None);
    save_status.add_css_class("library-status");
    save_status.set_wrap(true);
    save_status.set_xalign(0.0);
    save_status.set_widget_name("ai-save-status");

    let save_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    save_row.append(&save_button);
    save_row.append(&save_status);
    page.append(&save_row);

    let hairline = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    hairline.add_css_class("hairline");
    hairline.set_margin_top(6);
    hairline.set_margin_bottom(6);
    page.append(&hairline);

    let key_heading = gtk::Label::new(Some("API 密钥"));
    key_heading.add_css_class("library-title");
    key_heading.set_halign(gtk::Align::Start);
    page.append(&key_heading);

    let key_note = gtk::Label::new(Some(KEY_NOTE));
    key_note.add_css_class("faint");
    key_note.set_wrap(true);
    key_note.set_xalign(0.0);
    page.append(&key_note);

    let key_entry = gtk::Entry::builder()
        .placeholder_text("粘贴密钥后点「保存密钥」（不会回显）")
        .hexpand(true)
        .build();
    key_entry.set_visibility(false);
    key_entry.set_input_purpose(gtk::InputPurpose::Password);
    key_entry.set_widget_name("ai-key");
    page.append(&entry_row("密钥", &key_entry));

    let key_status = gtk::Label::new(Some("密钥：未配置"));
    key_status.add_css_class("library-status");
    key_status.set_xalign(0.0);
    key_status.set_widget_name("ai-key-status");
    page.append(&key_status);

    let save_key_button = gtk::Button::with_label("保存密钥");
    save_key_button.set_widget_name("ai-save-key");
    let clear_key_button = gtk::Button::with_label("清除密钥");
    clear_key_button.set_widget_name("ai-clear-key");
    let test_button = gtk::Button::with_label("测试连接");
    test_button.set_widget_name("ai-test");
    test_button.add_css_class("suggested-action");

    let key_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    key_buttons.append(&save_key_button);
    key_buttons.append(&clear_key_button);
    key_buttons.append(&test_button);
    page.append(&key_buttons);

    let test_status = gtk::Label::new(Some("尚未测试。"));
    test_status.add_css_class("library-status");
    test_status.set_wrap(true);
    test_status.set_xalign(0.0);
    test_status.set_widget_name("ai-test-status");
    page.append(&test_status);

    let test_detail = gtk::Label::new(None);
    test_detail.add_css_class("library-meta");
    test_detail.set_wrap(true);
    test_detail.set_xalign(0.0);
    test_detail.set_selectable(true);
    test_detail.set_widget_name("ai-test-detail");
    page.append(&test_detail);

    let scrolled = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&page)
        .build();
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 10);
    outer.append(&scrolled);

    let key_path = ai::key_path(&state.data_dir).display().to_string();
    let ai_page = AiPage {
        page: outer,
        provider: provider.clone(),
        base_url: base_url.clone(),
        model: model.clone(),
        temperature: temperature.clone(),
        max_tokens: max_tokens.clone(),
        enabled: enabled.clone(),
        key_entry: key_entry.clone(),
        key_status: key_status.clone(),
        save_status: save_status.clone(),
        test_status: test_status.clone(),
        test_detail: test_detail.clone(),
        save_button: save_button.clone(),
        save_key_button: save_key_button.clone(),
        clear_key_button: clear_key_button.clone(),
        test_button: test_button.clone(),
        state: state.clone(),
        data_dir: state.data_dir.clone(),
        key_path,
    };

    // provider 切换时，仅当 baseUrl/model 仍是某个 provider 的默认值才跟着切换，
    // 避免覆盖用户手填的 custom 端点。
    ai_page.provider.connect_selected_notify({
        let base_url = base_url.clone();
        let model = model.clone();
        move |dropdown| {
            let provider = ai::AI_PROVIDERS
                .get(dropdown.selected() as usize)
                .copied()
                .unwrap_or("custom");
            let (default_base, default_model) = PROVIDER_DEFAULTS
                .iter()
                .find(|(name, _, _)| *name == provider)
                .map(|(_, base, model)| (*base, *model))
                .unwrap_or(("", ""));
            let current_base = base_url.text().trim().to_string();
            let current_model = model.text().trim().to_string();
            let base_is_default = current_base.is_empty()
                || PROVIDER_DEFAULTS
                    .iter()
                    .any(|(_, base, _)| !base.is_empty() && *base == current_base);
            let model_is_default = current_model.is_empty()
                || PROVIDER_DEFAULTS
                    .iter()
                    .any(|(_, _, default)| !default.is_empty() && *default == current_model);
            if base_is_default && !default_base.is_empty() {
                base_url.set_text(default_base);
            }
            if model_is_default && !default_model.is_empty() {
                model.set_text(default_model);
            }
        }
    });

    ai_page.save_button.connect_clicked({
        let ai_page = ai_page.clone_ref();
        let state = state.clone();
        move |_| {
            let settings = ai_page.collect();
            if let Err(error) = ai::validate_ai_settings(&settings) {
                ai_page.set_save_status(&format!("设置无效：{error}"), true);
                return;
            }
            let normalized = ai::normalize_ai_settings(&settings);
            match state.client.ai_save_settings(&normalized) {
                Ok(saved) => {
                    ai_page.fill(&saved);
                    ai_page.set_save_status("已保存 AI 设置（core 已校验并写盘）。", false);
                }
                Err(error) => ai_page.set_save_status(
                    &format!("保存 AI 设置失败：{}", core_hint(&error, "sciark-core 0.12.0+")),
                    true,
                ),
            }
        }
    });

    ai_page.save_key_button.connect_clicked({
        let ai_page = ai_page.clone_ref();
        move |_| {
            let key = ai_page.key_entry.text().trim().to_string();
            if key.is_empty() {
                ai_page.set_save_status("先输入密钥；要删除已保存的密钥请点「清除密钥」。", true);
                return;
            }
            match ai::write_ai_key(&ai_page.data_dir, &key) {
                Ok(path) => {
                    ai_page.key_entry.set_text("");
                    ai_page.set_save_status(
                        &format!("已保存密钥到 {}（0600，仅本机）。", path.display()),
                        false,
                    );
                    ai_page.refresh_key_status(Some("刚写入"));
                }
                Err(error) => ai_page.set_save_status(&format!("保存密钥失败：{error}"), true),
            }
        }
    });

    ai_page.clear_key_button.connect_clicked({
        let ai_page = ai_page.clone_ref();
        move |_| match ai::clear_ai_key(&ai_page.data_dir) {
            Ok(()) => {
                ai_page.set_save_status(
                    &format!("已删除密钥文件 {}。", ai_page.key_path),
                    false,
                );
                ai_page.refresh_key_status(Some("已清除"));
            }
            Err(error) => ai_page.set_save_status(&format!("清除密钥失败：{error}"), true),
        }
    });

    ai_page.test_button.connect_clicked({
        let ai_page = ai_page.clone_ref();
        move |_| {
            let settings = ai_page.collect();
            if let Err(error) = ai::validate_ai_settings(&settings) {
                ai_page.set_test_status(&format!("连接测试失败：{error}"), true);
                return;
            }
            let key = match ai_page.key_entry.text().trim() {
                "" => ai::read_ai_key(&ai_page.data_dir),
                typed => Ok(Some(typed.to_string())),
            };
            let key = match key {
                Ok(Some(key)) => key,
                Ok(None) => {
                    ai_page.set_test_status(
                        "连接测试失败：未配置密钥（先点「保存密钥」；密钥只存本机 0600 文件）。",
                        true,
                    );
                    return;
                }
                Err(error) => {
                    ai_page.set_test_status(&format!("读取密钥失败：{error}"), true);
                    return;
                }
            };
            // 测试不受 enabled 影响：用户可以先验证再启用。
            let mut probe = ai::normalize_ai_settings(&settings);
            probe.enabled = true;
            ai_page.test_button.set_sensitive(false);
            ai_page.set_test_status(
                &format!("正在连接 {}（60 秒超时）…", probe.base_url),
                false,
            );
            ai_page.test_detail.set_text("");

            let (sender, receiver) = std::sync::mpsc::channel::<Result<ai::ChatReply, AiError>>();
            std::thread::spawn(move || {
                let _ = sender.send(ai::chat(&probe, &key, "这是一次连接测试。请只回复：pong"));
            });

            glib::timeout_add_local(Duration::from_millis(50), {
                let ai_page = ai_page.clone_ref();
                move || match receiver.try_recv() {
                    Ok(Ok(reply)) => {
                        ai_page.test_button.set_sensitive(true);
                        let elapsed = reply.elapsed.as_millis();
                        ai_page.set_test_status(
                            &format!(
                                "连接成功：{} ms · 模型 {}",
                                elapsed,
                                or_dash(&reply.model)
                            ),
                            false,
                        );
                        let mut detail = format!(
                            "回复片段：{}\n用时：{} ms · 模型：{}",
                            ai::snippet(&reply.content, 160),
                            elapsed,
                            or_dash(&reply.model)
                        );
                        match (reply.prompt_tokens, reply.completion_tokens, reply.total_tokens) {
                            (Some(prompt), Some(completion), Some(total)) => detail.push_str(
                                &format!("\n用量：prompt {prompt} · completion {completion} · total {total}"),
                            ),
                            _ => detail.push_str("\n用量：服务端未返回 usage"),
                        }
                        ai_page.test_detail.set_text(&detail);
                        glib::ControlFlow::Break
                    }
                    Ok(Err(error)) => {
                        ai_page.test_button.set_sensitive(true);
                        ai_page.set_test_status(
                            &format!("连接失败：{}", error.user_message()),
                            true,
                        );
                        ai_page.test_detail.set_text(&format!("{error}"));
                        glib::ControlFlow::Break
                    }
                    Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
                    Err(TryRecvError::Disconnected) => {
                        ai_page.test_button.set_sensitive(true);
                        ai_page.set_test_status(
                            "连接失败：测试线程意外结束，请重试。",
                            true,
                        );
                        glib::ControlFlow::Break
                    }
                }
            });
        }
    });

    ai_page
}

impl AiPage {
    fn clone_ref(&self) -> Self {
        Self {
            page: self.page.clone(),
            provider: self.provider.clone(),
            base_url: self.base_url.clone(),
            model: self.model.clone(),
            temperature: self.temperature.clone(),
            max_tokens: self.max_tokens.clone(),
            enabled: self.enabled.clone(),
            key_entry: self.key_entry.clone(),
            key_status: self.key_status.clone(),
            save_status: self.save_status.clone(),
            test_status: self.test_status.clone(),
            test_detail: self.test_detail.clone(),
            save_button: self.save_button.clone(),
            save_key_button: self.save_key_button.clone(),
            clear_key_button: self.clear_key_button.clone(),
            test_button: self.test_button.clone(),
            state: self.state.clone(),
            data_dir: self.data_dir.clone(),
            key_path: self.key_path.clone(),
        }
    }
}

// ---------------------------------------------------------------------------
// 更新页（M5.1）
// ---------------------------------------------------------------------------

/// 「更新」页的控件集合。检查只读：不下载资产、不写盘、不启动安装。
struct UpdatePage {
    page: gtk::Box,
    url: gtk::Entry,
    save_status: gtk::Label,
    result: gtk::Label,
    detail: gtk::Label,
    save_button: gtk::Button,
    check_button: gtk::Button,
    state: Rc<AppState>,
}

impl UpdatePage {
    fn clone_ref(&self) -> Self {
        Self {
            page: self.page.clone(),
            url: self.url.clone(),
            save_status: self.save_status.clone(),
            result: self.result.clone(),
            detail: self.detail.clone(),
            save_button: self.save_button.clone(),
            check_button: self.check_button.clone(),
            state: self.state.clone(),
        }
    }

    fn set_save_status(&self, text: &str, is_error: bool) {
        set_status(&self.save_status, text, is_error);
    }

    /// 读取已保存的清单地址；字段为空表示未配置。
    fn load(&self) {
        match self.state.client.update_settings() {
            Ok(settings) => {
                self.url.set_text(&settings.manifest_url);
                if settings.manifest_url.is_empty() {
                    self.set_save_status("当前未配置发布清单地址。", false);
                } else {
                    self.set_save_status(
                        &format!("已载入保存的地址：{}", settings.manifest_url),
                        false,
                    );
                }
            }
            Err(error) => {
                self.url.set_text("");
                self.set_save_status(&core_hint(&error, "sciark-core 0.15.0"), true);
            }
        }
        self.result.set_text("尚未检查。");
        self.detail.set_text("");
    }

    fn render(&self, check: &UpdateCheck) {
        let headline = if check.available {
            format!("有新版本：{}（当前 {}）", check.latest, check.current)
        } else {
            format!("已是最新：{}", check.current)
        };
        self.result.set_text(&headline);

        let mut lines = vec![
            format!("当前版本：{}", or_dash(&check.current)),
            format!("清单版本：{}", or_dash(&check.latest)),
            format!("通道：{}", or_dash(&check.channel)),
            format!("检查时间：{}", or_dash(&check.checked_at)),
        ];
        match &check.asset {
            Some(asset) => {
                lines.push(format!("Linux 资产：{}", or_dash(&asset.file)));
                lines.push(format!("资产大小：{} 字节", asset.bytes));
                lines.push(format!("SHA-256：{}", or_dash(&asset.sha256)));
            }
            None => lines.push("Linux 资产：清单没有 linux 条目。".to_string()),
        }
        if !check.notes.trim().is_empty() {
            lines.push(String::new());
            lines.push("发布说明：".to_string());
            lines.push(check.notes.clone());
        }
        self.detail.set_text(&lines.join("\n"));
    }
}

fn build_update_page(state: &Rc<AppState>) -> UpdatePage {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 12);
    page.set_margin_top(16);
    page.set_margin_bottom(16);
    page.set_margin_start(16);
    page.set_margin_end(16);

    let heading = gtk::Label::new(Some("更新检查（M5.1）"));
    heading.add_css_class("card-title");
    heading.set_halign(gtk::Align::Start);
    page.append(&heading);

    let intro = gtk::Label::new(Some(
        "从发布清单读取最新版本与 Linux 资产信息。检查是只读的：不下载资产、不校验签名、不安装。",
    ));
    intro.add_css_class("muted");
    intro.set_wrap(true);
    intro.set_xalign(0.0);
    page.append(&intro);

    let url = gtk::Entry::builder()
        .placeholder_text("https://…/sciark-release.json 或本机绝对路径")
        .hexpand(true)
        .build();
    url.set_widget_name("update-manifest-url");
    page.append(&entry_row("清单地址", &url));

    let url_note = gtk::Label::new(Some(&format!(
        "支持 http(s) URL 或本机绝对路径，最多 {UPDATE_MANIFEST_URL_MAX} 个字符；留空表示未配置。",
    )));
    url_note.add_css_class("faint");
    url_note.set_wrap(true);
    url_note.set_xalign(0.0);
    page.append(&url_note);

    let save_button = gtk::Button::with_label("保存地址");
    save_button.set_widget_name("update-save");
    save_button.add_css_class("primary");

    let check_button = gtk::Button::with_label("检查更新");
    check_button.set_widget_name("update-check");
    check_button.add_css_class("suggested-action");

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.append(&save_button);
    buttons.append(&check_button);
    page.append(&buttons);

    let save_status = gtk::Label::new(None);
    save_status.add_css_class("library-status");
    save_status.set_wrap(true);
    save_status.set_xalign(0.0);
    save_status.set_widget_name("update-save-status");
    page.append(&save_status);

    let hairline = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    hairline.add_css_class("hairline");
    hairline.set_margin_top(6);
    hairline.set_margin_bottom(6);
    page.append(&hairline);

    let result_heading = gtk::Label::new(Some("检查结果"));
    result_heading.add_css_class("library-title");
    result_heading.set_halign(gtk::Align::Start);
    page.append(&result_heading);

    let result = gtk::Label::new(Some("尚未检查。"));
    result.add_css_class("library-title");
    result.set_wrap(true);
    result.set_xalign(0.0);
    result.set_widget_name("update-result");
    page.append(&result);

    let detail = gtk::Label::new(None);
    detail.add_css_class("library-meta");
    detail.set_wrap(true);
    detail.set_xalign(0.0);
    detail.set_selectable(true);
    detail.set_widget_name("update-detail");
    page.append(&detail);

    let readonly_note = gtk::Label::new(Some(
        "检查只读：不会下载资产、不会写入磁盘、不会启动安装。安装请按发布说明手动完成。",
    ));
    readonly_note.add_css_class("faint");
    readonly_note.set_wrap(true);
    readonly_note.set_xalign(0.0);
    page.append(&readonly_note);

    let scrolled = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&page)
        .build();
    let outer = gtk::Box::new(gtk::Orientation::Vertical, 10);
    outer.append(&scrolled);

    let update_page = UpdatePage {
        page: outer,
        url: url.clone(),
        save_status: save_status.clone(),
        result: result.clone(),
        detail: detail.clone(),
        save_button: save_button.clone(),
        check_button: check_button.clone(),
        state: state.clone(),
    };

    update_page.save_button.connect_clicked({
        let update_page = update_page.clone_ref();
        move |_| {
            let url = update_page.url.text().trim().to_string();
            if url.chars().count() > UPDATE_MANIFEST_URL_MAX {
                update_page.set_save_status(
                    &format!("清单地址过长：最多 {UPDATE_MANIFEST_URL_MAX} 个字符。"),
                    true,
                );
                return;
            }
            // 协议与路径的规范化由 core 负责，界面只负责长度与展示。
            match update_page.state.client.save_update_settings(&url) {
                Ok(saved) => {
                    update_page.url.set_text(&saved.manifest_url);
                    if saved.manifest_url.is_empty() {
                        update_page.set_save_status("已保存：清单地址为空（未配置）。", false);
                    } else {
                        update_page.set_save_status(
                            &format!("已保存：{}", saved.manifest_url),
                            false,
                        );
                    }
                }
                Err(error) => update_page
                    .set_save_status(&core_hint(&error, "sciark-core 0.15.0"), true),
            }
        }
    });

    update_page.check_button.connect_clicked({
        let update_page = update_page.clone_ref();
        move |_| {
            // 空输入交给 core 的「单次参数否则已保存地址」规则处理。
            let url = update_page.url.text().trim().to_string();
            update_page.check_button.set_sensitive(false);
            update_page.result.set_text("正在检查…");
            update_page.detail.set_text("");
            let done_page = update_page.clone_ref();
            super::check_update(&update_page.state, Some(url), move |result| {
                done_page.check_button.set_sensitive(true);
                match result {
                    Ok(check) => done_page.render(&check),
                    Err(error) => {
                        done_page
                            .result
                            .set_text(&format!("检查失败：{}", error.user_message()));
                        done_page
                            .detail
                            .set_text(&core_hint(&error, "sciark-core 0.15.0"));
                    }
                }
            });
        }
    });

    update_page
}

fn entry_row(label_text: &str, entry: &gtk::Entry) -> gtk::Box {
    field_row(label_text, entry.upcast_ref())
}

fn field_row(label_text: &str, widget: &gtk::Widget) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let label = gtk::Label::new(Some(label_text));
    label.add_css_class("detail-key");
    label.set_size_request(150, -1);
    label.set_xalign(0.0);
    label.set_valign(gtk::Align::Center);
    row.append(&label);
    row.append(widget);
    row
}

fn set_status(label: &gtk::Label, text: &str, is_error: bool) {
    label.set_text(text);
    if is_error {
        label.add_css_class("library-status-error");
    } else {
        label.remove_css_class("library-status-error");
    }
}

fn core_hint(error: &CoreError, minimum: &str) -> String {
    match error.code() {
        Some("method_not_found") | Some("unknown_method") => format!(
            "{}（需要 {minimum}；当前后端可能仍是旧版 core）",
            error.user_message()
        ),
        _ => error.user_message(),
    }
}

fn or_dash(value: &str) -> &str {
    if value.trim().is_empty() {
        "未返回"
    } else {
        value
    }
}
